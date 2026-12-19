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
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Size, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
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
    parse_category, parse_status, AppError, AppResult, CaptureOutcome, Engine, EnvView, ExportResult, ImportView,
    RecentRun, RunView, StartRequest,
};
use crate::settings::{CaptureChoice, RegionMode, SavedRegion};
use crate::storage::write_file_atomic;

/// Event the UI listens to for hotkey captures.
pub(crate) const CAPTURE_EVENT: &str = "capture-result";
const MAIN: &str = "main";
pub(crate) const FIRST_RUN_FLAG: &str = "precheck-passed";

/// Shared state: the engine and the app's clock.
pub(crate) struct AppState {
    pub engine: Mutex<Engine>,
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
            Row {
                check,
                status,
                secondary_fix,
            }
        })
        .collect();
    Report {
        platform,
        os: os_info::get().to_string(),
        rows,
        summary,
    }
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
}

/// Mark runs waiting in the Jira queue as `queued` (the "Not uploaded" chip).
pub(crate) fn with_jira_state(state: &AppState, mut runs: Vec<RecentRun>) -> Vec<RecentRun> {
    let q = state.jira.queue();
    for r in &mut runs {
        if let Some(item) = q.get(&r.run_id.to_string()) {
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
        let required_failing = !precheck_report(&a).summary.ready;
        let state = a.state::<AppState>();
        let mut recent_runs = lock(&state).list_runs();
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

const BAR_W: f64 = 480.0;
const BAR_H: f64 = 120.0;
const PANEL_H: f64 = 360.0;

/// Place the window bottom-centre of its monitor's work area.
fn place_bottom(w: &WebviewWindow, height: f64) -> tauri::Result<()> {
    w.set_size(LogicalSize::new(BAR_W, height))?;
    if let Some(m) = w.current_monitor()? {
        let s = m.scale_factor();
        let area = m.work_area();
        let (ax, ay) = (f64::from(area.position.x) / s, f64::from(area.position.y) / s);
        let (aw, ah) = (f64::from(area.size.width) / s, f64::from(area.size.height) / s);
        w.set_position(LogicalPosition::new(ax + (aw - BAR_W) / 2.0, ay + ah - height - 24.0))?;
    }
    Ok(())
}

/// Switch the main window layout.
pub(crate) fn set_window_mode(app: &AppHandle, mode: WindowMode) -> tauri::Result<()> {
    let Some(w) = main_window(app) else {
        return Ok(());
    };
    match mode {
        WindowMode::Bar | WindowMode::Panel => {
            w.set_min_size(None::<Size>)?;
            w.set_decorations(false)?;
            w.set_resizable(false)?;
            w.set_always_on_top(true)?;
            place_bottom(&w, if mode == WindowMode::Bar { BAR_H } else { PANEL_H })?;
            w.show()?;
            if mode == WindowMode::Panel {
                // The Fail panel and reason prompts take keyboard focus (Capture bar: focus rule).
                w.set_focus()?;
            }
        }
        WindowMode::Full => {
            w.set_always_on_top(false)?;
            w.set_decorations(true)?;
            w.set_resizable(true)?;
            w.set_size(LogicalSize::new(920.0, 680.0))?;
            w.set_min_size(Some(Size::Logical(LogicalSize::new(720.0, 520.0))))?;
            w.center()?;
            w.show()?;
            w.set_focus()?;
        }
    }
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

fn toggle_bar(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
        }
    }
}

/// Show the bar with keyboard focus (Result menu, Focus bar), remembering
/// the window that had focus so Esc can give it back.
fn focus_bar(app: &AppHandle) {
    let state = app.state::<AppState>();
    crate::prefs::keys(&state).previous = crate::hotkeys::focus::remember();
    if let Some(w) = main_window(app) {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Capture in a thread and tell the UI (`capture-result`).
fn capture_in_background(app: &AppHandle, region: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let out = if region {
            region_by_setting(&app)
        } else {
            do_capture(&app, None)
        };
        let payload = match out {
            Ok(None) => return, // region selection cancelled
            Ok(Some(o)) => serde_json::json!({ "ok": true, "outcome": o }),
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }),
        };
        let _ = app.emit(CAPTURE_EVENT, payload);
    });
}

/// Called by the global-shortcut plugin for every key event (spec J4).
/// Capture, Region and Show or hide bar act here; the other actions go to
/// the UI as `hotkey {action}`.
pub(crate) fn on_shortcut(app: &AppHandle, sc: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }
    let st = app.state::<AppState>();
    let hk = crate::prefs::prefs(&st).merged.settings.hotkeys.clone();
    let Some(action) = crate::hotkeys::action_for(&hk, sc) else {
        return;
    };
    let in_run = lock(&st).recording_run().is_some();
    match action {
        "capture" if crate::prefs::key_check_pending(&st) => crate::prefs::emit_key_check(app),
        "capture" | "region" if !in_run => {}
        "capture" => capture_in_background(app, false),
        "region" => capture_in_background(app, true),
        "showHideBar" => toggle_bar(app),
        "resultMenu" | "focusBar" => {
            focus_bar(app);
            crate::prefs::emit_action(app, action);
        }
        other => crate::prefs::emit_action(app, other),
    }
}

fn with_notice(mut v: RunView, notice: Option<String>) -> RunView {
    if v.notice.is_none() {
        v.notice = notice;
    }
    v
}

pub(crate) mod api;
pub(crate) mod capture;
pub(crate) mod links;
pub(crate) mod region;
pub(crate) mod review;
pub(crate) mod run;
pub(crate) mod settings;

pub(crate) use api::{bundled_extension, extension_dir};
use capture::{do_capture, hide_main, screen_capturer, show_main};
use region::{region_by_setting, RegionSession};
