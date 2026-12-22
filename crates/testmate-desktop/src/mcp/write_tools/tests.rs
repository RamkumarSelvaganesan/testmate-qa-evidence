//! P4 tests (spec-mcp.md L-E3 §5 "R (app)", L-D3 FD-6..FD-23): the write
//! tools through `agent_dispatch`, consent waits, Review being human-only,
//! Activity rows. ★ tests check both halves and fail with their named
//! guard removed (proof in `docs/dev/test-plan.md` "Section L").

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testmate_core::host::CapturedImage;
use testmate_core::mcp::McpCode;
use testmate_core::model::{Rect, Stamp, StepStatus};

use super::*;
use crate::mcp::consent::{self, Answer, Editing, Panel};
use crate::mcp::dispatch::tests::{start_run, TickClock};
use crate::mcp::dispatch::{agent_dispatch, Conn, Ctx, Refusal};
use crate::mcp::store::{AppChoice, AppEntry, Store};

const CHILD: &str = "0123456789abcdef0123456789abcdef";

struct T {
    ctx: Arc<Ctx>,
    clock: Arc<Mutex<Instant>>,
    dir: tempfile::TempDir,
}

fn shot() -> CapturedImage {
    CapturedImage {
        png: crate::capture::encode_png(&crate::capture::fake_image(16, 10, 1)).unwrap(),
        shutter: Stamp {
            utc_ms: 1_797_585_060_000,
            utc_offset_min: 330,
            monotonic_ms: 0,
        },
        display_id: "1".into(),
        rect: Rect {
            x: 0,
            y: 0,
            w: 16,
            h: 10,
        },
        scale: 1.0,
        mostly_black: false,
    }
}

fn ok_shutter() -> Shutter {
    Arc::new(|_| Ok(Some((vec![shot()], CaptureMode::FullScreen))))
}

/// Allow on, "Helper" allowed, a movable clock, a fake shutter.
fn setup_with(free: Option<u64>) -> T {
    let dir = tempfile::tempdir().unwrap();
    let eng = Engine::new(
        dir.path().join("runs"),
        dir.path().join("results"),
        Box::new(TickClock(AtomicI64::new(0))),
        "macOS 15".into(),
    )
    .with_free_space(move |_| free);
    let mut store = Store::load(&dir.path().join("config"));
    store.data.allow = true;
    store.data.apps.push(AppEntry {
        name: "Helper".into(),
        state: AppChoice::Allowed,
        first_seen: 0,
        last_used: None,
    });
    let mut ctx = Ctx::new(Arc::new(Mutex::new(eng)), store);
    let clock = Arc::new(Mutex::new(Instant::now()));
    let c = clock.clone();
    ctx.now = Box::new(move || *c.lock().unwrap());
    ctx.writes.set_shutter(ok_shutter());
    T {
        ctx: Arc::new(ctx),
        clock,
        dir,
    }
}

fn setup() -> T {
    setup_with(Some(100 << 30))
}

fn conn(name: &str, child: &str) -> Conn {
    Conn {
        raw: name.into(),
        child_id: child.into(),
        gen: 0,
    }
}

impl T {
    fn advance(&self, d: Duration) {
        *self.clock.lock().unwrap() += d;
    }

    fn call(&self, tool: &str, args: Value) -> Result<Value, Refusal> {
        agent_dispatch(&self.ctx, &conn("Helper", CHILD), tool, args, None)
    }

    /// Start a run and let "Helper" control it (as `run_start` will, P5).
    fn run(&self) -> String {
        let run = start_run(&self.ctx);
        self.ctx.gate.lock().unwrap().set_controller(&run, "Helper");
        run
    }

    fn rev(&self) -> u64 {
        engine(&self.ctx).open_run().unwrap().rev
    }

    fn step(&self, i: usize) -> String {
        engine(&self.ctx).open_run().unwrap().steps[i].step_id.to_string()
    }

    fn log(&self, run: &str) -> String {
        std::fs::read_to_string(
            self.dir
                .path()
                .join("runs")
                .join(run)
                .join(testmate_core::eventlog::LOG_FILE),
        )
        .unwrap()
    }

    fn view(&self) -> crate::session::RunView {
        engine(&self.ctx).current().unwrap()
    }
}

fn code_of(r: Result<Value, Refusal>) -> McpCode {
    match r {
        Err(Refusal::Code(e)) => e.code,
        other => panic!("{other:?}"),
    }
}

fn mark(run: &str, step: &str, rev: u64, status: &str) -> Value {
    json!({"runId": run, "stepId": step, "expectedRev": rev, "status": status})
}

fn cap_args(run: &str, step: &str, rev: u64) -> Value {
    json!({"runId": run, "stepId": step, "expectedRev": rev})
}

fn open_id(ctx: &Ctx) -> Option<String> {
    ctx.gate.lock().unwrap().open_prompt_id()
}

fn wait_open(ctx: &Ctx) -> String {
    for _ in 0..800 {
        if let Some(id) = open_id(ctx) {
            return id;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no prompt opened");
}

/// Answer the next prompt from another thread, once the 1 s Allow delay
/// has passed on the test clock.
fn answer_next(t: &T, a: Answer) -> std::thread::JoinHandle<()> {
    let ctx = t.ctx.clone();
    let clock = t.clock.clone();
    std::thread::spawn(move || {
        let id = wait_open(&ctx);
        *clock.lock().unwrap() += Duration::from_millis(1100);
        assert_eq!(consent::answer(&ctx, &id, a), Ok(consent::Answered::Ok));
    })
}

type Seen = Arc<Mutex<Vec<(String, Value)>>>;

fn events(t: &T) -> Seen {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    t.ctx
        .gate
        .lock()
        .unwrap()
        .set_emit(Arc::new(move |name, v| s.lock().unwrap().push((name.to_string(), v))));
    seen
}

// ------------------------------------------------------------ marks

/// ★ FD-12, FD-21: an agent mark on step 3 while the tester is on step 1
/// sets an AI result "not confirmed" naming the app, and the bar stays on
/// step 1; the note goes in by the new engine path (`noteSet`). Positive
/// half: the status and note did change. (Guard: `advance: false` in
/// `step_set_status`; with `advance: true` the cursor moves when the
/// tester's step is marked, checked last.)
#[test]
fn agent_status_write_is_unconfirmed_and_the_bar_stays() {
    let t = setup();
    let run = t.run();
    let v = t
        .call(
            "step_set_status",
            json!({"runId": run, "stepId": t.step(2), "expectedRev": t.rev(), "status": "fail",
                   "actual": "Total shows 0", "note": "Seen twice"}),
        )
        .unwrap();
    assert_eq!(v["rev"], t.rev());
    let view = t.view();
    assert_eq!(view.cursor, 0, "the tester stays on step 1");
    let st = &view.steps[2];
    assert_eq!((st.status, st.actual.as_str()), ("fail", "Total shows 0"));
    let a = st.agent.as_ref().expect("AI mark");
    assert!(!a.confirmed && !a.rejected);
    assert_eq!(a.client.short, "Helper");
    assert_eq!(st.note, "Seen twice");
    assert_eq!(st.note_by.as_ref().map(|c| c.short.as_str()), Some("Helper"));
    let log = t.log(&run);
    assert!(
        log.contains("\"noteSet\"") && log.contains("\"client\":\"Helper\""),
        "{log}"
    );
    // Blocked with no actual: fixed words, nothing made up.
    t.call("step_set_status", mark(&run, &t.step(1), t.rev(), "blocked"))
        .unwrap();
    let st = &t.view().steps[1];
    assert_eq!((st.actual.as_str(), st.blocked_category), (NO_ACTUAL, Some("other")));
    t.call("step_set_status", mark(&run, &t.step(3), t.rev(), "skip"))
        .unwrap();
    assert_eq!(t.view().steps[3].reason, NO_SKIP_REASON);
    // The tester's own step marked by the app: still no advance.
    t.call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass"))
        .unwrap();
    assert_eq!(t.view().cursor, 0);
}

/// FD-12: an added step goes where the app said; the cursor still points
/// at the tester's step.
#[test]
fn step_add_keeps_the_tester_on_their_step() {
    let t = setup();
    let run = t.run();
    let first = t.step(0);
    engine(&t.ctx).navigate(1).unwrap();
    let on = t.step(1);
    let v = t
        .call(
            "step_add",
            json!({"runId": run, "afterStepId": first, "text": "Open the cart", "expectedRev": t.rev()}),
        )
        .unwrap();
    let view = t.view();
    assert_eq!(view.steps[1].id, v["stepId"].as_str().unwrap());
    assert_eq!(view.steps[1].text, "Open the cart");
    assert_eq!(
        view.steps[1].added_by.as_ref().map(|c| c.short.as_str()),
        Some("Helper")
    );
    assert_eq!(view.steps[view.cursor].id, on, "still on the tester's step");
    let v = t
        .call(
            "step_add",
            json!({"runId": run, "text": "Log out", "expectedRev": t.rev()}),
        )
        .unwrap();
    let view = t.view();
    assert_eq!(view.steps.last().unwrap().id, v["stepId"].as_str().unwrap());
    assert_eq!(view.steps[view.cursor].id, on);
}

/// L-E3 §8 item 18: a repeated `requestId` answers what the first call
/// did and writes nothing, also after the run was closed and opened again.
#[test]
fn request_id_repeat_writes_nothing_across_reopen() {
    let t = setup();
    let run = t.run();
    let mut args = mark(&run, &t.step(0), t.rev(), "pass");
    args["requestId"] = json!("req-1");
    let first = t.call("step_set_status", args.clone()).unwrap();
    let mut add = json!({"runId": run, "text": "Extra", "expectedRev": t.rev(), "requestId": "req-2"});
    let added = t.call("step_add", add.clone()).unwrap();
    let mut cap = cap_args(&run, &t.step(0), t.rev());
    cap["requestId"] = json!("req-3");
    let shot1 = t.call("run_capture", cap.clone()).unwrap();
    let before = t.log(&run);
    assert_eq!(t.call("step_set_status", args.clone()).unwrap(), first);
    assert_eq!(t.call("step_add", add.clone()).unwrap(), added);
    assert_eq!(t.call("run_capture", cap.clone()).unwrap(), shot1);
    assert_eq!(t.log(&run), before, "nothing written");
    {
        let mut eng = engine(&t.ctx);
        eng.close();
        eng.open(&run).unwrap();
    }
    args["expectedRev"] = json!(0);
    add["expectedRev"] = json!(0);
    cap["expectedRev"] = json!(0);
    assert_eq!(t.call("step_set_status", args).unwrap(), first);
    assert_eq!(t.call("step_add", add).unwrap(), added);
    assert_eq!(t.call("run_capture", cap).unwrap(), shot1);
    assert_eq!(t.log(&run), before, "nothing written after reopen");
}

#[test]
fn stale_expected_rev_returns_stale() {
    let t = setup();
    let run = t.run();
    let old = t.rev();
    engine(&t.ctx).navigate(1).unwrap();
    let before = t.log(&run).lines().count();
    assert_eq!(
        code_of(t.call("step_set_status", mark(&run, &t.step(0), old, "pass"))),
        McpCode::Stale
    );
    assert_eq!(t.view().steps[0].status, "notRun");
    assert_eq!(t.log(&run).lines().count(), before + 1, "the Activity row only");
    assert!(t
        .call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass"))
        .is_ok());
}

#[test]
fn agent_write_needs_recording_run() {
    let t = setup();
    let ghost = uuid::Uuid::new_v4().to_string();
    assert_eq!(
        code_of(t.call("step_set_status", mark(&ghost, &ghost, 1, "pass"))),
        McpCode::NoRun
    );
    assert_eq!(
        code_of(t.call("step_set_status", mark("not-a-uuid", &ghost, 1, "pass"))),
        McpCode::UnknownId
    );
    let run = t.run();
    assert_eq!(
        code_of(t.call("step_set_status", mark(&ghost, &ghost, 1, "pass"))),
        McpCode::UnknownId
    );
    assert_eq!(
        code_of(t.call("step_set_status", mark(&run, &ghost, t.rev(), "pass"))),
        McpCode::UnknownId
    );
}

#[test]
fn step_add_on_ended_run_returns_run_finished() {
    let t = setup();
    let run = t.run();
    engine(&t.ctx).stop(None).unwrap();
    let rev = t.rev();
    let add = json!({"runId": run, "text": "More", "expectedRev": rev});
    assert_eq!(code_of(t.call("step_add", add.clone())), McpCode::RunFinished);
    assert_eq!(t.rev(), rev, "the run was not reopened");
    engine(&t.ctx).close();
    let _other = t.run();
    assert_eq!(code_of(t.call("step_add", add)), McpCode::RunFinished);
}

#[test]
fn agent_write_while_busy_returns_busy() {
    let t = setup();
    let run = t.run();
    let guard = engine(&t.ctx).busy_guard(&run).unwrap();
    assert_eq!(
        code_of(t.call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass"))),
        McpCode::Busy
    );
    drop(guard);
    assert!(t
        .call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass"))
        .is_ok());
}

#[test]
fn too_long_note_is_refused_with_the_field() {
    let t = setup();
    let run = t.run();
    let mut a = mark(&run, &t.step(0), t.rev(), "fail");
    a["note"] = json!("n".repeat(1001));
    match t.call("step_set_status", a) {
        Err(Refusal::Code(e)) => {
            assert_eq!(e.code, McpCode::TooLong);
            assert!(e.text.contains("1001 / 1000"), "{}", e.text);
        }
        other => panic!("{other:?}"),
    }
}

/// ★ FD-15: with a draft saved for a step, or its Fail panel open, an
/// agent write to that step gets `editing`, the UI gets `ag-conflict`, and
/// the tester's draft is byte-equal afterwards. Positive half: another
/// step, and the same step once the panel closed, take the write. (Guard:
/// the editing check in `recheck`.)
#[test]
fn draft_and_agent_write_returns_editing_draft_byte_equal() {
    let t = setup();
    let seen = events(&t);
    let run = t.run();
    let (s1, s2) = (t.step(0), t.step(1));
    let typed = "Cart total is 0 \u{2014} tried twice\n";
    engine(&t.ctx).save_draft(&s1, StepStatus::Fail, typed, None).unwrap();
    let draft_before = format!("{:?}", engine(&t.ctx).open_run().unwrap().steps[0].draft);
    assert_eq!(
        code_of(t.call("step_set_status", mark(&run, &s1, t.rev(), "pass"))),
        McpCode::Editing
    );
    assert_eq!(
        code_of(t.call("run_capture", cap_args(&run, &s1, t.rev()))),
        McpCode::Editing
    );
    let after = engine(&t.ctx).open_run().unwrap().steps[0].clone();
    assert_eq!(format!("{:?}", after.draft), draft_before, "draft untouched");
    assert_eq!(after.status(), StepStatus::NotRun);
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|(n, v)| n == "ag-conflict" && v["stepId"] == s1.as_str()));
    consent::set_editing(
        &t.ctx,
        Editing {
            step_id: Some(s2.clone()),
            panel: Some(Panel::Fail),
        },
    );
    assert_eq!(
        code_of(t.call("step_set_status", mark(&run, &s2, t.rev(), "pass"))),
        McpCode::Editing
    );
    // Positive half.
    assert!(t
        .call("step_set_status", mark(&run, &t.step(2), t.rev(), "pass"))
        .is_ok());
    consent::set_editing(&t.ctx, Editing::default());
    assert!(t.call("step_set_status", mark(&run, &s2, t.rev(), "pass")).is_ok());
}

// ------------------------------------------------------------ captures

#[test]
fn capture_goes_to_the_named_step_and_is_marked() {
    let t = setup();
    let run = t.run();
    let v = t.call("run_capture", cap_args(&run, &t.step(2), t.rev())).unwrap();
    assert_eq!(v["label"], "Fig 3.1");
    assert_eq!(v["rev"], t.rev());
    let view = t.view();
    assert_eq!(view.cursor, 0);
    let img = &view.steps[2].images[0];
    assert_eq!(img.evidence_id.to_string(), v["figId"].as_str().unwrap());
    assert_eq!(img.by_agent.as_ref().map(|c| c.short.as_str()), Some("Helper"));
    assert!(view.steps[0].images.is_empty());
}

/// FD-9 and pacing: one agent capture in flight; one per app every 2 s;
/// none while a prompt is open.
#[test]
fn capture_every_2s_one_in_flight() {
    let t = setup();
    let run = t.run();
    let cap = |t: &T| t.call("run_capture", cap_args(&run, &t.step(0), t.rev()));
    assert!(cap(&t).is_ok());
    match cap(&t) {
        Err(Refusal::Code(e)) => {
            assert_eq!(e.code, McpCode::Limit);
            assert!(e.retry_after_ms.is_some_and(|ms| ms <= 2000));
        }
        other => panic!("{other:?}"),
    }
    t.advance(Duration::from_millis(2001));
    *t.ctx.writes.in_flight.lock().unwrap() = true;
    assert_eq!(code_of(cap(&t)), McpCode::Busy, "one in flight");
    *t.ctx.writes.in_flight.lock().unwrap() = false;
    let now = *t.clock.lock().unwrap();
    t.ctx.gate.lock().unwrap().offer(45_000, now);
    assert_eq!(code_of(cap(&t)), McpCode::Busy, "a prompt is open");
    t.ctx.gate.lock().unwrap().clear();
    assert!(cap(&t).is_ok());
}

#[test]
fn cap_300_per_run() {
    let t = setup();
    let run = t.run();
    let step = t.step(0);
    {
        let mut eng = engine(&t.ctx);
        let actor = Actor::agent("Helper", CHILD, None);
        for _ in 0..CAP_PER_RUN {
            eng.acting(actor.clone(), |e| {
                e.capture_on_step(&step, vec![shot()], CaptureMode::FullScreen)
                    .map(|_| ())
            })
            .unwrap();
        }
    }
    assert_eq!(
        code_of(t.call("run_capture", cap_args(&run, &step, t.rev()))),
        McpCode::CapLimit
    );
}

#[test]
fn disk_under_1gb() {
    let t = setup_with(Some(CAP_MIN_FREE - 1));
    let run = t.run();
    assert_eq!(
        code_of(t.call("run_capture", cap_args(&run, &t.step(0), t.rev()))),
        McpCode::Disk
    );
    assert!(t.view().steps[0].images.is_empty());
}

#[test]
fn agent_region_capture_uses_fixed_region_never_picker() {
    let t = setup();
    let run = t.run();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let a = asked.clone();
    t.ctx.writes.set_shutter(Arc::new(move |s| {
        a.lock().unwrap().push(s);
        Ok(Some((vec![shot()], CaptureMode::Region)))
    }));
    let mut args = cap_args(&run, &t.step(0), t.rev());
    args["mode"] = json!("region");
    assert_eq!(
        code_of(t.call("run_capture", args.clone())),
        McpCode::NoRegion,
        "no fixed box saved"
    );
    assert!(asked.lock().unwrap().is_empty());
    let mut s = engine(&t.ctx).settings().clone();
    s.fixed_region = Some(crate::settings::SavedRegion {
        display_id: "1".into(),
        x: 0,
        y: 0,
        w: 16,
        h: 10,
        scale: 1.0,
    });
    engine(&t.ctx).set_settings(s);
    assert!(t.call("run_capture", args).is_ok());
    assert_eq!(*asked.lock().unwrap(), vec![Shot::FixedRegion]);
}

/// ★ QA P7 F2: a screen Testmate can't read tells the AI app the tester
/// must act (`capture_blocked`), a saved box that no longer fits says so
/// (`region_off_screen`, Q2-4: not `no_region`), and only other errors stay
/// `failed` (retry). No figure
/// is saved in any of them.
#[test]
fn capture_failures_name_what_to_do() {
    use crate::capture::CaptureError;
    use crate::session::AppError;
    let cases: Vec<(fn() -> crate::commands::capture::AgentShot, McpCode)> = vec![
        (
            || Err(AppError::Capture(CaptureError::PermissionMissing)),
            McpCode::CaptureBlocked,
        ),
        (
            || Err(AppError::Capture(CaptureError::NoMonitor)),
            McpCode::CaptureBlocked,
        ),
        (|| Ok(None), McpCode::RegionOffScreen),
        (
            || Err(AppError::Capture(CaptureError::Backend("x".into()))),
            McpCode::Failed,
        ),
        (
            || Err(AppError::Other("The capture worker stopped. Restart Testmate.".into())),
            McpCode::Failed,
        ),
    ];
    for (shutter, want) in cases {
        let t = setup();
        let run = t.run();
        t.ctx.writes.set_shutter(Arc::new(move |_| shutter()));
        let r = t.call("run_capture", cap_args(&run, &t.step(0), t.rev()));
        assert_eq!(code_of(r), want);
        assert!(t.view().steps[0].images.is_empty());
    }
    let text = McpCode::CaptureBlocked.agent_text(&testmate_core::mcp::Params::default());
    assert!(
        text.contains("screen recording") && text.contains("pre-check"),
        "{text}"
    );
}

/// ★ B5, FD-18: the tester pauses AI apps while the shutter runs (after
/// every gate passed): no figure is saved and the call gets `paused`.
/// Positive half: the same capture without the pause saves one figure.
/// (Guard: the second `recheck` after the shot in `run_capture`.)
#[test]
fn pause_between_gate_and_shutter_writes_zero_figures() {
    let t = setup();
    let run = t.run();
    let ctx = t.ctx.clone();
    t.ctx.writes.set_shutter(Arc::new(move |_| {
        ctx.store().data.paused = true;
        Ok(Some((vec![shot()], CaptureMode::FullScreen)))
    }));
    assert_eq!(
        code_of(t.call("run_capture", cap_args(&run, &t.step(0), t.rev()))),
        McpCode::Paused
    );
    assert_eq!(t.view().image_count, 0, "0 figures");
    assert!(!t.log(&run).contains("evidenceAdded"));
    t.ctx.store().data.paused = false;
    t.ctx.writes.set_shutter(ok_shutter());
    t.advance(Duration::from_secs(3));
    assert!(t.call("run_capture", cap_args(&run, &t.step(0), t.rev())).is_ok());
    assert_eq!(t.view().image_count, 1);
}

/// FD-19: the app is removed while its call is in progress: `denied`, 0
/// events; Undo restores the list entry, not run control.
#[test]
fn removed_app_in_flight_call_denied_zero_events() {
    let t = setup();
    let run = t.run();
    let ctx = t.ctx.clone();
    t.ctx.writes.set_shutter(Arc::new(move |_| {
        assert!(ctx.store().remove(&crate::mcp::store::app_id("Helper")).is_some());
        ctx.gate.lock().unwrap().revoke("Helper");
        Ok(Some((vec![shot()], CaptureMode::FullScreen)))
    }));
    let before = t.log(&run);
    assert_eq!(
        code_of(t.call("run_capture", cap_args(&run, &t.step(0), t.rev()))),
        McpCode::Denied
    );
    assert_eq!(t.log(&run), before, "0 events");
    t.ctx.store().set_choice("Helper", AppChoice::Allowed, 0); // Undo
    assert_eq!(t.ctx.gate.lock().unwrap().controller(&run), None, "control not back");
}

// ------------------------------------------------------------ control

/// FD-6: the first write of an app that doesn't control the run asks in
/// the bar (kind `control`); Allow lets it write; another app then gets
/// `other_agent`; Don't allow is remembered for the run (`no_control`);
/// the answers are Activity rows.
#[test]
fn control_prompt_allow_other_agent_and_deny() {
    let t = setup();
    let seen = events(&t);
    let run = start_run(&t.ctx);
    let h = answer_next(&t, Answer::Allow);
    assert!(t
        .call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass"))
        .is_ok());
    h.join().unwrap();
    assert_eq!(t.ctx.gate.lock().unwrap().controller(&run), Some("Helper"));
    let consents: Vec<Value> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|(n, _)| n == "ag-consent")
        .map(|(_, v)| v.clone())
        .collect();
    assert_eq!(
        (consents[0]["op"].clone(), consents[0]["kind"].clone()),
        (json!("open"), json!("control"))
    );
    assert!(consents[0]["untrusted"].as_str().unwrap().starts_with("Test case: "));
    assert_eq!(consents.last().unwrap()["reason"], "answered");
    t.ctx.store().set_choice("Other", AppChoice::Allowed, 0);
    let other = conn("Other", &"b".repeat(32));
    let r = agent_dispatch(
        &t.ctx,
        &other,
        "step_set_status",
        mark(&run, &t.step(1), t.rev(), "pass"),
        None,
    );
    assert_eq!(code_of(r), McpCode::OtherAgent);
    t.ctx.gate.lock().unwrap().revoke("Helper");
    let add = json!({"runId": run, "text": "x", "expectedRev": t.rev()});
    let h = answer_next(&t, Answer::Deny);
    let r = agent_dispatch(&t.ctx, &other, "step_add", add.clone(), None);
    h.join().unwrap();
    assert_eq!(code_of(r), McpCode::NoControl);
    let r = agent_dispatch(&t.ctx, &other, "step_add", add, None);
    assert_eq!(code_of(r), McpCode::NoControl, "no second prompt");
    let acts = t.view().activity;
    assert!(acts.iter().any(|a| a.action == "control" && a.code.is_none()));
    assert!(acts
        .iter()
        .any(|a| a.action == "control" && a.code.as_deref() == Some("no_control")));
}

/// A wait never holds the engine lock: while a control prompt is open the
/// UI can still read and change the run.
#[test]
fn consent_wait_holds_no_engine_lock() {
    let t = setup();
    let run = start_run(&t.ctx);
    let ctx = t.ctx.clone();
    let args = mark(&run, &t.step(0), t.rev(), "pass");
    let call = std::thread::spawn(move || agent_dispatch(&ctx, &conn("Helper", CHILD), "step_set_status", args, None));
    let id = wait_open(&t.ctx);
    assert!(t.ctx.engine.try_lock().is_ok(), "engine lock is free during the wait");
    engine(&t.ctx).navigate(1).unwrap();
    t.advance(Duration::from_secs(2));
    consent::answer(&t.ctx, &id, Answer::Allow).unwrap();
    assert_eq!(code_of(call.join().unwrap()), McpCode::Stale, "the tester moved on");
}

/// Allow goes off while an app waits: the prompt closes `cancelled`, the
/// call gets `not_connected`, nothing is committed.
#[test]
fn allow_off_during_consent_wait_commits_nothing() {
    let t = setup();
    let seen = events(&t);
    let run = start_run(&t.ctx);
    let ctx = t.ctx.clone();
    let args = mark(&run, &t.step(0), t.rev(), "pass");
    let call = std::thread::spawn(move || agent_dispatch(&ctx, &conn("Helper", CHILD), "step_set_status", args, None));
    wait_open(&t.ctx);
    let before = t.log(&run);
    t.ctx.store().data.allow = false;
    t.ctx.gen.fetch_add(1, Ordering::SeqCst);
    consent::cancel_all(&t.ctx);
    assert_eq!(code_of(call.join().unwrap()), McpCode::NotConnected);
    assert_eq!(t.log(&run), before);
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|(n, v)| n == "ag-consent" && v["reason"] == "cancelled"));
}

// ------------------------------------------------------------ Review is human only

/// ★ FD-21: Confirm, Reject, Undo reject and Confirm all can't be reached
/// from MCP: no tool has those names (`BadInput` here, -32602 at the
/// child), and a decision under an agent actor is refused before anything
/// is written. Positive half: the tester's Confirm confirms. (Guard: the
/// `actor.is_human()` check in `Engine::decide_result`.)
#[test]
fn review_commands_are_human_only_and_unreachable_from_mcp() {
    let t = setup();
    let run = t.run();
    let s1 = t.step(0);
    t.call("step_set_status", mark(&run, &s1, t.rev(), "pass")).unwrap();
    let before = t.log(&run);
    for tool in [
        "review_confirm",
        "review_reject",
        "review_unreject",
        "review_confirm_all",
        "export_anyway",
    ] {
        assert!(
            matches!(
                t.call(tool, json!({"stepId": s1, "stepIds": [s1]})),
                Err(Refusal::BadInput(_))
            ),
            "{tool}"
        );
    }
    let human = crate::commands::review::HumanOnly::for_tests();
    let agent = Actor::agent("Helper", CHILD, None);
    for d in [
        crate::session::Decision::Confirm,
        crate::session::Decision::Reject,
        crate::session::Decision::Unreject,
    ] {
        let r = engine(&t.ctx).acting(agent.clone(), |e| e.decide_result(&s1, d, &human));
        assert!(r.is_err(), "{d:?} under an agent actor");
    }
    let r = engine(&t.ctx).acting(agent, |e| e.confirm_all(std::slice::from_ref(&s1), &human));
    assert!(r.is_err());
    assert_eq!(t.log(&run), before, "nothing written");
    assert!(!t.view().steps[0].agent.as_ref().unwrap().confirmed);
    let v = engine(&t.ctx)
        .decide_result(&s1, crate::session::Decision::Confirm, &human)
        .unwrap();
    assert!(v.steps[0].agent.as_ref().unwrap().confirmed);
}

/// FD-21: a later agent write clears the confirmation; Reject puts back
/// the result the tester had accepted (the confirmed Pass); Undo reject
/// puts the AI result back, not confirmed.
#[test]
fn later_write_clears_confirm_and_undo_reject_is_unconfirmed() {
    let t = setup();
    let run = t.run();
    let s1 = t.step(0);
    let human = crate::commands::review::HumanOnly::for_tests();
    t.call("step_set_status", mark(&run, &s1, t.rev(), "pass")).unwrap();
    engine(&t.ctx)
        .decide_result(&s1, crate::session::Decision::Confirm, &human)
        .unwrap();
    t.call("step_set_status", mark(&run, &s1, t.rev(), "skip")).unwrap();
    assert!(!t.view().steps[0].agent.as_ref().unwrap().confirmed, "cleared");
    let v = engine(&t.ctx)
        .decide_result(&s1, crate::session::Decision::Reject, &human)
        .unwrap();
    assert_eq!(v.steps[0].status, "pass");
    assert!(v.steps[0].agent.as_ref().unwrap().rejected);
    let v = engine(&t.ctx)
        .decide_result(&s1, crate::session::Decision::Unreject, &human)
        .unwrap();
    assert_eq!(v.steps[0].status, "skipped");
    let a = v.steps[0].agent.clone().unwrap();
    assert!(!a.confirmed && !a.rejected);
    let ids = [s1, t.step(1)];
    let all = engine(&t.ctx).confirm_all(&ids, &human).unwrap();
    assert!(all.steps[0].agent.as_ref().unwrap().confirmed);
}

// ------------------------------------------------------------ Activity

/// ★ FD-23 + final review 2: 500 `limit` refusals from one app within
/// 60 s write one log event (not 500 synced events under the engine lock)
/// and show one Activity row; the log holds the action, step and code only,
/// never the arguments. A minute later the next one is logged again.
/// (Guard: `Limits::log_limit_now`.)
#[test]
fn activity_500_limits_one_event_one_row_no_payload() {
    let t = setup();
    let run = t.run();
    let mut args = mark(&run, &t.step(0), t.rev(), "fail");
    args["actual"] = json!("CARD 4111 1111 1111 1111");
    let mut limited = 0;
    for _ in 0..(crate::mcp::limits::CALLS_PER_SEC + 500) {
        if let Err(Refusal::Code(e)) = t.call("step_set_status", args.clone()) {
            limited += usize::from(e.code == McpCode::Limit);
        }
    }
    assert_eq!(limited, 500);
    let rows: Vec<_> = t
        .view()
        .activity
        .into_iter()
        .filter(|a| a.code.as_deref() == Some("limit"))
        .collect();
    assert_eq!((rows.len(), rows[0].count), (1, 1));
    assert_eq!(rows[0].action, "step_set_status");
    let log = t.log(&run);
    let rows: Vec<&str> = log.lines().filter(|l| l.contains("agentActivity")).collect();
    assert_eq!(
        rows.iter().filter(|l| l.contains("\"limit\"")).count(),
        1,
        "one event, not 500"
    );
    assert!(
        !rows.iter().any(|l| l.contains("4111") || l.contains("CARD")),
        "no payload"
    );
    t.advance(Duration::from_secs(61));
    let _ = t.call("step_set_status", mark(&run, "bad", t.rev(), "pass"));
    assert_eq!(t.view().activity[0].code.as_deref(), Some("unknown_id"));
    // The next minute's first `limit` is logged again.
    for _ in 0..(crate::mcp::limits::CALLS_PER_SEC + 5) {
        let _ = t.call("step_set_status", args.clone());
    }
    let log = t.log(&run);
    let limits = log
        .lines()
        .filter(|l| l.contains("agentActivity") && l.contains("\"limit\""))
        .count();
    assert_eq!(limits, 2, "one per minute");
}

/// ★ PO 6: tool names never appear in any text an AI app can read back.
/// Writes, the refusals the write tools give, status, runs_list and
/// run_get are collected; none holds a tool name. Positive
/// half: the Activity rows the UI gets do carry the actions. (Guard:
/// refusals name the thing, `Params.kind` "run" or "step", never the
/// tool; Activity stays out of every tool result.)
#[test]
fn tool_names_never_in_agent_readable_text() {
    let t = setup();
    let run = t.run();
    let mut seen: Vec<String> = Vec::new();
    let mut push = |r: Result<Value, Refusal>| match r {
        Ok(v) => seen.push(v.to_string()),
        Err(Refusal::Code(e)) => seen.push(serde_json::to_string(&e).unwrap()),
        Err(Refusal::BadInput(d)) => panic!("bad input: {d}"),
    };
    let ghost = uuid::Uuid::new_v4().to_string();
    push(t.call("step_set_status", mark(&run, &t.step(0), t.rev(), "pass")));
    push(t.call(
        "step_add",
        json!({"runId": run, "text": "More", "expectedRev": t.rev()}),
    ));
    push(t.call("run_capture", cap_args(&run, &t.step(0), t.rev())));
    push(t.call("run_capture", cap_args(&run, &t.step(0), t.rev())));
    push(t.call("step_set_status", mark(&run, &t.step(0), 1, "pass")));
    push(t.call("step_set_status", mark(&run, &ghost, t.rev(), "pass")));
    push(t.call("step_set_status", mark(&ghost, &ghost, t.rev(), "pass")));
    push(t.call("step_set_status", mark("x", &ghost, t.rev(), "pass")));
    let mut long = mark(&run, &t.step(0), t.rev(), "fail");
    long["note"] = json!("n".repeat(1001));
    push(t.call("step_set_status", long));
    let s2 = t.step(1);
    engine(&t.ctx)
        .save_draft(&s2, StepStatus::Fail, "typing", None)
        .unwrap();
    push(t.call("step_set_status", mark(&run, &t.step(1), t.rev(), "pass")));
    push(t.call("testmate_status", json!({})));
    push(t.call("runs_list", json!({})));
    push(t.call("run_get", json!({"runId": run})));
    t.ctx.store().set_choice("Other", AppChoice::Allowed, 0);
    push(agent_dispatch(
        &t.ctx,
        &conn("Other", &"b".repeat(32)),
        "step_set_status",
        mark(&run, &t.step(0), t.rev(), "pass"),
        None,
    ));
    engine(&t.ctx).stop(None).unwrap();
    push(t.call(
        "step_add",
        json!({"runId": run, "text": "More", "expectedRev": t.rev()}),
    ));
    assert_eq!(seen.len(), 15);
    let names: Vec<&str> = testmate_core::mcp::TOOLS.iter().map(|d| d.name).collect();
    // Whole words: `run_finished` (a code) is not `run_finish` (a tool).
    for text in &seen {
        for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            assert!(!names.contains(&word), "{word} in {text}");
        }
    }
    let acts: Vec<String> = t.view().activity.iter().map(|a| a.action.clone()).collect();
    for a in ["step_set_status", "step_add", "run_capture"] {
        assert!(acts.iter().any(|x| x == a), "{a} in {acts:?}");
    }
}

// ------------------------------------------------------------ new apps

/// FD-5: an unknown app's tool call waits for the new-app prompt; Allow
/// puts it on the list and the call runs.
#[test]
fn new_app_waits_and_allow_adds_it() {
    let t = setup();
    let h = answer_next(&t, Answer::Allow);
    let r = agent_dispatch(&t.ctx, &conn("Newcomer", &"7".repeat(32)), "runs_list", json!({}), None);
    h.join().unwrap();
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(t.ctx.store().app("Newcomer").map(|a| a.state), Some(AppChoice::Allowed));
}

// ------------------------------------------------------------ consent rules

/// FD-8: T = min(45 s, clientTimeout − 5 s); More time only when the new
/// end stays 5 s under the client timeout, at most 10 times.
#[test]
fn deadline_formula_and_more_time_fit() {
    assert_eq!(consent::deadline_ms(60_000), 45_000);
    assert_eq!(consent::deadline_ms(30_000), 25_000);
    assert_eq!(consent::deadline_ms(3_000), 0);
    assert!(!consent::can_more(1_000, 44_000, 0, 60_000), "default timeout: no room");
    assert!(consent::can_more(1_000, 44_000, 0, 600_000));
    assert!(!consent::can_more(1_000, 44_000, 10, 600_000), "10 at most");
}

/// FD-7: Allow is refused for 1 s after the prompt shows and after the
/// window gets focus; Deny works at once.
#[test]
fn allow_within_1s_of_show_or_focus_refused() {
    let t = setup();
    let run = start_run(&t.ctx);
    let ctx = t.ctx.clone();
    let args = mark(&run, &t.step(0), t.rev(), "pass");
    let call = std::thread::spawn(move || agent_dispatch(&ctx, &conn("Helper", CHILD), "step_set_status", args, None));
    let id = wait_open(&t.ctx);
    assert_eq!(consent::answer(&t.ctx, &id, Answer::Allow), Ok(consent::Answered::Wait));
    t.advance(Duration::from_millis(1100));
    consent::focus(&t.ctx);
    assert_eq!(
        consent::answer(&t.ctx, &id, Answer::Allow),
        Ok(consent::Answered::Wait),
        "just focused"
    );
    t.advance(Duration::from_millis(1100));
    assert_eq!(consent::answer(&t.ctx, &id, Answer::Allow), Ok(consent::Answered::Ok));
    assert!(call.join().unwrap().is_ok());
}

/// FD-7, FD-9: Not now is `noanswer` and is not remembered past 60 s; in
/// that minute the same app is not asked again; a second app asking while
/// a prompt is open gets `waiting`.
#[test]
fn notnow_quiet_60s_and_second_request_waits() {
    let t = setup();
    let run = start_run(&t.ctx);
    t.ctx.store().set_choice("Other", AppChoice::Allowed, 0);
    let ctx = t.ctx.clone();
    let args = mark(&run, &t.step(0), t.rev(), "pass");
    let a2 = args.clone();
    let call = std::thread::spawn(move || agent_dispatch(&ctx, &conn("Helper", CHILD), "step_set_status", a2, None));
    let id = wait_open(&t.ctx);
    let other = agent_dispatch(
        &t.ctx,
        &conn("Other", &"b".repeat(32)),
        "step_set_status",
        args.clone(),
        None,
    );
    assert_eq!(code_of(other), McpCode::Waiting, "one prompt at a time");
    consent::answer(&t.ctx, &id, Answer::NotNow).unwrap();
    assert_eq!(code_of(call.join().unwrap()), McpCode::Noanswer);
    assert_eq!(
        code_of(t.call("step_set_status", args.clone())),
        McpCode::Noanswer,
        "quiet minute"
    );
    assert!(open_id(&t.ctx).is_none());
    t.advance(Duration::from_secs(61));
    let h = answer_next(&t, Answer::Allow);
    assert!(t.call("step_set_status", args).is_ok(), "asked again: not remembered");
    h.join().unwrap();
}

/// FD-10: one new-app prompt per 60 s; 3 denies in 10 min stop the asking
/// for new apps (`rotation_stopped`, saved).
#[test]
fn rotation_one_prompt_per_60s_stop_after_3_denies() {
    let t = setup();
    for (i, name) in ["New1", "New2", "New3"].iter().enumerate() {
        let h = answer_next(&t, Answer::Deny);
        let r = agent_dispatch(&t.ctx, &conn(name, &format!("{i:032x}")), "runs_list", json!({}), None);
        h.join().unwrap();
        assert_eq!(code_of(r), McpCode::Denied, "{name}");
        if i == 0 {
            let r = agent_dispatch(&t.ctx, &conn("Soon", &"9".repeat(32)), "runs_list", json!({}), None);
            assert_eq!(code_of(r), McpCode::Noanswer, "one new-app prompt per 60 s");
        }
        t.advance(Duration::from_secs(61));
    }
    assert!(t.ctx.store().data.rotation_stopped);
    let r = agent_dispatch(&t.ctx, &conn("New4", &"8".repeat(32)), "runs_list", json!({}), None);
    assert_eq!(code_of(r), McpCode::Noanswer);
    assert!(open_id(&t.ctx).is_none(), "no prompt after 3 denies");
}
