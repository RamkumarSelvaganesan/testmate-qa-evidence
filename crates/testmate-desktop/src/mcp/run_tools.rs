//! The P5 tools (spec-mcp.md L-E3 §3): `run_start`, `run_finish`,
//! `run_export` and `case_create_from_text`. They run after every
//! dispatcher gate, under `Engine::acting` with the connection's actor
//! (never from tool input, B4).
//!
//! - `run_start` takes a `fileId` and a `caseId` from `cases_list`, never a
//!   path (B3). The tester answers the start prompt in the main window
//!   (FD-6); the call waits without the engine lock. When allowed, the app
//!   that asked controls the run (FD-3) and the window goes to the bar.
//! - `run_finish` and `run_export` refuse while results from AI apps are not
//!   confirmed (`unconfirmed`) or steps are Not run (`notrun`): the tester
//!   decides in Testmate (FD-24). An AI app can never "Export anyway"; that
//!   is the tester's `export_run {confirmAgents}` in the UI only.
//! - `case_create_from_text` writes one case to `<data>/Agent cases.md`
//!   through the real text importer, and returns IDs only.
//!
//! A repeated `requestId` writes nothing: `run_finish` and `run_export`
//! replay from the run's log (survives a restart); `run_start` and
//! `case_create_from_text` from an in-memory list of the last 100 (L-E3 §8
//! item 18), and `run_start` also from its start event.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testmate_core::eventlog::EventKind;
use testmate_core::limits::Field;
use testmate_core::mcp::tools::{self as t, Overall};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::model::{OverallResult, StepStatus, TestCase};
use testmate_core::sanitize::{client_display, untrusted_box};
use uuid::Uuid;

use super::consent::{self, Kind, Outcome};
use super::dispatch::{Conn, Ctx, Refusal};
use super::store::AppChoice;
use super::write_tools::{
    actor, after_cancel, check_len, code, control, emit_activity, engine, engine_refusal, find_run, guarded, recheck,
    unknown,
};
use crate::session::{AppError, CapturedUnmarked, Engine, ExportOptions, ExportResult};

/// `requestId`s of `run_start` and `case_create_from_text` kept in memory.
pub(crate) const RECENT_MAX: usize = 100;

/// After [Don't allow] on a start prompt, the same app is not asked again
/// for this long (FD-7: only Don't allow is remembered).
pub(crate) const START_DENIED_QUIET: Duration = Duration::from_secs(60);

/// The UI event that moves the window to the run an AI app started or
/// finished: `{runId, op: "started" | "finished"}`.
pub(crate) const RUN_EVENT: &str = "ag-run";

/// (raw name, tool, requestId): the key of a remembered result.
type RequestKey = (String, &'static str, String);

/// State of the P5 tools shared by the calls.
#[derive(Default)]
pub(crate) struct RunTools {
    /// (raw name, tool, requestId) → the result that request got.
    recent: Mutex<VecDeque<(RequestKey, Value)>>,
    /// (raw name, when) after [Don't allow] on its start prompt.
    start_denied: Mutex<Vec<(String, Instant)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl RunTools {
    fn recall(&self, raw: &str, tool: &'static str, req: Option<&str>) -> Option<Value> {
        let req = req?;
        lock(&self.recent)
            .iter()
            .find(|((n, t, r), _)| n == raw && *t == tool && r == req)
            .map(|(_, v)| v.clone())
    }

    fn remember(&self, raw: &str, tool: &'static str, req: Option<&str>, v: &Value) {
        let Some(req) = req else { return };
        let mut q = lock(&self.recent);
        q.push_back(((raw.to_string(), tool, req.to_string()), v.clone()));
        while q.len() > RECENT_MAX {
            q.pop_front();
        }
    }
}

fn counted(c: McpCode, n: usize) -> Refusal {
    Refusal::Code(ToolError::new(
        c,
        &Params {
            n: Some(n),
            ..Params::default()
        },
    ))
}

fn overall_of(o: OverallResult) -> Overall {
    match o {
        OverallResult::Passed => Overall::Passed,
        OverallResult::Failed => Overall::Failed,
        OverallResult::Blocked => Overall::Blocked,
        OverallResult::Incomplete => Overall::Incomplete,
    }
}

/// Allow, pause, generation and the app's consent, checked again after a
/// wait (FD-18, FD-19).
fn still_allowed(ctx: &Ctx, conn: &Conn) -> Result<(), Refusal> {
    let store = ctx.store();
    if ctx.gen.load(Ordering::SeqCst) != conn.gen || !store.data.allow || store.corrupt {
        return Err(code(McpCode::NotConnected));
    }
    if store.data.paused {
        return Err(code(McpCode::Paused));
    }
    if store.app(&conn.raw).map(|a| a.state) != Some(AppChoice::Allowed) {
        drop(store);
        return Err(super::write_tools::denied(ctx, conn));
    }
    Ok(())
}

/// FD-24: what the tester still decides in Testmate, as the agent's code.
fn tester_decides(run: &testmate_core::Run) -> Result<(), Refusal> {
    let unconfirmed = run.unconfirmed_agent_results();
    if unconfirmed > 0 {
        return Err(counted(McpCode::Unconfirmed, unconfirmed));
    }
    let not_run = run.count(StepStatus::NotRun);
    if not_run > 0 {
        return Err(counted(McpCode::Notrun, not_run));
    }
    Ok(())
}

/// Log a run-level action the app did (FD-23), on the run open now.
fn log_done(ctx: &Ctx, conn: &Conn, eng: &mut Engine, tool: &str) {
    if eng
        .acting(actor(conn, None), |e| e.log_activity(tool, None, None))
        .is_ok()
    {
        emit_activity(ctx, eng);
    }
}

// ------------------------------------------------------------ run_start

/// `run_start {fileId, caseId?}`: ask the tester, then start the run as
/// the app; it controls the run until it ends.
pub(crate) fn run_start(ctx: &Ctx, conn: &Conn, i: t::RunStartIn) -> Result<Value, Refusal> {
    const TOOL: &str = "run_start";
    let req = i.request_id.as_deref();
    if let Some(v) = ctx.runs.recall(&conn.raw, TOOL, req) {
        return Ok(v);
    }
    // After a restart the start event still names the request.
    if let Some(req) = req {
        let eng = engine(ctx);
        if let Some(run) = eng.open_run().filter(|r| {
            r.agent_requests.get(req) == Some(&0)
                && eng
                    .event_at(0)
                    .is_some_and(|e| e.actor.client() == Some(conn.raw.as_str()))
        }) {
            return Ok(json!({"runId": run.header.id.to_string(), "rev": run.rev}));
        }
    }
    let recording = |eng: &Engine| eng.open_run().is_some_and(testmate_core::Run::is_active);
    if recording(&engine(ctx)) {
        let r = code(McpCode::RunOpen);
        super::write_tools::log_refusal(ctx, conn, TOOL, None, None, &r);
        return Err(r);
    }
    // B3: IDs only; the file is one the tester opened.
    let (file, case) = {
        let eng = engine(ctx);
        let f = eng.opened_files().get(&i.file_id).ok_or(unknown("file"))?;
        let case = match &i.case_id {
            None => None,
            Some(c) => {
                let id = Uuid::parse_str(c).map_err(|_| unknown("case"))?;
                let k = f.case_ids.iter().position(|x| *x == id).ok_or(unknown("case"))?;
                Some(f.report.cases.get(k).cloned().ok_or(unknown("case"))?)
            }
        };
        (f.name.clone(), case)
    };
    {
        let now = (ctx.now)();
        let mut denied = lock(&ctx.runs.start_denied);
        denied.retain(|(_, at)| now.saturating_duration_since(*at) < START_DENIED_QUIET);
        if denied.iter().any(|(n, _)| *n == conn.raw) {
            return Err(code(McpCode::NoControl));
        }
    }
    let untrusted = case
        .as_ref()
        .map(|c: &TestCase| untrusted_box(&format!("Test case: {} {}\nFile: {file}", c.case_id, c.title), 3, 240));
    let steps = case.as_ref().map(|c| u32::try_from(c.steps.len()).unwrap_or(u32::MAX));
    match consent::ask(ctx, conn, Kind::Start, None, untrusted, steps) {
        Outcome::Allowed => {}
        Outcome::Denied => {
            lock(&ctx.runs.start_denied).push((conn.raw.clone(), (ctx.now)()));
            return Err(code(McpCode::NoControl));
        }
        Outcome::NoAnswer => return Err(code(McpCode::Noanswer)),
        o => return Err(after_cancel(ctx, conn, o)),
    }
    let mut eng = engine(ctx);
    still_allowed(ctx, conn)?;
    if recording(&eng) {
        return Err(code(McpCode::RunOpen));
    }
    let view = eng
        .acting(actor(conn, req), |e| e.start_for_agent(&file, case))
        .map_err(|e| engine_refusal(&e))?;
    let run_id = view.run_id.to_string();
    ctx.gate
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .set_controller(&run_id, &conn.raw);
    log_done(ctx, conn, &mut eng, TOOL);
    let rev = eng.open_run().map_or(0, |r| r.rev);
    drop(eng);
    consent::send(ctx, RUN_EVENT, json!({"runId": run_id, "op": "started"}));
    ctx.changed();
    let v = json!({"runId": run_id, "rev": rev});
    ctx.runs.remember(&conn.raw, TOOL, req, &v);
    Ok(v)
}

// ------------------------------------------------------------ run_finish

/// `run_finish {runId, expectedRev}`: only when every result from an AI app
/// is confirmed and no step is Not run (FD-24).
pub(crate) fn run_finish(ctx: &Ctx, conn: &Conn, i: t::RunFinishIn) -> Result<Value, Refusal> {
    const TOOL: &str = "run_finish";
    let req = i.request_id.as_deref();
    // A repeat after the run ended answers from the log.
    if let (Some(req), Ok(id)) = (req, Uuid::parse_str(&i.run_id)) {
        let eng = engine(ctx);
        if let Some(run) = eng.open_run().filter(|r| r.header.id == id && !r.is_active()) {
            if let Some(seq) = run.agent_requests.get(req) {
                if eng
                    .event_at(*seq)
                    .is_some_and(|e| e.actor.client() == Some(conn.raw.as_str()))
                {
                    return Ok(json!({"rev": seq, "overall": overall_of(run.overall())}));
                }
            }
        }
    }
    guarded(ctx, conn, TOOL, &i.run_id, None, || {
        let run_id = find_run(ctx, &i.run_id)?;
        control(ctx, conn, &run_id)?;
        let mut eng = engine(ctx);
        recheck(ctx, conn, &eng, &run_id, i.expected_rev, None)?;
        let run = eng.open_run().ok_or(code(McpCode::NoRun))?;
        // FD-15: the tester's open panel or saved draft wins.
        let editing = {
            let g = ctx.gate.lock().unwrap_or_else(|p| p.into_inner());
            run.steps.iter().any(|s| {
                g.editing_step(&s.step_id.to_string()) || s.draft.as_ref().is_some_and(|d| !d.text.trim().is_empty())
            })
        };
        if editing {
            return Err(code(McpCode::Editing));
        }
        tester_decides(run)?;
        let v = eng
            .acting(actor(conn, req), |e| e.finish_with(CapturedUnmarked::Leave))
            .map_err(|e| engine_refusal(&e))?;
        let run = eng.open_run().ok_or(code(McpCode::NoRun))?;
        if run.is_active() {
            // `finish` stopped instead of finishing: nothing for the agent.
            return Err(code(McpCode::Failed));
        }
        let out = json!({"rev": run.rev, "overall": overall_of(run.overall())});
        log_done(ctx, conn, &mut eng, TOOL);
        drop(eng);
        consent::send(ctx, RUN_EVENT, json!({"runId": v.run_id.to_string(), "op": "finished"}));
        Ok(out)
    })
}

// ------------------------------------------------------------ run_export

/// The report file names an export wrote (names only, never the folder: B3).
fn report_names(folder: &str, stem: &str, version: u32) -> Vec<String> {
    let dir = std::path::Path::new(folder);
    ["docx", "pdf"]
        .iter()
        .map(|ext| testmate_core::naming::versioned(stem, version, ext))
        .filter(|n| dir.join(n).is_file())
        .collect()
}

/// `run_export {runId}`: a finished run this app controls, once every AI
/// result is confirmed and no step is Not run. Takes the busy guard.
pub(crate) fn run_export(ctx: &Ctx, conn: &Conn, i: t::RunExportIn) -> Result<Value, Refusal> {
    const TOOL: &str = "run_export";
    let req = i.request_id.as_deref();
    let id = Uuid::parse_str(&i.run_id).map_err(|_| unknown("run"))?.to_string();
    {
        let eng = engine(ctx);
        let run = eng.load_run(&id).map_err(|_| unknown("run"))?;
        if run.is_active() {
            // Finish first (`run_finish`): the tester's open run.
            return Err(code(McpCode::RunOpen));
        }
        if let Some(seq) = req.and_then(|r| run.agent_requests.get(r).copied()) {
            drop(eng);
            let mut eng = engine(ctx);
            let ev = eng.with_run(&id, |e| Ok(e.event_at(seq))).ok().flatten();
            if let Some(ev) = ev.filter(|e| e.actor.client() == Some(conn.raw.as_str())) {
                if let EventKind::ExportDone {
                    version,
                    folder: Some(folder),
                    stem: Some(stem),
                    ..
                } = ev.kind
                {
                    return Ok(json!({ "reportNames": report_names(&folder, &stem, version) }));
                }
            }
        }
    }
    // The run the tester has open may be asked for (the control prompt
    // names it); any other run only by the app that controls it.
    let controls = ctx.gate.lock().unwrap_or_else(|p| p.into_inner()).controller(&id) == Some(conn.raw.as_str());
    if !controls {
        let open = engine(ctx).open_run().is_some_and(|r| r.header.id.to_string() == id);
        if !open {
            return Err(code(McpCode::NoControl));
        }
        control(ctx, conn, &id)?;
    }
    let mut eng = engine(ctx);
    still_allowed(ctx, conn)?;
    if ctx.gate.lock().unwrap_or_else(|p| p.into_inner()).controller(&id) != Some(conn.raw.as_str()) {
        return Err(code(McpCode::OtherAgent));
    }
    let run = eng.load_run(&id).map_err(|_| unknown("run"))?;
    if run.is_active() {
        return Err(code(McpCode::RunOpen));
    }
    tester_decides(&run)?;
    let _guard = eng.busy_guard(&id).map_err(|_| code(McpCode::Busy))?;
    let out = eng
        .acting(actor(conn, req), |e| {
            e.with_run(&id, |e| {
                let r = e.export_with(true, &ExportOptions::default())?;
                if let ExportResult::Done(v) = &r {
                    e.log_activity(TOOL, None, None)?;
                    Ok(Some((v.docx.clone(), v.pdf.clone())))
                } else {
                    Ok(None)
                }
            })
        })
        .map_err(|e| engine_refusal(&e))?;
    let Some((docx, pdf)) = out else {
        return Err(code(McpCode::Failed));
    };
    emit_activity(ctx, &eng);
    let names: Vec<String> = [docx, pdf].into_iter().filter(|n| !n.is_empty()).collect();
    Ok(json!({ "reportNames": names }))
}

// ------------------------------------------------------------ cases

/// `case_create_from_text {title, text}`: one case in "Agent cases.md",
/// marked as written by the app; IDs only in the result.
pub(crate) fn case_create_from_text(ctx: &Ctx, conn: &Conn, i: t::CaseCreateFromTextIn) -> Result<Value, Refusal> {
    const TOOL: &str = "case_create_from_text";
    let req = i.request_id.as_deref();
    if let Some(v) = ctx.runs.recall(&conn.raw, TOOL, req) {
        return Ok(v);
    }
    check_len(Field::Title, Some(i.title.trim()))?;
    if i.text.chars().count() > testmate_core::limits::MCP_CASE_TEXT_MAX_CHARS {
        return Err(Refusal::bad(format!(
            "text is longer than {} characters",
            testmate_core::limits::MCP_CASE_TEXT_MAX_CHARS
        )));
    }
    // Check the text first: a refusal writes nothing.
    let section_len = match testmate_core::import::agent_case_section("AG-0", &i.title, &i.text, "") {
        Ok((section, _)) => section.len(),
        Err(testmate_core::import::AgentCaseError::TooLong(t)) => {
            return Err(super::write_tools::too_long(t.field, t.n));
        }
        Err(testmate_core::import::AgentCaseError::EmptyTitle) => {
            return Err(Refusal::bad("title must not be empty"));
        }
        Err(testmate_core::import::AgentCaseError::NoSteps) => {
            return Err(Refusal::bad("text has no steps; write one step per line"));
        }
    };
    let names: Vec<String> = ctx.store().names().into_iter().map(str::to_string).collect();
    let others: Vec<&str> = names.iter().map(String::as_str).collect();
    let by = format!("Written by AI app {}.", client_display(&conn.raw, &others).quoted());
    let mut eng = engine(ctx);
    still_allowed(ctx, conn)?;
    // The "Written by" line and a longer case number come on top.
    match eng.agent_cases_room(section_len + by.len() + 32) {
        Ok(()) => {}
        Err(crate::session::AgentCasesRoom::Full) => return Err(code(McpCode::CasesFull)),
        Err(crate::session::AgentCasesRoom::Disk) => return Err(code(McpCode::Disk)),
    }
    let (file_id, case_id, steps) = eng.add_agent_case(&i.title, &i.text, &by).map_err(|e| match e {
        AppError::Run(testmate_core::run::RunError::TooLong(t)) => super::write_tools::too_long(t.field, t.n),
        other => engine_refusal(&other),
    })?;
    drop(eng);
    let v = json!({
        "fileId": file_id.to_string(),
        "caseId": case_id.to_string(),
        "steps": u32::try_from(steps).unwrap_or(u32::MAX),
    });
    ctx.runs.remember(&conn.raw, TOOL, req, &v);
    Ok(v)
}

#[cfg(test)]
mod tests;
