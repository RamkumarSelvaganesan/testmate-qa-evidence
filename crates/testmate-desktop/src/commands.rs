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
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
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
use crate::settings::{CaptureChoice, RegionMode, SavedRegion, Settings};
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
    /// Why `testmate.yml` could not be used at start-up (AC-M11.N1); cleared on save.
    pub settings_error: Mutex<Option<String>>,
    /// The region selection in progress (H2).
    pub region: Mutex<Option<RegionSession>>,
    /// The last region box, for Enter-to-reuse (AC-M05.4). Memory only.
    pub last_region: Mutex<Option<RegionRef>>,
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
            let payload = match do_capture(&app, None) {
                Ok(None) => return, // region selection cancelled
                Ok(Some(o)) => serde_json::json!({ "ok": true, "outcome": o }),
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

/// Hide the main window (bar) and wait until it is really gone. Returns
/// whether it was visible, so it can be shown again.
fn hide_main(app: &AppHandle) -> bool {
    let Some(w) = main_window(app) else { return false };
    // Kept out of captures only while Testmate itself captures, so system
    // screenshots and screen sharing still show the app the rest of the time.
    let _ = w.set_content_protected(true);
    let was_visible = w.is_visible().unwrap_or(false);
    if was_visible {
        let _ = w.hide();
        // Wait until the window is really gone (up to 500 ms), then let the
        // compositor finish its fade.
        let start = std::time::Instant::now();
        while w.is_visible().unwrap_or(false) && start.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    std::thread::sleep(Duration::from_millis(150));
    was_visible
}

fn show_main(app: &AppHandle, was_visible: bool) {
    if let Some(w) = main_window(app) {
        if was_visible {
            let _ = w.show();
        }
        let _ = w.set_content_protected(false);
    }
}

/// Hides the bar while the inner capturer runs (AC-M05.2).
struct HidingCapturer<'a> {
    app: AppHandle,
    inner: ScreenCapturer<'a>,
}

impl Capturer for HidingCapturer<'_> {
    type Error = CaptureError;

    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        // Refuse before hiding or touching the capture API (no system prompt mid-test).
        self.inner.ready()?;
        let was_visible = hide_main(&self.app);
        let result = self.inner.capture(req);
        show_main(&self.app, was_visible);
        result
    }
}

fn screen_capturer<'a>(app: &AppHandle, clock: &'a SystemClock) -> ScreenCapturer<'a> {
    let screen = lock(&app.state::<AppState>()).settings().capture_screen;
    ScreenCapturer::new(clock)
        .with_cursor(probes::cursor_point(app))
        .with_screen(screen, main_window(app).and_then(|w| probes::window_centre(&w)))
}

/// Capture from the bar button or the hotkey. `mode`: `"full"`, `"region"`,
/// or `None` for the Settings choice ("Ask each time" without an answer
/// takes full screen). `None` when a region selection was cancelled.
pub fn do_capture(app: &AppHandle, mode: Option<&str>) -> AppResult<Option<CaptureOutcome>> {
    let state = app.state::<AppState>();
    // `fixed`: the Settings choice "Same region every time" applies. An
    // explicit "region" (⋯ Region, the Ask answer) always draws a new box.
    let (region, fixed) = match mode {
        Some("region") => (true, false),
        Some("full") => (false, false),
        Some(other) => return Err(AppError::Other(format!("Unknown capture mode: {other}"))),
        None => {
            let eng = lock(&state);
            let s = eng.settings();
            let region = s.capture_mode == CaptureChoice::Region;
            (region, region && s.region_mode == RegionMode::Fixed)
        }
    };
    let clock = state.clock;
    if fixed {
        if let Some(out) = fixed_region_capture(app, &clock)? {
            return Ok(Some(out));
        }
    }
    if region {
        return match region_capture(app, &clock, fixed) {
            Err(AppError::Capture(CaptureError::Cancelled)) => Ok(None),
            other => other.map(Some),
        };
    }
    let mut cap = HidingCapturer {
        app: app.clone(),
        inner: screen_capturer(app, &clock),
    };
    let mut eng = lock(&state);
    eng.capture(&mut cap).map(Some)
}

/// `run_capture {mode?}`: bar button, ⋯ "Capture region once", Fail panel.
/// `null` when the region selection was cancelled (Esc or 2 min timeout).
#[tauri::command]
pub async fn run_capture(app: AppHandle, mode: Option<String>) -> AppResult<Option<CaptureOutcome>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || do_capture(&a, mode.as_deref()))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

// ---------------------------------------------------------------- region (H2)

/// How long the region overlay waits for a box before it gives up.
const REGION_TIMEOUT: Duration = Duration::from_secs(120);
const REGION_PREFIX: &str = "region-";

/// One open overlay window and the frozen display under it.
struct Overlay {
    label: String,
    display_id: String,
    scale: f32,
    img_w: u32,
    img_h: u32,
}

/// The region selection in progress (one at a time).
pub struct RegionSession {
    overlays: Vec<Overlay>,
    tx: std::sync::mpsc::Sender<Option<(String, Rect)>>,
}

/// A box in CSS pixels of the overlay window (region.js).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CssRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `region_info` answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionInfo {
    last_rect: Option<CssRect>,
    /// The display, rectangle and scale all match, so Enter may reuse it (AC-M05.4).
    last_matches: bool,
}

/// "Same region every time": crop the saved box from a fresh capture of its
/// display, with no overlay. `None` when no box is saved yet or it no longer
/// fits (another display, scale or resolution): the caller then draws one.
fn fixed_region_capture(app: &AppHandle, clock: &SystemClock) -> AppResult<Option<CaptureOutcome>> {
    let state = app.state::<AppState>();
    let Some(saved) = lock(&state).settings().fixed_region.clone() else {
        return Ok(None);
    };
    lock(&state).can_capture()?;
    let screens = screen_capturer(app, clock);
    screens.ready()?;
    let was_visible = hide_main(app);
    let frozen = screens.freeze_all();
    show_main(app, was_visible);
    let frozen = frozen?;
    let r = RegionRef {
        display_id: saved.display_id.clone(),
        rect: Rect {
            x: saved.x,
            y: saved.y,
            w: saved.w,
            h: saved.h,
        },
        scale: saved.scale,
    };
    let Some(f) = frozen
        .iter()
        .find(|f| crate::capture::region_reusable(&r, &f.display.id, f.scale, f.image.width(), f.image.height()))
    else {
        return Ok(None);
    };
    let img = crate::capture::region_image(f, r.rect)?;
    let mut eng = lock(&state);
    eng.capture_as(&mut Prepared(vec![img]), CaptureMode::Region).map(Some)
}

/// Save the box just drawn as the "Same region every time" box.
fn save_fixed_region(state: &AppState, r: &RegionRef) {
    let mut next = lock(state).settings().clone();
    next.fixed_region = Some(SavedRegion {
        display_id: r.display_id.clone(),
        x: r.rect.x,
        y: r.rect.y,
        w: r.rect.w,
        h: r.rect.h,
        scale: r.scale,
    });
    if let Err(e) = save_settings(state, next) {
        warn_log(&format!("could not save the fixed region: {e}"));
    }
}

fn region_capture(app: &AppHandle, clock: &SystemClock, save_as_fixed: bool) -> AppResult<CaptureOutcome> {
    let state = app.state::<AppState>();
    lock(&state).can_capture()?;
    let screens = screen_capturer(app, clock);
    screens.ready()?;
    // Freeze every display first, so neither the bar nor the overlay is in the image.
    let was_visible = hide_main(app);
    let frozen = match screens.freeze_all() {
        Ok(f) => f,
        Err(e) => {
            show_main(app, was_visible);
            return Err(e.into());
        }
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let mut overlays = Vec::new();
    for (i, f) in frozen.iter().enumerate() {
        let label = format!("{REGION_PREFIX}{i}");
        match open_overlay(app, &label, f) {
            Ok(()) => overlays.push(Overlay {
                label,
                display_id: f.display.id.clone(),
                scale: f.scale,
                img_w: f.image.width(),
                img_h: f.image.height(),
            }),
            Err(e) => warn_log(&format!("region overlay {label}: {e}")),
        }
    }
    if overlays.is_empty() {
        show_main(app, was_visible);
        return Err(AppError::Other("The region overlay could not be opened.".into()));
    }
    let labels: Vec<String> = overlays.iter().map(|o| o.label.clone()).collect();
    *state.region.lock().unwrap_or_else(|p| p.into_inner()) = Some(RegionSession { overlays, tx });
    let pick = rx.recv_timeout(REGION_TIMEOUT).ok().flatten();
    *state.region.lock().unwrap_or_else(|p| p.into_inner()) = None;
    for l in &labels {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.destroy();
        }
    }
    show_main(app, was_visible);
    let Some((label, rect)) = pick else {
        return Err(CaptureError::Cancelled.into());
    };
    let i: usize = label.trim_start_matches(REGION_PREFIX).parse().unwrap_or(usize::MAX);
    let f = frozen.get(i).ok_or(CaptureError::NoMonitor)?;
    let img = crate::capture::region_image(f, rect)?;
    let picked = RegionRef {
        display_id: img.display_id.clone(),
        rect,
        scale: img.scale,
    };
    if save_as_fixed {
        save_fixed_region(&state, &picked);
    }
    *state.last_region.lock().unwrap_or_else(|p| p.into_inner()) = Some(picked);
    let mut eng = lock(&state);
    eng.capture_as(&mut Prepared(vec![img]), CaptureMode::Region)
}

fn warn_log(msg: &str) {
    eprintln!("warning: {msg}");
}

/// A borderless, transparent, always-on-top window over one display.
fn open_overlay(app: &AppHandle, label: &str, f: &Frozen) -> tauri::Result<()> {
    let d = &f.display;
    let w = WebviewWindowBuilder::new(app, label, WebviewUrl::App("region.html".into()))
        .title("Select a region")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()?;
    // macOS display coordinates are points; Windows ones are physical pixels.
    if cfg!(target_os = "macos") {
        w.set_position(LogicalPosition::new(f64::from(d.x), f64::from(d.y)))?;
        w.set_size(LogicalSize::new(f64::from(d.w), f64::from(d.h)))?;
    } else {
        w.set_position(tauri::PhysicalPosition::new(d.x, d.y))?;
        w.set_size(tauri::PhysicalSize::new(d.w, d.h))?;
    }
    // No content protection: the displays were frozen before this window
    // opened, so it is never in the image, and screen sharing (demos) shows it.
    w.show()?;
    w.set_focus()?;
    Ok(())
}

fn with_overlay<T>(state: &AppState, label: &str, f: impl FnOnce(&RegionSession, &Overlay) -> T) -> AppResult<T> {
    let guard = state.region.lock().unwrap_or_else(|p| p.into_inner());
    let session = guard
        .as_ref()
        .ok_or_else(|| AppError::Other("No region selection is open.".into()))?;
    let o = session
        .overlays
        .iter()
        .find(|o| o.label == label)
        .ok_or_else(|| AppError::Other("This window is not a region overlay.".into()))?;
    Ok(f(session, o))
}

/// `region_info`: the last box for this overlay, if Enter may reuse it.
#[tauri::command]
pub fn region_info(window: WebviewWindow, state: tauri::State<'_, AppState>) -> AppResult<RegionInfo> {
    let last = state.last_region.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let css_scale = window.scale_factor().unwrap_or(1.0);
    with_overlay(&state, window.label(), |_, o| match last {
        Some(l) if crate::capture::region_reusable(&l, &o.display_id, o.scale, o.img_w, o.img_h) => RegionInfo {
            last_rect: Some(CssRect {
                x: f64::from(l.rect.x) / css_scale,
                y: f64::from(l.rect.y) / css_scale,
                width: f64::from(l.rect.w) / css_scale,
                height: f64::from(l.rect.h) / css_scale,
            }),
            last_matches: true,
        },
        _ => RegionInfo {
            last_rect: None,
            last_matches: false,
        },
    })
}

/// `region_select {rect}`: the box drawn on this overlay, in its CSS pixels.
#[tauri::command]
pub fn region_select(window: WebviewWindow, state: tauri::State<'_, AppState>, rect: CssRect) -> AppResult<()> {
    let css_scale = window.scale_factor().unwrap_or(1.0);
    with_overlay(&state, window.label(), |session, o| {
        let px =
            crate::capture::css_rect_to_pixels((rect.x, rect.y, rect.width, rect.height), css_scale, o.img_w, o.img_h)
                .ok_or(AppError::Capture(CaptureError::EmptyRegion))?;
        let _ = session.tx.send(Some((o.label.clone(), px)));
        Ok(())
    })?
}

/// `region_cancel`: Esc on any overlay.
#[tauri::command]
pub fn region_cancel(window: WebviewWindow, state: tauri::State<'_, AppState>) -> AppResult<()> {
    with_overlay(&state, window.label(), |session, _| {
        let _ = session.tx.send(None);
    })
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

/// `step_delete`: delete a step in Review; the only step left is refused.
#[tauri::command]
pub fn step_delete(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    lock(&state).delete_step(&step_id)
}

/// `run_delete`: move a run to the OS Trash from Recent runs; returns the new list.
#[tauri::command]
pub async fn run_delete(app: AppHandle, run_id: String) -> AppResult<Vec<RecentRun>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut runs = lock(&state).delete_run(&run_id)?;
        runs.truncate(10);
        Ok(runs)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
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

/// `open_output {what}`: `report` / `folder` of the last export, or `results`
/// (the output folder from Settings), in the OS.
#[tauri::command]
pub fn open_output(app: AppHandle, state: tauri::State<'_, AppState>, what: String) -> AppResult<()> {
    let target = if what == "results" {
        // Settings → "Open folder": the output folder, created if needed.
        let root = lock(&state).output_root();
        std::fs::create_dir_all(&root).map_err(|e| AppError::Other(format!("{}: {e}", root.display())))?;
        root
    } else {
        let (folder, report) = lock(&state).output_of_current()?;
        if what == "report" {
            report
        } else {
            folder
        }
    };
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

// ---------------------------------------------------------------- settings

/// `settings_get` / `settings_set` / `settings_reset` answer: the flat
/// settings plus what the screen shows (view-only keys are ignored in a patch).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    /// The path the next report would get (AC-M13.R2); byte-equal to the
    /// export because both use the same code.
    file_name_preview: String,
    /// The folder used when `outputDir` is empty.
    default_output_dir: String,
    /// The OS user, used when `tester` is empty.
    default_tester: String,
    /// App version (About).
    version: &'static str,
    /// Why `testmate.yml` could not be used at start-up, with the line (AC-M11.N1).
    config_error: Option<String>,
}

fn settings_view(state: &AppState) -> AppResult<SettingsView> {
    let eng = lock(state);
    let mut settings = eng.settings().clone();
    // The screen shows the folder in use, also when it is the default.
    settings.output_dir = eng.output_root().display().to_string();
    Ok(SettingsView {
        settings,
        file_name_preview: eng.preview_path()?,
        default_output_dir: eng.results_dir().display().to_string(),
        default_tester: os_user(),
        version: env!("CARGO_PKG_VERSION"),
        config_error: state.settings_error.lock().unwrap_or_else(|p| p.into_inner()).clone(),
    })
}

fn save_settings(state: &AppState, next: Settings) -> AppResult<SettingsView> {
    crate::settings::save(&state.config_dir.join(crate::settings::SETTINGS_FILE), &next)?;
    lock(state).set_settings(next);
    *state.settings_error.lock().unwrap_or_else(|p| p.into_inner()) = None;
    settings_view(state)
}

/// `settings_get`: the settings, the path preview and any load error.
#[tauri::command]
pub fn settings_get(state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    settings_view(&state)
}

/// `settings_set {patch}`: change some settings. A bad value is refused
/// with `"<field>: <reason>"` and nothing is saved.
#[tauri::command]
pub fn settings_set(state: tauri::State<'_, AppState>, patch: serde_json::Value) -> AppResult<SettingsView> {
    let current = lock(&state).settings().clone();
    let next = crate::settings::apply_patch(&current, &patch).map_err(|e| AppError::Other(e.to_string()))?;
    save_settings(&state, next)
}

/// `settings_reset`: back to the defaults (the UI confirms first).
#[tauri::command]
pub fn settings_reset(state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    save_settings(&state, Settings::default())
}

/// `pick_folder`: the OS folder picker, run in Rust. `None` = cancelled.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> AppResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let picked = app.dialog().file().set_title("Save reports to").blocking_pick_folder();
        match picked {
            None => Ok(None),
            Some(fp) => fp
                .into_path()
                .map(|p| Some(p.display().to_string()))
                .map_err(|e| AppError::Other(e.to_string())),
        }
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

// ------------------------------------------------- API evidence (spec I)

type HubState<'a> = tauri::State<'a, std::sync::Arc<crate::nm::Hub>>;

fn home_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path().home_dir().map_err(|e| AppError::Other(e.to_string()))
}

/// The bundled extension folder (a Tauri resource; the repo copy in dev builds).
pub fn bundled_extension(app: &AppHandle) -> PathBuf {
    let res = app
        .path()
        .resource_dir()
        .map(|d| d.join("extension"))
        .unwrap_or_default();
    if res.join("manifest.json").exists() {
        return res;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extension")
}

/// The tester's extension folder.
pub fn extension_dir(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(crate::ext::install_dir(&home_dir(app)?))
}

/// `api_status`: connection and recording state for the Fail panel.
#[tauri::command]
pub fn api_status(state: tauri::State<'_, AppState>, hub: HubState<'_>) -> crate::nm::ApiStatus {
    let (style, now) = {
        let e = lock(&state);
        (e.style(), e.now())
    };
    hub.status(&style, now.utc_offset_min)
}

/// `api_calls {query}`: recent failures then the latest calls, or the matches.
#[tauri::command]
pub fn api_calls(
    state: tauri::State<'_, AppState>,
    hub: HubState<'_>,
    query: Option<String>,
) -> Vec<crate::nm::CallView> {
    let (style, now) = {
        let e = lock(&state);
        (e.style(), e.now())
    };
    hub.calls(query.as_deref().unwrap_or(""), &style, now.utc_offset_min)
}

/// `api_call {id}`: one call, masked, for the preview.
#[tauri::command]
pub fn api_call(hub: HubState<'_>, id: String) -> AppResult<serde_json::Value> {
    hub.call(&id)
        .ok_or_else(|| AppError::Other("That call is no longer in the buffer.".into()))
}

/// `api_attach {stepId, callIds, console}`: save the calls (and the console
/// excerpt) as evidence of the step.
#[tauri::command]
pub fn api_attach(
    state: tauri::State<'_, AppState>,
    hub: HubState<'_>,
    step_id: String,
    call_ids: Vec<String>,
    console: Option<bool>,
) -> AppResult<RunView> {
    let (calls, ring) = hub.take_for_attach(&call_ids);
    if calls.len() < call_ids.len() {
        return Err(AppError::Other(
            "Some calls are no longer in the buffer (it keeps the last 500). Pick them again.".into(),
        ));
    }
    let with_console = console.unwrap_or(false);
    lock(&state).attach_api(&step_id, &calls, with_console.then_some(&ring))
}

/// `browsers_list`: Settings → API evidence.
#[tauri::command]
pub fn browsers_list(app: AppHandle, hub: HubState<'_>) -> AppResult<Vec<crate::nm::BrowserView>> {
    let installed = crate::ext::version_of(&extension_dir(&app)?).is_some();
    Ok(hub.browsers(installed))
}

/// `browser_test {id}`: a ping to the extension; the answer text.
#[tauri::command]
pub async fn browser_test(hub: HubState<'_>, id: String) -> AppResult<String> {
    let hub = std::sync::Arc::clone(&hub);
    hub.test(&id).await.map_err(AppError::Other)
}

/// `browser_disconnect {id}`: stop and refuse that browser until restart.
#[tauri::command]
pub fn browser_disconnect(app: AppHandle, hub: HubState<'_>, id: String) -> AppResult<Vec<crate::nm::BrowserView>> {
    hub.disconnect(&id);
    browsers_list(app, hub)
}

/// `extension_install`: copy the bundled extension to the fixed folder.
#[tauri::command]
pub fn extension_install(app: AppHandle) -> AppResult<crate::ext::InstallResult> {
    crate::ext::install(&bundled_extension(&app), &extension_dir(&app)?, false).map_err(AppError::Other)
}

/// `extension_status`: installed version and whether start-up refreshed it.
#[tauri::command]
pub fn extension_status(app: AppHandle) -> AppResult<crate::ext::ExtensionStatus> {
    Ok(crate::ext::status(&bundled_extension(&app), &extension_dir(&app)?))
}

// ------------------------------------------------ links, paths, diagnostics

const RELEASES_URL: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/releases";
const TERMS_URL: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/blob/main/TERMS.md";

/// Open a browser's own extensions page (the OS cannot open `chrome://` links).
/// Put `text` on the system clipboard (macOS `pbcopy`, Windows `clip`).
fn copy_to_clipboard(text: &str) -> bool {
    use std::io::Write;
    let program = if cfg!(target_os = "macos") {
        "pbcopy"
    } else if cfg!(windows) {
        "clip"
    } else {
        return false;
    };
    let mut cmd = std::process::Command::new(program);
    cmd.stdin(std::process::Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let Ok(mut child) = cmd.spawn() else { return false };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Browsers refuse `chrome://` and `edge://` pages opened by another app, so
/// the address goes on the clipboard and the browser is brought forward; the
/// returned text tells the tester to paste it into a new tab.
fn open_extensions_page(edge: bool) -> AppResult<Option<String>> {
    let (name, app_name, url) = if edge {
        (
            "Edge",
            if cfg!(windows) { "msedge" } else { "Microsoft Edge" },
            "edge://extensions",
        )
    } else {
        (
            "Chrome",
            if cfg!(windows) { "chrome" } else { "Google Chrome" },
            "chrome://extensions",
        )
    };
    let copied = copy_to_clipboard(url);
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.args(["-a", app_name]);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", app_name]);
        c
    } else {
        std::process::Command::new(if edge { "microsoft-edge" } else { "google-chrome" })
    };
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let opened = cmd.status().is_ok_and(|s| s.success());
    let paste = if cfg!(target_os = "macos") {
        "⌘T, then ⌘V and Return"
    } else {
        "Ctrl+T, then Ctrl+V and Enter"
    };
    Ok(Some(match (opened, copied) {
        (true, true) => format!("{name} is open and {url} is copied. Open a new tab ({paste})."),
        (true, false) => format!("{name} is open. Open a new tab and type {url}."),
        (false, true) => format!("Could not open {name}. {url} is copied: open {name}, then a new tab ({paste})."),
        (false, false) => format!("Could not open {name}. Open it and type {url} in a new tab."),
    }))
}

/// `open_link {what}`: `licences`, `releases`, `extensionHelp`,
/// `chromeExtensions`, `edgeExtensions`. Targets are fixed here; the UI
/// passes only the name.
#[tauri::command]
pub fn open_link(app: AppHandle, what: String) -> AppResult<Option<String>> {
    let url = match what.as_str() {
        "releases" => RELEASES_URL.to_string(),
        "licences" => TERMS_URL.to_string(),
        "chromeExtensions" => return open_extensions_page(false),
        "edgeExtensions" => return open_extensions_page(true),
        "extensionHelp" => {
            // The guide that comes with the installed copy, else the bundled one.
            let installed = extension_dir(&app)?.join("INSTALL.md");
            let guide = if installed.exists() {
                installed
            } else {
                bundled_extension(&app).join("INSTALL.md")
            };
            return app
                .opener()
                .open_path(guide.to_string_lossy(), None::<&str>)
                .map(|()| None)
                .map_err(|e| AppError::Other(format!("{}: {e}", guide.display())));
        }
        other => return Err(AppError::Other(format!("Unknown link {other:?}."))),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map(|()| None)
        .map_err(|e| AppError::Other(e.to_string()))
}

/// The folders `open_path` may open: the output folder, the default
/// results folder and the extension folder.
fn openable_roots(app: &AppHandle) -> Vec<PathBuf> {
    let state = app.state::<AppState>();
    let eng = lock(&state);
    let mut v = vec![eng.output_root(), eng.results_dir().to_path_buf()];
    if let Ok(d) = extension_dir(app) {
        v.push(d);
    }
    v
}

/// True when `path` is inside one of `roots` (after resolving `..` and links).
pub fn inside_roots(path: &std::path::Path, roots: &[PathBuf]) -> bool {
    let Ok(p) = path.canonicalize() else { return false };
    roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|r| p.starts_with(r))
}

/// `open_path {path}`: open a file or folder, only inside the output folder
/// (or the results or extension folder); anything else is refused.
#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> AppResult<()> {
    let p = PathBuf::from(&path);
    if !inside_roots(&p, &openable_roots(&app)) {
        return Err(AppError::Other(
            "Only files in the reports folder can be opened.".into(),
        ));
    }
    app.opener()
        .open_path(p.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(format!("{path}: {e}")))
}

/// `export_diagnostics`: a zip of logs only (no evidence, no step text) in
/// `<output folder>/Diagnostics`. Returns its path.
#[tauri::command]
pub async fn export_diagnostics(app: AppHandle) -> AppResult<String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || write_diagnostics(&a))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

fn write_diagnostics(app: &AppHandle) -> AppResult<String> {
    use std::io::Write;
    let state = app.state::<AppState>();
    let report = precheck_report(app);
    let (root, stamp, about, runs) = {
        let eng = lock(&state);
        let now = eng.now();
        let style = eng.style();
        let about = format!(
            "Testmate QA Evidence {}\nOS: {}\nTime: {}\n{}\n",
            env!("CARGO_PKG_VERSION"),
            os_info::get(),
            style.date_time(&now),
            style.zone_line(&now)
        );
        let runs: Vec<String> = eng
            .list_runs()
            .iter()
            .map(|r| {
                format!(
                    "{} · {} · {} steps · {} screenshots · {} reports",
                    r.run_id, r.state, r.steps, r.screenshots, r.reports
                )
            })
            .collect();
        let stamp = testmate_core::timefmt::full(&now).replace([':', ' '], "-");
        (eng.output_root(), stamp, about, runs)
    };
    let hub = app.state::<std::sync::Arc<crate::nm::Hub>>();
    let dir = root.join("Diagnostics");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Other(format!("{}: {e}", dir.display())))?;
    let path = dir.join(format!("testmate-diagnostics-{stamp}.zip"));
    let mut files: Vec<(&str, Vec<u8>)> = vec![
        ("about.txt", about.into_bytes()),
        ("precheck.json", serde_json::to_vec_pretty(&report).unwrap_or_default()),
        ("browser-connection.log", hub.log_lines().join("\n").into_bytes()),
        ("runs.txt", runs.join("\n").into_bytes()),
    ];
    if let Ok(t) = std::fs::read(state.config_dir.join(crate::settings::SETTINGS_FILE)) {
        files.push(("testmate.yml", t));
    }
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in files {
        z.start_file(name, opts).map_err(|e| AppError::Other(e.to_string()))?;
        z.write_all(&body).map_err(|e| AppError::Other(e.to_string()))?;
    }
    let bytes = z.finish().map_err(|e| AppError::Other(e.to_string()))?.into_inner();
    write_file_atomic(&path, &bytes, true)?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_path_stays_inside_the_reports_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Results");
        std::fs::create_dir_all(root.join("2026-12-18/TC-014")).unwrap();
        std::fs::write(root.join("2026-12-18/TC-014/report.pdf"), b"%PDF").unwrap();
        std::fs::write(tmp.path().join("secret.txt"), b"x").unwrap();
        let roots = vec![root.clone()];
        assert!(inside_roots(&root.join("2026-12-18/TC-014/report.pdf"), &roots));
        assert!(inside_roots(&root, &roots));
        assert!(!inside_roots(&tmp.path().join("secret.txt"), &roots));
        assert!(
            !inside_roots(&root.join("../secret.txt"), &roots),
            "no escaping with .."
        );
        assert!(
            !inside_roots(&root.join("missing.pdf"), &roots),
            "only files that exist"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path().join("secret.txt"), root.join("link.txt")).unwrap();
            assert!(
                !inside_roots(&root.join("link.txt"), &roots),
                "no escaping through links"
            );
        }
    }
}
