//! `agent_dispatch` (spec-mcp.md L-E3 §1): every rule for a tool call from
//! an AI app, checked in this order:
//!
//! 1. generation: the connection was accepted under the current allow-on;
//! 2. allow: "Let AI apps use Testmate" is on;
//! 3. pause (FD-18);
//! 4. app consent: the app's name is on the list as allowed (FD-5);
//! 5. limits (S1, FD-3);
//! 6. input: the arguments parse into the tool's type, which denies
//!    unknown fields (B4: no `actor`, `confirm`, …);
//! 7. run gates (P4);
//!
//! then the tool runs, and its result is sanitised (untrusted text is
//! `{"untrusted": …}` through `sanitize`), scrubbed of the home folder
//! and capped before it leaves the app.
//!
//! P2 builds the read slice: `testmate_status` and `runs_list`. The other
//! tools pass the same gates and input check, then answer `failed` until
//! their phase (P3–P6) lands.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use testmate_core::limits::{mcp_request_id_ok, MCP_PAGE_DEFAULT, MCP_PAGE_MAX, MCP_PROJECT_BUDGET_BYTES};
use testmate_core::mcp::tools::{self as t, ActiveRun, Overall, RunState, RunSummary, RunsListOut, StatusOut};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::sanitize::{client_display, untrusted_for_agent};

use super::limits::Limits;
use super::store::{AppChoice, Store};
use crate::session::Engine;

/// A connected child, as its handshake named it.
#[derive(Debug, Clone)]
pub(crate) struct Conn {
    /// The raw `clientInfo.name` (≤ 256 B), "" when none was sent.
    pub raw: String,
    pub child_id: String,
    /// The allow-on generation the connection was accepted under.
    pub gen: u64,
}

impl Conn {
    /// `childId[0..8]`, the only part of it logs carry.
    pub(crate) fn short(&self) -> &str {
        self.child_id.get(..8).unwrap_or("")
    }
}

/// Why a call was not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A Testmate refusal: `isError` with `{code, text}`.
    Code(ToolError),
    /// The arguments don't fit the tool: a `bad_input` tool error naming
    /// the field and the rule (QA P7 F1, MCP 2025-11-25). Testmate text
    /// only, never the app's.
    BadInput(String),
}

impl Refusal {
    fn code(code: McpCode) -> Refusal {
        Refusal::Code(ToolError::new(code, &Params::default()))
    }

    pub(crate) fn bad(detail: impl Into<String>) -> Refusal {
        Refusal::BadInput(detail.into())
    }

    /// For the wire.
    pub(crate) fn into_error(self) -> ToolError {
        match self {
            Refusal::Code(e) => e,
            Refusal::BadInput(detail) => bad_input_error(detail),
        }
    }
}

/// When apps last called, for "Connected now" (FD-4).
#[derive(Debug, Default)]
pub(crate) struct Live {
    /// Raw name → (monotonic, epoch ms) of its last call.
    pub last_call: HashMap<String, (Instant, i64)>,
    /// The last call from any app: raw name and epoch ms.
    pub last: Option<(String, i64)>,
    /// The name each `childId` gave first (a changed name is `failed`).
    pins: HashMap<String, String>,
}

/// "Connected" = an allowed name made a call in the last 60 s (FD-4).
pub(crate) const CONNECTED_WINDOW: std::time::Duration = std::time::Duration::from_secs(60);

type Hook = Box<dyn Fn() + Send + Sync>;

/// What the dispatcher works with, shared with the server and the IPC
/// commands.
pub(crate) struct Ctx {
    /// Unique per context for the life of the process. Never the address:
    /// a context's memory is reused after it is gone (a test thread's
    /// stack, a dropped `Arc`), and an address is no identity then.
    pub id: u64,
    pub engine: Arc<Mutex<Engine>>,
    pub store: Mutex<Store>,
    pub limits: Mutex<Limits>,
    pub live: Mutex<Live>,
    /// Bumped at every allow on and off: connections of an older
    /// generation get `not_connected`.
    pub gen: AtomicU64,
    /// The home folder, scrubbed from every result.
    pub home: Option<String>,
    /// Monotonic now (tests inject it).
    pub now: Box<dyn Fn() -> Instant + Send + Sync>,
    /// Epoch ms now.
    pub now_ms: Box<dyn Fn() -> i64 + Send + Sync>,
    /// Called when the AI apps state changes (the app emits `ag-state`).
    pub on_change: Mutex<Option<Hook>>,
    /// Calls that reached the dispatcher (tests and diagnostics).
    pub dispatched: AtomicU64,
    /// The connected names `ag-state` last went out with.
    emitted: Mutex<Vec<String>>,
    /// Open UI panels and the bar prompt's hold (`ui_editing`, PO 8).
    pub gate: Mutex<super::consent::Gate>,
    /// The read tools' state: the browser hub (P3, `read_tools`).
    pub reads: super::read_tools::Reads,
    /// The write tools' state: the shutter and capture pacing (P4).
    pub writes: super::write_tools::Writes,
    /// The P5 tools' state: recent `requestId`s, start denials.
    pub runs: super::run_tools::RunTools,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Ctx {
    pub(crate) fn new(engine: Arc<Mutex<Engine>>, store: Store) -> Ctx {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Ctx {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            engine,
            store: Mutex::new(store),
            limits: Mutex::new(Limits::default()),
            live: Mutex::new(Live::default()),
            gen: AtomicU64::new(0),
            home: home_dir(),
            now: Box::new(Instant::now),
            now_ms: Box::new(testmate_nm_host::now_ms),
            on_change: Mutex::new(None),
            dispatched: AtomicU64::new(0),
            emitted: Mutex::new(Vec::new()),
            gate: Mutex::new(super::consent::Gate::default()),
            reads: super::read_tools::Reads::default(),
            writes: super::write_tools::Writes::default(),
            runs: super::run_tools::RunTools::default(),
        }
    }

    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    pub(crate) fn live(&self) -> MutexGuard<'_, Live> {
        lock(&self.live)
    }

    pub(crate) fn set_on_change(&self, f: Hook) {
        *lock(&self.on_change) = Some(f);
    }

    pub(crate) fn changed(&self) {
        if let Some(f) = lock(&self.on_change).as_ref() {
            f();
        }
    }

    /// Whether the connected set differs from the one `ag-state` last
    /// carried; records the new one. An app becomes connected on its call
    /// and stops 60 s after its last call (PO 5: `ag-state` both times).
    pub(crate) fn connected_changed(&self) -> bool {
        let now = self.connected();
        let mut last = lock(&self.emitted);
        if *last == now {
            return false;
        }
        *last = now;
        true
    }

    /// Raw names of allowed apps that called in the last 60 s.
    pub(crate) fn connected(&self) -> Vec<String> {
        let now = (self.now)();
        let store = self.store();
        let mut out: Vec<String> = self
            .live()
            .last_call
            .iter()
            .filter(|(n, (at, _))| {
                now.saturating_duration_since(*at) < CONNECTED_WINDOW
                    && store.app(n).is_some_and(|a| a.state == AppChoice::Allowed)
            })
            .map(|(n, _)| n.clone())
            .collect();
        out.sort();
        out
    }
}

fn home_dir() -> Option<String> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .filter(|h| h.len() > 1)
}

// ---------------------------------------------------------------- input

/// A tool call's arguments, parsed into the tool's input type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Input {
    Status,
    RunsList(t::RunsListIn),
    CasesList(t::CasesListIn),
    RunGet(t::RunGetIn),
    RunVerify(t::RunIdIn),
    ApiCallsList(t::ApiCallsListIn),
    RunCapture(t::RunCaptureIn),
    StepSetStatus(t::StepSetStatusIn),
    StepAdd(t::StepAddIn),
    RunStart(t::RunStartIn),
    RunFinish(t::RunFinishIn),
    RunExport(t::RunExportIn),
    CaseCreateFromText(t::CaseCreateFromTextIn),
    JiraUploadPrepare(t::RunIdIn),
    BugPrepare(t::BugPrepareIn),
}

/// A cursor that is not one Testmate gave out.
pub(crate) const BAD_CURSOR: &str =
    "cursor is not one Testmate gave; use nextCursor from the last page, or leave it out";

/// The `bad_input` tool error for `detail`.
pub(crate) fn bad_input_error(detail: String) -> ToolError {
    ToolError::new(
        McpCode::BadInput,
        &Params {
            detail: Some(detail),
            ..Params::default()
        },
    )
}

/// What is wrong with `args` for `tool` (QA P7 F1): the schema's answer,
/// else the rule `parse_input` adds on top of it.
pub(crate) fn bad_input_detail(tool: &str, args: &Value) -> String {
    let empty = json!({});
    let args = if args.is_null() { &empty } else { args };
    if let Some(p) = testmate_core::mcp::input_problem(tool, args) {
        return p;
    }
    if args.get("cursor").is_some() {
        return BAD_CURSOR.to_string();
    }
    "the input does not fit this tool".to_string()
}

fn parse<T: DeserializeOwned>(args: Value) -> Option<T> {
    serde_json::from_value(args).ok()
}

fn limit_ok(l: Option<u32>) -> bool {
    l.is_none_or(|l| (1..=MCP_PAGE_MAX).contains(&l))
}

fn cursor_ok(c: &Option<String>) -> bool {
    c.as_deref().is_none_or(|c| super::cursor_decode(c).is_some())
}

/// Parse `args` for `tool`. `None` = unknown tool or arguments that don't
/// fit: JSON-RPC −32602. Shared by the child (first check) and the app
/// (again, L-E3 §2). A missing `arguments` is `{}`.
pub(crate) fn parse_input(tool: &str, args: Value) -> Option<Input> {
    let args = if args.is_null() { json!({}) } else { args };
    let input = match tool {
        "testmate_status" => parse::<t::StatusIn>(args).map(|_| Input::Status),
        "runs_list" => parse::<t::RunsListIn>(args)
            .filter(|i| limit_ok(i.limit) && cursor_ok(&i.cursor))
            .map(Input::RunsList),
        "cases_list" => parse::<t::CasesListIn>(args)
            .filter(|i| cursor_ok(&i.cursor))
            .map(Input::CasesList),
        "run_get" => parse(args).map(Input::RunGet),
        "run_verify" => parse(args).map(Input::RunVerify),
        "api_calls_list" => parse::<t::ApiCallsListIn>(args)
            .filter(|i| limit_ok(i.limit) && cursor_ok(&i.cursor))
            .map(Input::ApiCallsList),
        "run_capture" => parse(args).map(Input::RunCapture),
        "step_set_status" => parse(args).map(Input::StepSetStatus),
        "step_add" => parse(args).map(Input::StepAdd),
        "run_start" => parse(args).map(Input::RunStart),
        "run_finish" => parse(args).map(Input::RunFinish),
        "run_export" => parse(args).map(Input::RunExport),
        "case_create_from_text" => parse(args).map(Input::CaseCreateFromText),
        "jira_upload_prepare" => parse(args).map(Input::JiraUploadPrepare),
        "bug_prepare" => parse(args).map(Input::BugPrepare),
        _ => None,
    }?;
    input.request_id().is_none_or(mcp_request_id_ok).then_some(input)
}

impl Input {
    /// `args.requestId`, the one the dispatcher uses (C0 QA note).
    pub(crate) fn request_id(&self) -> Option<&str> {
        match self {
            Input::RunCapture(i) => i.request_id.as_deref(),
            Input::StepSetStatus(i) => i.request_id.as_deref(),
            Input::StepAdd(i) => i.request_id.as_deref(),
            Input::RunStart(i) => i.request_id.as_deref(),
            Input::RunFinish(i) => i.request_id.as_deref(),
            Input::RunExport(i) => i.request_id.as_deref(),
            Input::CaseCreateFromText(i) => i.request_id.as_deref(),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- dispatch

/// `testmate_status` when the app can't be reached or allow is off.
pub(crate) fn status_not_connected() -> Value {
    to_value(&StatusOut {
        connected: false,
        hint: Some(McpCode::NotConnected.agent_text(&Params::default())),
        ..StatusOut::default()
    })
}

/// Run one tool call from `conn`. `call_request_id` is `mcp.call.requestId`:
/// when present it must equal `args.requestId`.
pub(crate) fn agent_dispatch(
    ctx: &Ctx,
    conn: &Conn,
    tool: &str,
    args: Value,
    call_request_id: Option<&str>,
) -> Result<Value, Refusal> {
    let status = tool == "testmate_status";
    let (allow, paused, choice, others) = {
        let store = ctx.store();
        (
            store.data.allow && !store.corrupt,
            store.data.paused,
            store.app(&conn.raw).map(|a| a.state),
            store.names().into_iter().map(str::to_string).collect::<Vec<_>>(),
        )
    };
    // 1. generation, 2. allow.
    if ctx.gen.load(Ordering::SeqCst) != conn.gen || !allow {
        return if status {
            Ok(status_not_connected())
        } else {
            Err(Refusal::code(McpCode::NotConnected))
        };
    }
    // One childId keeps the name it first gave (2026-07-28 sends it per call).
    {
        let mut live = ctx.live();
        if live.pins.len() > 4096 {
            live.pins.clear();
        }
        let pinned = live
            .pins
            .entry(conn.child_id.clone())
            .or_insert_with(|| conn.raw.clone());
        if *pinned != conn.raw {
            return Err(Refusal::code(McpCode::Failed));
        }
    }
    // 3. pause: status says only that (FD-18).
    if paused {
        return if status {
            Ok(to_value(&StatusOut {
                connected: true,
                paused: Some(true),
                ..StatusOut::default()
            }))
        } else {
            Err(Refusal::code(McpCode::Paused))
        };
    }
    // 4. app consent.
    match choice {
        Some(AppChoice::Allowed) => {}
        Some(AppChoice::Denied) => {
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            return if status {
                Ok(to_value(&StatusOut {
                    connected: true,
                    allowed: Some(false),
                    ..StatusOut::default()
                }))
            } else {
                Err(Refusal::Code(ToolError::new(
                    McpCode::Denied,
                    &Params {
                        client: Some(client_display(&conn.raw, &others).quoted()),
                        ..Params::default()
                    },
                )))
            };
        }
        // FD-5: status never waits; it opens the new-app prompt (rate
        // permitting) and reports `asking`. Other tools wait for the answer.
        None if status => {
            super::consent::offer_new_app(ctx, conn);
            return Ok(to_value(&StatusOut {
                connected: true,
                allowed: Some(false),
                asking: Some(true),
                hint: Some(McpCode::Asking.agent_text(&Params::default())),
                ..StatusOut::default()
            }));
        }
        None => super::write_tools::new_app(ctx, conn)?,
    }
    note_call(ctx, conn);
    // 5. limits (status never fails, FD-5).
    if !status {
        let now = (ctx.now)();
        let checked = lock(&ctx.limits).check(&conn.raw, &conn.child_id, now);
        if let Err(ms) = checked {
            let r = Refusal::Code(ToolError::new(
                McpCode::Limit,
                &Params {
                    seconds: Some(ms.div_ceil(1000)),
                    ..Params::default()
                },
            ));
            // One logged `limit` per app per minute (final review 2).
            let log = lock(&ctx.limits).log_limit_now(&conn.raw, now);
            if log {
                super::write_tools::refused_early(ctx, conn, tool, &r);
            }
            return Err(r);
        }
    }
    // 6. input.
    let input = match parse_input(tool, args.clone()) {
        Some(i) => i,
        None => return Err(Refusal::bad(bad_input_detail(tool, &args))),
    };
    if call_request_id.is_some() && call_request_id != input.request_id() {
        return Err(Refusal::bad("requestId must be the same as the call's requestId"));
    }
    // 7. run gates: the write tools (P4) check them here.
    let out = match input {
        Input::Status => status_allowed(ctx),
        Input::RunsList(i) => runs_list(ctx, &i)?,
        Input::CasesList(i) => super::read_tools::cases_list(ctx, &i)?,
        Input::RunGet(i) => super::read_tools::run_get(ctx, &i)?,
        Input::RunVerify(i) => super::read_tools::run_verify(ctx, &i)?,
        Input::ApiCallsList(i) => super::read_tools::api_calls_list(ctx, &i)?,
        Input::StepSetStatus(i) => super::write_tools::step_set_status(ctx, conn, i)?,
        Input::StepAdd(i) => super::write_tools::step_add(ctx, conn, i)?,
        Input::RunCapture(i) => super::write_tools::run_capture(ctx, conn, i)?,
        Input::RunStart(i) => super::run_tools::run_start(ctx, conn, i)?,
        Input::RunFinish(i) => super::run_tools::run_finish(ctx, conn, i)?,
        Input::RunExport(i) => super::run_tools::run_export(ctx, conn, i)?,
        Input::CaseCreateFromText(i) => super::run_tools::case_create_from_text(ctx, conn, i)?,
        Input::JiraUploadPrepare(i) => super::jira_tools::upload_prepare(ctx, conn, &i)?,
        Input::BugPrepare(i) => super::jira_tools::bug_prepare(ctx, conn, &i)?,
    };
    finish(ctx, out)
}

/// Record the call for "Connected now" and the last connection; tell the
/// UI when an app becomes connected.
fn note_call(ctx: &Ctx, conn: &Conn) {
    let now = (ctx.now)();
    let ms = (ctx.now_ms)();
    {
        let mut live = ctx.live();
        live.last_call.insert(conn.raw.clone(), (now, ms));
        live.last = Some((conn.raw.clone(), ms));
    }
    if let Some(a) = ctx.store().app_mut(&conn.raw) {
        a.last_used = Some(ms);
    }
    if ctx.connected_changed() {
        ctx.changed();
    }
}

fn to_value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// Scrub and cap a result (B3, BL-3). The child sends it twice
/// (`structuredContent` and the text block), so half of 256 KB is the cap.
fn finish(ctx: &Ctx, out: Value) -> Result<Value, Refusal> {
    super::project::finish(ctx, out)
}

// ---------------------------------------------------------------- tools

fn engine(ctx: &Ctx) -> MutexGuard<'_, Engine> {
    lock(&ctx.engine)
}

/// `testmate_status` for an allowed app (L-D2 6).
fn status_allowed(ctx: &Ctx) -> Value {
    let eng = engine(ctx);
    let s = eng.settings();
    let mut formats = Vec::new();
    if s.format_docx {
        formats.push("docx".to_string());
    }
    if s.format_pdf {
        formats.push("pdf".to_string());
    }
    let capture_mode = match s.capture_mode {
        crate::settings::CaptureChoice::Full => Some(t::CaptureMode::Full),
        crate::settings::CaptureChoice::Region => Some(t::CaptureMode::Region),
        crate::settings::CaptureChoice::Ask => None,
    };
    let rec = eng.recording_summary();
    to_value(&StatusOut {
        connected: true,
        allowed: Some(true),
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
        active_run: rec.as_ref().map(|(id, title, _)| ActiveRun {
            run_id: id.clone(),
            title: untrusted_for_agent(title),
        }),
        current_step_id: rec.and_then(|(_, _, step)| step),
        capture_mode,
        advance_on_pass: Some(s.advance_on_pass),
        formats: Some(formats),
        ..StatusOut::default()
    })
}

fn run_state(word: &str) -> RunState {
    match word {
        "active" => RunState::Active,
        "exported" => RunState::Exported,
        "damaged" => RunState::Damaged,
        _ => RunState::Ended,
    }
}

fn overall(word: Option<&str>) -> Option<Overall> {
    match word? {
        "passed" => Some(Overall::Passed),
        "failed" => Some(Overall::Failed),
        "blocked" => Some(Overall::Blocked),
        "incomplete" => Some(Overall::Incomplete),
        _ => None,
    }
}

/// No runs yet: fixed Testmate text.
pub(crate) const NO_RUNS_HINT: &str = "No runs yet. The tester starts one in Testmate.";

/// `runs_list`: active first, then newest first, paged by cursor, trimmed
/// to the 112 KB budget.
fn runs_list(ctx: &Ctx, i: &t::RunsListIn) -> Result<Value, Refusal> {
    let rows = engine(ctx).list_runs();
    let limit = i.limit.unwrap_or(MCP_PAGE_DEFAULT) as usize;
    let offset = match &i.cursor {
        Some(c) => super::cursor_decode(c).ok_or(Refusal::bad(BAD_CURSOR))?,
        None => 0,
    };
    let mut runs: Vec<RunSummary> = rows
        .iter()
        .skip(offset)
        .take(limit)
        .map(|r| RunSummary {
            run_id: r.run_id.to_string(),
            title: untrusted_for_agent(&r.title),
            state: run_state(r.state),
            overall: overall(r.overall),
            started_at: super::rfc3339(&r.started),
            rev: r.rev,
        })
        .collect();
    let mut truncated = None;
    loop {
        let end = offset + runs.len();
        let out = RunsListOut {
            hint: rows.is_empty().then(|| NO_RUNS_HINT.to_string()),
            next_cursor: (end < rows.len()).then(|| super::cursor_encode(end)),
            truncated,
            runs: runs.clone(),
        };
        let v = to_value(&out);
        if v.to_string().len() <= MCP_PROJECT_BUDGET_BYTES || runs.len() <= 1 {
            return Ok(v);
        }
        runs.pop();
        truncated = Some(true);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::mcp::store::AppEntry;
    use std::sync::atomic::AtomicI64;
    use testmate_core::host::Clock;
    use testmate_core::model::Stamp;

    pub(crate) struct TickClock(pub AtomicI64);

    impl Clock for TickClock {
        fn now(&self) -> Stamp {
            let n = self.0.fetch_add(1, Ordering::SeqCst);
            Stamp {
                utc_ms: 1_797_585_060_000 + n * 1000,
                utc_offset_min: 330,
                monotonic_ms: n as u64 * 1000,
            }
        }
    }

    /// A context with allow on and "Helper" allowed.
    pub(crate) fn ctx_in(dir: &std::path::Path) -> Ctx {
        let eng = Engine::new(
            dir.join("runs"),
            dir.join("results"),
            Box::new(TickClock(AtomicI64::new(0))),
            "macOS 15".into(),
        );
        let mut store = Store::load(&dir.join("config"));
        store.data.allow = true;
        store.data.apps.push(AppEntry {
            name: "Helper".into(),
            state: AppChoice::Allowed,
            first_seen: 0,
            last_used: None,
        });
        Ctx::new(Arc::new(Mutex::new(eng)), store)
    }

    fn conn(name: &str) -> Conn {
        Conn {
            raw: name.into(),
            child_id: "0123456789abcdef0123456789abcdef".into(),
            gen: 0,
        }
    }

    pub(crate) fn start_run(ctx: &Ctx) -> String {
        let mut eng = engine(ctx);
        eng.import_bytes("TC-014.csv", crate::selftest::SAMPLE_CSV.as_bytes())
            .unwrap();
        let v = eng
            .start(crate::session::StartRequest {
                case_id: Some("TC-014".into()),
                tester: "Jordan".into(),
                ..Default::default()
            })
            .unwrap();
        v.run_id.to_string()
    }

    fn log_lines(dir: &std::path::Path, run: &str) -> usize {
        std::fs::read_to_string(dir.join("runs").join(run).join(testmate_core::eventlog::LOG_FILE))
            .unwrap()
            .lines()
            .count()
    }

    fn code(r: Result<Value, Refusal>) -> McpCode {
        match r {
            Err(Refusal::Code(e)) => e.code,
            other => panic!("{other:?}"),
        }
    }

    /// ★ B4, FD-21 (dispatch half): tool arguments can't claim to be the
    /// tester or confirm anything. `actor`, `confirm`, `confirmedBy` and
    /// `force`, on a write and on a read, are refused at the input check
    /// and the run's log gains nothing. Positive half: the same arguments
    /// without the extra field pass the input check (they reach the tool;
    /// the writes answer `failed` until P4). (Guard: `deny_unknown_fields`
    /// on the input types, used by `parse_input`.)
    #[test]
    fn agent_args_cannot_claim_human_or_confirm() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let run = start_run(&ctx);
        let before = log_lines(dir.path(), &run);
        let step = engine(&ctx).recording_summary().unwrap().2.unwrap();
        let ok = json!({"runId": run, "stepId": step, "expectedRev": 1, "status": "pass"});
        for (extra, v) in [
            ("actor", json!("human")),
            ("confirm", json!(true)),
            ("confirmedBy", json!("human")),
            ("force", json!(true)),
        ] {
            let mut bad = ok.clone();
            bad[extra] = v.clone();
            let r = agent_dispatch(&ctx, &conn("Helper"), "step_set_status", bad, None);
            assert!(matches!(r, Err(Refusal::BadInput(_))), "{extra}");
            let r = agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({extra: v}), None);
            assert!(matches!(r, Err(Refusal::BadInput(_))), "runs_list {extra}");
        }
        let r = agent_dispatch(
            &ctx,
            &conn("Helper"),
            "run_get",
            json!({"runId": run, "include": ["tester"], "actor": {"kind": "human"}}),
            None,
        );
        assert!(matches!(r, Err(Refusal::BadInput(_))));
        assert_eq!(log_lines(dir.path(), &run), before, "nothing committed");
        // Positive half (P4: the write commits once Helper controls the run).
        assert!(agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({"limit": 5}), None).is_ok());
        assert_eq!(log_lines(dir.path(), &run), before);
        ctx.gate.lock().unwrap().set_controller(&run, "Helper");
        let r = agent_dispatch(&ctx, &conn("Helper"), "step_set_status", ok, None);
        assert!(
            !matches!(r, Err(Refusal::BadInput(_))),
            "valid args pass the input check"
        );
    }

    #[test]
    fn request_id_must_match_the_call_and_be_printable() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let args = json!({"runId": "x", "requestId": "r-1"});
        assert!(!matches!(
            agent_dispatch(&ctx, &conn("Helper"), "run_export", args.clone(), Some("r-1")),
            Err(Refusal::BadInput(_))
        ));
        assert!(matches!(
            agent_dispatch(&ctx, &conn("Helper"), "run_export", args, Some("r-2")),
            Err(Refusal::BadInput(_))
        ));
        assert_eq!(
            agent_dispatch(
                &ctx,
                &conn("Helper"),
                "run_export",
                json!({"runId": "x", "requestId": "r-1"}),
                Some("r-2")
            )
            .map_err(Refusal::into_error)
            .unwrap_err()
            .text,
            "Wrong input: requestId must be the same as the call's requestId. Fix the input and call again."
        );
        assert!(parse_input("run_export", json!({"runId": "x", "requestId": "a b"})).is_none());
        assert!(parse_input("run_export", json!({"runId": "x", "requestId": "a".repeat(65)})).is_none());
        assert!(parse_input("nope", json!({})).is_none(), "unknown tool");
        assert!(parse_input("runs_list", json!({"limit": 0})).is_none());
        assert!(parse_input("runs_list", json!({"limit": 51})).is_none());
        assert!(parse_input("runs_list", json!({"cursor": "zz"})).is_none());
        assert_eq!(parse_input("testmate_status", Value::Null), Some(Input::Status));
    }

    /// FD-5, FD-18, L-D2 6: what status says in each state. Never an error.
    #[test]
    fn status_by_state() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let st = |name: &str, gen: u64| {
            let c = Conn {
                raw: name.into(),
                child_id: format!("{:032x}", name.len()),
                gen,
            };
            agent_dispatch(&ctx, &c, "testmate_status", json!({}), None).expect("status never fails")
        };
        let v = st("Helper", 0);
        assert_eq!(
            (v["connected"].clone(), v["allowed"].clone()),
            (json!(true), json!(true))
        );
        assert!(v["version"].is_string() && v.get("activeRun").is_none());
        let run = start_run(&ctx);
        let v = st("Helper", 0);
        assert_eq!(v["activeRun"]["runId"], run.as_str());
        assert!(v["activeRun"]["title"]["untrusted"].is_string());
        assert!(v["currentStepId"].is_string());
        let asking = McpCode::Asking.agent_text(&Params::default());
        assert_eq!(
            st("Stranger", 0),
            json!({"connected": true, "allowed": false, "asking": true, "hint": asking})
        );
        ctx.store().set_choice("Stranger", AppChoice::Denied, 0);
        assert_eq!(st("Stranger", 0), json!({"connected": true, "allowed": false}));
        ctx.store().data.paused = true;
        assert_eq!(st("Helper", 0), json!({"connected": true, "paused": true}));
        ctx.store().data.paused = false;
        assert_eq!(st("Helper", 1)["connected"], false, "old generation");
        ctx.store().data.allow = false;
        assert_eq!(st("Helper", 0), status_not_connected());
        // Refusals for other tools in the same states.
        ctx.store().data.allow = true;
        let s = Conn {
            raw: "Stranger".into(),
            child_id: "f".repeat(32),
            gen: 0,
        };
        assert_eq!(
            code(agent_dispatch(&ctx, &s, "runs_list", json!({}), None)),
            McpCode::Denied
        );
        let n = Conn {
            raw: "Newcomer".into(),
            child_id: "e".repeat(32),
            gen: 0,
        };
        // FD-9: the new-app prompt status opened for "Stranger" is still
        // open, so a second new app gets `waiting` at once (P4).
        assert_eq!(
            code(agent_dispatch(&ctx, &n, "runs_list", json!({}), None)),
            McpCode::Waiting
        );
        ctx.store().data.paused = true;
        assert_eq!(
            code(agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({}), None)),
            McpCode::Paused
        );
    }

    #[test]
    fn a_child_cannot_change_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        ctx.store().set_choice("Other", AppChoice::Allowed, 0);
        assert!(agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({}), None).is_ok());
        assert_eq!(
            code(agent_dispatch(&ctx, &conn("Other"), "runs_list", json!({}), None)),
            McpCode::Failed
        );
    }

    #[test]
    fn connected_window_59s_and_61s() {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = ctx_in(dir.path());
        let t0 = Instant::now();
        let at = Arc::new(Mutex::new(t0));
        let a = at.clone();
        ctx.now = Box::new(move || *a.lock().unwrap());
        agent_dispatch(&ctx, &conn("Helper"), "testmate_status", json!({}), None).unwrap();
        *at.lock().unwrap() = t0 + std::time::Duration::from_secs(59);
        assert_eq!(ctx.connected(), vec!["Helper".to_string()]);
        assert!(!ctx.connected_changed(), "no change while connected");
        *at.lock().unwrap() = t0 + std::time::Duration::from_secs(61);
        assert!(ctx.connected().is_empty());
        assert!(ctx.connected_changed(), "PO 5: ag-state again when it drops");
        assert!(!ctx.connected_changed());
    }

    #[test]
    fn runs_list_pages_with_cursor_and_marks_titles_untrusted() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let v = agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({}), None).unwrap();
        assert_eq!(v, json!({"runs": [], "hint": NO_RUNS_HINT}));
        let mut ids = Vec::new();
        for _ in 0..3 {
            ids.push(start_run(&ctx));
            engine(&ctx).close();
        }
        let p1 = agent_dispatch(&ctx, &conn("Helper"), "runs_list", json!({"limit": 2}), None).unwrap();
        assert_eq!(p1["runs"].as_array().unwrap().len(), 2);
        assert!(p1["runs"][0]["title"]["untrusted"].is_string());
        assert!(p1["runs"][0]["startedAt"].as_str().unwrap().ends_with("+05:30"));
        assert!(p1["runs"][0]["rev"].is_u64());
        let cur = p1["nextCursor"].as_str().unwrap().to_string();
        let p2 = agent_dispatch(
            &ctx,
            &conn("Helper"),
            "runs_list",
            json!({"limit": 2, "cursor": cur}),
            None,
        )
        .unwrap();
        assert_eq!(p2["runs"].as_array().unwrap().len(), 1);
        assert!(p2.get("nextCursor").is_none());
        let mut seen: Vec<String> = p1["runs"]
            .as_array()
            .unwrap()
            .iter()
            .chain(p2["runs"].as_array().unwrap())
            .map(|r| r["runId"].as_str().unwrap().to_string())
            .collect();
        seen.sort();
        ids.sort();
        assert_eq!(seen, ids, "every run once");
    }
}
