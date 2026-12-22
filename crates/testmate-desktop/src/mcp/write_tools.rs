//! The P4 write tools (spec-mcp.md L-E3 §3): `step_set_status`, `step_add`
//! and `run_capture`. Every write goes through `Engine::acting` with the
//! actor of the connection (never from tool input, B4), so each event
//! names the app and the result stays "not confirmed" until the tester
//! confirms it in Review (FD-21).
//!
//! Gates, in order (each refusal on the open run is an Agent activity
//! row, FD-23):
//!
//! 1. the run: `unknown_id`, `no_run`, `run_finished`; a repeated
//!    `requestId` is answered from `Run::agent_requests` and writes nothing;
//! 2. input lengths: `too_long`;
//! 3. control (FD-6): `other_agent`, `no_control`, else the bar prompt
//!    (waits without the engine lock);
//! 4. under the engine lock, again: allow, pause and the app's consent
//!    (FD-18, FD-19: `paused`, `denied`), the run, control, `busy`,
//!    `stale`, the step (`unknown_id`), the tester's open panel or draft
//!    (FD-15: `editing`, the tester's text is never touched);
//! 5. captures also: one in flight, one every 2 s, 300 a run, 1 GB free,
//!    none while a prompt is open (FD-9). The shot is taken without the
//!    engine lock, and step 4 runs again before it is saved (B5).
//!
//! The bar stays on the tester's step (FD-12): marks don't advance, an
//! added step doesn't move the cursor, a capture goes to the named step.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testmate_core::eventlog::{Actor, EventKind};
use testmate_core::host::CapturedImage;
use testmate_core::limits::{self, Field};
use testmate_core::mcp::tools::{self as t, AgentBlockedCategory, AgentStatus};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::model::{BlockedCategory, CaptureMode, EvidenceKind, StepStatus};
use testmate_core::run::{ResultInput, Run};
use testmate_core::sanitize::client_display;
use uuid::Uuid;

use super::consent::{self, Kind, Outcome};
use super::dispatch::{Conn, Ctx, Refusal};
use super::store::AppChoice;
use crate::session::{AppError, Engine, MarkOptions};

/// Agent screenshots a run may hold (L-E3 §4 `cap_limit`).
pub(crate) const CAP_PER_RUN: usize = 300;
/// Free space an agent capture needs (L-E3 §4 `disk`).
pub(crate) const CAP_MIN_FREE: u64 = 1 << 30;
/// One agent capture per app in this window.
pub(crate) const CAP_EVERY: Duration = Duration::from_secs(2);

/// Fixed texts when the AI app left a required field out.
pub(crate) const NO_ACTUAL: &str = "Not given by the AI app.";
pub(crate) const NO_SKIP_REASON: &str = "Skipped by the AI app.";

/// What an agent capture asks the shutter for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shot {
    /// The screens as Settings say (one or all).
    Full,
    /// The tester's "Same region every time" box; never the picker.
    FixedRegion,
}

/// Takes an agent's screenshot: the app's keeps the bar out the same way a
/// human capture does (FD-17) and draws the outline (FD-16). `Ok(None)`
/// when the shot can't be taken that way (no fixed region saved).
pub(crate) type Shutter =
    Arc<dyn Fn(Shot) -> Result<Option<(Vec<CapturedImage>, CaptureMode)>, AppError> + Send + Sync>;

/// Write-side state shared by the calls.
#[derive(Default)]
pub(crate) struct Writes {
    shutter: Mutex<Option<Shutter>>,
    /// An agent capture is between its gate and its save.
    in_flight: Mutex<bool>,
    /// Each app's last capture.
    last_capture: Mutex<HashMap<String, Instant>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Writes {
    /// The app installs the real shutter; tests and the harness a fake one.
    pub(crate) fn set_shutter(&self, s: Shutter) {
        *lock(&self.shutter) = Some(s);
    }
}

// ------------------------------------------------------------ refusals

pub(super) fn code(c: McpCode) -> Refusal {
    Refusal::Code(ToolError::new(c, &Params::default()))
}

pub(super) fn unknown(kind: &'static str) -> Refusal {
    Refusal::Code(ToolError::new(
        McpCode::UnknownId,
        &Params {
            kind: Some(kind),
            ..Params::default()
        },
    ))
}

pub(super) fn too_long(f: Field, n: usize) -> Refusal {
    Refusal::Code(ToolError::new(
        McpCode::TooLong,
        &Params {
            field: Some(f.label()),
            n: Some(n),
            max: Some(f.max()),
            ..Params::default()
        },
    ))
}

pub(super) fn denied(ctx: &Ctx, conn: &Conn) -> Refusal {
    let names: Vec<String> = ctx.store().names().into_iter().map(str::to_string).collect();
    let others: Vec<&str> = names.iter().map(String::as_str).collect();
    Refusal::Code(ToolError::new(
        McpCode::Denied,
        &Params {
            client: Some(client_display(&conn.raw, &others).quoted()),
            ..Params::default()
        },
    ))
}

fn limit_ms(ms: u64) -> Refusal {
    Refusal::Code(ToolError::new(
        McpCode::Limit,
        &Params {
            seconds: Some(ms.div_ceil(1000).max(1)),
            ..Params::default()
        },
    ))
}

pub(super) fn check_len(f: Field, s: Option<&str>) -> Result<(), Refusal> {
    match s.map(|s| limits::check(f, s)) {
        Some(Err(e)) => Err(too_long(f, e.n)),
        _ => Ok(()),
    }
}

/// The code of a refusal, for the Activity row.
fn code_of(r: &Refusal) -> McpCode {
    match r {
        Refusal::Code(e) => e.code,
        Refusal::BadInput(_) => McpCode::BadInput,
    }
}

pub(super) fn engine(ctx: &Ctx) -> MutexGuard<'_, Engine> {
    lock(&ctx.engine)
}

pub(super) fn actor(conn: &Conn, req: Option<&str>) -> Actor {
    Actor::agent(&conn.raw, &conn.child_id, req)
}

// ------------------------------------------------------------ activity

/// Send the run's newest Activity row to the UI (`ag-activity`).
pub(super) fn emit_activity(ctx: &Ctx, eng: &Engine) {
    let Some(run) = eng.open_run() else { return };
    let view = eng.view_of(run);
    if let Some(row) = view.activity.first() {
        consent::send(
            ctx,
            "ag-activity",
            json!({"runId": view.run_id.to_string(), "row": row}),
        );
    }
}

/// Log a refusal of `tool` on the open run when the call named it (FD-23).
/// Never a payload: the action, the step and the code.
pub(super) fn log_refusal(ctx: &Ctx, conn: &Conn, tool: &str, run_id: Option<&str>, step: Option<Uuid>, r: &Refusal) {
    let mut eng = engine(ctx);
    let open = eng
        .open_run()
        .filter(|run| run.is_active())
        .map(|run| run.header.id.to_string());
    if open.is_none() || (run_id.is_some() && open.as_deref() != run_id) {
        return;
    }
    let code = code_of(r);
    // FD-19 / allow off: a removed or disconnected app leaves no trace in
    // the run (0 events).
    if matches!(code, McpCode::Denied | McpCode::NotConnected) {
        return;
    }
    let c = code.as_str();
    let logged = eng.acting(actor(conn, None), |e| e.log_activity(tool, step, Some(c)));
    if logged.is_ok() {
        emit_activity(ctx, &eng);
    }
}

/// A refusal before the input was read (the S1 limit): logged on the
/// recording run, if any.
pub(crate) fn refused_early(ctx: &Ctx, conn: &Conn, tool: &str, r: &Refusal) {
    if is_write(tool) {
        log_refusal(ctx, conn, tool, None, None, r);
    }
}

/// The write tools on a run (P4, and P5's finish and export): an S1 limit
/// refusal of one is an Activity row.
pub(crate) fn is_write(tool: &str) -> bool {
    matches!(
        tool,
        "step_set_status" | "step_add" | "run_capture" | "run_finish" | "run_export"
    )
}

/// An app not on the list called a tool other than status (FD-5): ask the
/// tester and wait. `Ok` once allowed.
pub(crate) fn new_app(ctx: &Ctx, conn: &Conn) -> Result<(), Refusal> {
    match consent::ask(ctx, conn, Kind::NewApp, None, None, None) {
        Outcome::Allowed => Ok(()),
        Outcome::Denied => Err(denied(ctx, conn)),
        Outcome::NoAnswer => Err(code(McpCode::Noanswer)),
        o => Err(after_cancel(ctx, conn, o)),
    }
}

// ------------------------------------------------------------ gates

/// The run a write names, checked against the open run (gate 1).
pub(super) fn find_run(ctx: &Ctx, run_id: &str) -> Result<String, Refusal> {
    let id = Uuid::parse_str(run_id).map_err(|_| unknown("run"))?.to_string();
    let eng = engine(ctx);
    match eng.open_run() {
        Some(run) if run.header.id.to_string() == id => {
            if run.is_active() {
                Ok(id)
            } else {
                Err(code(McpCode::RunFinished))
            }
        }
        open => {
            let recording = open.is_some_and(Run::is_active);
            if eng.load_run(&id).is_ok() {
                Err(code(McpCode::RunFinished))
            } else if recording {
                Err(unknown("run"))
            } else {
                Err(code(McpCode::NoRun))
            }
        }
    }
}

/// A repeated `requestId` (L-E3 §8 item 18): what that request wrote,
/// read from the run, with nothing written now. `None` = a new request.
pub(super) fn replay(
    ctx: &Ctx,
    conn: &Conn,
    req: Option<&str>,
    f: impl FnOnce(&Engine, u64) -> Option<Value>,
) -> Option<Value> {
    let req = req?;
    let eng = engine(ctx);
    let seq = *eng.open_run()?.agent_requests.get(req)?;
    let ev = eng.event_at(seq)?;
    if ev.actor.client() != Some(conn.raw.as_str()) {
        return None;
    }
    f(&eng, seq)
}

/// Gate 3: this app controls the run, asking the tester if no app does.
pub(super) fn control(ctx: &Ctx, conn: &Conn, run_id: &str) -> Result<(), Refusal> {
    {
        let g = ctx.gate.lock().unwrap_or_else(|p| p.into_inner());
        match g.controller(run_id) {
            Some(n) if n == conn.raw => return Ok(()),
            Some(_) => return Err(code(McpCode::OtherAgent)),
            None if g.control_refused(run_id, &conn.raw) => return Err(code(McpCode::NoControl)),
            None => {}
        }
    }
    let untrusted = engine(ctx)
        .open_run()
        .map(|r| testmate_core::sanitize::untrusted_box(&format!("Test case: {}", r.header.case.title), 3, 240));
    let out = consent::ask(ctx, conn, Kind::Control, Some(run_id), untrusted, None);
    // The answer is an Activity row (FD-23).
    let code_word = match out {
        Outcome::Allowed => None,
        Outcome::Denied => Some(McpCode::NoControl),
        Outcome::NoAnswer => Some(McpCode::Noanswer),
        Outcome::Waiting | Outcome::Cancelled => return Err(after_cancel(ctx, conn, out)),
    };
    {
        let mut eng = engine(ctx);
        if eng.open_run().is_some_and(|r| r.header.id.to_string() == run_id) {
            let c = code_word.map(McpCode::as_str);
            if eng
                .acting(actor(conn, None), |e| e.log_activity("control", None, c))
                .is_ok()
            {
                emit_activity(ctx, &eng);
            }
        }
    }
    match code_word {
        None => Ok(()),
        Some(c) => Err(code(c)),
    }
}

/// A prompt that ended without an answer from the tester.
pub(super) fn after_cancel(ctx: &Ctx, conn: &Conn, out: Outcome) -> Refusal {
    if out == Outcome::Waiting {
        return code(McpCode::Waiting);
    }
    let store = ctx.store();
    if ctx.gen.load(Ordering::SeqCst) != conn.gen || !store.data.allow {
        code(McpCode::NotConnected)
    } else if store.data.paused {
        code(McpCode::Paused)
    } else {
        code(McpCode::NotConnected)
    }
}

/// Gate 4, under the engine lock: everything that can change while the
/// call waited. Returns the step's UUID when `step` is given.
pub(super) fn recheck(
    ctx: &Ctx,
    conn: &Conn,
    eng: &Engine,
    run_id: &str,
    expected_rev: u64,
    step: Option<&str>,
) -> Result<Option<Uuid>, Refusal> {
    {
        let store = ctx.store();
        if ctx.gen.load(Ordering::SeqCst) != conn.gen || !store.data.allow || store.corrupt {
            return Err(code(McpCode::NotConnected));
        }
        if store.data.paused {
            return Err(code(McpCode::Paused));
        }
        if store.app(&conn.raw).map(|a| a.state) != Some(AppChoice::Allowed) {
            drop(store);
            return Err(denied(ctx, conn));
        }
    }
    let run = eng
        .open_run()
        .filter(|r| r.header.id.to_string() == run_id)
        .ok_or(code(McpCode::NoRun))?;
    if !run.is_active() {
        return Err(code(McpCode::RunFinished));
    }
    {
        let g = ctx.gate.lock().unwrap_or_else(|p| p.into_inner());
        if g.controller(run_id) != Some(conn.raw.as_str()) {
            return Err(code(McpCode::OtherAgent));
        }
    }
    if eng.is_busy(run_id) {
        return Err(code(McpCode::Busy));
    }
    if run.rev != expected_rev {
        return Err(code(McpCode::Stale));
    }
    let Some(step) = step else { return Ok(None) };
    let id = Uuid::parse_str(step).map_err(|_| unknown("step"))?;
    let s = run.step(id).ok_or(unknown("step"))?;
    // FD-15: the tester's open panel or saved draft wins.
    let editing = ctx
        .gate
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .editing_step(&id.to_string());
    if editing || s.draft.as_ref().is_some_and(|d| !d.text.trim().is_empty()) {
        let names: Vec<String> = ctx.store().names().into_iter().map(str::to_string).collect();
        let others: Vec<&str> = names.iter().map(String::as_str).collect();
        consent::send(
            ctx,
            "ag-conflict",
            json!({"stepId": id.to_string(), "client": client_display(&conn.raw, &others)}),
        );
        return Err(code(McpCode::Editing));
    }
    Ok(Some(id))
}

/// Map an engine error after the gates passed.
pub(super) fn engine_refusal(e: &AppError) -> Refusal {
    match e {
        AppError::Run(testmate_core::run::RunError::Ended) => code(McpCode::RunFinished),
        AppError::Run(testmate_core::run::RunError::NoSuchStep) => unknown("step"),
        AppError::Run(testmate_core::run::RunError::TooLong(t)) => too_long(t.field, t.n),
        AppError::Busy => code(McpCode::Busy),
        AppError::NoRun => code(McpCode::NoRun),
        AppError::DiskFull | AppError::SaveDiskFull => code(McpCode::Disk),
        _ => code(McpCode::Failed),
    }
}

/// Run one write with its gates; log a refusal as an Activity row.
pub(super) fn guarded(
    ctx: &Ctx,
    conn: &Conn,
    tool: &str,
    run_id: &str,
    step: Option<&str>,
    f: impl FnOnce() -> Result<Value, Refusal>,
) -> Result<Value, Refusal> {
    let out = f();
    if let Err(r) = &out {
        let open = Uuid::parse_str(run_id).ok().map(|u| u.to_string());
        let step = step.and_then(|s| Uuid::parse_str(s).ok());
        if open.is_some() {
            log_refusal(ctx, conn, tool, open.as_deref(), step, r);
        }
    }
    out
}

// ------------------------------------------------------------ tools

fn status_of(s: AgentStatus) -> StepStatus {
    match s {
        AgentStatus::Pass => StepStatus::Pass,
        AgentStatus::Fail => StepStatus::Fail,
        AgentStatus::Blocked => StepStatus::Blocked,
        AgentStatus::Skip => StepStatus::Skipped,
    }
}

fn category_of(c: AgentBlockedCategory) -> BlockedCategory {
    match c {
        AgentBlockedCategory::Environment => BlockedCategory::EnvironmentDown,
        AgentBlockedCategory::TestData => BlockedCategory::TestData,
        AgentBlockedCategory::OtpCaptcha => BlockedCategory::OtpCaptcha,
        AgentBlockedCategory::ThirdParty => BlockedCategory::ThirdParty,
        AgentBlockedCategory::Other => BlockedCategory::Other,
    }
}

fn non_empty(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// `step_set_status`: the result is the AI app's, not confirmed (FD-21);
/// the bar does not advance (FD-12). `note` is the step note (Skip: the
/// reason). Fail and Blocked need an actual result; when the app gives
/// none, Testmate says so in fixed words instead of making one up.
pub(crate) fn step_set_status(ctx: &Ctx, conn: &Conn, i: t::StepSetStatusIn) -> Result<Value, Refusal> {
    let tool = "step_set_status";
    guarded(ctx, conn, tool, &i.run_id, Some(&i.step_id), || {
        let run_id = find_run(ctx, &i.run_id)?;
        let req = i.request_id.as_deref();
        if let Some(v) = replay(ctx, conn, req, |_, seq| Some(json!({ "rev": seq }))) {
            return Ok(v);
        }
        check_len(Field::Actual, i.actual.as_deref())?;
        check_len(Field::Reason, i.note.as_deref())?;
        control(ctx, conn, &run_id)?;
        let status = status_of(i.status);
        let note = non_empty(&i.note);
        let input = ResultInput {
            actual: match status {
                StepStatus::Fail | StepStatus::Blocked => non_empty(&i.actual).or_else(|| Some(NO_ACTUAL.into())),
                _ => non_empty(&i.actual),
            },
            blocked_category: (status == StepStatus::Blocked)
                .then(|| category_of(i.blocked_category.unwrap_or(AgentBlockedCategory::Other))),
            reason: (status == StepStatus::Skipped).then(|| note.clone().unwrap_or_else(|| NO_SKIP_REASON.into())),
        };
        let mut eng = engine(ctx);
        let step = recheck(ctx, conn, &eng, &run_id, i.expected_rev, Some(&i.step_id))?
            .ok_or(unknown("step"))?
            .to_string();
        let opts = MarkOptions::default(); // advance: false (FD-12)
        let rev = eng
            .acting(actor(conn, req), |e| {
                e.mark_with(&step, status, input, None, &opts)?;
                if let Some(n) = note.as_deref().filter(|_| status != StepStatus::Skipped) {
                    e.set_note(&step, n)?;
                }
                Ok(e.open_run().map_or(0, |r| r.rev))
            })
            .map_err(|e| engine_refusal(&e))?;
        emit_activity(ctx, &eng);
        Ok(json!({ "rev": rev }))
    })
}

/// `step_add`: after `afterStepId`, else at the end. The tester's cursor
/// stays on their step (FD-12).
pub(crate) fn step_add(ctx: &Ctx, conn: &Conn, i: t::StepAddIn) -> Result<Value, Refusal> {
    let tool = "step_add";
    guarded(ctx, conn, tool, &i.run_id, i.after_step_id.as_deref(), || {
        let run_id = find_run(ctx, &i.run_id)?;
        let req = i.request_id.as_deref();
        if let Some(v) = replay(ctx, conn, req, |eng, seq| match eng.event_at(seq)?.kind {
            EventKind::StepAdded { step, .. } => Some(json!({"stepId": step.step_id.to_string(), "rev": seq})),
            _ => None,
        }) {
            return Ok(v);
        }
        let text = i.text.trim().to_string();
        check_len(Field::StepText, Some(&text))?;
        if text.is_empty() {
            return Err(Refusal::bad("text must not be empty"));
        }
        control(ctx, conn, &run_id)?;
        let mut eng = engine(ctx);
        recheck(ctx, conn, &eng, &run_id, i.expected_rev, None)?;
        let after = match &i.after_step_id {
            Some(s) => {
                let id = Uuid::parse_str(s).map_err(|_| unknown("step"))?;
                eng.open_run().and_then(|r| r.step(id)).ok_or(unknown("step"))?;
                Some(id)
            }
            None => eng.open_run().and_then(|r| r.steps.last()).map(|s| s.step_id),
        };
        let after = after.map(|a| a.to_string());
        let (step_id, rev) = eng
            .acting(actor(conn, req), |e| {
                let v = e.add_step_after(&text, after.as_deref())?;
                // The new step sits right after `after` (or last).
                let at = after
                    .as_deref()
                    .and_then(|a| v.steps.iter().position(|s| s.id == a))
                    .map_or(v.steps.len().saturating_sub(1), |i| i + 1);
                let id = v.steps.get(at).map(|s| s.id.clone()).ok_or(AppError::NoRun)?;
                Ok((id, e.open_run().map_or(0, |r| r.rev)))
            })
            .map_err(|e| engine_refusal(&e))?;
        emit_activity(ctx, &eng);
        Ok(json!({"stepId": step_id, "rev": rev}))
    })
}

/// What a failed shutter tells the AI app (QA P7 F2): the tester must act
/// when the screen can't be read at all; anything else is worth a retry.
pub(crate) fn shutter_code(e: &crate::session::AppError) -> McpCode {
    use crate::capture::CaptureError;
    match e {
        crate::session::AppError::Capture(CaptureError::PermissionMissing | CaptureError::NoMonitor) => {
            McpCode::CaptureBlocked
        }
        _ => McpCode::Failed,
    }
}

/// `run_capture`: a screenshot into the named step (FD-12), with the bar
/// kept out the same way as a human capture (FD-17).
pub(crate) fn run_capture(ctx: &Ctx, conn: &Conn, i: t::RunCaptureIn) -> Result<Value, Refusal> {
    let tool = "run_capture";
    guarded(ctx, conn, tool, &i.run_id, Some(&i.step_id), || {
        let run_id = find_run(ctx, &i.run_id)?;
        let req = i.request_id.as_deref();
        if let Some(v) = replay(ctx, conn, req, |eng, seq| match eng.event_at(seq)?.kind {
            EventKind::EvidenceAdded { evidence } => {
                let (n, k) = eng.open_run()?.figure_of(evidence.id)?;
                Some(json!({"figId": evidence.id.to_string(), "label": format!("Fig {n}.{k}"), "rev": seq}))
            }
            _ => None,
        }) {
            return Ok(v);
        }
        control(ctx, conn, &run_id)?;
        let shot = match i.mode {
            Some(t::CaptureMode::Region) => Shot::FixedRegion,
            _ => Shot::Full,
        };
        // Gate 5, then take the shot without the engine lock.
        {
            let eng = engine(ctx);
            recheck(ctx, conn, &eng, &run_id, i.expected_rev, Some(&i.step_id))?;
            let run = eng.open_run().ok_or(code(McpCode::NoRun))?;
            let by_agent = run
                .evidence
                .iter()
                .filter(|e| e.by_agent.is_some() && e.kind == EvidenceKind::Screenshot)
                .count();
            if by_agent >= CAP_PER_RUN {
                return Err(code(McpCode::CapLimit));
            }
            if eng.run_free_bytes().is_some_and(|b| b < CAP_MIN_FREE) {
                return Err(code(McpCode::Disk));
            }
            if shot == Shot::FixedRegion && eng.settings().fixed_region.is_none() {
                return Err(code(McpCode::NoRegion));
            }
        }
        if ctx.gate.lock().unwrap_or_else(|p| p.into_inner()).prompt_open() {
            return Err(code(McpCode::Busy));
        }
        let now = (ctx.now)();
        {
            let mut flight = lock(&ctx.writes.in_flight);
            if *flight {
                return Err(code(McpCode::Busy));
            }
            let mut last = lock(&ctx.writes.last_capture);
            if let Some(at) = last.get(&conn.raw) {
                let gone = now.saturating_duration_since(*at);
                if gone < CAP_EVERY {
                    return Err(limit_ms(u64::try_from((CAP_EVERY - gone).as_millis()).unwrap_or(2000)));
                }
            }
            last.insert(conn.raw.clone(), now);
            if last.len() > 64 {
                last.retain(|_, t| now.saturating_duration_since(*t) < CAP_EVERY);
            }
            *flight = true;
        }
        let shutter = lock(&ctx.writes.shutter).clone();
        consent::capturing(ctx, true);
        let shot = shutter.map(|s| s(shot));
        consent::capturing(ctx, false);
        let out = (|| {
            let (images, mode) = match shot {
                Some(Ok(Some(x))) => x,
                Some(Err(e)) => return Err(code(shutter_code(&e))),
                // The saved region no longer fits a screen (QA P7 Q2-4: not
                // `no_region`, which says nothing is saved).
                Some(Ok(None)) => return Err(code(McpCode::RegionOffScreen)),
                // No shutter on this computer (a test app, no screens).
                None => return Err(code(McpCode::CaptureBlocked)),
            };
            // B5: pause, Remove or allow off while the shutter ran: no figure.
            let mut eng = engine(ctx);
            let step = recheck(ctx, conn, &eng, &run_id, i.expected_rev, Some(&i.step_id))?
                .ok_or(unknown("step"))?
                .to_string();
            let o = eng
                .acting(actor(conn, req), |e| e.capture_on_step(&step, images, mode))
                .map_err(|e| engine_refusal(&e))?;
            let rev = eng.open_run().map_or(0, |r| r.rev);
            emit_activity(ctx, &eng);
            Ok(json!({"figId": o.evidence_id.to_string(), "label": format!("Fig {}", o.fig), "rev": rev}))
        })();
        *lock(&ctx.writes.in_flight) = false;
        out
    })
}

#[cfg(test)]
mod tests;
