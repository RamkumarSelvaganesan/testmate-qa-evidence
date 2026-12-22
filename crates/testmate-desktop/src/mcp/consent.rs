//! Consent prompts (FD-5..FD-11): one queue, the waits and the answers.
//!
//! - **One prompt at a time** (FD-9): a second request gets `waiting`.
//!   Kinds: `newApp` (an app not on the list; main window), `start`
//!   (`run_start`, P5; main window) and `control` (an app's first write to
//!   the tester's run; the bar).
//! - **Hold** (FD-9, PO 8): while the UI reports a bar row open
//!   (`barAsk`, `barStop`, `barAdd`) or an agent capture is in flight, the
//!   prompt is not shown and its timer is stopped; `ag-state.waitask` is
//!   true. It shows with the whole time left when the row closes.
//! - **Time** (FD-8): T = min(45 s, client timeout − 5 s), counted while
//!   shown. [More time] adds 45 s, at most 10 times, only while the new
//!   deadline stays under the client timeout.
//! - **Answers** (FD-7): Allow counts only 1 s after the prompt showed and
//!   after the window last became active (`{wait:true}` before). [Not now],
//!   Esc and the timeout are `noanswer` and keep that app and kind quiet
//!   for 60 s; they are not remembered. Only [Don't allow] is.
//! - **Rotation** (FD-10): at most one new-app prompt every 60 s across all
//!   names; after 3 [Don't allow] on new apps in 10 min, new names get
//!   `noanswer` until [Ask about new apps again].
//! - **Control** (FD-6, FD-19): the app the tester let control a run, per
//!   run. Removing the app ends it; Undo does not bring it back.
//!
//! A wait never holds the engine lock (`consent_wait_holds_no_engine_lock`).
//! The thread that runs a tool call carries a [`CallCtx`]: the wait sends
//! `mcp.pending` through it and stops when the AI app went away.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::dispatch::{Conn, Ctx};
use super::store::AppChoice;

/// A panel the UI has open (`ui_editing.panel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Panel {
    Fail,
    Reason,
    BarAsk,
    BarStop,
    BarAdd,
}

impl Panel {
    pub(crate) fn parse(s: &str) -> Option<Panel> {
        Some(match s {
            "fail" => Panel::Fail,
            "reason" => Panel::Reason,
            "barAsk" => Panel::BarAsk,
            "barStop" => Panel::BarStop,
            "barAdd" => Panel::BarAdd,
            _ => return None,
        })
    }

    /// A bar row: a bar prompt can't show over it.
    fn is_bar_row(self) -> bool {
        matches!(self, Panel::BarAsk | Panel::BarStop | Panel::BarAdd)
    }

    /// A panel where the tester types a step's result (FD-15).
    fn is_result_editor(self) -> bool {
        matches!(self, Panel::Fail | Panel::Reason)
    }
}

/// What the UI has open now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Editing {
    pub step_id: Option<String>,
    pub panel: Option<Panel>,
}

/// What a change did to the open prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    None,
    /// Show it now (`ag-consent open` with this many ms left).
    Show {
        left_ms: u64,
    },
    /// Hidden behind a bar row or a capture; the timer stopped
    /// (`ag-consent close`, reason `superseded`, and `waitask: true`).
    Hold,
}

/// Why a prompt closed (`ag-consent` `close`, PO 2): the UI says "No
/// answer" for `Timeout` only and never guesses from the deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CloseReason {
    Answered,
    Timeout,
    /// The app went away, or allow went off.
    Cancelled,
    /// Held behind a bar row; it opens again with a new deadline.
    Superseded,
}

/// The `ag-consent` payload (ipc-contract Section L).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConsentEvent {
    pub op: &'static str,
    pub prompt_id: String,
    pub kind: &'static str,
    pub client: testmate_core::sanitize::ClientDisplay,
    pub untrusted: Option<String>,
    pub deadline: u64,
    pub can_more: bool,
    /// The run's step count from the file, for "{n} steps" (kind `start`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<CloseReason>,
}

pub(crate) const CONSENT_EVENT: &str = "ag-consent";

/// A prompt kind (`ag-consent.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    NewApp,
    /// `run_start` (P5), in the main window only (FD-6).
    Start,
    Control,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::NewApp => "newApp",
            Kind::Start => "start",
            Kind::Control => "control",
        }
    }
}

/// How a prompt ended, for the waiting call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Allowed,
    /// [Don't allow].
    Denied,
    /// [Not now], Esc, the timeout, or a quiet minute after one (FD-7).
    NoAnswer,
    /// Another prompt is open (FD-9).
    Waiting,
    /// The app went away, or allow went off.
    Cancelled,
}

/// `ag_consent_answer.answer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    NotNow,
    Deny,
    Allow,
    More,
}

impl Answer {
    pub(crate) fn parse(s: &str) -> Option<Answer> {
        Some(match s {
            "notnow" => Answer::NotNow,
            "deny" => Answer::Deny,
            "allow" => Answer::Allow,
            "more" => Answer::More,
            _ => return None,
        })
    }
}

/// What `ag_consent_answer` returns: `{ok:true}` or `{wait:true}` (FD-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answered {
    Ok,
    Wait,
}

/// The longest a prompt waits (FD-8).
pub(crate) const PROMPT_MAX_MS: u64 = 45_000;
/// [More time] adds this much, at most [`MORE_MAX`] times.
pub(crate) const MORE_MS: u64 = 45_000;
pub(crate) const MORE_MAX: u32 = 10;
/// Allow counts only this long after the prompt showed or the window got
/// focus (FD-7).
pub(crate) const ALLOW_DELAY: Duration = Duration::from_secs(1);
/// After [Not now] or a timeout, the same app and kind are not asked again
/// for this long (FD-7).
pub(crate) const QUIET: Duration = Duration::from_secs(60);
/// One new-app prompt per this long, across all names (FD-10).
pub(crate) const NEW_APP_EVERY: Duration = Duration::from_secs(60);
/// 3 [Don't allow] on new apps in this many ms stop the asking (FD-10).
pub(crate) const ROTATION_WINDOW_MS: i64 = 10 * 60_000;
pub(crate) const ROTATION_DENIES: usize = 3;

/// T = min(45 s, client timeout − 5 s) (FD-8).
pub(crate) fn deadline_ms(client_timeout_ms: u64) -> u64 {
    PROMPT_MAX_MS.min(client_timeout_ms.saturating_sub(5_000))
}

/// Whether [More time] fits: the call has run `elapsed_ms`, has `left_ms`
/// to go, has had `more` extensions; the new end must stay 5 s under the
/// client timeout (FD-8).
pub(crate) fn can_more(elapsed_ms: u64, left_ms: u64, more: u32, client_timeout_ms: u64) -> bool {
    more < MORE_MAX && elapsed_ms + left_ms + MORE_MS + 5_000 <= client_timeout_ms
}

/// How the app sends `ag-consent`, `ag-conflict` and `ag-activity`.
pub(crate) type Emit = Arc<dyn Fn(&'static str, Value) + Send + Sync>;

#[derive(Default)]
struct Emitter(Option<Emit>);

impl std::fmt::Debug for Emitter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Emitter(set)"
        } else {
            "Emitter(none)"
        })
    }
}

/// One prompt.
#[derive(Debug, Clone)]
struct Prompt {
    id: String,
    kind: Kind,
    /// Raw app name.
    raw: String,
    run_id: Option<String>,
    untrusted: Option<String>,
    steps: Option<u32>,
    /// When the AI app's call began (the client timeout counts from here).
    started: Instant,
    total_ms: u64,
    used_ms: u64,
    shown_since: Option<Instant>,
    more: u32,
    /// Epoch ms of the deadline the UI was last told.
    deadline: u64,
    /// No call waits for it (`testmate_status`, FD-5).
    detached: bool,
    end: Option<(Outcome, CloseReason)>,
}

#[derive(Debug, Default)]
pub(crate) struct Gate {
    editing: Editing,
    prompt: Option<Prompt>,
    /// Ended prompts, for the calls that wait on them.
    done: Vec<(String, Outcome)>,
    focus_at: Option<Instant>,
    /// (raw name, kind, when) after [Not now] or a timeout.
    quiet: Vec<(String, Kind, Instant)>,
    last_new_app: Option<Instant>,
    /// (run, raw name) of the app controlling that run.
    control: Option<(String, String)>,
    /// (run, raw name) the tester said no to.
    no_control: Vec<(String, String)>,
    /// An agent capture is in flight (FD-9).
    capturing: bool,
    emit: Emitter,
    next_id: u64,
}

fn ms(a: Instant, b: Instant) -> u64 {
    u64::try_from(b.saturating_duration_since(a).as_millis()).unwrap_or(u64::MAX)
}

impl Prompt {
    fn left_ms(&self, now: Instant) -> u64 {
        let running = self.shown_since.map_or(0, |s| ms(s, now));
        self.total_ms.saturating_sub(self.used_ms + running)
    }

    fn can_more(&self, now: Instant) -> bool {
        can_more(
            ms(self.started, now),
            self.left_ms(now),
            self.more,
            testmate_core::mcp::CLIENT_TIMEOUT_MS,
        )
    }
}

impl Gate {
    fn held(&self) -> bool {
        self.capturing || self.editing.panel.is_some_and(Panel::is_bar_row)
    }

    /// `ag-state.waitask`: a prompt waits behind a bar row or a capture.
    pub(crate) fn waitask(&self) -> bool {
        self.prompt
            .as_ref()
            .is_some_and(|p| p.shown_since.is_none() && p.end.is_none())
    }

    /// A prompt is open or waiting: agent captures get `busy` (FD-9).
    pub(crate) fn prompt_open(&self) -> bool {
        self.prompt.as_ref().is_some_and(|p| p.end.is_none())
    }

    /// The open prompt's id (tests and the debug harness app answer it as
    /// the tester would).
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn open_prompt_id(&self) -> Option<String> {
        self.prompt
            .as_ref()
            .filter(|p| p.end.is_none() && p.shown_since.is_some())
            .map(|p| p.id.clone())
    }

    /// Set how the app sends events.
    pub(crate) fn set_emit(&mut self, e: Emit) {
        self.emit = Emitter(Some(e));
    }

    pub(crate) fn emitter(&self) -> Option<Emit> {
        self.emit.0.clone()
    }

    /// The window became active: Allow waits 1 s again (FD-7).
    pub(crate) fn focus(&mut self, now: Instant) {
        self.focus_at = Some(now);
    }

    /// The app controlling `run_id`, if any.
    pub(crate) fn controller(&self, run_id: &str) -> Option<&str> {
        self.control
            .as_ref()
            .filter(|(r, _)| r == run_id)
            .map(|(_, n)| n.as_str())
    }

    /// The tester said no to `raw` controlling `run_id`.
    pub(crate) fn control_refused(&self, run_id: &str, raw: &str) -> bool {
        self.no_control.iter().any(|(r, n)| r == run_id && n == raw)
    }

    /// `raw` controls `run_id` (P5: the app that started the run).
    pub(crate) fn set_controller(&mut self, run_id: &str, raw: &str) {
        self.control = Some((run_id.to_string(), raw.to_string()));
    }

    /// FD-19: a removed app loses run control (Undo doesn't restore it).
    pub(crate) fn revoke(&mut self, raw: &str) {
        if self.control.as_ref().is_some_and(|(_, n)| n == raw) {
            self.control = None;
        }
    }

    /// The tester has `step_id`'s Fail panel or reason prompt open (FD-15).
    pub(crate) fn editing_step(&self, step_id: &str) -> bool {
        self.editing.step_id.as_deref() == Some(step_id) && self.editing.panel.is_some_and(Panel::is_result_editor)
    }

    /// A prompt with `deadline_ms` to answer (tests drive the timer).
    #[cfg(test)]
    pub(crate) fn offer(&mut self, deadline_ms: u64, now: Instant) -> Change {
        let p = Prompt {
            id: "t".into(),
            kind: Kind::Control,
            raw: String::new(),
            run_id: None,
            untrusted: None,
            steps: None,
            started: now,
            total_ms: deadline_ms,
            used_ms: 0,
            shown_since: None,
            more: 0,
            deadline: 0,
            detached: true,
            end: None,
        };
        self.place(p, now)
    }

    /// Open `p`: shown now, or held.
    fn place(&mut self, mut p: Prompt, now: Instant) -> Change {
        let held = self.held();
        p.shown_since = (!held).then_some(now);
        let left = p.total_ms;
        self.prompt = Some(p);
        if held {
            Change::Hold
        } else {
            Change::Show { left_ms: left }
        }
    }

    /// The prompt ended (tests).
    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.prompt = None;
    }

    /// Time left to answer; the timer is stopped while held.
    #[cfg(test)]
    pub(crate) fn left_ms(&self, now: Instant) -> Option<u64> {
        self.prompt.as_ref().map(|p| p.left_ms(now))
    }

    fn rehold(&mut self, was: bool, now: Instant) -> Change {
        let held = self.held();
        let Some(p) = self.prompt.as_mut().filter(|p| p.end.is_none()) else {
            return Change::None;
        };
        match (was, held) {
            (false, true) => {
                if let Some(s) = p.shown_since.take() {
                    p.used_ms += ms(s, now);
                }
                Change::Hold
            }
            (true, false) => {
                p.shown_since = Some(now);
                Change::Show {
                    left_ms: p.total_ms.saturating_sub(p.used_ms),
                }
            }
            _ => Change::None,
        }
    }

    /// `ui_editing` from the UI.
    pub(crate) fn set_editing(&mut self, e: Editing, now: Instant) -> Change {
        let was = self.held();
        self.editing = e;
        self.rehold(was, now)
    }

    /// An agent capture starts or ends (FD-9: prompts wait behind it).
    fn set_capturing(&mut self, on: bool, now: Instant) -> Change {
        let was = self.held();
        self.capturing = on;
        self.rehold(was, now)
    }

    fn quiet_for(&mut self, raw: &str, kind: Kind, now: Instant) -> bool {
        self.quiet
            .retain(|(_, _, at)| now.saturating_duration_since(*at) < QUIET);
        self.quiet.iter().any(|(n, k, _)| n == raw && *k == kind)
    }

    /// The `ag-consent` payload for the open prompt.
    fn event(&self, op: &'static str, reason: Option<CloseReason>, now: Instant, others: &[&str]) -> Option<Value> {
        let p = self.prompt.as_ref()?;
        let e = ConsentEvent {
            op,
            prompt_id: p.id.clone(),
            kind: p.kind.word(),
            client: testmate_core::sanitize::client_display(&p.raw, others),
            untrusted: p.untrusted.clone(),
            deadline: p.deadline,
            can_more: p.can_more(now),
            steps: p.steps,
            reason,
        };
        serde_json::to_value(e).ok()
    }
}

// ------------------------------------------------------------ the call

/// What the thread running one tool call knows about its connection.
pub(crate) struct CallCtx {
    /// Send `mcp.pending {deadlineMs}` to the child.
    pub pending: Box<dyn Fn(u64) + Send>,
    /// The AI app closed the connection.
    pub gone: Arc<AtomicBool>,
}

thread_local! {
    static CALL: RefCell<Option<CallCtx>> = const { RefCell::new(None) };
}

/// Run `f` (one tool call) with `c` as its connection.
pub(crate) fn with_call<T>(c: CallCtx, f: impl FnOnce() -> T) -> T {
    CALL.with(|x| *x.borrow_mut() = Some(c));
    let out = f();
    CALL.with(|x| *x.borrow_mut() = None);
    out
}

fn send_pending(ms: u64) {
    CALL.with(|x| {
        if let Some(c) = x.borrow().as_ref() {
            (c.pending)(ms);
        }
    });
}

fn call_gone() -> bool {
    CALL.with(|x| x.borrow().as_ref().is_some_and(|c| c.gone.load(Ordering::SeqCst)))
}

// ------------------------------------------------------------ with the context

fn gate(ctx: &Ctx) -> MutexGuard<'_, Gate> {
    ctx.gate.lock().unwrap_or_else(|p| p.into_inner())
}

fn names(ctx: &Ctx) -> Vec<String> {
    ctx.store().names().into_iter().map(str::to_string).collect()
}

fn emit(e: Option<Emit>, name: &'static str, v: Option<Value>) {
    if let (Some(e), Some(v)) = (e, v) {
        e(name, v);
    }
}

/// Send an app event (`ag-conflict`, `ag-activity`) when the app set an emitter.
pub(crate) fn send(ctx: &Ctx, name: &'static str, v: Value) {
    let e = gate(ctx).emitter();
    emit(e, name, Some(v));
}

/// Tell the UI about a show or a hold of the open prompt.
fn announce(ctx: &Ctx, g: &mut Gate, change: Change, now: Instant, others: &[&str]) -> (Option<Emit>, Option<Value>) {
    let now_ms = u64::try_from((ctx.now_ms)()).unwrap_or(0);
    match change {
        Change::Show { left_ms } => {
            if let Some(p) = g.prompt.as_mut() {
                p.deadline = now_ms + left_ms;
            }
            (g.emitter(), g.event("open", None, now, others))
        }
        Change::Hold => (
            g.emitter(),
            g.event("close", Some(CloseReason::Superseded), now, others),
        ),
        Change::None => (None, None),
    }
}

/// `ui_editing`: hold or show the open prompt (FD-9, PO 8).
pub(crate) fn set_editing(ctx: &Ctx, e: Editing) {
    let now = (ctx.now)();
    let n = names(ctx);
    let others: Vec<&str> = n.iter().map(String::as_str).collect();
    let (em, v) = {
        let mut g = gate(ctx);
        let change = g.set_editing(e, now);
        announce(ctx, &mut g, change, now, &others)
    };
    let changed = v.is_some();
    emit(em, CONSENT_EVENT, v);
    if changed {
        ctx.changed();
    }
}

/// An agent capture starts or ends: prompts wait behind it (FD-9).
pub(crate) fn capturing(ctx: &Ctx, on: bool) {
    let now = (ctx.now)();
    let n = names(ctx);
    let others: Vec<&str> = n.iter().map(String::as_str).collect();
    let (em, v) = {
        let mut g = gate(ctx);
        let change = g.set_capturing(on, now);
        announce(ctx, &mut g, change, now, &others)
    };
    let changed = v.is_some();
    emit(em, CONSENT_EVENT, v);
    if changed {
        ctx.changed();
    }
}

/// The main window became active (FD-7).
pub(crate) fn focus(ctx: &Ctx) {
    let now = (ctx.now)();
    gate(ctx).focus(now);
}

/// Open a prompt, or say why not. `Ok(id)` when it opened (shown or held).
fn open(
    ctx: &Ctx,
    conn: &Conn,
    kind: Kind,
    run_id: Option<&str>,
    untrusted: Option<String>,
    steps: Option<u32>,
    detached: bool,
) -> Result<String, Outcome> {
    let now = (ctx.now)();
    let n = names(ctx);
    let others: Vec<&str> = n.iter().map(String::as_str).collect();
    let rotation_stopped = ctx.store().data.rotation_stopped;
    let (em, v, id) = {
        let mut g = gate(ctx);
        if g.quiet_for(&conn.raw, kind, now) {
            return Err(Outcome::NoAnswer);
        }
        if g.prompt.is_some() {
            return Err(Outcome::Waiting);
        }
        if kind == Kind::NewApp {
            if rotation_stopped {
                return Err(Outcome::NoAnswer);
            }
            if g.last_new_app
                .is_some_and(|t| now.saturating_duration_since(t) < NEW_APP_EVERY)
            {
                return Err(Outcome::NoAnswer);
            }
            g.last_new_app = Some(now);
        }
        g.next_id += 1;
        let id = format!("p{}-{}", g.next_id, super::random_hex(4).unwrap_or_default());
        let p = Prompt {
            id: id.clone(),
            kind,
            raw: conn.raw.clone(),
            run_id: run_id.map(str::to_string),
            untrusted,
            steps,
            started: now,
            total_ms: deadline_ms(testmate_core::mcp::CLIENT_TIMEOUT_MS),
            used_ms: 0,
            shown_since: None,
            more: 0,
            deadline: 0,
            detached,
            end: None,
        };
        let change = g.place(p, now);
        let (em, v) = announce(ctx, &mut g, change, now, &others);
        (em, v.filter(|_| matches!(change, Change::Show { .. })), id)
    };
    emit(em, CONSENT_EVENT, v);
    ctx.changed();
    Ok(id)
}

/// FD-5: `testmate_status` from a new app opens the new-app prompt, rate
/// permitting, and never waits.
pub(crate) fn offer_new_app(ctx: &Ctx, conn: &Conn) {
    let _ = open(ctx, conn, Kind::NewApp, None, None, None, true);
}

/// Ask the tester and wait for the answer (no engine lock is held). The
/// effects (the app list, run control, the quiet minute) are applied
/// before this returns.
pub(crate) fn ask(
    ctx: &Ctx,
    conn: &Conn,
    kind: Kind,
    run_id: Option<&str>,
    untrusted: Option<String>,
    steps: Option<u32>,
) -> Outcome {
    let id = match open(ctx, conn, kind, run_id, untrusted, steps, false) {
        Ok(id) => id,
        Err(o) => return o,
    };
    let mut told: Option<(u64, Instant)> = None;
    loop {
        settle(ctx);
        {
            let mut g = gate(ctx);
            if let Some(i) = g.done.iter().position(|(d, _)| *d == id) {
                return g.done.remove(i).1;
            }
        }
        let cancelled = call_gone()
            || ctx.gen.load(Ordering::SeqCst) != conn.gen
            || !ctx.store().data.allow
            || ctx.store().data.paused;
        let now = (ctx.now)();
        let open = {
            let mut g = gate(ctx);
            match g.prompt.as_mut().filter(|p| p.id == id && p.end.is_none()) {
                Some(p) if cancelled => {
                    p.end = Some((Outcome::Cancelled, CloseReason::Cancelled));
                    None
                }
                Some(p) => Some((p.total_ms, p.left_ms(now))),
                None => None,
            }
        };
        if let Some((total, left)) = open {
            // Tell the child how long to wait: at the start, after More
            // time, and every 5 s (its timer restarts on each).
            let real = Instant::now();
            if told.is_none_or(|(t, at)| t != total || real.duration_since(at) >= Duration::from_secs(5)) {
                send_pending(left.max(1_000));
                told = Some((total, real));
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Time out shown prompts, and apply the end of the one that ended. Called
/// by every waiting call, by `ag_consent_answer` and by the server's
/// 500 ms ticker (for prompts nobody waits on).
pub(crate) fn settle(ctx: &Ctx) {
    let now = (ctx.now)();
    let n = names(ctx);
    let others: Vec<&str> = n.iter().map(String::as_str).collect();
    let (p, em, v) = {
        let mut g = gate(ctx);
        let Some(p) = g.prompt.as_mut() else { return };
        if p.end.is_none() && p.shown_since.is_some() && p.left_ms(now) == 0 {
            p.end = Some((Outcome::NoAnswer, CloseReason::Timeout));
        }
        let Some((outcome, reason)) = p.end else { return };
        let v = if p.shown_since.is_some() {
            g.event("close", Some(reason), now, &others)
        } else {
            // Never shown (held): the UI closed it as superseded already.
            g.event("close", Some(reason), now, &others)
                .filter(|_| reason == CloseReason::Cancelled)
        };
        let em = g.emitter();
        let Some(p) = g.prompt.take() else { return };
        match (p.kind, outcome) {
            (Kind::Control, Outcome::Allowed) => {
                if let Some(r) = &p.run_id {
                    g.control = Some((r.clone(), p.raw.clone()));
                }
            }
            (Kind::Control, Outcome::Denied) => {
                if let Some(r) = &p.run_id {
                    g.no_control.push((r.clone(), p.raw.clone()));
                    if g.no_control.len() > 64 {
                        g.no_control.remove(0);
                    }
                }
            }
            (_, Outcome::NoAnswer) => g.quiet.push((p.raw.clone(), p.kind, now)),
            _ => {}
        }
        if !p.detached {
            g.done.push((p.id.clone(), outcome));
            if g.done.len() > 16 {
                g.done.remove(0);
            }
        }
        (p, em, v)
    };
    if p.kind == Kind::NewApp && matches!(p.end, Some((Outcome::Allowed | Outcome::Denied, _))) {
        let allowed = matches!(p.end, Some((Outcome::Allowed, _)));
        let at = (ctx.now_ms)();
        let mut store = ctx.store();
        store.set_choice(&p.raw, if allowed { AppChoice::Allowed } else { AppChoice::Denied }, at);
        if !allowed {
            store.data.denies.retain(|t| at.saturating_sub(*t) < ROTATION_WINDOW_MS);
            store.data.denies.push(at);
            if store.data.denies.len() >= ROTATION_DENIES {
                store.data.rotation_stopped = true;
            }
        }
        if store.save().is_err() {
            eprintln!("mcp: prefs_save_failed");
        }
    }
    emit(em, CONSENT_EVENT, v);
    ctx.changed();
}

/// `ag_consent_answer {promptId, answer}` (FD-7, FD-8).
pub(crate) fn answer(ctx: &Ctx, prompt_id: &str, a: Answer) -> Result<Answered, String> {
    let now = (ctx.now)();
    let n = names(ctx);
    let others: Vec<&str> = n.iter().map(String::as_str).collect();
    let (em, v) = {
        let mut g = gate(ctx);
        let focus_at = g.focus_at;
        let Some(p) = g.prompt.as_mut().filter(|p| p.id == prompt_id && p.end.is_none()) else {
            return Err("That question is no longer open.".into());
        };
        let Some(shown) = p.shown_since else {
            return Err("That question is waiting; finish what is open first.".into());
        };
        match a {
            Answer::Allow => {
                let early = |t: Instant| now.saturating_duration_since(t) < ALLOW_DELAY;
                if early(shown) || focus_at.is_some_and(early) {
                    return Ok(Answered::Wait);
                }
                p.end = Some((Outcome::Allowed, CloseReason::Answered));
                (None, None)
            }
            Answer::Deny => {
                p.end = Some((Outcome::Denied, CloseReason::Answered));
                (None, None)
            }
            Answer::NotNow => {
                p.end = Some((Outcome::NoAnswer, CloseReason::Answered));
                (None, None)
            }
            Answer::More => {
                if !p.can_more(now) {
                    return Err("No more time can be added.".into());
                }
                p.more += 1;
                p.total_ms += MORE_MS;
                let left = p.left_ms(now);
                let now_ms = u64::try_from((ctx.now_ms)()).unwrap_or(0);
                p.deadline = now_ms + left;
                (g.emitter(), g.event("open", None, now, &others))
            }
        }
    };
    emit(em, CONSENT_EVENT, v);
    settle(ctx);
    Ok(Answered::Ok)
}

/// Allow went off: the open prompt closes as `cancelled`, and run control
/// ends.
pub(crate) fn cancel_all(ctx: &Ctx) {
    {
        let mut g = gate(ctx);
        if let Some(p) = g.prompt.as_mut().filter(|p| p.end.is_none()) {
            p.end = Some((Outcome::Cancelled, CloseReason::Cancelled));
        }
        g.control = None;
    }
    settle(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn panel(p: Option<Panel>) -> Editing {
        Editing {
            step_id: None,
            panel: p,
        }
    }

    /// ★ PO 8, FD-9: a bar consent prompt offered while another bar row is
    /// open (Stop asking here) is held: not shown, `waitask`, timer
    /// stopped however long the row stays open. When the row closes it
    /// shows with the whole time left, and only then counts down. Positive
    /// half: with no bar row open (or only the Fail panel) it shows at once
    /// and counts down. (Guard: the hold in `offer`/`set_editing`.)
    #[test]
    fn bar_prompt_waits_behind_an_open_bar_row_with_its_timer_stopped() {
        let t0 = Instant::now();
        let s = |n: u64| t0 + Duration::from_secs(n);
        let mut g = Gate::default();
        g.set_editing(panel(Some(Panel::BarStop)), t0);
        assert_eq!(g.offer(45_000, t0), Change::Hold);
        assert!(g.waitask());
        assert_eq!(g.left_ms(s(30)), Some(45_000), "timer stopped while held");
        assert_eq!(
            g.set_editing(panel(Some(Panel::BarAdd)), s(31)),
            Change::None,
            "still a bar row"
        );
        assert_eq!(g.set_editing(panel(None), s(40)), Change::Show { left_ms: 45_000 });
        assert!(!g.waitask());
        assert_eq!(g.left_ms(s(50)), Some(35_000), "counts down once shown");
        // Opened again mid-way: paused with what was left.
        assert_eq!(g.set_editing(panel(Some(Panel::BarAsk)), s(50)), Change::Hold);
        assert_eq!(g.left_ms(s(90)), Some(35_000));
        assert_eq!(g.set_editing(panel(None), s(90)), Change::Show { left_ms: 35_000 });
        // Positive half.
        let mut g = Gate::default();
        g.set_editing(panel(Some(Panel::Fail)), t0);
        assert_eq!(g.offer(45_000, t0), Change::Show { left_ms: 45_000 });
        assert!(!g.waitask());
        assert_eq!(g.left_ms(s(5)), Some(40_000));
        g.clear();
        assert_eq!(g.left_ms(s(5)), None);
    }

    #[test]
    fn consent_event_has_steps_and_close_reason() {
        let mut e = ConsentEvent {
            op: "open",
            prompt_id: "p1".into(),
            kind: "start",
            client: testmate_core::sanitize::client_display("Helper", &[]),
            untrusted: None,
            deadline: 1,
            can_more: true,
            steps: Some(12),
            reason: None,
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["steps"], 12);
        assert_eq!(v["canMore"], true);
        assert!(v.get("reason").is_none());
        e.op = "close";
        e.steps = None;
        for (r, s) in [
            (CloseReason::Answered, "answered"),
            (CloseReason::Timeout, "timeout"),
            (CloseReason::Cancelled, "cancelled"),
            (CloseReason::Superseded, "superseded"),
        ] {
            e.reason = Some(r);
            let v = serde_json::to_value(&e).unwrap();
            assert_eq!(v["reason"], s);
            assert!(v.get("steps").is_none());
        }
    }

    #[test]
    fn panel_names_follow_the_contract() {
        for (s, p) in [
            ("fail", Panel::Fail),
            ("reason", Panel::Reason),
            ("barAsk", Panel::BarAsk),
            ("barStop", Panel::BarStop),
            ("barAdd", Panel::BarAdd),
        ] {
            assert_eq!(Panel::parse(s), Some(p));
        }
        assert_eq!(Panel::parse("bar"), None);
    }
}
