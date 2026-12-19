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
    world_with(export, false).await
}

/// An API call (with a correlation ID) and a console excerpt on step 1.
pub(crate) fn attach_api_and_console(eng: &mut Engine, step: &str) {
    let call = testmate_core::api::CallRecord::parse(
        &serde_json::json!({ "id": "c1", "tabId": 1, "resourceType": "Fetch", "method": "GET",
            "url": "https://demo-store.example/api/customer/ana.secret@example.com", "status": 500,
            "error": null, "startedAt": 1_797_585_060_000i64, "durationMs": 12,
            "response": { "headers": { "x-request-id": "req-SECRET-1" }, "body": "x" } }),
        0,
    )
    .unwrap();
    let mut ring = testmate_core::api::Ring::new(10, 1 << 20);
    let entry = testmate_core::api::ConsoleRecord::parse(
        &serde_json::json!({ "level": "error", "source": "js", "text": "CONSOLE-SECRET token=abc",
            "at": 1_797_585_060_000i64 }),
        0,
    )
    .unwrap();
    let size = entry.size();
    ring.push(entry, size);
    eng.attach_api(step, &[call], Some(&ring)).unwrap();
}

async fn world_with(export: bool, api: bool) -> World {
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
    if api {
        attach_api_and_console(&mut eng, &v.steps[0].id);
    }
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
    let p = take_prepared(&w.svc, &v.prepare_id, &w.run_id).unwrap();
    let left = v.images[1].evidence_id;
    // U10: the ticked set: both reports and the first image.
    let include = vec!["docx".to_string(), "pdf".into(), v.images[0].evidence_id.to_string()];
    let (files, leave_out) = split_include(&p, &include).unwrap();
    assert_eq!(
        (files.clone(), leave_out.clone()),
        (vec!["docx".to_string(), "pdf".into()], vec![left])
    );
    assert!(
        v.files.iter().all(|f| f.include) && v.images.iter().all(|i| i.include),
        "ticked by default"
    );
    assert_eq!(
        split_include(&p, &[v.images[0].evidence_id.to_string()]).unwrap_err(),
        "Keep the Word or PDF report."
    );
    assert!(split_include(&p, &["nope".into(), "pdf".into()]).is_err());
    let j = job(&w, &["docx", "pdf"], vec![left]);
    let r = upload(&w.ctx(), &j).await.unwrap();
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
    let r = upload(&w.ctx(), &j).await.unwrap();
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
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason_code, Some(Failure::Server));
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
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.reason_code, Some(Failure::Forbidden));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::NeedsAction);
    assert_eq!(retry_queue(&w.ctx()).await, 0, "needsAction is never retried by itself");
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(401));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.reason_code, Some(Failure::Auth));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::Reconnect);
    let mut j = job(&w, &["pdf"], vec![]);
    j.issue_key = "QA-9".into();
    let r = upload(&w.ctx(), &j).await.unwrap();
    assert_eq!(r.reason_code, Some(Failure::NotFound));
    assert!(r.reason.unwrap().contains("QA-9"));
    w.svc.forget(&w.run_id);
    assert!(w.svc.queue().items.is_empty());
}

#[tokio::test]
async fn too_large_falls_back_to_pdf_only_then_jpeg_then_queues() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    let r = upload(&w.ctx(), &job(&w, &["docx", "pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "uploaded", "{r:?}");
    let names: Vec<String> = w.jira.lock().unwrap().attachments.iter().map(|a| a.1.clone()).collect();
    assert_eq!(names.len(), 1);
    assert!(names[0].ends_with(".pdf"), "PDF only: {names:?}");
    // Everything too large: queued with the reason.
    let w = world(true).await;
    for _ in 0..4 {
        script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    }
    let r = upload(&w.ctx(), &job(&w, &["docx", "pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason.as_deref(), Some(rules::TOO_LARGE));
    assert_eq!(w.run().report_version, 2, "the JPEG version was tried");
}

#[tokio::test]
async fn a_changed_run_drops_the_item_to_needs_check() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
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

/// E14-1 ★: a manual upload and a background retry of one run never run
/// together: the second is refused ("busy") or skipped.
#[tokio::test]
async fn e14_1_one_upload_per_run_at_a_time() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "queued");
    // A manual upload holds the run's guard...
    let guard = lock(&w.engine).busy_guard(&w.run_id).unwrap();
    // ...so the background pass skips the run, sending nothing,
    let before = w.mock.requests().len();
    assert_eq!(retry_queue(&w.ctx()).await, 0);
    assert_eq!(w.mock.requests().len(), before, "nothing sent while busy");
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::Queued);
    // ...and a second manual upload or a retry's prepare is refused.
    assert_eq!(upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap_err(), BUSY);
    assert_eq!(prepare(&w.ctx(), &w.run_id, None, false).await.unwrap_err(), BUSY);
    drop(guard);
    assert_eq!(retry_queue(&w.ctx()).await, 1, "free again: sent");
    assert!(!lock(&w.engine).busy().is_busy(&w.run_id), "released after the pass");
}

/// E9-1 ★: Retry now with a bad key is refused first and the queue file is
/// not touched; a good key that fails prepare leaves it unchanged too.
#[tokio::test]
async fn e9_1_retry_checks_the_key_first_and_changes_the_item_only_after_prepare() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(503));
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    let path = w._dir.path().join("jira-queue.json");
    let saved = std::fs::read(&path).unwrap();
    let e = retry_prepare(&w.ctx(), &w.run_id, Some("qa-0"), false)
        .await
        .unwrap_err();
    assert_eq!(e, testmate_core::jira::bug::B_KEY);
    assert_eq!(std::fs::read(&path).unwrap(), saved, "queue file unchanged");
    assert!(
        retry_prepare(&w.ctx(), &w.run_id, Some("QA-9"), false).await.is_err(),
        "QA-9 does not exist"
    );
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().issue_key, "QA-1");
    // A good new key: prepare works, then the item takes it and is saved.
    let v = retry_prepare(&w.ctx(), &w.run_id, Some(" qa-1 "), false).await.unwrap();
    assert_eq!(v.issue_key, "QA-1");
}

/// E10-1: the upload works, then the run's log can't be written: the
/// message says so, the link is given, and nothing is queued.
#[tokio::test]
async fn e10_1_uploaded_but_the_local_record_failed_is_not_queued() {
    let w = world(true).await;
    let log = {
        let mut eng = lock(&w.engine);
        eng.close();
        w._dir
            .path()
            .join("runs")
            .join(&w.run_id)
            .join(testmate_core::eventlog::LOG_FILE)
    };
    let mut perm = std::fs::metadata(&log).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&log, perm.clone()).unwrap();
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    #[allow(clippy::permissions_set_readonly_false)]
    {
        perm.set_readonly(false);
        std::fs::set_permissions(&log, perm).unwrap();
    }
    assert_eq!(r.status, "uploadedLocalFail", "{r:?}");
    assert_eq!(
        r.reason.as_deref(),
        Some("Uploaded to QA-1; the local record could not be updated.")
    );
    assert_eq!(r.issue_url.as_deref(), Some("https://acme.atlassian.net/browse/QA-1"));
    assert!(w.svc.queue().items.is_empty(), "never queued");
    assert_eq!(w.jira.lock().unwrap().comments.len(), 1, "it was uploaded");
}

/// K3 Check against Jira: match, differs (manifest edited), a raised
/// version with no record (red, P2-3), and Jira not set up (a clear error).
/// GETs only.
#[tokio::test]
async fn verify_against_jira_match_differs_not_found_and_no_jira() {
    let w = world(true).await;
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "uploaded");
    let folder = PathBuf::from(&w.run().last_export.unwrap().folder);
    let posts = w.mock.requests().iter().filter(|r| r.method == "POST").count();
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.key.as_str(), c.version), ("match", "QA-1", 1));
    assert_eq!(
        c.line,
        "Jira record: manifest.json matches the upload record for v1 on QA-1."
    );
    // Someone edits manifest.json: differs.
    let mpath = folder.join(MANIFEST_FILE);
    let mut text = std::fs::read_to_string(&mpath).unwrap();
    text.push(' ');
    std::fs::write(&mpath, &text).unwrap();
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!(c.result, "differs");
    assert!(c.line.contains("the file list was changed after upload"), "{}", c.line);
    assert_eq!(
        w.mock.requests().iter().filter(|r| r.method == "POST").count(),
        posts,
        "nothing is sent"
    );
    // ★ P2-3: the edited manifest claims a raised version: red, not neutral.
    let mut m: Manifest = serde_json::from_str(&text).unwrap();
    m.report_version = 7;
    std::fs::write(&mpath, m.to_json().unwrap()).unwrap();
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.versions.clone()), ("noRecordForVersion", vec![1]));
    assert_eq!(
        c.line,
        "Jira record: No matching upload for this report version (v7) on QA-1. Jira has records for v1."
    );
    // Jira not set up.
    let mut ctx = w.ctx();
    ctx.settings.use_jira = false;
    assert_eq!(
        verify_against_jira(&ctx, &folder).await.unwrap_err(),
        "Turn on Use Jira in Settings → Jira."
    );
    // Not a run folder.
    assert!(verify_against_jira(&w.ctx(), w._dir.path())
        .await
        .unwrap_err()
        .contains("manifest.json"));
}

/// Forget the run on this machine (an auditor's computer has only the folder).
fn forget_run(w: &World) {
    lock(&w.engine).close();
    std::fs::remove_dir_all(w._dir.path().join("runs").join(&w.run_id)).unwrap();
    assert!(lock(&w.engine).load_run(&w.run_id).is_err());
}

/// ★ F15-2: Check against Jira works without the run on this machine: the
/// key comes from the folder's session.jsonl, which verifies Unchanged.
#[tokio::test]
async fn verify_against_jira_works_on_another_computer_f15_2() {
    let w = world(true).await;
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    let folder = PathBuf::from(&w.run().last_export.unwrap().folder);
    forget_run(&w);
    let v = crate::commands::verify::check(&folder, &mut |_, _| {}).unwrap();
    assert_eq!(v.jira_key.as_deref(), Some("QA-1"), "the button's key");
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.key.as_str()), ("match", "QA-1"));
}

/// ★ P2-1/P2-3: an edited session.jsonl (pointing at another issue) is not
/// trusted for the key: no key, nothing compared.
#[tokio::test]
async fn edited_session_log_is_not_trusted_for_the_key_p2_3() {
    let w = world(true).await;
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    let folder = PathBuf::from(&w.run().last_export.unwrap().folder);
    forget_run(&w);
    let log = folder.join(testmate_core::eventlog::LOG_FILE);
    let t = std::fs::read_to_string(&log).unwrap().replace("QA-1", "QA-9");
    std::fs::write(&log, t).unwrap();
    assert_eq!(crate::commands::verify::folder_jira_key(&folder), None);
    let v = crate::commands::verify::check(&folder, &mut |_, _| {}).unwrap();
    assert_eq!(v.jira_key, None);
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.key.as_str()), ("noKey", ""));
    assert!(w.mock.requests().iter().all(|r| !r.path.contains("QA-9")));
}

/// A Testmate-shaped upload comment as Jira returns it.
fn upload_comment(
    id: &str,
    run: &str,
    v: u32,
    sha: &str,
    author: &str,
    created: &str,
    updated: &str,
) -> serde_json::Value {
    let lines = [
        "Testmate QA Evidence: Passed · Place an order as a guest".to_string(),
        format!("Report version {v}"),
        format!("manifest.json SHA-256: {sha}"),
        format!("testmate-run:{run} v{v}"),
    ];
    let content: Vec<serde_json::Value> = lines
        .iter()
        .map(|l| serde_json::json!({"type": "paragraph", "content": [{"type": "text", "text": l}]}))
        .collect();
    serde_json::json!({"id": id, "body": {"type": "doc", "version": 1, "content": content},
        "author": {"accountId": author, "displayName": format!("Name {author}")},
        "created": created, "updated": updated})
}

fn comments_page(list: Vec<serde_json::Value>) -> Resp {
    Resp::json(
        200,
        serde_json::json!({"startAt": 0, "total": list.len(), "comments": list}),
    )
}

/// ★ P2-3: the tamperer raises the version and posts a matching v2 comment
/// from another account: only the first uploader's records count, so the
/// result is red. An edited record is not trusted; an older genuine export
/// says so. (The old code matched the forged comment.)
#[tokio::test]
async fn forged_edited_and_older_records_are_flagged_p2_3() {
    let w = world(true).await;
    let folder = PathBuf::from(&w.run().last_export.unwrap().folder);
    let mpath = folder.join(MANIFEST_FILE);
    let v1_sha = sha256_hex(&std::fs::read(&mpath).unwrap());
    let mut m: Manifest = serde_json::from_str(&std::fs::read_to_string(&mpath).unwrap()).unwrap();
    m.report_version = 2;
    std::fs::write(&mpath, m.to_json().unwrap()).unwrap();
    let v2_forged = sha256_hex(&std::fs::read(&mpath).unwrap());
    let t0 = "2026-12-18T09:12:00.000+0000";
    let t1 = "2026-12-18T11:00:00.000+0000";
    let path = "/rest/api/3/issue/QA-1/comment";
    let run = w.run_id.clone();
    script(
        &w.jira,
        "GET",
        path,
        comments_page(vec![
            upload_comment("10", &run, 1, &v1_sha, "acc-ana", t0, t0),
            upload_comment("11", &run, 2, &v2_forged, "acc-mallory", t1, t1),
        ]),
    );
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.versions.clone()), ("noRecordForVersion", vec![1]), "{c:?}");
    // The genuine v1 folder against v1 and a later v2 by the same uploader.
    m.report_version = 1;
    std::fs::write(&mpath, m.to_json().unwrap()).unwrap();
    let sha = sha256_hex(&std::fs::read(&mpath).unwrap());
    script(
        &w.jira,
        "GET",
        path,
        comments_page(vec![
            upload_comment("10", &run, 1, &sha, "acc-ana", t0, t0),
            upload_comment("12", &run, 2, &"b".repeat(64), "acc-ana", t1, t1),
        ]),
    );
    let c = verify_against_jira(&w.ctx(), &folder).await.unwrap();
    assert_eq!((c.result, c.latest), ("olderVersion", Some(2)), "{c:?}");
    assert_eq!(
        c.line,
        "Jira record: Matches an earlier version (v1), not the latest (v2) on QA-1 (posted 2026-12-18 09:12 +0000 by Name acc-ana)."
    );
    // The v1 record was edited after it was posted.
    script(
        &w.jira,
        "GET",
        path,
        comments_page(vec![upload_comment("10", &run, 1, &sha, "acc-ana", t0, t1)]),
    );
    assert_eq!(verify_against_jira(&w.ctx(), &folder).await.unwrap().result, "edited");
    // A later copy of the genuine comment by someone else is ignored: the earliest counts.
    script(
        &w.jira,
        "GET",
        path,
        comments_page(vec![
            upload_comment("10", &run, 1, &"c".repeat(64), "acc-ana", t0, t0),
            upload_comment("13", &run, 1, &sha, "acc-mallory", t1, t1),
        ]),
    );
    assert_eq!(verify_against_jira(&w.ctx(), &folder).await.unwrap().result, "differs");
}

// ------------------------------------------------- F17 privacy-check leaks

fn names(w: &World) -> Vec<String> {
    w.jira.lock().unwrap().attachments.iter().map(|a| a.1.clone()).collect()
}

fn ids(v: &PrepareView, keep: impl Fn(&str) -> bool) -> Vec<String> {
    v.images
        .iter()
        .map(|i| i.evidence_id.to_string())
        .chain(v.files.iter().map(|f| f.id.clone()))
        .filter(|id| keep(id))
        .collect()
}

/// F17-2 ★ (L1): PDF unticked, Word kept, too large: the JPEG fallback
/// sends the Word report, never the unticked PDF (the old code reloaded
/// `["pdf", "docx"]` and sent the PDF).
#[tokio::test]
async fn f17_2_the_size_fallback_never_sends_an_unticked_pdf() {
    let w = world(true).await;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    let r = upload(&w.ctx(), &job(&w, &["docx"], vec![])).await.unwrap();
    assert_eq!(r.status, "uploaded", "{r:?}");
    // F17 P2-3 ★: the refused Word file is not sent again as "report only"
    // (the old code tried the same docx twice before the JPEG version).
    assert_eq!(w.mock.count("POST", "/rest/api/3/issue/QA-1/attachments"), 2);
    let sent = names(&w);
    assert!(sent.iter().all(|n| !n.ends_with(".pdf")), "no PDF: {sent:?}");
    assert_eq!(sent.len(), 1);
    assert!(sent[0].ends_with(".docx"));
    // F17-5: the result says the JPEG fallback sent only the report, and the PDF was left out.
    // F17 P2-3 ★: named by the report that went, never "pdfJpeg" for Word.
    assert_eq!(r.fallback, Some("wordJpeg"));
    assert_eq!(r.sent, sent);
    assert!(r.left_out.iter().any(|n| n.ends_with(".pdf")), "{:?}", r.left_out);
    // Too large even then: a clear message, still no PDF.
    let w = world(true).await;
    for _ in 0..4 {
        script(&w.jira, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    }
    let r = upload(&w.ctx(), &job(&w, &["docx"], vec![])).await.unwrap();
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason.as_deref(), Some(TOO_LARGE_KEPT));
    assert!(names(&w).is_empty());
    assert_eq!(
        w.mock
            .requests()
            .iter()
            .filter(|q| q.method == "POST" && String::from_utf8_lossy(&q.body).contains(".pdf\""))
            .count(),
        0,
        "the PDF was never even tried"
    );
}

/// F17-1 ★ (L2): an image and a file left out once stay unticked on the
/// next check from Done, after a plain re-export, after a restart and on
/// Retry now from the queue (the old `prepare` ticked every row).
#[tokio::test]
async fn f17_1_earlier_left_out_rows_come_back_unticked() {
    let mut w = world(true).await;
    w.settings.jira_attach_images_zip = true;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let left = v.images[1].evidence_id;
    let r = upload(&w.ctx(), &job(&w, &["docx", "zip"], vec![left])).await.unwrap();
    assert_eq!(r.status, "uploaded", "{r:?}");
    assert_eq!(r.left_out.len(), 2, "{:?}", r.left_out);
    assert!(r.left_out.contains(&"Fig 1.2".to_string()), "{:?}", r.left_out);
    let unticked = |v: &PrepareView| -> Vec<String> {
        v.images
            .iter()
            .filter(|i| !i.include)
            .map(|i| i.evidence_id.to_string())
            .chain(v.files.iter().filter(|f| !f.include).map(|f| f.id.clone()))
            .collect()
    };
    let want = vec![left.to_string(), "pdf".to_string()];
    // A new upload from Done.
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert_eq!(unticked(&v), want);
    // F17-6: the zip row counts only the kept image.
    let zip = v.files.iter().find(|f| f.kind == "zip").unwrap();
    assert!(v.images.iter().all(|i| i.bytes > 0));
    assert_eq!(zip.bytes, v.images[0].bytes, "zip size without the left-out image");
    // Only "I checked": the ticked set is what the UI sends; nothing left out comes back.
    let p = take_prepared(&w.svc, &v.prepare_id, &w.run_id).unwrap();
    let include: Vec<String> = ids(&v, |id| !want.contains(&id.to_string()));
    let (files, leave_out) = split_include(&p, &include).unwrap();
    assert_eq!((files, leave_out), (vec!["docx".to_string(), "zip".into()], vec![left]));
    // A plain export from Done (manifest without exclusions) and a restart.
    lock(&w.engine)
        .with_run(&w.run_id, |e| e.export(true).map(|_| ()))
        .unwrap();
    let path = w._dir.path().join("jira-queue.json");
    let mut svc = JiraService::new(Box::new(MemoryStore::default()), &path);
    svc.test_base = Some(w.mock.base.clone());
    let tokens = MemoryStore::default();
    tokens.set(&account(SITE, EMAIL), "t0ken").unwrap();
    svc.tokens = Box::new(tokens);
    w.svc = svc;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert_eq!(unticked(&v), want, "after re-export and restart");
    // A deleted run forgets its choice.
    w.svc.forget(&w.run_id);
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(unticked(&v).is_empty());
}

/// F17-1 ★ (L2): Retry now starts from the queue item's left-out set.
#[tokio::test]
async fn f17_1_retry_now_keeps_the_queued_left_out_set() {
    let w = world(true).await;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let left = v.images[0].evidence_id;
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![left])).await.unwrap();
    assert_eq!(r.status, "queued");
    // Only the queue remembers it (e.g. a queue from before F17).
    w.svc.left_out().forget(&w.run_id);
    let v = retry_prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(!v.images[0].include && v.images[1].include);
    let docx = v.files.iter().find(|f| f.id == "docx").unwrap();
    assert!(!docx.include, "the Word report was not in the confirmed set");
    assert!(v.files.iter().find(|f| f.id == "pdf").unwrap().include);
}

/// F17-1: a left-out choice never unticks every report (the report rule).
#[test]
fn f17_1_the_report_rule_survives_an_old_choice() {
    let mut files = vec![FileRow {
        id: "pdf".into(),
        name: "a.pdf".into(),
        bytes: 1,
        kind: "pdf",
        include: true,
        sent_as: SENT_FILE,
    }];
    let left = LeftOut {
        files: vec!["pdf".into()],
        images: Vec::new(),
    };
    apply_left_out(&left, &mut [], &mut files);
    assert!(files[0].include);
}

/// F17-4 ★ (L3): with "API and console files" off, the API call and the
/// console excerpt printed in the report are still rows (`report`);
/// unticking them takes them out of the uploaded report copy (a "Left out
/// by the tester" line), while the local files and the first report stay.
#[tokio::test]
async fn f17_4_in_report_api_and_console_are_rows_and_can_be_left_out() {
    let mut w = world_with(true, true).await;
    w.settings.jira_attach_api = false;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let rows: Vec<(&str, &str, u64)> = v
        .files
        .iter()
        .filter(|f| f.kind == "api" || f.kind == "console")
        .map(|f| (f.kind, f.sent_as, f.bytes))
        .collect();
    assert_eq!(rows, [("api", SENT_REPORT, 0), ("console", SENT_REPORT, 0)]);
    let run = w.run();
    let folder = PathBuf::from(&run.last_export.as_ref().unwrap().folder);
    let stem = run.last_export.as_ref().unwrap().stem.clone();
    let (v1, _) = read_docx(&folder.join(naming::versioned(&stem, 1, "docx"))).unwrap();
    assert!(v1.contains("ana.secret@example.com") && v1.contains("CONSOLE-SECRET"));
    let p = take_prepared(&w.svc, &v.prepare_id, &w.run_id).unwrap();
    let include = ids(&v, |id| !id.ends_with(".json") && !id.ends_with(".txt"));
    let (files, leave_out) = split_include(&p, &include).unwrap();
    let r = upload(
        &w.ctx(),
        &Job {
            run_id: w.run_id.clone(),
            issue_key: "QA-1".into(),
            files,
            leave_out,
        },
    )
    .await
    .unwrap();
    assert_eq!(r.status, "uploaded", "{r:?}");
    assert_eq!(w.run().report_version, 2, "a new report copy for the upload");
    let (v2, _) = read_docx(&folder.join(naming::versioned(&stem, 2, "docx"))).unwrap();
    assert!(v2.contains(testmate_core::report::LEFT_OUT), "placeholder");
    assert!(!v2.contains("ana.secret@example.com"), "no API URL in the sent copy");
    assert!(!v2.contains("CONSOLE-SECRET"), "no console text in the sent copy");
    let pdf = std::fs::read(folder.join(naming::versioned(&stem, 2, "pdf"))).unwrap();
    assert!(!String::from_utf8_lossy(&pdf).contains("ana.secret"));
    for a in names(&w) {
        assert!(a.ends_with(".docx") || a.ends_with(".pdf"), "only reports: {a}");
    }
    // The local original: v1 and the evidence files are untouched.
    let (v1_again, _) = read_docx(&folder.join(naming::versioned(&stem, 1, "docx"))).unwrap();
    assert_eq!(v1_again, v1);
    let api_row = v.files.iter().find(|f| f.kind == "api").unwrap();
    assert!(folder.join(&api_row.id).is_file());
    // Ticked but not attached: in the report, never as a file.
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(
        v.files.iter().filter(|f| f.sent_as == SENT_REPORT).all(|f| !f.include),
        "remembered"
    );
}

/// F17-4: ticked `report` rows stay in the report and are not attached;
/// with the setting on they are `reportAndFile` and attached.
#[tokio::test]
async fn f17_4_ticked_report_rows_are_printed_not_attached() {
    let mut w = world_with(true, true).await;
    w.settings.jira_attach_api = false;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let p = take_prepared(&w.svc, &v.prepare_id, &w.run_id).unwrap();
    let (files, leave_out) = split_include(&p, &ids(&v, |_| true)).unwrap();
    let j = Job {
        run_id: w.run_id.clone(),
        issue_key: "QA-1".into(),
        files,
        leave_out,
    };
    assert_eq!(upload(&w.ctx(), &j).await.unwrap().status, "uploaded");
    assert_eq!(names(&w).len(), 2, "docx and pdf only: {:?}", names(&w));
    assert_eq!(w.run().report_version, 1, "nothing left out: no new version");
    w.settings.jira_attach_api = true;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(v
        .files
        .iter()
        .filter(|f| f.kind == "api" || f.kind == "console")
        .all(|f| f.sent_as == SENT_BOTH && f.bytes > 0));
}

// ------------------------------------------- F18 pass 2 / F17 pass 2 (★)

fn requests(w: &World) -> usize {
    w.mock.requests().len()
}

/// F18 P2-3 ★: a background re-export followed by a failed send keeps the
/// item in step with the new report version, so the next pass sends it (the
/// old code left it in needsCheck for good).
#[tokio::test]
async fn p2_3_background_reexport_then_failure_still_retries() {
    let w = world(true).await;
    let v = prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    let left = v.images[1].evidence_id;
    w.svc.close_check(&v.prepare_id);
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![left])).await.unwrap();
    assert_eq!(r.status, "queued");
    script(&w.jira, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(503));
    assert_eq!(retry_queue(&w.ctx()).await, 0);
    let item = w.svc.queue().get(&w.run_id).cloned().unwrap();
    assert_eq!(item.report_version, w.run().report_version);
    assert_eq!(item.state, QueueState::Queued);
    assert_eq!(retry_queue(&w.ctx()).await, 1, "the next pass sends it");
    assert!(w.svc.queue().items.is_empty());
}

/// F18 P2-2 ★: the background pass leaves a run alone while its Retry now
/// privacy check is open; once the check closes, it is sent.
#[tokio::test]
async fn p2_2_background_waits_while_the_retry_check_is_open() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    let r = upload(&w.ctx(), &job(&w, &["docx", "pdf"], vec![])).await.unwrap();
    assert_eq!(r.status, "queued");
    let v = retry_prepare(&w.ctx(), &w.run_id, None, false).await.unwrap();
    assert!(!v.prepare_id.is_empty(), "check is open");
    assert_eq!(retry_queue(&w.ctx()).await, 0, "not sent behind the open check");
    assert!(names(&w).is_empty());
    w.svc.close_check(&v.prepare_id);
    assert_eq!(retry_queue(&w.ctx()).await, 1);
}

/// F18 P2-2 ★: an item removed (or re-keyed) after the pass took its list
/// is read again under the guard and not sent.
#[tokio::test]
async fn p2_2_an_item_removed_during_the_pass_is_not_sent() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    let due = w.svc.queue().due();
    assert_eq!(due.len(), 1);
    w.svc.queue().remove(&w.run_id);
    assert!(retry_queue_items(&w.ctx()).await.is_empty());
    assert!(names(&w).is_empty());
}

/// F18-13 ★: the background pass has its own Stop: it neither wipes the
/// tester's Stop nor is stopped by it.
#[tokio::test]
async fn f18_13_background_and_interactive_stops_are_separate() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    w.svc.cancel.cancel();
    assert_eq!(
        retry_queue(&w.ctx()).await,
        1,
        "a Stop of the dialog never parks the queue"
    );
    assert!(w.svc.cancel.is_set(), "and the pass did not wipe it");
}

/// F18 P2-4 ★: items recovered from a damaged queue file are written back,
/// so a quit before any change keeps them.
#[test]
fn p2_4_partial_queue_recovery_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jira-queue.json");
    let good = serde_json::json!({"kind":"run","runId":"g","title":"x","issueKey":"QA-1","reason":"r",
        "reasonCode":"network","state":"queued","sinceMs":1,"reportVersion":1,"files":["pdf"],"leaveOut":[]});
    std::fs::write(
        &path,
        serde_json::to_vec(&serde_json::json!([good, {"runId": 3}])).unwrap(),
    )
    .unwrap();
    let svc = JiraService::new(Box::new(MemoryStore::default()), &path);
    assert_eq!(svc.queue().items.len(), 1);
    drop(svc);
    let svc = JiraService::new(Box::new(MemoryStore::default()), &path);
    assert_eq!(svc.queue().items.len(), 1, "the readable item survived the restart");
}

/// F18-4 + P2-1 ★: Stop after one file reached the issue leaves the run on
/// Home as `stopped` (never auto-sent); Stop before anything went leaves
/// nothing; an upload in flight at a quit is `stopped` after the restart.
#[tokio::test]
async fn f18_4_a_stopped_partial_upload_stays_as_stopped() {
    let w = world(true).await;
    script(
        &w.jira,
        "POST",
        "/rest/api/3/issue/QA-1/attachments",
        Resp::json(200, serde_json::json!([{"id": "1"}])),
    );
    script(
        &w.jira,
        "POST",
        "/rest/api/3/issue/QA-1/attachments",
        Resp::json(200, serde_json::json!([{"id": "2"}])).with_delay(5_000),
    );
    let stop = async {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        w.svc.cancel.cancel();
    };
    let (ctx, j) = (w.ctx(), job(&w, &["docx", "pdf"], vec![]));
    let (r, ()) = tokio::join!(upload(&ctx, &j), stop);
    let r = r.unwrap();
    assert_eq!(r.status, "cancelled");
    assert!(
        r.reason.as_deref().unwrap().contains("1 of 2 files is on QA-1"),
        "{r:?}"
    );
    let item = w.svc.queue().get(&w.run_id).cloned().unwrap();
    assert_eq!(item.state, QueueState::Stopped);
    assert!(!item.in_flight);
    assert_eq!(retry_queue(&w.ctx()).await, 0, "stopped is never sent by itself");

    // Stop before anything went: no item.
    let w = world(true).await;
    w.svc.cancel.cancel();
    let job2 = job(&w, &["pdf"], vec![]);
    let ctx = w.ctx();
    let fut = upload(&ctx, &job2);
    // upload() resets the Stop first; press it again as soon as it starts.
    let stop = async {
        tokio::task::yield_now().await;
        w.svc.cancel.cancel();
    };
    let (r, ()) = tokio::join!(fut, stop);
    assert_eq!(r.unwrap().status, "cancelled");
    assert!(w.svc.queue().get(&w.run_id).is_none(), "nothing went: nothing to show");
}

/// F17 P2-1 ★: a queued upload is bound to the site and account it was
/// checked for. After Settings move to another site, nothing is sent by the
/// background or by Retry now until the tester chooses "Send to <new site>".
#[tokio::test]
async fn f17_p2_1_switching_the_site_sends_nothing() {
    let mut w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(503));
    upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    let item = w.svc.queue().get(&w.run_id).cloned().unwrap();
    assert_eq!((item.site.as_str(), item.email.as_str()), (SITE, EMAIL));
    w.settings.jira_site = "https://other.atlassian.net".into();
    let before = requests(&w);
    assert_eq!(retry_queue(&w.ctx()).await, 0);
    assert_eq!(requests(&w), before, "not one request to any site");
    let run = w.run();
    assert_eq!(current_state(&item, Some(&run), &w.settings), QueueState::OtherSite);
    let e = retry_prepare(&w.ctx(), &w.run_id, None, false).await.unwrap_err();
    assert!(e.starts_with("Was for acme.atlassian.net"), "{e}");
    assert_eq!(requests(&w), before);
    // Explicit choice: the item now belongs to the new site and waits for a check.
    w.settings.jira_site = SITE.into(); // the mock answers on one address only
    w.settings.jira_email = "bo@example.com".into();
    w.svc.tokens.set(&account(SITE, "bo@example.com"), "t0ken").unwrap();
    let v = retry_prepare(&w.ctx(), &w.run_id, None, true).await;
    let item = w.svc.queue().get(&w.run_id).cloned().unwrap();
    assert_eq!(item.email, "bo@example.com");
    assert_eq!(item.state, QueueState::NeedsCheck, "{v:?}");
    assert_eq!(retry_queue(&w.ctx()).await, 0, "still waits for the confirmed check");
}

/// F18-1 ★: a successful Connect moves Reconnect items of the same site back
/// to the queue (other sites stay).
#[tokio::test]
async fn f18_1_reconnect_requeues_items_of_the_same_site() {
    let w = world(true).await;
    script(&w.jira, "GET", "/rest/api/3/issue/QA-1?fields", Resp::status(401));
    let r = upload(&w.ctx(), &job(&w, &["pdf"], vec![])).await.unwrap();
    assert_eq!(r.reason_code, Some(Failure::Auth));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::Reconnect);
    let mut other = w.settings.clone();
    other.jira_site = "https://other.atlassian.net".into();
    assert!(!w.svc.requeue_reconnect(&other));
    assert!(w.svc.requeue_reconnect(&w.settings));
    assert_eq!(w.svc.queue().get(&w.run_id).unwrap().state, QueueState::Queued);
    assert_eq!(retry_queue(&w.ctx()).await, 1);
}

/// F16-5: a retest's upload comment names the earlier run in words, with its
/// build; a first run has no retest line.
#[tokio::test]
async fn retest_comment_names_the_earlier_run() {
    let w = world(true).await;
    let mut eng = lock(&w.engine);
    let step = eng.current().unwrap().steps[0].id.clone();
    let fail = testmate_core::run::ResultInput {
        actual: Some("Cart is empty".into()),
        ..Default::default()
    };
    eng.correct_status(&step, testmate_core::model::StepStatus::Fail, fail, None)
        .unwrap();
    let earlier = eng.load_run(&w.run_id).unwrap();
    assert!(comment_for(&eng, &earlier, "QA-1", &[], 0).retest_of.is_empty());
    let r = eng.retest(Some("2026.12.19-rc2".into())).unwrap();
    let run = eng.load_run(&r.run_id.to_string()).unwrap();
    let c = comment_for(&eng, &run, "QA-1", &[], 0);
    assert!(c.retest_of.starts_with("the run of "), "{}", c.retest_of);
    assert!(
        c.retest_of.ends_with(&format!("run ID {}", w.run_id)),
        "{}",
        c.retest_of
    );
    assert_eq!(c.build, "2026.12.19-rc2");
    let text = testmate_core::jira::adf_text(&testmate_core::jira::build_comment(&c));
    assert!(text.contains("Retest of the run of "), "{text}");
}
