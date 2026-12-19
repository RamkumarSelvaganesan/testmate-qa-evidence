//! Upload flow against the mock Jira: prepare, leave-out re-export,
//! idempotent retry, queueing, the 413 fallback and the background retry.

use std::sync::{Arc, Mutex};

use testmate_core::jira::{Failure, QueueState};
use testmate_core::manifest::Manifest;

use super::*;
use crate::capture::FakeCapturer;
use crate::clock::SystemClock;
use crate::jira::mock::{self, Mock, Resp};
use crate::jira::tests::{route, script, Fake};
use crate::jira::token::{account, MemoryStore, TokenStore};
use crate::selftest::{read_docx, SAMPLE_CSV};
use crate::session::{Engine, StartRequest};

const SITE: &str = "https://acme.atlassian.net";
const EMAIL: &str = "ana@example.com";

struct World {
    _dir: tempfile::TempDir,
    engine: Mutex<Engine>,
    svc: JiraService,
    settings: Settings,
    run_id: String,
    mock: Mock,
    jira: Arc<Mutex<Fake>>,
}

fn no_progress(_: &str, _: usize, _: usize) {}

impl World {
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            engine: &self.engine,
            settings: self.settings.clone(),
            svc: &self.svc,
            progress: &no_progress,
        }
    }

    fn run(&self) -> Run {
        lock(&self.engine).load_run(&self.run_id).unwrap()
    }
}

/// A stopped TC-014 run with two images and `QA-1` as its Jira key.
async fn world(export: bool) -> World {
    let dir = tempfile::tempdir().unwrap();
    let clock = SystemClock::new();
    let mut eng = Engine::new(
        dir.path().join("runs"),
        dir.path().join("results"),
        Box::new(clock),
        "macOS 15".into(),
    );
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            tester: "Jordan".into(),
            jira_key: Some("QA-1".into()),
            ..Default::default()
        })
        .unwrap();
    let mut cap = FakeCapturer::new(&clock);
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.stop(None).unwrap();
    if export {
        eng.export(true).unwrap();
    }
    let jira = Arc::new(Mutex::new(Fake::default()));
    let j2 = jira.clone();
    let mock = mock::start(move |r| route(&j2, r)).await;
    let tokens = MemoryStore::default();
    tokens.set(&account(SITE, EMAIL), "t0ken").unwrap();
    let mut svc = JiraService::new(Box::new(tokens), &dir.path().join("jira-queue.json"));
    svc.test_base = Some(mock.base.clone());
    let settings = Settings {
        use_jira: true,
        jira_site: SITE.into(),
        jira_email: EMAIL.into(),
        ..Settings::default()
    };
    World {
        engine: Mutex::new(eng),
        svc,
        settings,
        run_id: v.run_id.to_string(),
        mock,
        jira,
        _dir: dir,
    }
}

fn job(w: &World, files: &[&str], leave_out: Vec<Uuid>) -> Job {
    Job {
        run_id: w.run_id.clone(),
        issue_key: "QA-1".into(),
        files: files.iter().map(|s| s.to_string()).collect(),
        leave_out,
    }
}

#[tokio::test]
async fn needs_export_first_then_exports_on_request() {
    let w = world(false).await;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(v.needs_export && v.files.is_empty() && v.prepare_id.is_empty());
    assert_eq!(v.issue_key, "QA-1");
    let v = prepare(&w.ctx(), &w.run_id, None, true).await.unwrap();
    assert!(!v.needs_export);
    assert_eq!(v.images.len(), 2);
    assert_eq!(v.images[0].fig, "1.1");
    let kinds: Vec<&str> = v.files.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, ["docx", "pdf"]);
    assert_eq!(v.upload_limit, Some(1_000_000));
    assert!(take_prepared(&w.svc, &v.prepare_id, "other-run").is_err());
}

#[tokio::test]
async fn leave_out_makes_a_new_version_and_a_retry_sends_nothing_twice() {
    let w = world(true).await;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let rows = take_prepared(&w.svc, &v.prepare_id, &w.run_id).unwrap();
    let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    check_files(&rows, &ids).unwrap();
    let left = v.images[1].evidence_id;
    let j = job(&w, &["docx", "pdf"], vec![left]);
    let r = upload(&w.ctx(), &j).await;
    assert_eq!(r.status, "uploaded", "{r:?}");
    assert_eq!(r.issue_url.as_deref(), Some("https://acme.atlassian.net/browse/QA-1"));
    let run = w.run();
    assert_eq!(run.report_version, 2, "a new version without the image");
    assert_eq!(run.jira_uploads.len(), 1);
    assert_eq!(run.jira_uploads[0].report_version, 2);
    assert_eq!(run.jira_uploads[0].attachment_ids.len(), 2);
    let folder = PathBuf::from(&run.last_export.as_ref().unwrap().folder);
    let m: Manifest = serde_json::from_slice(&std::fs::read(folder.join(MANIFEST_FILE)).unwrap()).unwrap();
    let excluded: Vec<&String> = m
        .files
        .iter()
        .filter(|(_, f)| f.excluded_from_upload)
        .map(|(k, _)| k)
        .collect();
    assert_eq!(excluded.len(), 1);
    let stem = &run.last_export.as_ref().unwrap().stem;
    let (text, _) = read_docx(&folder.join(naming::versioned(stem, 2, "docx"))).unwrap();
    assert!(text.contains("Removed before upload"), "placeholder in the report");
    // The same job again: no new version, no new files, no new comment.
    let r = upload(&w.ctx(), &j).await;
    assert_eq!(r.status, "uploaded");
    assert_eq!(w.run().report_version, 2);
    assert_eq!(w.mock.count("POST", "/rest/api/3/issue/QA-1/attachments"), 2);
    assert_eq!(w.mock.count("POST", "/rest/api/3/issue/QA-1/comment"), 1);
    let comment = w.jira.lock().unwrap().comments[0].1.clone();
    let text = rules::adf_text(&comment);
    assert!(text.contains(&rules::marker(run.header.id, 2)), "{text}");
    assert!(text.contains("1 image removed before upload"));
}

#[tokio::test]
async fn network_failure_is_queued_and_retried_in_the_background() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await;
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason_code, Some(Failure::Network));
    let item = w.svc.queue().get(&w.run_id).cloned().unwrap();
    assert_eq!(item.state, QueueState::Queued);
    assert_eq!(item.files, ["pdf"], "the confirmed set is kept");
    assert_eq!(retry_queue(&w.ctx()).await, 1);
    assert!(w.svc.queue().items.is_empty());
    assert_eq!(
        w.mock.count("POST", "/rest/api/3/issue/QA-1/attachments"),
        1,
        "no duplicate"
    );
    assert_eq!(w.jira.lock().unwrap().comments.len(), 1);
}

#[tokio::test]
async fn failures_403_404_413_need_action_and_401_reconnect() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(403));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await;
    assert_eq!(r.reason_code, Some(Failure::Forbidden));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::NeedsAction);
    assert_eq!(retry_queue(&w.ctx()).await, 0, "needsAction is never retried by itself");
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(401));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await;
    assert_eq!(r.reason_code, Some(Failure::Auth));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::Reconnect);
    let mut j = job(&w, &["pdf"], vec![]);
    j.issue_key = "QA-9".into();
    let r = upload(&w.ctx(), &j).await;
    assert_eq!(r.reason_code, Some(Failure::NotFound));
    assert!(r.reason.unwrap().contains("QA-9"));
    w.svc.forget(&w.run_id);
    assert!(w.svc.queue().items.is_empty());
}

#[tokio::test]
async fn too_large_falls_back_to_pdf_only_then_jpeg_then_queues() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    let r = upload(&w.ctx(), &job(&w, &["docx", "pdf"], vec![])).await;
    assert_eq!(r.status, "uploaded", "{r:?}");
    let names: Vec<String> = w.jira.lock().unwrap().attachments.iter().map(|a| a.1.clone()).collect();
    assert_eq!(names.len(), 1);
    assert!(names[0].ends_with(".pdf"), "PDF only: {names:?}");
    // Everything too large: queued with the reason.
    let w = world(true).await;
    for _ in 0..4 {
        script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    }
    let r = upload(&w.ctx(), &job(&w, &["docx", "pdf"], vec![])).await;
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason.as_deref(), Some(rules::TOO_LARGE));
    assert_eq!(w.run().report_version, 2, "the JPEG version was tried");
}

#[tokio::test]
async fn a_changed_run_drops_the_item_to_needs_check() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await;
    assert_eq!(r.status, "queued");
    lock(&w.engine)
        .with_run(&w.run_id, |e| e.export(true).map(|_| ()))
        .unwrap();
    assert_eq!(retry_queue(&w.ctx()).await, 0);
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::NeedsCheck);
}

#[tokio::test]
async fn sign_in_details_are_checked_first() {
    let w = world(true).await;
    let mut s = w.settings.clone();
    s.jira_token_expiry = "2000-01-01".into();
    assert_eq!(w.svc.creds(&s, today()).err().unwrap().message, TOKEN_EXPIRED);
    s.jira_token_expiry.clear();
    s.jira_email = "bo@example.com".into();
    assert!(w.svc.creds(&s, today()).is_err(), "token is per site and email");
    assert!(!w.svc.has_token(&s) && w.svc.has_token(&w.settings));
    s.use_jira = false;
    assert!(w.svc.creds(&s, today()).is_err());
    script(
        &w.jira,
        "GET",
        "/rest/api/3/mypermissions",
        crate::jira::tests::no_comment_permission(),
    );
    let (ok, msg, _) = test_connection(&w.svc, &w.settings, Some("QA-1")).await;
    assert!(ok, "{msg}");
    assert!(msg.starts_with("Connected as Ana Tester."), "{msg}");
    assert!(msg.contains("may not add comments"), "{msg}");
    assert!(check_files(&[], &["x".into()]).is_err());
}
