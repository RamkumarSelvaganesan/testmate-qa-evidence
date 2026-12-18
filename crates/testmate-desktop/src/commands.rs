//! Tauri commands: the only way the UI reaches the machine. The UI passes
//! run IDs, step IDs and form values; every path is chosen here (the file
//! dialog runs in Rust). Window and hotkey changes for the capture bar live
//! here too, so the UI cannot leave hotkeys registered by mistake.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Size, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use testmate_core::host::{CaptureRequest, CapturedImage, Capturer};
use testmate_core::precheck::{self, CheckId, Status, Summary};
use testmate_core::run::ResultInput;

use crate::capture::{CaptureError, ScreenCapturer};
use crate::clock::SystemClock;
use crate::probes;
use crate::selftest::{SAMPLE_CSV, SAMPLE_TXT};
use crate::session::{
    parse_category, parse_status, AppError, AppResult, CaptureOutcome, Engine, EnvView, ExportResult, ImportView,
    RecentRun, RunView, StartRequest,
};
use crate::storage::write_file_atomic;

/// Capture hotkey (PRD Hotkeys).
pub const CAPTURE_KEY: &str = "CommandOrControl+Shift+F8";
/// Show or hide bar hotkey (PRD Hotkeys).
pub const BAR_KEY: &str = "CommandOrControl+Shift+F7";
/// Event the UI listens to for hotkey captures.
pub const CAPTURE_EVENT: &str = "capture-result";
const MAIN: &str = "main";
const FIRST_RUN_FLAG: &str = "precheck-passed";

/// Shared state: the engine and the app's clock.
pub struct AppState {
    pub engine: Mutex<Engine>,
    pub clock: SystemClock,
    pub config_dir: PathBuf,
}

fn lock(state: &AppState) -> MutexGuard<'_, Engine> {
    state.engine.lock().unwrap_or_else(|p| p.into_inner())
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// `CommandOrControl+Shift+F8` → `⌘⇧F8` on macOS, `Ctrl+Shift+F8` elsewhere.
pub fn key_label(key: &str) -> String {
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
pub struct Row {
    check: precheck::Check,
    status: Status,
    /// A second button next to Fix, e.g. "Reset permission" for a stale macOS entry.
    secondary_fix: Option<SecondaryFix>,
}

/// A second pre-check action with its button label.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryFix {
    label: &'static str,
    #[serde(flatten)]
    fix: precheck::Fix,
}

/// The pre-check result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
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
pub fn precheck_report(app: &AppHandle) -> Report {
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
pub async fn precheck_run(app: AppHandle) -> Report {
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
pub async fn precheck_fix(app: AppHandle, id: CheckId, secondary: Option<bool>) -> Result<String, String> {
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
pub fn precheck_passed(state: tauri::State<'_, AppState>) -> AppResult<()> {
    write_file_atomic(&state.config_dir.join(FIRST_RUN_FLAG), b"1\n", true)?;
    Ok(())
}

// ---------------------------------------------------------------- start-up

/// `app_state`: what the UI needs at start-up.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateView {
    first_launch: bool,
    required_failing: bool,
    tester: String,
    recent_runs: Vec<RecentRun>,
}

/// The OS user name, the default tester (EC-3.07).
pub fn os_user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default()
}

/// Start-up facts: first launch, whether a Required check fails now, recent runs.
#[tauri::command]
pub async fn app_state(app: AppHandle) -> AppResult<AppStateView> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let required_failing = !precheck_report(&a).summary.ready;
        let state = a.state::<AppState>();
        let mut recent_runs = lock(&state).list_runs();
        recent_runs.truncate(10);
        AppStateView {
            first_launch: !state.config_dir.join(FIRST_RUN_FLAG).exists(),
            required_failing,
            tester: os_user(),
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
pub enum WindowMode {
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
pub fn set_window_mode(app: &AppHandle, mode: WindowMode) -> tauri::Result<()> {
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
pub fn window_mode(app: AppHandle, mode: WindowMode) -> AppResult<()> {
    set_window_mode(&app, mode).map_err(|e| AppError::Other(e.to_string()))
}

fn shortcut(key: &str) -> Option<Shortcut> {
    key.parse::<Shortcut>().ok()
}

/// Register the run hotkeys and show the bar. A key taken by another app is
/// reported, never silent (AC-M04.N1).
fn enter_run_mode(app: &AppHandle) -> Option<String> {
    let _ = set_window_mode(app, WindowMode::Bar);
    let gs = app.global_shortcut();
    let mut taken = Vec::new();
    for key in [CAPTURE_KEY, BAR_KEY] {
        match shortcut(key) {
            Some(s) if gs.is_registered(s) => {}
            Some(s) => {
                if gs.register(s).is_err() {
                    taken.push(key_label(key));
                }
            }
            None => taken.push(key_label(key)),
        }
    }
    (!taken.is_empty()).then(|| {
        format!(
            "Hotkey in use by another app: {}. Use the bar buttons instead.",
            taken.join(", ")
        )
    })
}

/// Release the run hotkeys and restore the full window.
fn leave_run_mode(app: &AppHandle) {
    let gs = app.global_shortcut();
    for key in [CAPTURE_KEY, BAR_KEY] {
        if let Some(s) = shortcut(key) {
            if gs.is_registered(s) {
                let _ = gs.unregister(s);
            }
        }
    }
    let _ = set_window_mode(app, WindowMode::Full);
}

/// Called by the global-shortcut plugin for every key event. Hotkey
/// captures run in Rust; the UI sees them through `run_view` polling (and
/// the `capture-result` event).
pub fn on_shortcut(app: &AppHandle, sc: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }
    if shortcut(CAPTURE_KEY).is_some_and(|k| k.id() == sc.id()) {
        let app = app.clone();
        std::thread::spawn(move || {
            let payload = match do_capture(&app) {
                Ok(o) => serde_json::json!({ "ok": true, "outcome": o }),
                Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }),
            };
            let _ = app.emit(CAPTURE_EVENT, payload);
        });
    } else if shortcut(BAR_KEY).is_some_and(|k| k.id() == sc.id()) {
        if let Some(w) = main_window(app) {
            if w.is_visible().unwrap_or(false) {
                let _ = w.hide();
            } else {
                let _ = w.show();
            }
        }
    }
}

fn with_notice(mut v: RunView, notice: Option<String>) -> RunView {
    if v.notice.is_none() {
        v.notice = notice;
    }
    v
}

// ---------------------------------------------------------------- run setup

/// `import_open`: native file dialog (in Rust), then import (M1). `None` = cancelled.
#[tauri::command]
pub async fn import_open(app: AppHandle) -> AppResult<Option<ImportView>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let picked = a
            .dialog()
            .file()
            .set_title("Open test cases")
            .add_filter("Test cases", &["xlsx", "csv", "txt", "md"])
            .blocking_pick_file();
        let Some(fp) = picked else {
            return Ok(None);
        };
        let path = fp.into_path().map_err(|e| AppError::Other(e.to_string()))?;
        let state = a.state::<AppState>();
        let mut eng = lock(&state);
        eng.import_file(&path).map(Some)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `samples_open`: copy the sample files to the results folder and open it.
#[tauri::command]
pub fn samples_open(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<String> {
    let dir = lock(&state).results_dir().join("Sample files");
    write_file_atomic(&dir.join("TC-014.csv"), SAMPLE_CSV.as_bytes(), true)?;
    write_file_atomic(&dir.join("TC-014.txt"), SAMPLE_TXT.as_bytes(), true)?;
    let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
    Ok(dir.display().to_string())
}

/// `run_start`: `caseId: null` is a Quick run. Switches to the bar.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn run_start(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    case_id: Option<String>,
    tester: Option<String>,
    env: Option<EnvView>,
    jira_key: Option<String>,
    title: Option<String>,
) -> AppResult<RunView> {
    let req = StartRequest {
        case_id,
        tester: tester.unwrap_or_default(),
        env: env.unwrap_or_default(),
        jira_key,
        title,
    };
    let run = lock(&state).start(req)?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `run_resume`: open a run from Recent runs; the bar if active, else full.
#[tauri::command]
pub fn run_resume(app: AppHandle, state: tauri::State<'_, AppState>, run_id: String) -> AppResult<RunView> {
    let run = lock(&state).open(&run_id)?;
    if run.state == "active" {
        let warn = enter_run_mode(&app);
        Ok(with_notice(run, warn))
    } else {
        let _ = set_window_mode(&app, WindowMode::Full);
        Ok(run)
    }
}

/// `run_view`: the open run, if any.
#[tauri::command]
pub fn run_view(state: tauri::State<'_, AppState>) -> Option<RunView> {
    lock(&state).current()
}

// ---------------------------------------------------------------- capture

/// Hides the window around the capture so the app never appears in
/// evidence (AC-M05.2). A window already hidden (hotkey) stays hidden.
struct HidingCapturer<'a> {
    window: Option<WebviewWindow>,
    inner: ScreenCapturer<'a>,
}

impl Capturer for HidingCapturer<'_> {
    type Error = CaptureError;

    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        // Refuse before hiding or touching the capture API (no system prompt mid-test).
        self.inner.ready()?;
        let was_visible = self.window.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false));
        if was_visible {
            if let Some(w) = &self.window {
                let _ = w.hide();
                // Wait until the window is really gone (up to 500 ms), then let
                // the compositor finish its fade.
                let start = std::time::Instant::now();
                while w.is_visible().unwrap_or(false) && start.elapsed() < Duration::from_millis(500) {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
        let result = self.inner.capture(req);
        if was_visible {
            if let Some(w) = &self.window {
                let _ = w.show();
            }
        }
        result
    }
}

/// Capture from the bar button or the hotkey.
pub fn do_capture(app: &AppHandle) -> AppResult<CaptureOutcome> {
    let state = app.state::<AppState>();
    let clock = state.clock;
    let mut cap = HidingCapturer {
        window: main_window(app),
        inner: ScreenCapturer::new(&clock).with_cursor(probes::cursor_point(app)),
    };
    let mut eng = lock(&state);
    eng.capture(&mut cap)
}

/// `run_capture`: bar button.
#[tauri::command]
pub async fn run_capture(app: AppHandle) -> AppResult<CaptureOutcome> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || do_capture(&a))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

// ---------------------------------------------------------------- results

/// `run_set_status`: Pass / Fail / Blocked / Skip. Core validation errors
/// come back as the error string.
#[tauri::command]
pub fn run_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    lock(&state).set_status(&step_id, status, input)
}

/// `step_edit`: set a step name from the Quick-run bar or Review.
#[tauri::command]
pub fn step_edit(state: tauri::State<'_, AppState>, step_id: String, text: String) -> AppResult<RunView> {
    lock(&state).edit_step(&step_id, &text)
}

/// `review_set_status`: correct a status in Review; `notRun` is refused.
#[tauri::command]
pub fn review_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    lock(&state).correct_status(&step_id, status, input)
}

/// `run_go`: ‹ › navigation.
#[tauri::command]
pub fn run_go(state: tauri::State<'_, AppState>, index: usize) -> AppResult<RunView> {
    lock(&state).navigate(index)
}

/// `run_retry`: new attempt on the current step.
#[tauri::command]
pub fn run_retry(state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    lock(&state).retry_step()
}

/// `run_add_step`: add a step after `afterStepId` (or the current step).
/// An ended run is reopened first and the window goes back to the bar.
#[tauri::command]
pub fn run_add_step(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
    after_step_id: Option<String>,
) -> AppResult<RunView> {
    let (was_active, v) = {
        let mut eng = lock(&state);
        let was_active = eng.current().is_some_and(|r| r.state == "active");
        (was_active, eng.add_step_after(&text, after_step_id.as_deref())?)
    };
    if was_active {
        Ok(v)
    } else {
        let warn = enter_run_mode(&app);
        Ok(with_notice(v, warn))
    }
}

/// `run_reopen`: continue testing an ended run (Review). Bar mode.
#[tauri::command]
pub fn run_reopen(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let v = lock(&state).reopen()?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(v, warn))
}

/// `run_stop`: from the bar (`null`) or the Fail panel (the step number).
#[tauri::command]
pub fn run_stop(app: AppHandle, state: tauri::State<'_, AppState>, from_fail_at: Option<usize>) -> AppResult<RunView> {
    let v = lock(&state).stop(from_fail_at)?;
    leave_run_mode(&app);
    Ok(v)
}

/// `run_finish`: window back to full mode.
#[tauri::command]
pub fn run_finish(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let v = lock(&state).finish()?;
    leave_run_mode(&app);
    Ok(v)
}

// ---------------------------------------------------------------- review, export, done

/// `evidence_thumb`: PNG data URL, at most 320 px wide.
#[tauri::command]
pub async fn evidence_thumb(app: AppHandle, evidence_id: String) -> AppResult<String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let eng = lock(&state);
        eng.thumbnail(&evidence_id)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `evidence_remove`: remove an image (Review); the file stays.
#[tauri::command]
pub fn evidence_remove(state: tauri::State<'_, AppState>, evidence_id: String) -> AppResult<RunView> {
    lock(&state).remove_image(&evidence_id)
}

/// `export_run` (M8): first with `false`; after the Not run prompt with `true`.
#[tauri::command]
pub async fn export_run(app: AppHandle, confirm_not_run: bool) -> AppResult<ExportResult> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut eng = lock(&state);
        eng.export(confirm_not_run)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `open_output`: open the last export's folder or PDF report in the OS.
#[tauri::command]
pub fn open_output(app: AppHandle, state: tauri::State<'_, AppState>, what: String) -> AppResult<()> {
    let (folder, pdf) = lock(&state).output_of_current()?;
    let target = if what == "report" { pdf } else { folder };
    app.opener()
        .open_path(target.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(format!("{}: {e}", target.display())))
}

/// `retest_start`: a new run linked to this one, straight into the bar.
#[tauri::command]
pub fn retest_start(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let run = lock(&state).retest()?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `go_home`: drop the open run from memory (files stay), full window.
#[tauri::command]
pub fn go_home(app: AppHandle, state: tauri::State<'_, AppState>) {
    lock(&state).close();
    leave_run_mode(&app);
}
