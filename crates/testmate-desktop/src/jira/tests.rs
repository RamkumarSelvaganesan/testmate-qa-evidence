//! Jira contract tests against a local mock server (spec J2, J-R1, J-R2):
//! 200, 401, 403, 404, 413, 429, 5xx, paging, and retry without duplicates.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use testmate_core::jira::{marker, CommentInput, Failure, SizePlan};
use uuid::Uuid;

use super::mock::{self, Mock, Req, Resp};
use super::*;

/// A small in-memory Jira with one issue, QA-1.
#[derive(Default)]
pub(crate) struct Fake {
    pub(crate) attachments: Vec<(String, String, u64)>,
    pub(crate) comments: Vec<(String, Value)>,
    /// One-shot answers: (method, path prefix, answer), used first.
    pub(crate) script: Vec<(String, String, Resp)>,
    next_id: u64,
}

fn multipart_file(body: &[u8]) -> Option<(String, u64)> {
    let text = String::from_utf8_lossy(body);
    let at = text.find("filename=\"")? + 10;
    let name = text[at..].split('"').next()?.to_string();
    let start = body.windows(4).skip(at).position(|w| w == b"\r\n\r\n")? + at + 4;
    let end = body[start..].windows(4).position(|w| w == b"\r\n--")? + start;
    Some((name, (end - start) as u64))
}

pub(crate) fn route(state: &Mutex<Fake>, r: &Req) -> Resp {
    let mut s = state.lock().unwrap();
    if let Some(i) = s
        .script
        .iter()
        .position(|(m, p, _)| *m == r.method && r.path.starts_with(p.as_str()))
    {
        return s.script.remove(i).2;
    }
    let path = r.path.as_str();
    match (r.method.as_str(), path) {
        ("GET", "/rest/api/3/myself") => Resp::json(200, json!({"displayName": "Ana Tester"})),
        ("GET", "/rest/api/3/attachment/meta") => Resp::json(200, json!({"enabled": true, "uploadLimit": 1_000_000})),
        ("GET", p) if p.starts_with("/rest/api/3/mypermissions") => Resp::json(
            200,
            json!({"permissions": {"CREATE_ATTACHMENTS": {"havePermission": true}, "ADD_COMMENTS": {"havePermission": true}}}),
        ),
        ("GET", p) if p.starts_with("/rest/api/3/issue/QA-1?fields=attachment") => {
            let list: Vec<Value> = s
                .attachments
                .iter()
                .map(|(id, n, sz)| json!({"id": id, "filename": n, "size": sz}))
                .collect();
            Resp::json(200, json!({"key": "QA-1", "fields": {"attachment": list}}))
        }
        ("GET", p) if p.starts_with("/rest/api/3/issue/QA-1/comment") => {
            let start: usize = p
                .split("startAt=")
                .nth(1)
                .and_then(|v| v.split('&').next())
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let page: Vec<Value> = s
                .comments
                .iter()
                .skip(start)
                .take(100)
                .map(|(id, b)| json!({"id": id, "body": b}))
                .collect();
            Resp::json(
                200,
                json!({"startAt": start, "total": s.comments.len(), "comments": page}),
            )
        }
        ("POST", "/rest/api/3/issue/QA-1/attachments") => {
            let Some((name, size)) = multipart_file(&r.body) else {
                return Resp::status(400);
            };
            s.next_id += 1;
            let id = format!("{}", 1000 + s.next_id);
            s.attachments.push((id.clone(), name.clone(), size));
            Resp::json(200, json!([{"id": id, "filename": name, "size": size}]))
        }
        ("POST", "/rest/api/3/issue/QA-1/comment") => {
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            s.next_id += 1;
            let id = format!("{}", 5000 + s.next_id);
            s.comments.push((id.clone(), v["body"].clone()));
            Resp::json(201, json!({"id": id}))
        }
        _ => Resp::json(404, json!({"errorMessages": ["Issue does not exist"]})),
    }
}

async fn fake() -> (Mock, Arc<Mutex<Fake>>, Client) {
    let state = Arc::new(Mutex::new(Fake::default()));
    let st = state.clone();
    let m = mock::start(move |r| route(&st, r)).await;
    let c = Client::for_test(&m.base);
    (m, state, c)
}

pub(crate) fn no_comment_permission() -> Resp {
    Resp::json(
        200,
        json!({"permissions": {"CREATE_ATTACHMENTS": {"havePermission": true}, "ADD_COMMENTS": {"havePermission": false}}}),
    )
}

pub(crate) fn script(state: &Mutex<Fake>, method: &str, path: &str, resp: Resp) {
    state.lock().unwrap().script.push((method.into(), path.into(), resp));
}

fn files() -> Vec<LocalFile> {
    vec![
        LocalFile {
            id: "docx".into(),
            name: "TC-1_v1.docx".into(),
            bytes: vec![1; 300],
        },
        LocalFile {
            id: "pdf".into(),
            name: "TC-1_v1.pdf".into(),
            bytes: vec![2; 200],
        },
    ]
}

fn comment(version: u32) -> CommentInput {
    CommentInput {
        run_id: Uuid::nil(),
        version,
        title: "Checkout".into(),
        overall: "Passed".into(),
        counts: vec![("Pass".into(), 2)],
        tester: "Ana".into(),
        ..CommentInput::default()
    }
}

fn no_progress(_: &str, _: usize, _: usize) {}

#[tokio::test]
async fn myself_200_and_auth_header() {
    let (m, _, c) = fake().await;
    assert_eq!(c.myself().await.unwrap(), "Ana Tester");
    let r = &m.requests()[0];
    assert!(r.header("authorization").unwrap().starts_with("Basic "));
    assert!(
        !r.header("authorization").unwrap().contains("t0ken"),
        "encoded, never plain"
    );
}

#[tokio::test]
async fn status_401_403_404_map_to_failures() {
    let (_, st, c) = fake().await;
    script(&st, "GET", "/rest/api/3/myself", Resp::status(401));
    let e = c.myself().await.unwrap_err();
    assert_eq!(e.failure, Failure::Auth);
    assert!(e.message.contains("Settings → Jira") && !e.message.contains("t0ken"));
    script(
        &st,
        "GET",
        "/rest/api/3/myself",
        Resp::json(403, json!({"message": "scope does not match"})),
    );
    let e = c.myself().await.unwrap_err();
    assert_eq!(e.failure, Failure::Forbidden);
    assert!(e.message.contains("write:jira-work"), "names the scopes: {}", e.message);
    let e = c.attachments("QA-9").await.unwrap_err();
    assert_eq!(e.failure, Failure::NotFound);
    assert_eq!(e.message, "Issue QA-9 not found or you can't see it.");
    assert!(c.missing_permissions("QA-1").await.unwrap().is_empty());
    script(&st, "GET", "/rest/api/3/mypermissions", no_comment_permission());
    assert_eq!(c.missing_permissions("QA-1").await.unwrap(), ["add comments"]);
}

#[tokio::test]
async fn status_429_waits_then_succeeds_or_gives_up_after_3() {
    let (m, st, c) = fake().await;
    for _ in 0..2 {
        script(
            &st,
            "GET",
            "/rest/api/3/myself",
            Resp::status(429).with_header("Retry-After", "0"),
        );
    }
    assert_eq!(c.myself().await.unwrap(), "Ana Tester");
    assert_eq!(m.count("GET", "/rest/api/3/myself"), 3);
    for _ in 0..3 {
        script(
            &st,
            "GET",
            "/rest/api/3/myself",
            Resp::status(429).with_header("Retry-After", "0"),
        );
    }
    let e = c.myself().await.unwrap_err();
    assert_eq!(e.failure, Failure::RateLimited);
    assert_eq!(m.count("GET", "/rest/api/3/myself"), 6, "at most 3 tries");
}

#[tokio::test]
async fn status_5xx_and_no_network_are_queued_failures() {
    let (_, st, c) = fake().await;
    script(&st, "GET", "/rest/api/3/myself", Resp::status(503));
    let e = c.myself().await.unwrap_err();
    assert_eq!(e.failure, Failure::Network);
    assert!(e.message.contains("503"));
    // Nothing listens on this port.
    let gone = Client::for_test("http://127.0.0.1:9");
    assert_eq!(gone.myself().await.unwrap_err().failure, Failure::Network);
}

#[tokio::test]
async fn status_413_and_the_401_quirk_are_too_large() {
    let (_, st, c) = fake().await;
    script(&st, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(413));
    assert_eq!(
        c.attach("QA-1", "a.pdf", b"x").await.unwrap_err().failure,
        Failure::TooLarge
    );
    script(&st, "POST", "/rest/api/3/issue/QA-1/attachments", Resp::status(401));
    let e = c.attach("QA-1", "a.pdf", b"x").await.unwrap_err();
    assert_eq!(e.failure, Failure::TooLarge, "JRACLOUD-75756");
    assert_eq!(e.message, testmate_core::jira::TOO_LARGE);
}

#[tokio::test]
async fn attachment_meta_unknown_on_failure_or_redirect() {
    let (_, st, c) = fake().await;
    let meta = c.attachment_meta().await;
    assert_eq!(meta.upload_limit, Some(1_000_000));
    script(
        &st,
        "GET",
        "/rest/api/3/attachment/meta",
        Resp::status(302).with_header("Location", "https://elsewhere.example.com/"),
    );
    let meta = c.attachment_meta().await;
    assert!(
        meta.enabled && meta.upload_limit.is_none(),
        "redirect not followed; limit unknown"
    );
}

#[tokio::test]
async fn multipart_uses_field_file_and_no_check_header() {
    let (m, _, c) = fake().await;
    let ids = c.attach("QA-1", "r.pdf", &[7; 50]).await.unwrap();
    assert_eq!(ids.len(), 1);
    let r = m.requests().into_iter().find(|r| r.method == "POST").unwrap();
    assert_eq!(r.header("x-atlassian-token"), Some("no-check"));
    assert!(r.body_text().contains("name=\"file\""));
}

#[tokio::test]
async fn push_then_retry_creates_no_duplicates() {
    let (m, st, c) = fake().await;
    let fs = files();
    let refs: Vec<&LocalFile> = fs.iter().collect();
    let cancel = AtomicBool::new(false);
    let first = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap();
    assert_eq!(first.sent.len(), 2);
    assert!(first.comment_added);
    let body = st.lock().unwrap().comments[0].1.clone();
    assert_eq!(body["type"], "doc", "comment POST body is {{body: ADF}}");
    // The same upload again: nothing new.
    let again = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap();
    assert!(again.sent.is_empty() && !again.comment_added);
    assert_eq!(again.attachment_ids, first.attachment_ids);
    assert_eq!(again.comment_id, first.comment_id);
    assert_eq!(m.count("POST", "/rest/api/3/issue/QA-1/attachments"), 2);
    assert_eq!(m.count("POST", "/rest/api/3/issue/QA-1/comment"), 1);
    // A new report version adds its comment, keeps the old files.
    let v2 = push(&c, "QA-1", &refs, &comment(2), &cancel, &no_progress)
        .await
        .unwrap();
    assert!(v2.comment_added && v2.sent.is_empty());
}

#[tokio::test]
async fn a_dropped_upload_resumes_where_it_stopped() {
    let (m, st, c) = fake().await;
    let fs = files();
    let refs: Vec<&LocalFile> = fs.iter().collect();
    let cancel = AtomicBool::new(false);
    script(&st, "POST", "/rest/api/3/issue/QA-1/comment", Resp::status(502));
    let e = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap_err();
    assert_eq!(e.failure.queue_state(), testmate_core::jira::QueueState::Queued);
    let done = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap();
    assert!(done.sent.is_empty(), "files were already there");
    assert!(done.comment_added);
    assert_eq!(m.count("POST", "/rest/api/3/issue/QA-1/attachments"), 2);
    assert_eq!(st.lock().unwrap().comments.len(), 1);
    // Same name, other size: sent again (J-R1: match on name and size).
    let changed = [LocalFile {
        bytes: vec![2; 201],
        ..fs[1].clone()
    }];
    let refs: Vec<&LocalFile> = changed.iter().collect();
    let r = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap();
    assert_eq!(r.sent.len(), 1);
}

#[tokio::test]
async fn comment_marker_is_found_on_a_later_page() {
    let (m, st, c) = fake().await;
    {
        let mut s = st.lock().unwrap();
        for i in 0..150 {
            s.comments
                .push((format!("{i}"), json!({"type":"doc","version":1,"content":[]})));
        }
        let mk = marker(Uuid::nil(), 1);
        let (a, b) = mk.split_at(12);
        s.comments.push((
            "found".into(),
            json!({"type":"doc","version":1,"content":[{"type":"paragraph","content":[{"type":"text","text":a},{"type":"text","text":b}]}]}),
        ));
    }
    let cancel = AtomicBool::new(false);
    let r = push(&c, "QA-1", &[], &comment(1), &cancel, &no_progress).await.unwrap();
    assert_eq!(r.comment_id, "found");
    assert!(!r.comment_added);
    assert_eq!(m.count("GET", "/rest/api/3/issue/QA-1/comment"), 2, "paged to the end");
}

#[tokio::test]
async fn cancel_stops_before_the_next_request() {
    let (m, _, c) = fake().await;
    let fs = files();
    let refs: Vec<&LocalFile> = fs.iter().collect();
    let cancel = AtomicBool::new(true);
    let e = push(&c, "QA-1", &refs, &comment(1), &cancel, &no_progress)
        .await
        .unwrap_err();
    assert_eq!(e.failure, Failure::Cancelled);
    assert_eq!(m.count("POST", "/"), 0);
}

#[test]
fn size_plans_pick_the_report() {
    let fs = files();
    assert_eq!(plan_files(SizePlan::AsChosen, &fs).len(), 2);
    let p = plan_files(SizePlan::PdfOnly, &fs);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].id, "pdf");
    let word_only = [fs[0].clone()];
    assert_eq!(plan_files(SizePlan::PdfJpeg, &word_only)[0].id, "docx");
    assert!(plan_files(SizePlan::TooLarge, &fs).is_empty());
}
