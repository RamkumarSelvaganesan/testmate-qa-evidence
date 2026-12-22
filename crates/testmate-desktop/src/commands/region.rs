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
    /// The frozen display as a JPEG: the overlay shows the picture that is
    /// saved, not the live screen (PO decision, review F08-12).
    frame: std::sync::Arc<Vec<u8>>,
}

/// The region selection in progress (one at a time).
pub(crate) struct RegionSession {
    overlays: Vec<Overlay>,
    tx: std::sync::mpsc::Sender<Option<(String, Rect)>>,
    /// The saved or last box no longer fits any display (AC-M05.4, EC-4.05).
    display_changed: bool,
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
    /// The saved or last box no longer fits: the pill says "The screen
    /// changed. Draw the region again." (EC-4.05).
    display_changed: bool,
}

/// Whether a box fits one of the displays as they are now (same display,
/// scale and a size that still holds it).
pub(crate) fn fits_any<'a>(r: &RegionRef, displays: impl IntoIterator<Item = (&'a str, f32, u32, u32)>) -> bool {
    displays
        .into_iter()
        .any(|(id, scale, w, h)| crate::capture::region_reusable(r, id, scale, w, h))
}

fn frozen_displays(frozen: &[Frozen]) -> impl Iterator<Item = (&str, f32, u32, u32)> {
    frozen
        .iter()
        .map(|f| (f.display.id.as_str(), f.scale, f.image.width(), f.image.height()))
}

/// The frozen display for the overlay to show. JPEG keeps the bytes small
/// (a 4K frame is about 1-2 MB) and encodes fast; empty if encoding fails,
/// and the overlay then falls back to the live screen.
pub(crate) fn frame_jpeg(img: &image::RgbaImage) -> Vec<u8> {
    let rgb: image::RgbImage = image::buffer::ConvertBuffer::convert(img);
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
    match image::ImageEncoder::write_image(
        enc,
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    ) {
        Ok(()) => out,
        Err(_) => Vec::new(),
    }
}

/// Encode every frozen display at once, one thread each.
fn frames(frozen: &[Frozen]) -> Vec<std::sync::Arc<Vec<u8>>> {
    std::thread::scope(|s| {
        let jobs: Vec<_> = frozen.iter().map(|f| s.spawn(|| frame_jpeg(&f.image))).collect();
        jobs.into_iter()
            .map(|j| std::sync::Arc::new(j.join().unwrap_or_default()))
            .collect()
    })
}

/// Log `displayChanged` in the run (AC-M05.4, EC-4.05). Best effort: the
/// tester still gets the overlay.
fn log_display_changed(state: &AppState) {
    if let Err(e) = lock(state).log_display_changed() {
        warn_log(&format!("could not log displayChanged: {e}"));
    }
}

/// What "Same region every time" found.
enum Fixed {
    Saved(Box<CaptureOutcome>),
    /// No box saved yet: draw one.
    None,
    /// The saved box no longer fits (another display, scale or resolution).
    Changed,
}

/// "Same region every time": crop the saved box from a fresh capture of its
/// display, with no overlay. When no box is saved yet or it no longer fits
/// (another display, scale or resolution), the caller draws one.
fn fixed_region_capture(app: &AppHandle, clock: &SystemClock) -> AppResult<Fixed> {
    let state = app.state::<AppState>();
    lock(&state).can_capture()?;
    let img = match fixed_region_image(app, clock)? {
        FixedImage::Image(img) => img,
        FixedImage::None => return Ok(Fixed::None),
        FixedImage::Changed => return Ok(Fixed::Changed),
    };
    let mut eng = lock(&state);
    eng.capture_as(&mut Prepared(vec![img]), CaptureMode::Region)
        .map(|o| Fixed::Saved(Box::new(o)))
}

/// What a crop of the saved box gave.
pub(crate) enum FixedImage {
    Image(CapturedImage),
    /// No box saved yet.
    None,
    /// The saved box no longer fits.
    Changed,
}

/// Crop the "Same region every time" box from a fresh capture, keeping the
/// bar out the same way as every capture (`hide_main`). Saves nothing: a
/// human capture and an AI app's (`run_capture` mode region, never the
/// picker) both use it.
pub(crate) fn fixed_region_image(app: &AppHandle, clock: &SystemClock) -> AppResult<FixedImage> {
    let state = app.state::<AppState>();
    let Some(saved) = lock(&state).settings().fixed_region.clone() else {
        return Ok(FixedImage::None);
    };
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
        return Ok(FixedImage::Changed);
    };
    Ok(FixedImage::Image(crate::capture::region_image(f, r.rect)?))
}

// ---------------------------------------------------------------- AI app capture marker (FD-16)

const MARK_LABEL: &str = "agent-mark";
/// How long the outline shows.
const MARK_SHOW: Duration = Duration::from_secs(1);

/// FD-16: after an AI app's capture, one 3 px `--warn` outline on the
/// captured display for 1 s, no blinking. The window is made once, hidden,
/// click-through and always protected (FD-17), so it is never in an image.
/// Best effort: a window error only loses the marker.
pub(crate) fn agent_outline(app: &AppHandle, rect: Rect) {
    let w = match app.get_webview_window(MARK_LABEL) {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, MARK_LABEL, WebviewUrl::App("mark.html".into()))
                .title("Testmate")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .focused(false)
                .visible(false)
                .content_protected(true)
                .build();
            match built {
                Ok(w) => w,
                Err(e) => {
                    warn_log(&format!("agent outline: {e}"));
                    return;
                }
            }
        }
    };
    let _ = w.set_ignore_cursor_events(true);
    let _ = w.set_content_protected(true);
    if cfg!(target_os = "macos") {
        let _ = w.set_position(LogicalPosition::new(f64::from(rect.x), f64::from(rect.y)));
        let _ = w.set_size(LogicalSize::new(f64::from(rect.w), f64::from(rect.h)));
    } else {
        let _ = w.set_position(tauri::PhysicalPosition::new(rect.x, rect.y));
        let _ = w.set_size(tauri::PhysicalSize::new(rect.w, rect.h));
    }
    let _ = w.show();
    std::thread::spawn(move || {
        std::thread::sleep(MARK_SHOW);
        let _ = w.hide();
    });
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

fn region_capture(
    app: &AppHandle,
    clock: &SystemClock,
    save_as_fixed: bool,
    fixed_changed: bool,
) -> AppResult<CaptureOutcome> {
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
    let last = state.last_region.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let last_changed = last.as_ref().is_some_and(|l| !fits_any(l, frozen_displays(&frozen)));
    let display_changed = fixed_changed || last_changed;
    if display_changed {
        log_display_changed(&state);
    }
    // The session exists before any overlay loads, so region.js always finds it.
    let (tx, rx) = std::sync::mpsc::channel();
    let overlays: Vec<Overlay> = frozen
        .iter()
        .zip(frames(&frozen))
        .enumerate()
        .map(|(i, (f, frame))| Overlay {
            label: format!("{REGION_PREFIX}{i}"),
            display_id: f.display.id.clone(),
            scale: f.scale,
            img_w: f.image.width(),
            img_h: f.image.height(),
            frame,
        })
        .collect();
    let labels: Vec<String> = overlays.iter().map(|o| o.label.clone()).collect();
    *state.region.lock().unwrap_or_else(|p| p.into_inner()) = Some(RegionSession {
        overlays,
        tx,
        display_changed,
    });
    let mut opened = Vec::new();
    for (label, f) in labels.iter().zip(&frozen) {
        match open_overlay(app, label, f) {
            Ok(()) => opened.push(label.clone()),
            Err(e) => warn_log(&format!("region overlay {label}: {e}")),
        }
    }
    if opened.is_empty() {
        *state.region.lock().unwrap_or_else(|p| p.into_inner()) = None;
        show_main(app, was_visible);
        return Err(AppError::Other("The region overlay could not be opened.".into()));
    }
    show_late(app, opened.clone());
    let pick = rx.recv_timeout(REGION_TIMEOUT);
    *state.region.lock().unwrap_or_else(|p| p.into_inner()) = None;
    for l in &opened {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.destroy();
        }
    }
    show_main(app, was_visible);
    let (label, rect) = match pick {
        Ok(Some(p)) => p,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Err(CaptureError::RegionTimeout.into()),
        Ok(None) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(CaptureError::Cancelled.into()),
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

/// How long an overlay may take to paint its frame before it is shown anyway.
const SHOW_FALLBACK: Duration = Duration::from_millis(1500);

/// Overlays show themselves once the frozen frame is painted (`region_ready`),
/// so the live screen never flashes. If one never says so, show it anyway.
fn show_late(app: &AppHandle, labels: Vec<String>) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_FALLBACK);
        for l in &labels {
            if let Some(w) = app.get_webview_window(l) {
                if !w.is_visible().unwrap_or(true) {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        }
    });
}

/// A second Region key while the overlay is open: bring it forward (one
/// overlay at a time, F08-3).
pub(super) fn focus_overlay(app: &AppHandle) {
    let mut wins: Vec<_> = app
        .webview_windows()
        .into_iter()
        .filter(|(l, _)| l.starts_with(REGION_PREFIX))
        .collect();
    wins.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some((_, w)) = wins.first() {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn warn_log(msg: &str) {
    eprintln!("warning: {msg}");
}

/// A borderless, always-on-top window over one display. It opens hidden;
/// `region_ready` shows it once the frozen frame is painted.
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
        // F21-2: protected like every Testmate window, so a screen share
        // doesn't show it while "Hide Testmate from screenshots and screen
        // sharing" is on (and shows it when off or shown for this run).
        .content_protected(super::capture::effective(app))
        .build()?;
    // macOS display coordinates are points; Windows ones are physical pixels.
    if cfg!(target_os = "macos") {
        w.set_position(LogicalPosition::new(f64::from(d.x), f64::from(d.y)))?;
        w.set_size(LogicalSize::new(f64::from(d.w), f64::from(d.h)))?;
    } else {
        w.set_position(tauri::PhysicalPosition::new(d.x, d.y))?;
        w.set_size(tauri::PhysicalSize::new(d.w, d.h))?;
    }
    // The displays were frozen before this window opened, so it is never in
    // Testmate's own image either way.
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
    with_overlay(&state, window.label(), |session, o| match last {
        Some(l) if crate::capture::region_reusable(&l, &o.display_id, o.scale, o.img_w, o.img_h) => RegionInfo {
            last_rect: Some(CssRect {
                x: f64::from(l.rect.x) / css_scale,
                y: f64::from(l.rect.y) / css_scale,
                width: f64::from(l.rect.w) / css_scale,
                height: f64::from(l.rect.h) / css_scale,
            }),
            last_matches: true,
            display_changed: session.display_changed,
        },
        _ => RegionInfo {
            last_rect: None,
            last_matches: false,
            display_changed: session.display_changed,
        },
    })
}

/// `region_frame`: the frozen display under this overlay, as JPEG bytes
/// (raw, no JSON). Empty when it could not be encoded.
#[tauri::command]
pub(crate) fn region_frame(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> AppResult<tauri::ipc::Response> {
    let frame = with_overlay(&state, window.label(), |_, o| std::sync::Arc::clone(&o.frame))?;
    Ok(tauri::ipc::Response::new(frame.as_ref().clone()))
}

/// `region_ready`: the overlay painted its frame; show it and take focus.
#[tauri::command]
pub(crate) fn region_ready(window: WebviewWindow, state: tauri::State<'_, AppState>) -> AppResult<()> {
    with_overlay(&state, window.label(), |_, _| ())?;
    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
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
    let mut changed = false;
    if fixed {
        match fixed_region_capture(app, &clock)? {
            Fixed::Saved(out) => return Ok(Some(*out)),
            Fixed::Changed => changed = true,
            Fixed::None => {}
        }
    }
    match region_capture(app, &clock, fixed, changed) {
        Err(AppError::Capture(CaptureError::Cancelled)) => Ok(None),
        other => other.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(display: &str, w: u32, scale: f32) -> RegionRef {
        RegionRef {
            display_id: display.into(),
            rect: Rect {
                x: 10,
                y: 10,
                w,
                h: 100,
            },
            scale,
        }
    }

    /// AC-M05.4, EC-4.05: a box that no display holds any more (resolution,
    /// scale, an unplugged monitor) is a changed display; one that fits is not.
    #[test]
    fn a_box_that_no_display_holds_means_the_display_changed() {
        let now = [("1", 2.0, 2880, 1800), ("2", 1.0, 1920, 1080)];
        assert!(fits_any(&boxed("1", 500, 2.0), now));
        assert!(fits_any(&boxed("2", 500, 1.0), now));
        assert!(!fits_any(&boxed("1", 500, 1.0), now), "scale changed");
        assert!(!fits_any(&boxed("2", 1915, 1.0), now), "resolution got smaller");
        assert!(!fits_any(&boxed("3", 500, 1.0), now), "monitor unplugged");
    }

    /// F08-12: the frame the overlay shows is the frozen image, as a JPEG
    /// of the same size.
    #[test]
    fn the_overlay_frame_is_a_jpeg_of_the_frozen_image() {
        let img = image::RgbaImage::from_pixel(64, 40, image::Rgba([200, 30, 30, 255]));
        let jpeg = frame_jpeg(&img);
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "JPEG start marker");
        let back = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((back.width(), back.height()), (64, 40));
    }
}
