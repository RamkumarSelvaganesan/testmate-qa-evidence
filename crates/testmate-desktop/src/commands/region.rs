//! Region capture (H2): frozen displays, the overlay windows, the fixed box.

use super::*;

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
pub(crate) struct RegionSession {
    overlays: Vec<Overlay>,
    tx: std::sync::mpsc::Sender<Option<(String, Rect)>>,
}

/// A box in CSS pixels of the overlay window (region.js).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CssRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `region_info` answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RegionInfo {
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
    let saved = SavedRegion {
        display_id: r.display_id.clone(),
        x: r.rect.x,
        y: r.rect.y,
        w: r.rect.w,
        h: r.rect.h,
        scale: r.scale,
    };
    if let Err(e) = crate::prefs::update_user(state, |s| s.fixed_region = Some(saved)) {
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
pub(crate) fn region_info(window: WebviewWindow, state: tauri::State<'_, AppState>) -> AppResult<RegionInfo> {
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
pub(crate) fn region_select(window: WebviewWindow, state: tauri::State<'_, AppState>, rect: CssRect) -> AppResult<()> {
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
pub(crate) fn region_cancel(window: WebviewWindow, state: tauri::State<'_, AppState>) -> AppResult<()> {
    with_overlay(&state, window.label(), |session, _| {
        let _ = session.tx.send(None);
    })
}

/// The Region key: a region using the Settings choice "draw" or "fixed" (H2b).
pub(super) fn region_by_setting(app: &AppHandle) -> AppResult<Option<CaptureOutcome>> {
    let fixed = lock(&app.state::<AppState>()).settings().region_mode == RegionMode::Fixed;
    region(app, fixed)
}

/// A region capture: the saved box when `fixed` and it still fits, else a
/// box drawn now (saved when `fixed`). `None` when the drawing was cancelled.
pub(super) fn region(app: &AppHandle, fixed: bool) -> AppResult<Option<CaptureOutcome>> {
    let clock = app.state::<AppState>().clock;
    if fixed {
        if let Some(out) = fixed_region_capture(app, &clock)? {
            return Ok(Some(out));
        }
    }
    match region_capture(app, &clock, fixed) {
        Err(AppError::Capture(CaptureError::Cancelled)) => Ok(None),
        other => other.map(Some),
    }
}
