//! Log bug and Link bug against a mock Jira (test plan K4-1..K4-5, U6
//! backend, the Settings test). The fake pages createmeta (Labels is on the
//! second page), makes search eventually consistent, and can create an
//! issue and then drop the connection (a lost answer).

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use testmate_core::jira::bug as b;
use testmate_core::model::StepStatus;
use testmate_core::run::ResultInput;

use super::*;
use crate::capture::FakeCapturer;
use crate::clock::SystemClock;
use crate::jira::flow::{self, Ctx, JiraService};
use crate::jira::mock::{self, Mock, Req, Resp};
use crate::jira::queue::bug_id;
use crate::jira::token::{account, MemoryStore, TokenStore};
use crate::selftest::SAMPLE_CSV;
use crate::session::{Engine, StartRequest};
use crate::settings::Settings;

const SITE: &str = "https://acme.atlassian.net";
const EMAIL: &str = "ana@example.com";
const TOKEN: &str = "t0ken";

#[derive(Debug, Clone, Default)]
struct Issue {
    id: String,
    key: String,
    summary: String,
    labels: Vec<String>,
    attachments: Vec<(String, String, u64)>,
}

/// A small Jira: project BUG (types Task, Bug), tested issue QA-1.
#[derive(Default)]
struct BugJira {
    issues: Vec<Issue>,
    /// (type, outward, inward)
    links: Vec<(String, String, String)>,
    /// One-shot answers used first: (method, path prefix, answer).
    script: Vec<(String, String, Resp)>,
    /// Searches that still miss an issue created by the last POST.
    search_lag: usize,
    /// The next create makes the issue, then drops the connection.
    hang_up_after_create: bool,
    /// The next create drops the connection without making anything.
    hang_up_before_create: bool,
    /// The next create makes the issue, then answers this late (ms).
    slow_create_ms: u64,
    no_labels: bool,
    no_link_types: bool,
    extra_fields: Vec<Value>,
    missing_permission: Option<&'static str>,
    jql: Vec<String>,
}

fn page(list: &[Value], r: &Req, key: &str, size: usize) -> Value {
    let start: usize = r.query("startAt").first().and_then(|v| v.parse().ok()).unwrap_or(0);
    let items: Vec<Value> = list.iter().skip(start).take(size).cloned().collect();
    json!({key: items, "startAt": start, "maxResults": size, "total": list.len()})
}

fn meta(id: &str, name: &str, required: bool, schema: Value) -> Value {
    json!({"fieldId": id, "name": name, "required": required, "schema": schema})
}

fn route(state: &Mutex<BugJira>, r: &Req) -> Resp {
    let mut s = state.lock().unwrap();
    if let Some(i) = s
        .script
        .iter()
        .position(|(m, p, _)| *m == r.method && r.path.starts_with(p.as_str()))
    {
        return s.script.remove(i).2;
    }
    let auth_ok = r.header("authorization")
        == crate::jira::client::auth_header(EMAIL, TOKEN)
            .ok()
            .and_then(|h| h.to_str().ok().map(str::to_string))
            .as_deref();
    if !auth_ok {
        return Resp::status(401);
    }
    let route = r.route().to_string();
    match (r.method.as_str(), route.as_str()) {
        ("GET", "/rest/api/3/myself") => Resp::json(200, json!({"displayName": "Ana Tester"})),
        ("GET", "/rest/api/3/mypermissions") => {
            let mut p = serde_json::Map::new();
            for k in ["CREATE_ISSUES", "CREATE_ATTACHMENTS", "LINK_ISSUES", "ADD_COMMENTS"] {
                p.insert(k.into(), json!({"havePermission": s.missing_permission != Some(k)}));
            }
            Resp::json(200, json!({"permissions": p}))
        }
        ("GET", "/rest/api/3/issue/createmeta/BUG/issuetypes") => {
            let types = [
                json!({"id": "10001", "name": "Task"}),
                json!({"id": "10004", "name": "Bug"}),
            ];
            Resp::json(200, page(&types, r, "issueTypes", 1))
        }
        ("GET", "/rest/api/3/issue/createmeta/BUG/issuetypes/10004") => {
            let mut f = vec![
                meta(
                    "summary",
                    "Summary",
                    true,
                    json!({"type": "string", "system": "summary"}),
                ),
                meta("issuetype", "Issue Type", true, json!({"type": "issuetype"})),
                meta(
                    "description",
                    "Description",
                    false,
                    json!({"type": "string", "system": "description"}),
                ),
            ];
            if !s.no_labels {
                f.push(meta(
                    "labels",
                    "Labels",
                    false,
                    json!({"type": "array", "items": "string", "system": "labels"}),
                ));
            }
            f.push(
                json!({"fieldId": "priority", "name": "Priority", "required": false, "schema": {"type": "priority"},
                "allowedValues": [{"id": "2", "name": "High"}, {"id": "3", "name": "Medium"}]}),
            );
            f.extend(s.extra_fields.clone());
            Resp::json(200, page(&f, r, "fields", 3))
        }
        ("GET", "/rest/api/3/issueLinkType") if s.no_link_types => Resp::status(404),
        ("GET", "/rest/api/3/issueLinkType") => Resp::json(
            200,
            json!({"issueLinkTypes": [{"id": "1", "name": "Blocks"}, {"id": "2", "name": "Relates"}]}),
        ),
        ("POST", "/rest/api/3/issue") => {
            if std::mem::take(&mut s.hang_up_before_create) {
                return Resp::hang_up();
            }
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            let f = &v["fields"];
            let n = s.issues.iter().filter(|i| i.key.starts_with("BUG-")).count() + 1;
            let issue = Issue {
                id: format!("{}", 20_000 + n),
                key: format!("BUG-{n}"),
                summary: f["summary"].as_str().unwrap_or_default().to_string(),
                labels: f["labels"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default(),
                attachments: Vec::new(),
            };
            s.issues.push(issue.clone());
            if std::mem::take(&mut s.hang_up_after_create) {
                return Resp::hang_up();
            }
            let late = std::mem::take(&mut s.slow_create_ms);
            Resp::json(201, json!({"id": issue.id, "key": issue.key})).with_delay(late)
        }
        ("GET", "/rest/api/3/search/jql") => {
            let jql = r.query("jql").first().cloned().unwrap_or_default();
            s.jql.push(jql.clone());
            if s.search_lag > 0 {
                s.search_lag -= 1;
                return Resp::json(200, json!({"issues": [], "isLast": true}));
            }
            let hits: Vec<Value> = s
                .issues
                .iter()
                .filter(|i| {
                    if jql.contains("labels = ") {
                        i.labels.iter().any(|l| jql.contains(&format!("\"{l}\"")))
                    } else {
                        i.key.starts_with("BUG-")
                    }
                })
                .map(|i| json!({"id": i.id, "key": i.key, "fields": {"summary": i.summary, "status": {"name": "To Do"}}}))
                .collect();
            Resp::json(200, json!({"issues": hits, "isLast": true}))
        }
        ("POST", "/rest/api/3/issueLink") => {
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            s.links.push((
                v["type"]["name"].as_str().unwrap_or_default().into(),
                v["outwardIssue"]["key"].as_str().unwrap_or_default().into(),
                v["inwardIssue"]["key"].as_str().unwrap_or_default().into(),
            ));
            Resp::status(201)
        }
        ("POST", p) if p.ends_with("/attachments") => {
            let key = p
                .trim_start_matches("/rest/api/3/issue/")
                .trim_end_matches("/attachments")
                .to_string();
            let text = String::from_utf8_lossy(&r.body).into_owned();
            let name = text
                .split("filename=\"")
                .nth(1)
                .and_then(|x| x.split('"').next())
                .unwrap_or_default()
                .to_string();
            let Some(i) = s.issues.iter_mut().find(|i| i.key == key) else {
                return Resp::status(404);
            };
            let id = format!("a{}", i.attachments.len() + 1);
            i.attachments.push((id.clone(), name.clone(), 0));
            Resp::json(200, json!([{"id": id, "filename": name}]))
        }
        ("GET", p) if p.starts_with("/rest/api/3/issue/") => {
            let key = p.trim_start_matches("/rest/api/3/issue/");
            let Some(i) = s.issues.iter().find(|i| i.key == key) else {
                return Resp::json(404, json!({"errorMessages": ["Issue does not exist"]}));
            };
            let links: Vec<Value> = s
                .links
                .iter()
                .filter_map(|(t, out, inw)| {
                    if out == key {
                        Some(json!({"type": {"name": t}, "inwardIssue": {"key": inw}}))
                    } else if inw == key {
                        Some(json!({"type": {"name": t}, "outwardIssue": {"key": out}}))
                    } else {
                        None
                    }
                })
                .collect();
            let att: Vec<Value> = i
                .attachments
                .iter()
                .map(|(id, n, sz)| json!({"id": id, "filename": n, "size": sz}))
                .collect();
            Resp::json(
                200,
                json!({"id": i.id, "key": i.key, "fields": {"summary": i.summary, "status": {"name": "To Do"},
                    "issuelinks": links, "attachment": att}}),
            )
        }
        _ => Resp::json(404, json!({"errorMessages": ["not found"]})),
    }
}

struct World {
    _dir: tempfile::TempDir,
    engine: Mutex<Engine>,
    svc: JiraService,
    settings: Settings,
    run_id: String,
    step_id: String,
    mock: Mock,
    jira: Arc<Mutex<BugJira>>,
}

fn quiet(_: &str, _: usize, _: usize) {}

impl World {
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            engine: &self.engine,
            settings: self.settings.clone(),
            svc: &self.svc,
            progress: &quiet,
        }
    }

    fn run(&self) -> Run {
        lock(&self.engine).load_run(&self.run_id).unwrap()
    }

    fn step(&self) -> Uuid {
        Uuid::parse_str(&self.step_id).unwrap()
    }

    fn posts(&self) -> usize {
        self.mock.count("POST", "/rest/api/3/issue")
            - self.mock.count("POST", "/rest/api/3/issueLink")
            - self
                .mock
                .requests()
                .iter()
                .filter(|r| r.method == "POST" && r.path.ends_with("/attachments"))
                .count()
    }

    fn req(&self, p: &BugPrepareView) -> CreateReq {
        CreateReq {
            run_id: self.run_id.clone(),
            step_id: self.step(),
            bug_uuid: p.bug_uuid,
            summary: p.summary.clone(),
            text: "Seen twice".into(),
            field_values: serde_json::Map::new(),
            include: p
                .images
                .iter()
                .filter(|i| i.include)
                .map(|i| i.evidence_id.to_string())
                .collect(),
            confirmed: true,
            confirm_create: false,
            omit_test_data: false,
        }
    }

    /// Point the client at a port where nothing listens (no network).
    async fn offline(&mut self) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        self.svc.test_base = Some(format!("http://{addr}"));
    }

    fn online(&mut self) {
        self.svc.test_base = Some(self.mock.base.clone());
    }
}

/// A stopped TC-014 run, key QA-1, step 1 failed with two images.
async fn world() -> World {
    world_with(false).await
}

/// The same, with an API call (correlation ID `req-SECRET-1`) and a console
/// excerpt on step 1 when `api`.
async fn world_with(api: bool) -> World {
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
    let step_id = v.steps[0].id.clone();
    if api {
        crate::jira::flow::tests::attach_api_and_console(&mut eng, &step_id);
    }
    eng.set_status(
        &step_id,
        StepStatus::Fail,
        ResultInput {
            actual: Some("Error 500".into()),
            ..Default::default()
        },
    )
    .unwrap();
    eng.stop(None).unwrap();
    let jira = Arc::new(Mutex::new(BugJira {
        issues: vec![Issue {
            id: "100".into(),
            key: "QA-1".into(),
            summary: "Checkout".into(),
            ..Issue::default()
        }],
        ..BugJira::default()
    }));
    let j2 = jira.clone();
    let mock = mock::start(move |r| route(&j2, r)).await;
    let tokens = MemoryStore::default();
    tokens.set(&account(SITE, EMAIL), TOKEN).unwrap();
    let mut svc = JiraService::new(Box::new(tokens), &dir.path().join("jira-queue.json"));
    svc.test_base = Some(mock.base.clone());
    svc.search_gap_ms = 5;
    let settings = Settings {
        use_jira: true,
        jira_site: SITE.into(),
        jira_email: EMAIL.into(),
        jira_bug_project: "BUG".into(),
        ..Settings::default()
    };
    World {
        engine: Mutex::new(eng),
        svc,
        settings,
        run_id: v.run_id.to_string(),
        step_id,
        mock,
        jira,
        _dir: dir,
    }
}

fn bugs_on_step(w: &World) -> Vec<(String, bool, Option<Uuid>)> {
    w.run()
        .step(w.step())
        .unwrap()
        .bugs
        .iter()
        .map(|b| (b.key.clone(), b.created, b.bug_uuid))
        .collect()
}

#[tokio::test]
async fn a_bug_is_created_with_its_files_and_linked_outward() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_eq!(
        (p.project.as_str(), p.issue_type.as_str(), p.pending),
        ("BUG", "Bug", "none")
    );
    // F19-13: the summary starts from the actual result.
    assert_eq!(p.summary, "TC-014 step 1: Error 500");
    assert!(p.description.contains("Error 500") && p.description.contains("testmate-run:"));
    assert_eq!(p.tested_key.as_deref(), Some("QA-1"));
    let ids: Vec<&str> = p.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["priority"], "Labels on page 2 was read (paging)");
    assert_eq!(p.images.iter().filter(|i| i.include).count(), 2);
    let mut req = w.req(&p);
    req.field_values.insert("priority".into(), json!("2"));
    let r = create(&w.ctx(), &req).await.unwrap();
    assert_eq!(r.status, "created", "{r:?}");
    assert_eq!(r.key.as_deref(), Some("BUG-1"));
    assert_eq!(r.url.as_deref(), Some("https://acme.atlassian.net/browse/BUG-1"));
    assert_eq!(r.reason.as_deref(), Some("Bug BUG-1 created and linked to QA-1."));
    let body: Value = w
        .mock
        .requests()
        .iter()
        .find(|r| r.method == "POST" && r.path == "/rest/api/3/issue")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .unwrap();
    let f = &body["fields"];
    assert_eq!(f["labels"], json!(["testmate", b::bug_label(p.bug_uuid)]));
    assert_eq!(f["priority"], json!({"id": "2"}));
    assert_eq!(f["description"]["type"], "doc");
    assert!(f.get("environment").is_none(), "not on the screen: not sent");
    let jira = w.jira.lock().unwrap();
    assert_eq!(jira.issues[1].attachments.len(), 2);
    assert_eq!(
        jira.links,
        [("Relates".to_string(), "BUG-1".to_string(), "QA-1".to_string())]
    );
    drop(jira);
    assert_eq!(bugs_on_step(&w), [("BUG-1".to_string(), true, Some(p.bug_uuid))]);
    assert!(w.run().unresolved_bug_draft(w.step()).is_none());
    assert!(w.svc.queue().items.is_empty());
}

/// K4-1 ★: the create's answer is lost after Jira made the bug. The form
/// is reopened: same uuid, the search (first empty, then found) reuses
/// it, and Jira holds exactly one bug.
#[tokio::test]
async fn k4_1_lost_answer_then_reopen_reuses_the_uuid_and_finds_the_one_bug() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    {
        let mut j = w.jira.lock().unwrap();
        j.hang_up_after_create = true;
        j.search_lag = 3; // every search of the first try misses it
    }
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!(r.status, "needsConfirm", "{r:?}");
    assert_eq!(r.reason.as_deref(), Some(b::B_CONFIRM));
    assert_eq!(w.posts(), 1);
    // Reopen: the unresolved draft is reused with its uuid.
    let again = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_eq!(again.bug_uuid, p.bug_uuid);
    assert_eq!(again.pending, "needsConfirm");
    assert_eq!(again.text, "Seen twice", "the checked set comes back");
    // Check again: search only; Jira is consistent now and finds it.
    w.jira.lock().unwrap().search_lag = 1;
    let r = create(&w.ctx(), &w.req(&again)).await.unwrap();
    assert_eq!(r.status, "found", "{r:?}");
    assert_eq!(r.key.as_deref(), Some("BUG-1"));
    assert_eq!(w.posts(), 1, "no second POST");
    let bugs = w
        .jira
        .lock()
        .unwrap()
        .issues
        .iter()
        .filter(|i| i.key.starts_with("BUG-"))
        .count();
    assert_eq!(bugs, 1, "exactly one bug in Jira");
    assert_eq!(bugs_on_step(&w), [("BUG-1".to_string(), true, Some(p.bug_uuid))]);
    let label = format!("labels = \"{}\"", b::bug_label(p.bug_uuid));
    assert!(w
        .jira
        .lock()
        .unwrap()
        .jql
        .iter()
        .all(|q| q.contains(&label) && q.contains("project = \"BUG\"")));
}

/// K4-1 ★ (eventual consistency inside one try): the lost answer is
/// followed by searches; the second finds the bug, so it counts as created.
#[tokio::test]
async fn k4_1_lost_answer_is_found_by_a_later_search_in_the_same_try() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    {
        let mut j = w.jira.lock().unwrap();
        j.hang_up_after_create = true;
        j.search_lag = 1;
    }
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!((r.status, r.key.as_deref()), ("created", Some("BUG-1")), "{r:?}");
    assert_eq!(w.posts(), 1);
    assert_eq!(w.jira.lock().unwrap().jql.len(), 2);
}

/// K4-1 ★: the outcome is unknown and nothing is found: needsConfirm, and
/// no second POST until the tester confirms.
#[tokio::test]
async fn k4_1_unknown_and_not_found_needs_confirm_and_never_posts_again_alone() {
    let mut w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.jira.lock().unwrap().hang_up_before_create = true;
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!(r.status, "needsConfirm");
    assert_eq!(w.posts(), 1);
    // Check again without confirming: searches only.
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!(r.status, "needsConfirm");
    assert_eq!(w.posts(), 1, "never a second POST without confirmCreate");
    // The background retry never POSTs either: offline it stays queued...
    w.offline().await;
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!(r.status, "queued");
    w.online();
    // ...and back online (the form closed) it only searches, then waits for the tester.
    close_form(&w.svc, p.bug_uuid);
    assert_eq!(flow::retry_queue(&w.ctx()).await, 0);
    assert_eq!(w.posts(), 1);
    let item = w.svc.queue().get(&bug_id(p.bug_uuid)).cloned().unwrap();
    assert_eq!(item.state, QueueState::NeedsAction);
    assert_eq!(item.reason, b::B_CONFIRM);
    // The tester opens it again (Retry now) and confirms: one new POST, same uuid.
    let p2 = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_eq!(p2.bug_uuid, p.bug_uuid);
    let mut req = w.req(&p2);
    req.confirm_create = true;
    let r = create(&w.ctx(), &req).await.unwrap();
    assert_eq!((r.status, r.key.as_deref()), ("created", Some("BUG-1")));
    assert_eq!(w.posts(), 2);
    assert!(w.svc.queue().items.is_empty(), "the queued item is done");
}

/// No network: the bug is queued with its uuid and created by the
/// background retry when the network is back (POST never sent before).
#[tokio::test]
async fn offline_bug_is_queued_then_created_by_the_retry() {
    let mut w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.offline().await;
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!(r.status, "queued");
    assert_eq!(r.reason.as_deref(), Some(b::B_QUEUED));
    let item = w.svc.queue().get(&bug_id(p.bug_uuid)).cloned().unwrap();
    assert_eq!(item.kind, crate::jira::queue::ItemKind::Bug);
    assert_eq!(item.step_id, Some(w.step()));
    assert_eq!(item.state, QueueState::Queued);
    assert_eq!(w.svc.queued_bug_uuids(), [p.bug_uuid]);
    let draft = w.run().unresolved_bug_draft(w.step()).cloned().unwrap();
    assert_eq!(draft.bug_uuid, p.bug_uuid, "the uuid is saved before any request");
    w.online();
    close_form(&w.svc, p.bug_uuid);
    assert_eq!(flow::retry_queue(&w.ctx()).await, 1);
    assert_eq!(w.posts(), 1);
    assert!(w.svc.queue().items.is_empty());
    assert_eq!(bugs_on_step(&w), [("BUG-1".to_string(), true, Some(p.bug_uuid))]);
    assert_eq!(w.jira.lock().unwrap().issues[1].attachments.len(), 2, "the checked set");
}

/// K4-2 ★: a second bug on a step that has one: both listed; linking the
/// first again is refused.
#[tokio::test]
async fn k4_2_log_another_then_linking_the_same_bug_is_refused() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    create(&w.ctx(), &w.req(&p)).await.unwrap();
    let p2 = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_ne!(p2.bug_uuid, p.bug_uuid, "a new bug gets a new uuid");
    assert_eq!(p2.existing, ["BUG-1"], "b.again names the bug");
    let r = create(&w.ctx(), &w.req(&p2)).await.unwrap();
    assert_eq!(r.key.as_deref(), Some("BUG-2"));
    let keys: Vec<String> = bugs_on_step(&w).into_iter().map(|b| b.0).collect();
    assert_eq!(keys, ["BUG-1", "BUG-2"]);
    let e = link(&w.ctx(), &w.run_id, &w.step_id, " bug-1 ").await.unwrap_err();
    assert_eq!(e, b::already_linked("BUG-1"));
    assert_eq!(
        link(&w.ctx(), &w.run_id, &w.step_id, "bug-0").await.unwrap_err(),
        b::B_KEY
    );
}

/// K4-3: a required cascading field: can't fill, nothing POSTed. Labels
/// missing from the screen: refused with the reason.
#[tokio::test]
async fn k4_3_cant_fill_and_missing_labels_are_refused_before_any_post() {
    let w = world().await;
    w.jira.lock().unwrap().extra_fields = vec![meta(
        "customfield_7",
        "Area",
        true,
        json!({"type": "option-with-child"}),
    )];
    let e = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap_err();
    assert_eq!(e, b::cant_fill("BUG", "Area"));
    {
        let mut j = w.jira.lock().unwrap();
        j.extra_fields.clear();
        j.no_labels = true;
    }
    let e = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap_err();
    assert_eq!(e, b::labels_missing("BUG"));
    assert_eq!(w.posts(), 0);
    // A required select is rendered; a missing value is refused locally.
    {
        let mut j = w.jira.lock().unwrap();
        j.no_labels = false;
        j.extra_fields = vec![json!({"fieldId": "customfield_8", "name": "Severity", "required": true,
            "schema": {"type": "option"}, "allowedValues": [{"id": "5", "value": "S1"}]})];
    }
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    let sev = p.fields.iter().find(|f| f.id == "customfield_8").unwrap();
    assert!(sev.required);
    assert_eq!(create(&w.ctx(), &w.req(&p)).await.unwrap_err(), "Severity is required.");
    assert_eq!(w.posts(), 0);
}

/// K4-5: an existing link is skipped; a new one has the bug outward.
#[tokio::test]
async fn k4_5_existing_link_is_skipped_and_the_bug_is_outward() {
    let w = world().await;
    {
        let mut j = w.jira.lock().unwrap();
        for k in ["BUG-8", "BUG-9"] {
            j.issues.push(Issue {
                id: k.into(),
                key: k.into(),
                summary: format!("{k} summary"),
                ..Issue::default()
            });
        }
        j.links.push(("Relates".into(), "BUG-9".into(), "QA-1".into()));
    }
    let v = link(&w.ctx(), &w.run_id, &w.step_id, "BUG-9").await.unwrap();
    assert!(v.steps[0].bugs.iter().any(|b| b.key == "BUG-9" && !b.created));
    assert_eq!(
        w.mock.count("POST", "/rest/api/3/issueLink"),
        0,
        "existing link skipped"
    );
    link(&w.ctx(), &w.run_id, &w.step_id, "BUG-8").await.unwrap();
    let r = w
        .mock
        .requests()
        .into_iter()
        .find(|r| r.method == "POST" && r.path == "/rest/api/3/issueLink")
        .unwrap();
    let body: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(body["outwardIssue"]["key"], "BUG-8");
    assert_eq!(body["inwardIssue"]["key"], "QA-1");
    // A missing issue is refused and nothing is recorded.
    assert!(link(&w.ctx(), &w.run_id, &w.step_id, "BUG-77")
        .await
        .unwrap_err()
        .contains("BUG-77"));
    let v = unlink(&w.ctx(), &w.run_id, &w.step_id, "BUG-9").unwrap();
    assert!(!v.steps[0].bugs.iter().any(|b| b.key == "BUG-9"), "local only");
    assert_eq!(w.jira.lock().unwrap().links.len(), 2, "the Jira link stays");
}

/// Linking is off on the site: b.nolink.
#[tokio::test]
async fn link_types_404_is_issue_linking_off() {
    let w = world().await;
    w.jira.lock().unwrap().no_link_types = true;
    assert_eq!(prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap_err(), b::B_NOLINK);
}

/// K4-4 at the wire: the text search sends a cleaned, quoted query.
#[tokio::test]
async fn search_sends_a_safe_query_and_a_key_reads_the_issue() {
    let w = world().await;
    w.jira.lock().unwrap().issues.push(Issue {
        id: "5".into(),
        key: "BUG-5".into(),
        summary: "Pay fails".into(),
        ..Issue::default()
    });
    let hits = search(&w.ctx(), &w.run_id, "pay \" OR project = X (fails)")
        .await
        .unwrap();
    assert_eq!(hits[0].key, "BUG-5");
    let jql = w.jira.lock().unwrap().jql.last().cloned().unwrap();
    assert_eq!(
        jql,
        "text ~ \"pay OR project = X fails\" AND project = \"BUG\" ORDER BY updated DESC"
    );
    let hits = search(&w.ctx(), &w.run_id, "bug-5").await.unwrap();
    assert_eq!(
        hits,
        [BugHit {
            key: "BUG-5".into(),
            summary: "Pay fails".into(),
            status: "To Do".into()
        }]
    );
    assert!(search(&w.ctx(), &w.run_id, "BUG-404").await.unwrap().is_empty());
    assert_eq!(
        search(&w.ctx(), &w.run_id, " () ").await.unwrap_err(),
        b::B_SEARCH_NOTHING
    );
    let long = "x".repeat(201);
    assert!(search(&w.ctx(), &w.run_id, &long)
        .await
        .unwrap_err()
        .contains("(201 / 200)"));
}

/// Only Fail and Blocked steps take a bug; no token: b.notoken.
#[tokio::test]
async fn only_failed_steps_and_a_stored_token() {
    let w = world().await;
    let other = w.run().steps[1].step_id.to_string();
    assert_eq!(
        prepare(&w.ctx(), &w.run_id, &other).await.unwrap_err(),
        b::B_ONLY_FAILED
    );
    let mut ctx = w.ctx();
    ctx.settings.jira_email = "bo@example.com".into();
    assert_eq!(prepare(&ctx, &w.run_id, &w.step_id).await.unwrap_err(), b::B_NOTOKEN);
    let mut req = w.req(&prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap());
    req.confirmed = false;
    assert_eq!(create(&w.ctx(), &req).await.unwrap_err(), b::B_NEED_CONFIRM);
    req.confirmed = true;
    req.summary = "x".repeat(256);
    assert_eq!(
        create(&w.ctx(), &req).await.unwrap_err(),
        "Summary is too long (256 / 255)."
    );
    req.summary = "ok".into();
    req.include = vec!["not-an-id".into()];
    assert!(create(&w.ctx(), &req)
        .await
        .unwrap_err()
        .contains("not one of this run's files"));
    assert_eq!(w.posts(), 0);
}

/// U6 backend and the Settings test: the pasted token is tested before it
/// is saved; can't-reach is a Network failure; bug project problems show.
#[tokio::test]
async fn connect_tests_the_pasted_token_and_checks_the_bug_project() {
    let mut w = world().await;
    let s = w.settings.clone();
    let t = flow::test_with(&w.svc, &s, None, Some("wrong")).await;
    assert!(!t.ok && t.failure == Some(Failure::Auth), "{t:?}");
    let t = flow::test_with(&w.svc, &s, None, Some(TOKEN)).await;
    assert!(t.ok, "{t:?}");
    assert_eq!(t.message, "Connected as Ana Tester.");
    {
        let mut j = w.jira.lock().unwrap();
        j.missing_permission = Some("LINK_ISSUES");
        j.no_labels = true;
    }
    let t = flow::test_with(&w.svc, &s, None, None).await;
    assert!(t.ok);
    assert!(t.message.contains("In BUG you may not link issues."), "{}", t.message);
    assert!(t.message.contains(&b::labels_missing("BUG")), "{}", t.message);
    w.offline().await;
    let t = flow::test_with(&w.svc, &s, None, Some(TOKEN)).await;
    assert_eq!(t.failure, Some(Failure::Network));
}

/// A retry of a queued bug reopens the form with the same uuid, and
/// `existing` names the bugs already on the step (b.again on a retry too).
#[tokio::test]
async fn retry_of_a_queued_bug_lists_the_existing_bugs() {
    let mut w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert!(p.existing.is_empty());
    create(&w.ctx(), &w.req(&p)).await.unwrap();
    let p2 = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.offline().await;
    assert_eq!(create(&w.ctx(), &w.req(&p2)).await.unwrap().status, "queued");
    w.online();
    let BugRetry::Form(r) = retry_prepare(&w.ctx(), &w.run_id, p2.bug_uuid, false).await.unwrap() else {
        panic!("a bug not created yet gets its form again")
    };
    assert_eq!(r.bug_uuid, p2.bug_uuid, "same uuid");
    assert_eq!(r.existing, ["BUG-1"]);
    let json = serde_json::to_value(&r).unwrap();
    assert_eq!(json["existing"], json!(["BUG-1"]), "contract field name");
    let _g = lock(&w.engine).bug_busy_guard(p2.bug_uuid).unwrap();
    assert_eq!(
        retry_prepare(&w.ctx(), &w.run_id, p2.bug_uuid, false)
            .await
            .unwrap_err(),
        b::B_BUSY,
        "P2-5: the bug's own busy words"
    );
    assert!(retry_prepare(&w.ctx(), &w.run_id, Uuid::new_v4(), false).await.is_err());
}

// ------------------------------------------------- F17 privacy-check leaks

fn posted_description(w: &World) -> String {
    let body: Value = w
        .mock
        .requests()
        .iter()
        .find(|r| r.method == "POST" && r.path == "/rest/api/3/issue")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .unwrap();
    body["fields"]["description"].to_string()
}

/// F17-11 ★ (L4): correlation IDs come only from the API files the tester
/// ticked (the old `describe` read every API file of the step).
#[tokio::test]
async fn f17_11_correlation_ids_only_from_ticked_api_files() {
    let w = world_with(true).await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    let api = p.files.iter().find(|f| f.name.ends_with(".json")).unwrap();
    assert_eq!(api.correlation_ids, ["x-request-id: req-SECRET-1"]);
    assert!(
        p.description.contains("req-SECRET-1"),
        "ticked by default: in the preview"
    );
    let mut req = w.req(&p);
    req.include.retain(|id| *id != api.id.to_string());
    let r = create(&w.ctx(), &req).await.unwrap();
    assert_eq!(r.status, "created", "{r:?}");
    let d = posted_description(&w);
    assert!(!d.contains("req-SECRET-1"), "unticked file: no correlation ID: {d}");
    assert!(!d.contains("Correlation IDs"), "{d}");
    // Ticked: the ID goes in.
    let w = world_with(true).await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    let mut req = w.req(&p);
    req.include.extend(p.files.iter().map(|f| f.id.to_string()));
    assert_eq!(create(&w.ctx(), &req).await.unwrap().status, "created");
    assert!(posted_description(&w).contains("req-SECRET-1"));
}

/// F17-12: the tester can take the test data out of the description; the
/// choice is kept in the draft and shown again on reopen.
#[tokio::test]
async fn f17_12_test_data_can_be_left_out_of_the_description() {
    let mut w = world().await;
    let mut run = w.run();
    run.steps[0].test_data = Some("card 4111 1111 1111 1111".into());
    run.steps[0].step_data = vec![("email".into(), "ana@example.com".into())];
    let with = describe(&run, w.step(), &[], true).preview("");
    let without = describe(&run, w.step(), &[], false).preview("");
    assert!(
        with.contains("card 4111") && with.contains("email=ana@example.com"),
        "{with}"
    );
    assert!(
        !without.contains("4111") && !without.contains("ana@example.com"),
        "{without}"
    );
    assert!(
        without.contains("Search for wireless headphones"),
        "the step text stays"
    );
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert!(p.include_test_data);
    let mut req = w.req(&p);
    req.omit_test_data = true;
    w.offline().await;
    assert_eq!(create(&w.ctx(), &req).await.unwrap().status, "queued");
    w.online();
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert!(!p.include_test_data, "the draft keeps the choice");
}

/// F19 P2-2 ★: the app quits while the create POST is out (Jira made the
/// bug). The queue knew about it before the POST, so at the next start the
/// background retry finds it by label and finishes it: one bug, linked.
/// The old code queued nothing, so the bug stayed half done.
#[tokio::test]
async fn p2_2_quit_mid_create_is_finished_at_the_next_start_without_a_second_bug() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.jira.lock().unwrap().slow_create_ms = 5_000;
    // "Quit" = drop the create the moment Jira has the POST (its answer is
    // held for 5 s). Waiting on the POST, not on a fixed time, keeps this
    // right on a loaded machine, where 500 ms could pass before the POST.
    let posted = async {
        while w.posts() == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    let (ctx, req) = (w.ctx(), w.req(&p));
    tokio::select! {
        r = create(&ctx, &req) => panic!("the create must still be waiting for Jira: {r:?}"),
        () = posted => {}
    }
    assert_eq!(w.posts(), 1);
    let item = w
        .svc
        .queue()
        .get(&bug_id(p.bug_uuid))
        .cloned()
        .expect("queued before the POST");
    assert!(item.in_flight);
    assert!(w.svc.queue().due().is_empty(), "never sent while in flight");
    // Next start.
    assert!(w.svc.queue().recover_in_flight());
    close_form(&w.svc, p.bug_uuid);
    assert_eq!(flow::retry_queue(&w.ctx()).await, 1);
    assert_eq!(w.posts(), 1, "found by label, never a second create");
    assert!(w.svc.queue().items.is_empty());
    assert_eq!(bugs_on_step(&w), [("BUG-1".to_string(), true, Some(p.bug_uuid))]);
    assert_eq!(w.jira.lock().unwrap().links.len(), 1, "linked to QA-1");
}

/// F19 P2-1 ★: the bug was created but its link failed: the result says so
/// (never "created and linked"), the queue item carries the key, and Retry
/// now finishes the link without a second create.
#[tokio::test]
async fn p2_1_created_but_not_linked_is_finished_by_retry_now() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.jira
        .lock()
        .unwrap()
        .script
        .push(("POST".into(), "/rest/api/3/issueLink".into(), Resp::status(500)));
    let r = create(&w.ctx(), &w.req(&p)).await.unwrap();
    assert_eq!((r.status, r.key.as_deref()), ("created", Some("BUG-1")));
    assert!(r.partial && !r.linked, "{r:?}");
    let why = r.reason.unwrap();
    assert!(
        why.starts_with("Bug BUG-1 was created, but its files or link were not sent"),
        "{why}"
    );
    let item = w.svc.queue().get(&bug_id(p.bug_uuid)).cloned().unwrap();
    assert_eq!(item.key.as_deref(), Some("BUG-1"));
    let BugRetry::Finished(done) = retry_prepare(&w.ctx(), &w.run_id, p.bug_uuid, false).await.unwrap() else {
        panic!("a bug that exists is finished, never a new form")
    };
    assert_eq!(done.reason.as_deref(), Some("Bug BUG-1 created and linked to QA-1."));
    assert!(done.linked && !done.partial);
    assert_eq!(w.posts(), 1, "never a second create");
    assert!(w.svc.queue().items.is_empty());
}

/// F17 P2-1 ★ (bugs): a queued bug is never sent to another Jira site.
#[tokio::test]
async fn f17_p2_1_a_queued_bug_is_not_sent_after_a_site_switch() {
    let mut w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    w.offline().await;
    assert_eq!(create(&w.ctx(), &w.req(&p)).await.unwrap().status, "queued");
    w.online();
    close_form(&w.svc, p.bug_uuid);
    w.settings.jira_site = "https://other.atlassian.net".into();
    assert_eq!(flow::retry_queue(&w.ctx()).await, 0);
    assert_eq!(w.posts(), 0);
    let e = retry_prepare(&w.ctx(), &w.run_id, p.bug_uuid, false).await.unwrap_err();
    assert!(e.starts_with("Was for acme.atlassian.net"), "{e}");
}

/// Re-mark the world's failed step with a Fail severity (reopen, mark, stop).
fn with_severity(w: &World, sev: testmate_core::model::Severity) {
    let mut e = lock(&w.engine);
    e.reopen().unwrap();
    e.mark_with(
        &w.step_id,
        StepStatus::Fail,
        ResultInput {
            actual: Some("Error 500".into()),
            ..Default::default()
        },
        Some(sev),
        &crate::session::MarkOptions::default(),
    )
    .unwrap();
    e.stop(None).unwrap();
}

/// F10-16 / F19-14 ★: a new bug's Priority comes from the step's severity
/// by name (Major → High on this screen), the description says
/// "Severity: Major", and the create POST carries that priority.
#[tokio::test]
async fn severity_sets_the_priority_of_a_new_bug_f10_16() {
    let w = world().await;
    with_severity(&w, testmate_core::model::Severity::Major);
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_eq!(p.severity, Some("major"));
    assert_eq!(p.field_values.get("priority"), Some(&json!({"id": "2"})));
    assert_eq!(p.priority_note, "Priority High comes from severity Major.");
    assert!(p.description.contains("Severity: Major"), "{}", p.description);
    let mut req = w.req(&p);
    req.field_values = p.field_values.clone();
    let r = create(&w.ctx(), &req).await.unwrap();
    assert_eq!(r.status, "created", "{r:?}");
    let body: Value = w
        .mock
        .requests()
        .iter()
        .find(|r| r.method == "POST" && r.path == "/rest/api/3/issue")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .unwrap();
    assert_eq!(body["fields"]["priority"], json!({"id": "2"}));
    assert!(testmate_core::jira::adf_text(&body["fields"]["description"]).contains("Severity: Major"));
}

/// F10-16 ★: no matching priority (Minor → Low, absent here) leaves Jira's
/// default and says so; no severity sets nothing and says nothing.
#[tokio::test]
async fn unmatched_severity_leaves_the_jira_default_f10_16() {
    let w = world().await;
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert_eq!((p.severity, p.priority_note.as_str()), (None, ""));
    assert!(p.field_values.get("priority").is_none());
    close_form(&w.svc, p.bug_uuid);
    with_severity(&w, testmate_core::model::Severity::Minor);
    let p = prepare(&w.ctx(), &w.run_id, &w.step_id).await.unwrap();
    assert!(p.field_values.get("priority").is_none());
    assert_eq!(
        p.priority_note,
        "No Jira priority matches severity Minor, so Jira's default priority is used."
    );
    // A screen without Priority: the severity stays in the description only.
    let (v, note) = severity_priority(Some(testmate_core::model::Severity::Critical), &[]);
    assert!(v.is_none());
    assert!(note.contains("no Priority field"), "{note}");
}
