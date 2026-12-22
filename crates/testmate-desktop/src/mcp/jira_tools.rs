//! The Jira tools (spec-mcp.md L-E3 §3, P6; L-P2 B6, L-S 9b):
//! `jira_upload_prepare {runId}` and `bug_prepare {runId, stepId}`.
//!
//! Neither tool talks to Jira, and neither can upload or create anything.
//! Each one asks the main window to open Testmate's own screen, the same
//! one the tester opens by hand:
//!
//! - `jira_upload_prepare`: the privacy check before an upload ("Check
//!   before upload"), with the run's issue key when it has one;
//! - `bug_prepare`: Log bug for a failed or blocked step.
//!
//! The tester reads it, ticks "I checked for personal data" and presses
//! Upload or Create bug there, or closes it. The AI app only learns
//! `check_opened`: no Jira site, email, token, file list or bug key crosses
//! MCP, and this module never touches the Jira client or the keychain.
//!
//! `check_opened` is honest: the app sends `ag-jira-open` and waits (at
//! most [`ACK_WAIT`]) for the window to say it opened the screen
//! (`ag_jira_opened`). A window that can't (another Jira screen, a prompt
//! or a dialog is open) answers no → `busy`; no answer → `failed`.

use std::collections::HashMap;
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};
use testmate_core::mcp::tools::{self as t, CheckOpenedOut};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::model::StepStatus;
use testmate_core::sanitize::client_display;
use uuid::Uuid;

use super::dispatch::{Conn, Ctx, Refusal};
use crate::session::AppError;

/// The event that asks the main window to open a Jira screen:
/// `{openId, kind: "upload" | "bug", runId, issueKey?, stepId?, number?,
/// client: ClientName}`.
pub(crate) const OPEN_EVENT: &str = "ag-jira-open";

/// How long a call waits for the window to say it opened the screen.
#[cfg(not(test))]
pub(crate) const ACK_WAIT: Duration = Duration::from_secs(5);
#[cfg(test)]
pub(crate) const ACK_WAIT: Duration = Duration::from_millis(300);

/// Opens waiting for the window's answer, by `openId`: the context they
/// belong to (`Ctx::id`; one app has one) and the answer's channel.
type Opens = HashMap<String, (u64, SyncSender<bool>)>;

/// An entry in `opens()`, taken out however the call ends: an answer, a
/// timeout, or a panic in the emitter. Before this, a panic left the entry
/// behind and every later call of that context said `busy`; with the
/// context's address as its key, a later context at the same address (a
/// new test thread on a reused stack) was `busy` too: the P5 flake.
struct Waiting(String);

impl Drop for Waiting {
    fn drop(&mut self) {
        opens().remove(&self.0);
    }
}

fn opens() -> MutexGuard<'static, Opens> {
    static OPENS: OnceLock<Mutex<Opens>> = OnceLock::new();
    OPENS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn refuse(code: McpCode) -> Refusal {
    Refusal::Code(ToolError::new(code, &Params::default()))
}

fn unknown(kind: &'static str) -> Refusal {
    Refusal::Code(ToolError::new(
        McpCode::UnknownId,
        &Params {
            kind: Some(kind),
            ..Params::default()
        },
    ))
}

fn engine(ctx: &Ctx) -> MutexGuard<'_, crate::session::Engine> {
    ctx.engine.lock().unwrap_or_else(|p| p.into_inner())
}

/// The run, written the way the app writes run IDs; refusals for an ID
/// that isn't a run, and `busy` while an export or upload of it runs.
fn load(ctx: &Ctx, run_id: &str) -> Result<testmate_core::run::Run, Refusal> {
    let id = Uuid::parse_str(run_id).map_err(|_| unknown("run"))?.to_string();
    let eng = engine(ctx);
    let run = match eng.load_run(&id) {
        Ok(r) => r,
        Err(AppError::UnknownRun) => return Err(unknown("run")),
        Err(_) => return Err(refuse(McpCode::Failed)),
    };
    if eng.is_busy(&id) {
        return Err(refuse(McpCode::Busy));
    }
    Ok(run)
}

/// `jira_upload_prepare {runId}`: open the privacy check for the run.
pub(crate) fn upload_prepare(ctx: &Ctx, conn: &Conn, i: &t::RunIdIn) -> Result<Value, Refusal> {
    let run = load(ctx, &i.run_id)?;
    let key = crate::jira::flow::resolve_key(&run, None).ok();
    open(
        ctx,
        conn,
        json!({
            "kind": "upload",
            "runId": run.header.id.to_string(),
            "issueKey": key,
        }),
    )
}

/// `bug_prepare {runId, stepId}`: open Log bug for a failed or blocked step.
/// Any other step is "No failed step with that ID" (Log bug is only for
/// those, K4).
pub(crate) fn bug_prepare(ctx: &Ctx, conn: &Conn, i: &t::BugPrepareIn) -> Result<Value, Refusal> {
    let run = load(ctx, &i.run_id)?;
    let step = Uuid::parse_str(&i.step_id).map_err(|_| unknown("step"))?;
    let n = run
        .steps
        .iter()
        .position(|s| s.step_id == step)
        .ok_or_else(|| unknown("step"))?;
    if !matches!(run.steps[n].status(), StepStatus::Fail | StepStatus::Blocked) {
        return Err(unknown("failed step"));
    }
    open(
        ctx,
        conn,
        json!({
            "kind": "bug",
            "runId": run.header.id.to_string(),
            "stepId": step.to_string(),
            "number": n + 1,
        }),
    )
}

/// Ask the window to open the screen and wait for its answer.
fn open(ctx: &Ctx, conn: &Conn, mut payload: Value) -> Result<Value, Refusal> {
    let open_id = super::random_hex(8).ok_or_else(|| refuse(McpCode::Failed))?;
    let (tx, rx) = sync_channel(1);
    let waiting = {
        let mut o = opens();
        // One open at a time: the window shows one Jira screen.
        if o.values().any(|(c, _)| *c == ctx.id) {
            return Err(refuse(McpCode::Busy));
        }
        o.insert(open_id.clone(), (ctx.id, tx));
        Waiting(open_id.clone())
    };
    let others: Vec<String> = ctx.store().names().into_iter().map(str::to_string).collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    payload["openId"] = json!(open_id);
    payload["client"] = serde_json::to_value(client_display(&conn.raw, &others)).unwrap_or(Value::Null);
    super::consent::send(ctx, OPEN_EVENT, payload);
    let answer = rx.recv_timeout(ACK_WAIT);
    drop(waiting);
    match answer {
        Ok(true) => Ok(serde_json::to_value(CheckOpenedOut {
            code: McpCode::CheckOpened,
            text: McpCode::CheckOpened.agent_text(&Params::default()),
        })
        .unwrap_or(Value::Null)),
        Ok(false) => Err(refuse(McpCode::Busy)),
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
            eprintln!("mcp: {} jira_open_timeout", conn.short());
            Err(refuse(McpCode::Failed))
        }
    }
}

/// The window's answer to `ag-jira-open`. `false` when no call waits for
/// that `openId` (it timed out, or the ID is made up).
pub(crate) fn answer(open_id: &str, opened: bool) -> bool {
    match opens().get(open_id) {
        Some((_, tx)) => tx.try_send(opened).is_ok(),
        None => false,
    }
}

/// `ag_jira_opened {openId, opened}`: the main window opened (or could not
/// open) the screen an AI app asked for.
#[tauri::command]
pub(crate) fn ag_jira_opened(open_id: String, opened: bool) -> bool {
    answer(&open_id, opened)
}

#[cfg(test)]
mod tests;
