//! P6 Jira tool tests (spec-mcp.md L-E3 §3, L-P2 B6, L-S 9b). Everything
//! goes through `agent_dispatch`. ★ tests check both halves and fail with
//! their named guard removed (proof in `docs/dev/test-plan.md` "Section L").

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use testmate_core::mcp::McpCode;
use testmate_core::model::StepStatus;
use testmate_core::run::ResultInput;

use crate::mcp::dispatch::tests::{ctx_in, start_run};
use crate::mcp::dispatch::{agent_dispatch, Conn, Ctx, Refusal};

/// What the fake main window does with `ag-jira-open`.
#[derive(Clone, Copy, PartialEq)]
enum Window {
    Opens,
    Refuses,
    Silent,
    /// The emitter panics (a broken window bridge).
    Panics,
}

type Seen = Arc<Mutex<Vec<Value>>>;

fn conn() -> Conn {
    Conn {
        raw: "Helper".into(),
        child_id: "0123456789abcdef0123456789abcdef".into(),
        gen: 0,
    }
}

/// A main window that records each `ag-jira-open` and answers as told.
fn window(ctx: &Ctx, w: Window) -> Seen {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    ctx.gate.lock().unwrap().set_emit(Arc::new(move |name, v: Value| {
        if name != super::OPEN_EVENT {
            return;
        }
        let id = v["openId"].as_str().unwrap_or_default().to_string();
        s.lock().unwrap().push(v);
        match w {
            Window::Opens => assert!(super::answer(&id, true)),
            Window::Refuses => assert!(super::answer(&id, false)),
            Window::Silent => {}
            Window::Panics => panic!("the window bridge broke"),
        }
    }));
    seen
}

fn call(ctx: &Ctx, tool: &str, args: Value) -> Result<Value, Refusal> {
    agent_dispatch(ctx, &conn(), tool, args, None)
}

fn code(r: Result<Value, Refusal>) -> McpCode {
    match r {
        Err(Refusal::Code(e)) => e.code,
        other => panic!("{other:?}"),
    }
}

fn text(r: Result<Value, Refusal>) -> String {
    match r {
        Err(Refusal::Code(e)) => e.text,
        other => panic!("{other:?}"),
    }
}

/// The tester's current step, marked `status`.
fn mark_current(ctx: &Ctx, status: StepStatus) -> String {
    let mut eng = ctx.engine.lock().unwrap();
    let step = eng.recording_summary().unwrap().2.unwrap();
    let input = ResultInput {
        actual: Some("It broke".into()),
        blocked_category: Some(testmate_core::model::BlockedCategory::TestData),
        reason: Some("Not in scope".into()),
    };
    eng.set_status(&step, status, input).unwrap();
    step
}

fn checked(v: &Value) {
    assert_eq!(
        *v,
        json!({"code": "check_opened",
               "text": "Testmate opened its privacy check. Nothing is sent until the tester confirms there."})
    );
}

/// ★ `check_opened` means the window really opened Testmate's screen.
/// Positive half: the window opens it → `check_opened`, and the event named
/// the run, its kind and the app (as a ClientName, never raw). Negative
/// halves: a window that can't open it (another Jira screen or a prompt is
/// up) → `busy`; no window answer → `failed`. (Guard: the wait for the
/// window's answer in `open`; without it every call says `check_opened`.)
#[test]
fn prepare_says_check_opened_only_when_the_window_opened_it() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let run = start_run(&ctx);
    let step = mark_current(&ctx, StepStatus::Fail);

    let seen = window(&ctx, Window::Opens);
    checked(&call(&ctx, "jira_upload_prepare", json!({"runId": run})).unwrap());
    checked(&call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step})).unwrap());
    let ev = seen.lock().unwrap().clone();
    assert_eq!(ev.len(), 2);
    assert_eq!(
        (ev[0]["kind"].as_str(), ev[0]["runId"].as_str()),
        (Some("upload"), Some(run.as_str()))
    );
    assert_eq!(ev[0]["client"]["short"], "Helper");
    assert_eq!(
        (ev[1]["kind"].as_str(), ev[1]["stepId"].as_str()),
        (Some("bug"), Some(step.as_str()))
    );
    assert_eq!(ev[1]["number"], 1);
    assert_ne!(ev[0]["openId"], ev[1]["openId"]);

    window(&ctx, Window::Refuses);
    assert_eq!(
        code(call(&ctx, "jira_upload_prepare", json!({"runId": run}))),
        McpCode::Busy
    );
    assert_eq!(
        code(call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step}))),
        McpCode::Busy
    );

    let seen = window(&ctx, Window::Silent);
    assert_eq!(
        code(call(&ctx, "jira_upload_prepare", json!({"runId": run}))),
        McpCode::Failed
    );
    assert_eq!(seen.lock().unwrap().len(), 1);
    // A late answer finds nobody waiting; the next call works again.
    let late = seen.lock().unwrap()[0]["openId"].as_str().unwrap().to_string();
    assert!(!super::answer(&late, true));
    window(&ctx, Window::Opens);
    checked(&call(&ctx, "jira_upload_prepare", json!({"runId": run})).unwrap());
}

/// ★ Log bug is only for a failed or blocked step (K4). Negative half: a
/// passed, skipped or not-run step → "No failed step with that ID", and no
/// screen opens. Positive half: Fail and Blocked open it. (Guard: the
/// status check in `bug_prepare`.)
#[test]
fn bug_prepare_only_opens_for_a_failed_or_blocked_step() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let run = start_run(&ctx);
    let seen = window(&ctx, Window::Opens);
    let not_run = ctx.engine.lock().unwrap().recording_summary().unwrap().2.unwrap();
    let r = call(&ctx, "bug_prepare", json!({"runId": run, "stepId": not_run}));
    assert_eq!(text(r), "No failed step with that ID. List them again.");
    for status in [StepStatus::Pass, StepStatus::Skipped] {
        let step = mark_current(&ctx, status);
        let r = call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step}));
        assert_eq!(code(r), McpCode::UnknownId, "{status:?}");
    }
    assert!(seen.lock().unwrap().is_empty(), "no screen for a step that didn't fail");
    for status in [StepStatus::Fail, StepStatus::Blocked] {
        let step = mark_current(&ctx, status);
        checked(&call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step})).unwrap());
    }
    assert_eq!(seen.lock().unwrap().len(), 2);
}

/// IDs the app never issued, and a run being exported or uploaded.
#[test]
fn prepare_refuses_unknown_ids_and_a_busy_run() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let run = start_run(&ctx);
    let step = mark_current(&ctx, StepStatus::Fail);
    let seen = window(&ctx, Window::Opens);
    let other = uuid::Uuid::new_v4().to_string();
    for (tool, args, want) in [
        (
            "jira_upload_prepare",
            json!({"runId": "QA-123"}),
            "No run with that ID. List them again.",
        ),
        (
            "jira_upload_prepare",
            json!({"runId": other}),
            "No run with that ID. List them again.",
        ),
        (
            "bug_prepare",
            json!({"runId": other, "stepId": step}),
            "No run with that ID. List them again.",
        ),
        (
            "bug_prepare",
            json!({"runId": run, "stepId": "1"}),
            "No step with that ID. List them again.",
        ),
        (
            "bug_prepare",
            json!({"runId": run, "stepId": other}),
            "No step with that ID. List them again.",
        ),
    ] {
        assert_eq!(text(call(&ctx, tool, args.clone())), want, "{tool} {args}");
    }
    let guard = ctx.engine.lock().unwrap().busy_guard(&run).unwrap();
    assert_eq!(
        code(call(&ctx, "jira_upload_prepare", json!({"runId": run}))),
        McpCode::Busy
    );
    assert_eq!(
        code(call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step}))),
        McpCode::Busy
    );
    drop(guard);
    assert!(seen.lock().unwrap().is_empty());
    // Arguments outside the schema never reach the tool (B4).
    for bad in [
        json!({"runId": run, "issueKey": "QA-1"}),
        json!({"runId": run, "confirmed": true}),
    ] {
        assert!(matches!(
            call(&ctx, "jira_upload_prepare", bad),
            Err(Refusal::BadInput(_))
        ));
    }
}

/// B6, L-S 9b: what the AI app gets back, and what the window is told,
/// carry no Jira site, email or token, even with all three set; the result
/// is fixed Testmate text.
#[test]
fn jira_tools_carry_no_site_email_or_token() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let run = start_run(&ctx);
    let step = mark_current(&ctx, StepStatus::Fail);
    {
        let mut eng = ctx.engine.lock().unwrap();
        let mut s = eng.settings().clone();
        s.jira_site = "https://acme-private.atlassian.net".into();
        s.jira_email = "jordan@acme-private.example".into();
        s.use_jira = true;
        eng.set_settings(s);
    }
    let seen = window(&ctx, Window::Opens);
    let a = call(&ctx, "jira_upload_prepare", json!({"runId": run})).unwrap();
    let b = call(&ctx, "bug_prepare", json!({"runId": run, "stepId": step})).unwrap();
    let all = format!("{a}{b}{}", serde_json::to_string(&*seen.lock().unwrap()).unwrap());
    for bad in ["acme-private", "atlassian", "jordan@", "token", "https://"] {
        assert!(!all.contains(bad), "{bad} in {all}");
    }
}

/// "No tool uploads to Jira or creates anything there by itself": the
/// module that serves the Jira tools can't reach the Jira client, the
/// queue, the keychain or the network.
#[test]
fn jira_tools_cannot_reach_jira_or_the_keychain() {
    let src = include_str!("../jira_tools.rs");
    let code: String = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for banned in [
        "jira::client",
        "jira::token",
        "jira::bug",
        "jira::queue",
        "flow::upload",
        "flow::prepare",
        "JiraService",
        "keyring",
        "reqwest",
        "svc",
        "AppState",
    ] {
        assert!(!code.contains(banned), "jira_tools.rs uses {banned}");
    }
    // The one Jira helper it uses is the pure issue-key reader.
    assert!(code.contains("jira::flow::resolve_key"));
}

/// ★ A call that ends in a panic (here the emitter) takes its open with it:
/// the next call of the same context opens the screen again. Negative half:
/// while one open really waits, a second one is `busy`. Contexts are told
/// apart by `Ctx::id`, never their address. (Guard: `Waiting`'s drop; with
/// the remove after `recv_timeout` only, the panic skips it and every later
/// call says `busy`, the P5 flake when a test on a reused stack got the
/// leaked entry's address.)
#[test]
fn a_panic_in_the_emitter_never_leaves_the_context_busy() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let run = start_run(&ctx);
    window(&ctx, Window::Panics);
    let hit = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        call(&ctx, "jira_upload_prepare", json!({"runId": run}))
    }));
    assert!(hit.is_err(), "the emitter panicked");
    window(&ctx, Window::Opens);
    checked(&call(&ctx, "jira_upload_prepare", json!({"runId": run})).unwrap());

    // While an open waits, the same context is busy; another context is not.
    let other_dir = tempfile::tempdir().unwrap();
    let other = ctx_in(other_dir.path());
    assert_ne!(ctx.id, other.id);
    let other_run = start_run(&other);
    window(&other, Window::Opens);
    let seen = window(&ctx, Window::Silent);
    std::thread::scope(|s| {
        let waiting = s.spawn(|| code(call(&ctx, "jira_upload_prepare", json!({"runId": run}))));
        while seen.lock().unwrap().is_empty() {
            std::thread::yield_now();
        }
        assert_eq!(
            code(call(&ctx, "jira_upload_prepare", json!({"runId": run}))),
            McpCode::Busy
        );
        checked(&call(&other, "jira_upload_prepare", json!({"runId": other_run})).unwrap());
        assert_eq!(waiting.join().unwrap(), McpCode::Failed);
    });
}
