//! Full-screen capture from the bar button and the hotkey (AC-M05.1, AC-M05.2).

use super::*;

// ---------------------------------------------------------------- capture

/// Hide the main window (bar) and wait until it is really gone. Returns
/// whether it was visible, so it can be shown again.
pub(super) fn hide_main(app: &AppHandle) -> bool {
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

pub(super) fn show_main(app: &AppHandle, was_visible: bool) {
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

pub(super) fn screen_capturer<'a>(app: &AppHandle, clock: &'a SystemClock) -> ScreenCapturer<'a> {
    let screen = lock(&app.state::<AppState>()).settings().capture_screen;
    ScreenCapturer::new(clock)
        .with_cursor(probes::cursor_point(app))
        .with_screen(screen, main_window(app).and_then(|w| probes::window_centre(&w)))
}

/// Capture from the bar button or the hotkey. `mode`: `"full"`, `"region"`,
/// or `None` for the Settings choice ("Ask each time" without an answer
/// takes full screen). `None` when a region selection was cancelled.
pub(super) fn do_capture(app: &AppHandle, mode: Option<&str>) -> AppResult<Option<CaptureOutcome>> {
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
    if region {
        return super::region::region(app, fixed);
    }
    let clock = state.clock;
    let mut cap = HidingCapturer {
        app: app.clone(),
        inner: screen_capturer(app, &clock),
    };
    // The engine is locked only to check and to save: the UI's other calls
    // are not held up while the bar hides and the screen is read.
    let mode = {
        let eng = lock(&state);
        eng.can_capture()?;
        eng.full_capture_mode()
    };
    let images = cap.capture(&CaptureRequest {
        mode,
        delay_ms: 0,
        region: None,
    })?;
    let mut eng = lock(&state);
    eng.capture_as(&mut Prepared(images), mode).map(Some)
}

/// `run_capture {mode?}`: bar button, ⋯ "Capture region once", Fail panel.
/// `null` when the region selection was cancelled (Esc or 2 min timeout).
#[tauri::command]
pub(crate) async fn run_capture(app: AppHandle, mode: Option<String>) -> AppResult<Option<CaptureOutcome>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || do_capture(&a, mode.as_deref()))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}
