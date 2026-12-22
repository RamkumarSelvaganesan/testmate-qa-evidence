//! Tauri commands: the only way the UI reaches the machine. The UI passes
//! run IDs, step IDs and form values; every path is chosen here (the file
//! dialog runs in Rust). Window and hotkey changes for the capture bar live
//! here too, so the UI cannot leave hotkeys registered by mistake.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Deserialize;
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use testmate_core::host::{CaptureRequest, CapturedImage, Capturer, RegionRef};
use testmate_core::model::{CaptureMode, Rect};
use testmate_core::precheck::{self, CheckId, Status, Summary};
use testmate_core::run::ResultInput;

use crate::capture::{CaptureError, Frozen, Prepared, ScreenCapturer};
use crate::clock::SystemClock;
use crate::probes;
use crate::selftest::{SAMPLE_CSV, SAMPLE_TXT};
use crate::session::{
    parse_category, parse_status, trash_word, AppError, AppResult, CaptureOutcome, DeleteError, Engine, EnvView,
    ExportResult, ImportView, RecentRun, RunView, StartRequest,
};
use crate::settings::{CaptureChoice, RegionMode, SavedRegion};
use crate::storage::write_file_atomic;

/// Event the UI listens to for hotkey captures.
pub(crate) const CAPTURE_EVENT: &str = "capture-result";
const MAIN: &str = "main";
pub(crate) const FIRST_RUN_FLAG: &str = "precheck-passed";

/// Shared state: the engine and the app's clock.
pub(crate) struct AppState {
    /// Shared with the AI apps dispatcher (`mcp::dispatch::Ctx`).
    pub engine: std::sync::Arc<Mutex<Engine>>,
    pub clock: SystemClock,
    pub config_dir: PathBuf,
    /// Config levels and the user file (spec J5).
    pub prefs: Mutex<crate::prefs::Prefs>,
    /// Hotkey registration state (spec J4).
    pub keys: Mutex<crate::prefs::Keys>,
    /// Jira upload, token store and queue (spec J2).
    pub jira: std::sync::Arc<crate::jira::flow::JiraService>,
    /// The region selection in progress (H2).
    pub region: Mutex<Option<RegionSession>>,
    /// The last region box, for Enter-to-reuse (AC-M05.4). Memory only.
    pub last_region: Mutex<Option<RegionRef>>,
}

pub(crate) fn lock(state: &AppState) -> MutexGuard<'_, Engine> {
    state.engine.lock().unwrap_or_else(|p| p.into_inner())
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// `CommandOrControl+Shift+F8` → `⌘⇧F8` on macOS, `Ctrl+Shift+F8` elsewhere.
pub(crate) fn key_label(key: &str) -> String {
    if cfg!(target_os = "macos") {
        key.replace("CommandOrControl+", "⌘").replace("Shift+", "⇧")
    } else {
        key.replace("CommandOrControl", "Ctrl")
    }
}

// ---------------------------------------------------------------- pre-check

/// One row of the pre-check screen.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Row {
    check: precheck::Check,
    status: Status,
    /// A second button next to Fix, e.g. "Reset permission" for a stale macOS entry.
    secondary_fix: Option<SecondaryFix>,
}

/// A second pre-check action with its button label.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecondaryFix {
    label: &'static str,
    #[serde(flatten)]
    fix: precheck::Fix,
}

/// The pre-check result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    platform: precheck::Platform,
    os: String,
    rows: Vec<Row>,
    summary: Summary,
}

fn current_platform() -> precheck::Platform {
    if cfg!(target_os = "windows") {
        precheck::Platform::Windows
    } else {
        precheck::Platform::MacOs
    }
}

/// Probe every check for this machine.
pub(crate) fn precheck_report(app: &AppHandle) -> Report {
    let platform = current_platform();
    let checks = precheck::checks_for(platform);
    let ctx = probes::Context::new(app);
    let results: Vec<(CheckId, Status)> = checks.iter().map(|c| (c.id, ctx.probe(c.id))).collect();
    let summary = precheck::summarize(&checks, &results);
    let rows = checks
        .into_iter()
        .zip(results)
        .map(|(mut check, (_, mut status))| {
            let mut secondary_fix = None;
            // macOS reports a new Screen Recording grant only after a restart (see probes).
            if check.id == CheckId::ScreenRecordingPermission
                && probes::screen_restart_pending()
                && !matches!(status, Status::Ok { .. })
            {
                check.fix = precheck::Fix::Restart;
                status = Status::NeedsAction {
                    detail: "Turned it on? Restart Testmate QA Evidence to apply it. Already on in the list but still not working? Click Reset permission.".into(),
                };
                secondary_fix = Some(SecondaryFix {
                    label: "Reset permission",
                    fix: precheck::Fix::AppAction {
                        action: "resetScreenPermission",
                    },
                });
            }
            // A folder that cannot be created or written: the probe already
            // tried to create it, so the one useful action is to pick
            // another folder (P18, N1).
            if check.id == CheckId::OutputFolderWritable && !status.passed() {
                check.fix = precheck::Fix::AppAction {
                    action: "chooseOutputFolder",
                };
            }
            Row {
                check,
                status,
                secondary_fix,
            }
        })
        .collect();
    Report {
        platform,
        os: probes::os_label(),
        rows,
        summary,
    }
}

/// True when every Required check passes. Start-up (`app_state`) probes
/// only these, so it registers no hotkeys and reads no browsers (P10).
pub(crate) fn required_ready(app: &AppHandle) -> bool {
    let checks = precheck::required_checks(current_platform());
    let ctx = probes::Context::new(app);
    let results: Vec<(CheckId, Status)> = checks.iter().map(|c| (c.id, ctx.probe(c.id))).collect();
    precheck::summarize(&checks, &results).ready
}

/// Run every check for this machine.
#[tauri::command]
pub(crate) async fn precheck_run(app: AppHandle) -> Report {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || precheck_report(&a))
        .await
        .unwrap_or_else(|_| Report {
            platform: current_platform(),
            os: String::new(),
            rows: Vec::new(),
            summary: Summary::default(),
        })
}

/// Run the fix for one check. Returns a message for the tester.
#[tauri::command]
pub(crate) async fn precheck_fix(app: AppHandle, id: CheckId, secondary: Option<bool>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ctx = probes::Context::new(&app);
        if secondary.unwrap_or(false) {
            ctx.secondary_fix(id)
        } else {
            ctx.fix(id)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `precheck_passed`: remember that the first-launch pre-check was passed.
#[tauri::command]
pub(crate) fn precheck_passed(state: tauri::State<'_, AppState>) -> AppResult<()> {
    write_file_atomic(&state.config_dir.join(FIRST_RUN_FLAG), b"1\n", true)?;
    Ok(())
}

// ---------------------------------------------------------------- start-up

/// `app_state`: what the UI needs at start-up.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppStateView {
    first_launch: bool,
    required_failing: bool,
    tester: String,
    recent_runs: Vec<RecentRun>,
    /// Every run on disk; more than `recent_runs` when older runs exist,
    /// so Home can offer "Show all runs" (F02-4).
    total_runs: usize,
    /// "Trash" or "Recycle Bin" (F02-P2-5), for the delete dialog and toast.
    trash_name: &'static str,
}

/// Mark runs waiting in the Jira queue as `queued` (the "Not uploaded" chip).
pub(crate) fn with_jira_state(state: &AppState, mut runs: Vec<RecentRun>) -> Vec<RecentRun> {
    let q = state.jira.queue();
    for r in &mut runs {
        // An upload in flight shows as busy, not as "Not uploaded".
        if let Some(item) = q.get(&r.run_id.to_string()).filter(|i| !i.in_flight) {
            r.jira.issue_key = item.issue_key.clone();
            r.jira.state = "queued";
        }
    }
    runs
}

/// The OS user name, the default tester (EC-3.07).
pub(crate) fn os_user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default()
}

/// Start-up facts: first launch, whether a Required check fails now, recent runs.
#[tauri::command]
pub(crate) async fn app_state(app: AppHandle) -> AppResult<AppStateView> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let required_failing = !required_ready(&a);
        let state = a.state::<AppState>();
        let mut recent_runs = lock(&state).list_runs();
        let total_runs = recent_runs.len();
        recent_runs.truncate(10);
        let recent_runs = with_jira_state(&state, recent_runs);
        AppStateView {
            first_launch: !state.config_dir.join(FIRST_RUN_FLAG).exists(),
            required_failing,
            tester: {
                let t = lock(&state).settings().tester.trim().to_string();
                if t.is_empty() {
                    os_user()
                } else {
                    t
                }
            },
            recent_runs,
            total_runs,
            trash_name: trash_word(),
        }
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))
}

// ---------------------------------------------------------------- window modes

/// Window layouts: the app window, the capture bar, the bar with a panel open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WindowMode {
    Full,
    Bar,
    Panel,
}

/// Switch the main window layout: the full window, the bar, or the bar
/// with the Fail panel open. The bar is non-activating and keeps its place
/// (see [`crate::bar_window`]). Protection follows at once, so a run-only
/// "Show Testmate in screen shares" ends with its run.
pub(crate) fn set_window_mode(app: &AppHandle, mode: WindowMode) -> tauri::Result<()> {
    let Some(w) = main_window(app) else {
        return Ok(());
    };
    crate::bar_window::switch(app, &w, mode)?;
    capture::apply_effective(app);
    Ok(())
}

/// `window_mode`: the UI asks for Panel while a prompt is open.
#[tauri::command]
pub(crate) fn window_mode(app: AppHandle, mode: WindowMode) -> AppResult<()> {
    set_window_mode(&app, mode).map_err(|e| AppError::Other(e.to_string()))
}

/// Show the bar for a run. The hotkeys stay registered from start-up; a
/// key another app holds is reported, never silent (AC-M04.N1).
fn enter_run_mode(app: &AppHandle) -> Option<String> {
    let _ = set_window_mode(app, WindowMode::Bar);
    let state = app.state::<AppState>();
    let hk = crate::prefs::prefs(&state).merged.settings.hotkeys.clone();
    let conflicts = crate::prefs::keys(&state).conflicts.clone();
    let taken: Vec<String> = ["capture", "showHideBar"]
        .into_iter()
        .filter(|a| conflicts.contains(*a))
        .filter_map(|a| hk.get(a).map(key_label))
        .collect();
    (!taken.is_empty()).then(|| {
        format!(
            "Hotkey in use by another app: {}. Use the bar buttons instead.",
            taken.join(", ")
        )
    })
}

/// Restore the full window.
fn leave_run_mode(app: &AppHandle) {
    let _ = set_window_mode(app, WindowMode::Full);
}

/// Show or hide bar: shown again without taking the keyboard (F06-N2).
fn toggle_bar(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            crate::bar_window::reshow(app, &w);
        }
    }
}

/// Show the bar with keyboard focus (Result menu, Focus bar), remembering
/// the window that had focus so Esc can give it back.
fn focus_bar(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        crate::bar_window::take_focus(app, &w);
    }
}

/// `bar_take_focus`: a text field in the bar (the Quick-run step name, Add
/// step) needs the keyboard. The bar never takes it on a plain click; it is
/// given back with `bar_release_focus`.
#[tauri::command]
pub(crate) fn bar_take_focus(app: AppHandle) {
    focus_bar(&app);
}

/// Event: the Capture or Region key with no run open (PRD EC-4.01). The UI
/// asks "Start a quick run?"; nothing is captured until the tester says Start.
pub(crate) const CAPTURE_NO_RUN_EVENT: &str = "capture-no-run";

/// Show the window with focus (remembering the app under test, so the
/// answer can give focus back) and ask to start a quick run.
fn ask_quick_run(app: &AppHandle, action: &str) {
    focus_bar(app);
    let _ = app.emit(CAPTURE_NO_RUN_EVENT, serde_json::json!({ "action": action }));
}

/// Called by the global-shortcut plugin for every key event (spec J4).
/// Capture, Region and Show or hide bar act here; the other actions go to
/// the UI as `hotkey {action}`. A key held down acts once (EC-4.18).
pub(crate) fn on_shortcut(app: &AppHandle, sc: &Shortcut, state: ShortcutState) {
    let st = app.state::<AppState>();
    let hk = crate::prefs::prefs(&st).merged.settings.hotkeys.clone();
    let Some(action) = crate::hotkeys::action_for(&hk, sc) else {
        return;
    };
    if state != ShortcutState::Pressed {
        queue::keys().release(action);
        return;
    }
    if !queue::keys().press(action, std::time::Instant::now()) {
        return; // auto-repeat of a key still held
    }
    let in_run = lock(&st).recording_run().is_some();
    match action {
        "capture" if crate::prefs::key_check_pending(&st) => crate::prefs::emit_key_check(app),
        "capture" | "region" if !in_run => ask_quick_run(app, action),
        "capture" => queue::hotkey(app, false),
        "region" => queue::hotkey(app, true),
        "showHideBar" => toggle_bar(app),
        // Pause works in Rust, so a busy or hung UI can't hold it up (B5,
        // FD-18); the UI only reflects `ag-state`.
        "pauseAgents" => {
            let Some(agents) = app.try_state::<agents::Agents>() else {
                return;
            };
            match agents::pause_from_hotkey(&agents) {
                // The UI only says so; `ag-state` already went out.
                Ok(true) => crate::prefs::emit_action(app, "pauseAgents"),
                Ok(false) => crate::prefs::emit_action(app, "pauseAgentsAlready"),
                Err(e) => eprintln!("pause AI apps: {e}"),
            }
        }
        "resultMenu" | "focusBar" => {
            focus_bar(app);
            crate::prefs::emit_action(app, action);
        }
        other => crate::prefs::emit_action(app, other),
    }
}

/// Add a one-time warning (a hotkey in use) to the view's notice: both are
/// shown, the restore notice first (F12-8).
fn with_notice(mut v: RunView, notice: Option<String>) -> RunView {
    v.notice = join_notices(v.notice.take(), notice);
    v
}

fn join_notices(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod notice_tests {
    /// ★ F12-8: a hotkey warning no longer replaces the restore notice.
    #[test]
    fn restore_notice_and_hotkey_warning_are_both_kept_f12_8() {
        let j = super::join_notices(Some("Run restored.".into()), Some("Hotkey in use.".into()));
        assert_eq!(j.as_deref(), Some("Run restored. Hotkey in use."));
        assert_eq!(super::join_notices(None, Some("b".into())).as_deref(), Some("b"));
        assert_eq!(super::join_notices(None, None), None);
    }
}

pub(crate) mod agents;
pub(crate) mod api;
pub(crate) mod capture;
pub(crate) mod cli;
pub(crate) mod links;
pub(crate) mod queue;
pub(crate) mod region;
pub(crate) mod review;
pub(crate) mod run;
pub(crate) mod settings;
pub(crate) mod verify;

pub(crate) use api::{bundled_extension, extension_dir};
use capture::{do_capture, hide_main, screen_capturer, show_main};
use region::{region_by_setting, RegionSession};
