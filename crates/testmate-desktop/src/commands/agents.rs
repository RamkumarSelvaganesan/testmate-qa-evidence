//! Settings → AI apps (ipc-contract.md "Section L", P2 commands): the
//! allow switch, pause, the app list and the rotation stop. Everything here
//! is user-level and lives in `<config>/agents.json` (FD-20).
//!
//! The UI never gets a raw app name: every name is a `ClientName` from
//! `sanitize::client_display` (S-1..S-5).
//!
//! P4 adds `ag_consent_answer` and the run controller in `ag-state`
//! (`review_confirm*` live in `commands/review.rs`); P6 adds
//! `agents_setup_text` and `agents_save_mcpb`.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::State;
use testmate_core::model::Stamp;
use testmate_core::sanitize::{client_display, ClientDisplay};

use crate::mcp::server::Server;
use crate::mcp::store::{app_id, AppChoice, AppEntry};

/// The AI apps side of the app state.
pub(crate) struct Agents {
    pub server: Arc<Server>,
    /// Removed entries for Undo (FD-19), newest last.
    undo: Mutex<Vec<(String, AppEntry)>>,
}

impl Agents {
    pub(crate) fn new(server: Arc<Server>) -> Agents {
        Agents {
            server,
            undo: Mutex::new(Vec::new()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentApp {
    id: String,
    name: ClientDisplay,
    state: &'static str,
    connected: bool,
    first_seen: String,
    last_used: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LastConnection {
    name: ClientDisplay,
    at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentsView {
    allow: bool,
    paused: bool,
    sock_err: Option<&'static str>,
    translocated: bool,
    nonstd_path: bool,
    rotation_stopped: bool,
    client_timeout_ms: u64,
    last_connection: Option<LastConnection>,
    apps: Vec<AgentApp>,
}

/// `ag-state`: the view plus who is connected now.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentsState {
    #[serde(flatten)]
    view: AgentsView,
    connected_names: Vec<ClientDisplay>,
    /// The app controlling the open run (P4).
    controller: Option<ClientDisplay>,
    /// A prompt waits behind a bar panel (P4).
    waitask: bool,
}

pub(crate) const AG_STATE_EVENT: &str = "ag-state";

fn shown(ms: i64, style: &testmate_core::timefmt::TimeStyle) -> String {
    style.date_time(&Stamp {
        utc_ms: ms,
        utc_offset_min: style.offset_min,
        monotonic_ms: 0,
    })
}

/// Build the Settings view (also the base of `ag-state`).
pub(crate) fn view(server: &Server) -> AgentsView {
    let ctx = &server.ctx;
    let style = ctx.engine.lock().unwrap_or_else(|p| p.into_inner()).style();
    let connected = ctx.connected();
    let last = ctx.live().last.clone();
    let store = ctx.store();
    let names = store.names();
    AgentsView {
        allow: store.data.allow && !store.corrupt,
        paused: store.data.paused,
        sock_err: server.sock_err().map(|e| e.as_str()),
        // P6: setup is refused from Translocation, a disk image or
        // Downloads; the `.mcpb` needs the standard path (`mcp::setup`).
        translocated: crate::mcp::setup::refused_here(),
        nonstd_path: crate::mcp::setup::nonstd_here(),
        rotation_stopped: store.data.rotation_stopped,
        client_timeout_ms: testmate_core::mcp::CLIENT_TIMEOUT_MS,
        last_connection: last.map(|(n, at)| LastConnection {
            name: client_display(&n, &names),
            at: shown(at, &style),
        }),
        apps: store
            .data
            .apps
            .iter()
            .map(|a| AgentApp {
                id: app_id(&a.name),
                name: client_display(&a.name, &names),
                state: match a.state {
                    AppChoice::Allowed => "allowed",
                    AppChoice::Denied => "denied",
                },
                connected: connected.contains(&a.name),
                first_seen: shown(a.first_seen, &style),
                last_used: a.last_used.map(|t| shown(t, &style)),
            })
            .collect(),
    }
}

/// The `ag-state` payload.
pub(crate) fn state_payload(server: &Server) -> AgentsState {
    let names: Vec<String> = server.ctx.store().names().into_iter().map(str::to_string).collect();
    let others: Vec<&str> = names.iter().map(String::as_str).collect();
    AgentsState {
        view: view(server),
        connected_names: server
            .ctx
            .connected()
            .iter()
            .map(|n| client_display(n, &others))
            .collect(),
        controller: controller(server).map(|n| client_display(&n, &others)),
        waitask: server.ctx.gate.lock().unwrap_or_else(|p| p.into_inner()).waitask(),
    }
}

/// The app controlling the recording run, if any (raw name).
fn controller(server: &Server) -> Option<String> {
    let run = server
        .ctx
        .engine
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .recording_run()?;
    let g = server.ctx.gate.lock().unwrap_or_else(|p| p.into_inner());
    g.controller(&run).map(str::to_string)
}

fn save(server: &Server) -> Result<(), String> {
    server
        .ctx
        .store()
        .save()
        .map_err(|_| "Testmate couldn't save the AI apps settings.".to_string())?;
    server.ctx.changed();
    Ok(())
}

#[tauri::command]
pub(crate) fn agents_get(agents: State<'_, Agents>) -> AgentsView {
    view(&agents.server)
}

/// On: private folder, new secret, bind (a socket error is `sockErr`, and
/// allow stays on so the tester can retry with Off/On). Off: cancel every
/// connection, delete the socket and the secret.
#[tauri::command]
pub(crate) fn agents_set_allow(
    app: tauri::AppHandle,
    agents: State<'_, Agents>,
    on: bool,
) -> Result<AgentsView, String> {
    agents
        .server
        .set_allow(on)
        .map_err(|_| "Testmate couldn't save the AI apps settings.".to_string())?;
    crate::bar_window::set_agent_row(&app, on);
    Ok(view(&agents.server))
}

fn set_paused(agents: &Agents, paused: bool) -> Result<AgentsView, String> {
    agents.server.ctx.store().data.paused = paused;
    save(&agents.server)?;
    Ok(view(&agents.server))
}

/// The "Pause AI apps" key (FD-18): pauses at once, in Rust, and the UI
/// learns it from `ag-state`. The key only pauses; already paused is a
/// no-op. `Ok(false)` when it was already paused.
pub(crate) fn pause_from_hotkey(agents: &Agents) -> Result<bool, String> {
    if agents.server.ctx.store().data.paused {
        return Ok(false);
    }
    set_paused(agents, true).map(|_| true)
}

#[tauri::command]
pub(crate) fn agents_pause(agents: State<'_, Agents>) -> Result<AgentsView, String> {
    set_paused(&agents, true)
}

#[tauri::command]
pub(crate) fn agents_resume(agents: State<'_, Agents>) -> Result<AgentsView, String> {
    set_paused(&agents, false)
}

#[derive(Debug, Serialize)]
pub(crate) struct UndoToken {
    undo: String,
}

/// Remove an app from the list (FD-19). Its next call is asked about again.
#[tauri::command]
pub(crate) fn agents_app_remove(agents: State<'_, Agents>, id: String) -> Result<UndoToken, String> {
    remove(&agents, &id)
}

fn remove(agents: &Agents, id: &str) -> Result<UndoToken, String> {
    let entry = agents
        .server
        .ctx
        .store()
        .remove(id)
        .ok_or_else(|| "That AI app is no longer on the list.".to_string())?;
    // FD-19: it stops controlling the run now; Undo doesn't give it back.
    agents
        .server
        .ctx
        .gate
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .revoke(&entry.name);
    save(&agents.server)?;
    let token = crate::mcp::random_hex(8).unwrap_or_else(|| id.to_string());
    let mut undo = agents.undo.lock().unwrap_or_else(|p| p.into_inner());
    undo.push((token.clone(), entry));
    let len = undo.len();
    if len > 8 {
        undo.drain(..len - 8);
    }
    Ok(UndoToken { undo: token })
}

/// Undo a remove: the list entry comes back, not run control (FD-19).
#[tauri::command]
pub(crate) fn agents_app_undo(agents: State<'_, Agents>, undo: String) -> Result<AgentsView, String> {
    restore(&agents, &undo)
}

fn restore(agents: &Agents, token: &str) -> Result<AgentsView, String> {
    let entry = {
        let mut list = agents.undo.lock().unwrap_or_else(|p| p.into_inner());
        let i = list
            .iter()
            .position(|(t, _)| t == token)
            .ok_or_else(|| "Too late to undo.".to_string())?;
        list.remove(i).1
    };
    {
        let mut store = agents.server.ctx.store();
        if store.app(&entry.name).is_none() {
            store.data.apps.push(entry);
        }
    }
    save(&agents.server)?;
    Ok(view(&agents.server))
}

/// A denied app becomes allowed.
#[tauri::command]
pub(crate) fn agents_app_allow(agents: State<'_, Agents>, id: String) -> Result<AgentsView, String> {
    {
        let mut store = agents.server.ctx.store();
        let raw = store
            .by_id(&id)
            .map(|a| a.name.clone())
            .ok_or_else(|| "That AI app is no longer on the list.".to_string())?;
        let now = (agents.server.ctx.now_ms)();
        store.set_choice(&raw, AppChoice::Allowed, now);
    }
    save(&agents.server)?;
    Ok(view(&agents.server))
}

/// The UI's open panel (FD-9, FD-15): a bar prompt waits behind another
/// bar row, with its timer stopped, and shows when the row closes (PO 8).
#[tauri::command]
pub(crate) fn ui_editing(agents: State<'_, Agents>, step_id: Option<String>, panel: Option<String>) {
    let e = crate::mcp::consent::Editing {
        step_id,
        panel: panel.as_deref().and_then(crate::mcp::consent::Panel::parse),
    };
    crate::mcp::consent::set_editing(&agents.server.ctx, e);
}

/// `ag_consent_answer {promptId, answer}` (FD-7, FD-8): `{ok:true}`, or
/// `{wait:true}` when Allow came within 1 s of the prompt showing or the
/// window becoming active.
#[tauri::command]
pub(crate) fn ag_consent_answer(
    agents: State<'_, Agents>,
    prompt_id: String,
    answer: String,
) -> Result<serde_json::Value, String> {
    let a = crate::mcp::consent::Answer::parse(&answer).ok_or_else(|| format!("Unknown answer: {answer}"))?;
    consent_answer(&agents.server.ctx, &prompt_id, a)
}

pub(crate) fn consent_answer(
    ctx: &crate::mcp::dispatch::Ctx,
    prompt_id: &str,
    a: crate::mcp::consent::Answer,
) -> Result<serde_json::Value, String> {
    Ok(match crate::mcp::consent::answer(ctx, prompt_id, a)? {
        crate::mcp::consent::Answered::Ok => serde_json::json!({"ok": true}),
        crate::mcp::consent::Answered::Wait => serde_json::json!({"wait": true}),
    })
}

/// [Ask about new apps again] (FD-10).
#[tauri::command]
pub(crate) fn agents_ask_again(agents: State<'_, Agents>) -> Result<AgentsView, String> {
    {
        let mut store = agents.server.ctx.store();
        store.data.rotation_stopped = false;
        store.data.denies.clear();
    }
    save(&agents.server)?;
    Ok(view(&agents.server))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::mcp::dispatch::tests::ctx_in;
    use std::path::Path;

    fn agents(dir: &Path) -> Agents {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let server = Server::new(Arc::new(ctx_in(dir)), dir.join("appdata"), rt.handle().clone());
        std::mem::forget(rt);
        Agents::new(server)
    }

    #[test]
    fn view_never_has_raw_names_and_remove_undo_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let a = agents(dir.path());
        a.server.ctx.store().set_choice("Allow\u{202E}me", AppChoice::Denied, 0);
        let v = serde_json::to_value(view(&a.server)).unwrap();
        assert!(!v.to_string().contains('\u{202E}'), "{v}");
        assert_eq!(v["clientTimeoutMs"], 60_000);
        assert_eq!(v["apps"].as_array().unwrap().len(), 2);
        let id = app_id("Helper");
        let t = remove(&a, &id).unwrap();
        assert!(a.server.ctx.store().by_id(&id).is_none());
        restore(&a, &t.undo).unwrap();
        assert!(a.server.ctx.store().by_id(&id).is_some());
        assert!(restore(&a, &t.undo).is_err(), "one undo per remove");
        // Saved to agents.json, user-only.
        let back = crate::mcp::store::Store::load(&dir.path().join("config"));
        assert!(back.by_id(&id).is_some());
    }

    #[test]
    fn pause_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let a = agents(dir.path());
        set_paused(&a, true).unwrap();
        assert!(crate::mcp::store::Store::load(&dir.path().join("config")).data.paused);
        set_paused(&a, false).unwrap();
        assert!(!crate::mcp::store::Store::load(&dir.path().join("config")).data.paused);
    }

    /// ★ PO 3 (FD-18, B5): the "Pause AI apps" key is a Rust hotkey
    /// action, so it pauses with no UI at all (the UI blocked or hung):
    /// the key maps to `pauseAgents`, the handler pauses, saves, emits
    /// `ag-state` once, and the next agent call gets `paused`. A second
    /// press changes nothing. Positive half: before the key, the same call
    /// runs. (Guard: `pauseAgents` in `HOTKEY_ACTIONS` and its
    /// `on_shortcut` arm; old code had the action in the UI only.)
    #[test]
    fn pause_hotkey_pauses_with_the_ui_blocked() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let a = agents(dir.path());
        let mut hk = crate::settings::Hotkeys::default();
        assert!(hk.set("pauseAgents", "CommandOrControl+Alt+Shift+P"), "a hotkey action");
        assert!(crate::settings::HOTKEY_ACTIONS.contains(&"pauseAgents"));
        let sc: tauri_plugin_global_shortcut::Shortcut = "CommandOrControl+Alt+Shift+P".parse().unwrap();
        assert_eq!(crate::hotkeys::action_for(&hk, &sc), Some("pauseAgents"));
        let fired = Arc::new(AtomicUsize::new(0));
        let f = fired.clone();
        a.server.ctx.set_on_change(Box::new(move || {
            f.fetch_add(1, Ordering::SeqCst);
        }));
        let conn = crate::mcp::dispatch::Conn {
            raw: "Helper".into(),
            child_id: "a".repeat(32),
            gen: 0,
        };
        let call =
            || crate::mcp::dispatch::agent_dispatch(&a.server.ctx, &conn, "runs_list", serde_json::json!({}), None);
        assert!(call().is_ok(), "runs before the key");
        let before = fired.load(Ordering::SeqCst);
        assert!(pause_from_hotkey(&a).unwrap(), "paused now");
        assert_eq!(fired.load(Ordering::SeqCst), before + 1, "ag-state once");
        assert!(
            crate::mcp::store::Store::load(&dir.path().join("config")).data.paused,
            "saved"
        );
        match call() {
            Err(crate::mcp::dispatch::Refusal::Code(e)) => assert_eq!(e.code, testmate_core::mcp::McpCode::Paused),
            other => panic!("{other:?}"),
        }
        assert!(!pause_from_hotkey(&a).unwrap(), "already paused");
        assert_eq!(fired.load(Ordering::SeqCst), before + 1, "the key only pauses");
    }
}
