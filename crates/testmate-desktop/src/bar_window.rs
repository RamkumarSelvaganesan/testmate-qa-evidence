//! The capture bar's window: shown and clicked without taking the keyboard
//! from the app under test, kept where the tester put it, and brought back on
//! screen when a monitor goes away (review F06-3, F06-N1..N4, F06-12; PRD
//! AC-M03.2, AC-M03.N1, EC-4.09, EC-4.16).
//!
//! The bar is the same `main` window as Home and Review, so the native
//! changes are switched on when a run shows the bar and off again for the
//! full window:
//! - macOS: the window becomes a non-activating `NSPanel` (tauri-nspanel) for
//!   the run and goes back to a normal window for Review and Home. It is shown
//!   with `orderFrontRegardless`, never `makeKeyAndOrderFront`, and joins
//!   every Space and full-screen app. It may become key only while Testmate
//!   wants the keyboard (the Fail panel, the Focus bar and Result menu keys,
//!   a text field in the bar), so a button click never takes typing away.
//! - Windows: `WS_EX_NOACTIVATE` (tao `set_focusable(false)`) and
//!   `ShowWindow(SW_SHOWNOACTIVATE)` instead of `SW_SHOW`.
//!
//! Positions are physical pixels, the unit monitors report on both systems.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, Size, WebviewWindow};

use crate::commands::{AppState, WindowMode};

const MAIN: &str = "main";
/// AC-M03.1: the bar is at most 480 × 112 (review F06-6).
pub(crate) const BAR_W: f64 = 480.0;
pub(crate) const BAR_H: f64 = 112.0;
pub(crate) const PANEL_H: f64 = 360.0;
/// The AI apps row under the bar (FD-13, PO 7): reserved whenever AI apps
/// are allowed, before any app calls, so the strip never resizes the bar.
pub(crate) const AGENT_ROW_H: f64 = 22.0;
/// "Let AI apps use Testmate" is on (set by `commands::agents`).
static AGENT_ROW: AtomicBool = AtomicBool::new(false);

/// The bar height: 134 while AI apps are allowed, else 112.
pub(crate) fn bar_height(ai_apps_allowed: bool) -> f64 {
    if ai_apps_allowed {
        BAR_H + AGENT_ROW_H
    } else {
        BAR_H
    }
}

fn bar_h() -> f64 {
    bar_height(AGENT_ROW.load(SeqCst))
}

/// Record whether AI apps are allowed; `true` only when that changed, so a
/// state change resizes the bar at most once.
fn agent_row_change(on: bool) -> bool {
    AGENT_ROW.swap(on, SeqCst) != on
}

/// Allow on or off: set the bar height, resizing an open bar once.
pub(crate) fn set_agent_row(app: &AppHandle, on: bool) {
    if !agent_row_change(on) || mode_now() != BAR {
        return;
    }
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.set_size(LogicalSize::new(BAR_W, bar_h()));
    }
}
/// Gap between the bar and the bottom of the work area when it is placed.
const BOTTOM_GAP: f64 = 24.0;
/// How much of the bar must stay on a screen to count as on screen: enough
/// to see the step and grab it.
const MIN_VISIBLE_W: f64 = 120.0;
const MIN_VISIBLE_H: f64 = 40.0;
/// Saved bar positions, one per monitor layout (user data, not a setting).
pub(crate) const POSITIONS_FILE: &str = "bar-position.json";
/// Layouts kept in the file; the oldest is dropped first.
const MAX_LAYOUTS: usize = 16;
/// AC-M03.N1: an unplugged monitor brings the bar back within 1 s.
const WATCH_EVERY: Duration = Duration::from_millis(1000);
/// A drag sends many moves; the position is written once it stops.
const SAVE_AFTER: Duration = Duration::from_millis(600);

// ---------------------------------------------------------------- geometry

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    fn right(&self) -> f64 {
        self.x + self.w
    }
    fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// One monitor as the bar sees it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Screen {
    pub name: String,
    /// Full size in physical pixels.
    pub size: (u32, u32),
    pub scale: f64,
    /// The work area (without menu bar, Dock or taskbar).
    pub work: Area,
}

/// The monitor layout a saved position belongs to: every monitor's name,
/// size and scale, sorted, so the same desk gives the same key.
pub(crate) fn layout_key(screens: &[Screen]) -> String {
    let mut parts: Vec<String> = screens
        .iter()
        .map(|s| format!("{}:{}x{}@{}", s.name, s.size.0, s.size.1, (s.scale * 100.0).round()))
        .collect();
    parts.sort();
    parts.join("|")
}

fn overlap(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

/// True when enough of `bar` is inside some screen's work area to use it.
pub(crate) fn on_screen(bar: Area, screens: &[Screen]) -> bool {
    screens.iter().any(|s| {
        overlap(bar.x, bar.right(), s.work.x, s.work.right()) >= MIN_VISIBLE_W.min(bar.w)
            && overlap(bar.y, bar.bottom(), s.work.y, s.work.bottom()) >= MIN_VISIBLE_H.min(bar.h)
    })
}

/// The screen holding most of `bar`, if any part of it is on one.
pub(crate) fn screen_of(bar: Area, screens: &[Screen]) -> Option<&Screen> {
    screens
        .iter()
        .map(|s| {
            let a = overlap(bar.x, bar.right(), s.work.x, s.work.right())
                * overlap(bar.y, bar.bottom(), s.work.y, s.work.bottom());
            (a, s)
        })
        .filter(|(a, _)| *a > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s)
}

/// Bottom-centre of a work area, `gap` above its bottom edge: where a bar
/// with no saved place opens.
pub(crate) fn bottom_centre(work: Area, w: f64, h: f64, gap: f64) -> (f64, f64) {
    (work.x + (work.w - w) / 2.0, work.y + work.h - h - gap)
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if hi < lo {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

/// Where the bar opens: the saved place when the bar is still on a screen
/// there, else bottom-centre of `home` (the screen it was on, or the main one).
pub(crate) fn bar_spot(
    saved: Option<(f64, f64)>,
    (w, h, gap): (f64, f64, f64),
    screens: &[Screen],
    home: Area,
) -> (f64, f64) {
    match saved {
        Some((x, y)) if on_screen(Area { x, y, w, h }, screens) => (x, y),
        _ => bottom_centre(home, w, h, gap),
    }
}

/// The Fail panel grows upward from the bar (its bottom edge stays where the
/// bar's is) and stays inside the work area of the bar's screen (F06-N4).
pub(crate) fn panel_spot(bar: (f64, f64), bar_h: f64, panel_w: f64, panel_h: f64, work: Area) -> (f64, f64) {
    (
        clamp(bar.0, work.x, work.right() - panel_w),
        clamp(bar.1 + bar_h - panel_h, work.y, work.bottom() - panel_h),
    )
}

// ---------------------------------------------------------------- saved positions

/// One saved place: the layout key and the bar's top-left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Spot {
    pub layout: String,
    pub x: f64,
    pub y: f64,
}

/// The positions file: most recent last.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Positions {
    pub spots: Vec<Spot>,
}

impl Positions {
    pub(crate) fn get(&self, layout: &str) -> Option<(f64, f64)> {
        self.spots.iter().find(|s| s.layout == layout).map(|s| (s.x, s.y))
    }

    /// Remember `(x, y)` for `layout`; at most [`MAX_LAYOUTS`] are kept.
    pub(crate) fn put(&mut self, layout: &str, x: f64, y: f64) {
        self.spots.retain(|s| s.layout != layout);
        self.spots.push(Spot {
            layout: layout.to_string(),
            x,
            y,
        });
        let extra = self.spots.len().saturating_sub(MAX_LAYOUTS);
        self.spots.drain(..extra);
    }

    /// A missing or unreadable file is no saved places (never an error).
    pub(crate) fn parse(bytes: &[u8]) -> Self {
        serde_json::from_slice(bytes).unwrap_or_default()
    }
}

fn positions_path(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().config_dir.join(POSITIONS_FILE)
}

fn load_positions(app: &AppHandle) -> Positions {
    std::fs::read(positions_path(app))
        .map(|b| Positions::parse(&b))
        .unwrap_or_default()
}

fn save_spot(app: &AppHandle, layout: &str, at: (f64, f64)) {
    let mut p = load_positions(app);
    if p.get(layout) == Some(at) {
        return;
    }
    p.put(layout, at.0, at.1);
    if let Ok(bytes) = serde_json::to_vec_pretty(&p) {
        if let Err(e) = crate::storage::write_file_atomic(&positions_path(app), &bytes, true) {
            eprintln!("warning: could not save the bar position: {e}");
        }
    }
}

// ---------------------------------------------------------------- state

const FULL: u8 = 0;
const BAR: u8 = 1;
const PANEL: u8 = 2;

/// The window layout now.
static MODE: AtomicU8 = AtomicU8::new(FULL);
/// Where the bar was last (physical), so it comes back there after a panel.
static BAR_AT: Mutex<Option<(f64, f64)>> = Mutex::new(None);
/// Bumped when the bar goes away, so an old screen watcher stops.
static WATCH_GEN: AtomicU64 = AtomicU64::new(0);
/// The last move, for the save after a drag.
static LAST_MOVE: Mutex<Option<Instant>> = Mutex::new(None);
static SAVE_PENDING: AtomicBool = AtomicBool::new(false);

fn mode_now() -> u8 {
    MODE.load(SeqCst)
}

/// True while the bar or the Fail panel is shown (a run is on screen).
pub(crate) fn in_bar() -> bool {
    mode_now() != FULL
}

fn bar_at() -> Option<(f64, f64)> {
    *BAR_AT.lock().unwrap_or_else(|p| p.into_inner())
}

fn set_bar_at(at: (f64, f64)) {
    *BAR_AT.lock().unwrap_or_else(|p| p.into_inner()) = Some(at);
}

fn screens(w: &WebviewWindow) -> Vec<Screen> {
    w.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let wa = m.work_area();
            Screen {
                name: m.name().cloned().unwrap_or_default(),
                size: (m.size().width, m.size().height),
                scale: m.scale_factor(),
                work: Area {
                    x: f64::from(wa.position.x),
                    y: f64::from(wa.position.y),
                    w: f64::from(wa.size.width),
                    h: f64::from(wa.size.height),
                },
            }
        })
        .collect()
}

fn work_of(m: &tauri::Monitor) -> Area {
    let wa = m.work_area();
    Area {
        x: f64::from(wa.position.x),
        y: f64::from(wa.position.y),
        w: f64::from(wa.size.width),
        h: f64::from(wa.size.height),
    }
}

fn outer(w: &WebviewWindow) -> Option<Area> {
    let p = w.outer_position().ok()?;
    let s = w.outer_size().ok()?;
    Some(Area {
        x: f64::from(p.x),
        y: f64::from(p.y),
        w: f64::from(s.width),
        h: f64::from(s.height),
    })
}

/// The main screen's work area (bottom-centre fallback).
fn primary_work(w: &WebviewWindow) -> Option<Area> {
    w.primary_monitor()
        .ok()
        .flatten()
        .or_else(|| w.current_monitor().ok().flatten())
        .map(|m| work_of(&m))
}

fn move_to(w: &WebviewWindow, at: (f64, f64)) -> tauri::Result<()> {
    w.set_position(PhysicalPosition::new(at.0.round() as i32, at.1.round() as i32))
}

// ---------------------------------------------------------------- mode switch

/// Switch the main window between the full window, the bar and the bar with
/// the Fail panel open. Shown without taking focus, except the panel.
pub(crate) fn switch(app: &AppHandle, w: &WebviewWindow, mode: WindowMode) -> tauri::Result<()> {
    let from = mode_now();
    match mode {
        WindowMode::Bar | WindowMode::Panel => {
            if from == FULL {
                // Style changes first: on macOS they reset the style mask, so they
                // must come before the window becomes a panel (and never while it is one).
                w.set_min_size(None::<Size>)?;
                w.set_decorations(false)?;
                w.set_resizable(false)?;
                w.set_always_on_top(true)?;
            } else if from == BAR {
                if let Some(a) = outer(w) {
                    set_bar_at((a.x, a.y));
                }
            }
            let panel = mode == WindowMode::Panel;
            MODE.store(if panel { PANEL } else { BAR }, SeqCst);
            w.set_size(LogicalSize::new(BAR_W, if panel { PANEL_H } else { bar_h() }))?;
            place(w, panel, from == FULL);
            if from == FULL {
                native::enter(app);
                watch(app);
            }
            if panel {
                // The Fail panel and reason prompts take the keyboard (Capture bar
                // focus rule) and give it back on close (bar_release_focus, F06-1).
                remember_previous(app, w);
                native::show(app, w);
                native::take_focus(app, w);
            } else {
                if from == PANEL {
                    native::drop_focus(app);
                }
                native::show(app, w);
            }
        }
        WindowMode::Full => {
            MODE.store(FULL, SeqCst);
            WATCH_GEN.fetch_add(1, SeqCst);
            native::leave(app, w);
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

/// Place the bar or the panel (sizes already set).
fn place(w: &WebviewWindow, panel: bool, entering: bool) {
    let Some(now) = outer(w) else { return };
    let all = screens(w);
    let home = screen_of(now, &all)
        .map(|s| s.work)
        .or_else(|| primary_work(w))
        .unwrap_or(Area {
            x: 0.0,
            y: 0.0,
            w: now.w,
            h: now.h,
        });
    // The bar's size in physical pixels on its screen.
    let scale = w.scale_factor().unwrap_or(1.0);
    let (bw, bh) = (BAR_W * scale, bar_h() * scale);
    let bar = if entering {
        // A new run: the place saved for these monitors, if it is on screen.
        let saved = load_positions_for(w, &all);
        bar_spot(saved, (bw, bh, BOTTOM_GAP * scale), &all, home)
    } else {
        // Back from the panel, or into it: where the bar was.
        bar_spot(bar_at(), (bw, bh, BOTTOM_GAP * scale), &all, home)
    };
    set_bar_at(bar);
    let at = if panel {
        let work = screen_of(
            Area {
                x: bar.0,
                y: bar.1,
                w: bw,
                h: bh,
            },
            &all,
        )
        .map(|s| s.work)
        .unwrap_or(home);
        panel_spot(bar, bh, bw, PANEL_H * scale, work)
    } else {
        bar
    };
    let _ = move_to(w, at);
}

fn load_positions_for(w: &WebviewWindow, all: &[Screen]) -> Option<(f64, f64)> {
    let app = w.app_handle();
    load_positions(app).get(&layout_key(all))
}

/// `WindowEvent::Moved` of the main window: in Bar mode the place is kept
/// and written to the positions file once the drag stops.
pub(crate) fn moved(app: &AppHandle, at: PhysicalPosition<i32>) {
    if mode_now() != BAR {
        return;
    }
    set_bar_at((f64::from(at.x), f64::from(at.y)));
    *LAST_MOVE.lock().unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
    if SAVE_PENDING.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SAVE_AFTER);
            let last = *LAST_MOVE.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_none_or(|t| t.elapsed() >= SAVE_AFTER) {
                break;
            }
        }
        SAVE_PENDING.store(false, SeqCst);
        if mode_now() != BAR {
            return;
        }
        let (Some(w), Some(at)) = (app.get_webview_window(MAIN), bar_at()) else {
            return;
        };
        save_spot(&app, &layout_key(&screens(&w)), at);
    });
}

/// While the bar is up, check every second that it is still on a screen; if
/// its monitor went away (or the resolution shrank) it moves to the bottom
/// centre of the main screen and the run logs `displayChanged` (AC-M03.N1).
fn watch(app: &AppHandle) {
    let gen = WATCH_GEN.fetch_add(1, SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(WATCH_EVERY);
        if WATCH_GEN.load(SeqCst) != gen || !in_bar() {
            return;
        }
        let Some(w) = app.get_webview_window(MAIN) else { return };
        let (Some(now), all) = (outer(&w), screens(&w)) else {
            continue;
        };
        if all.is_empty() || on_screen(now, &all) {
            continue;
        }
        let Some(home) = primary_work(&w) else { continue };
        let scale = w.scale_factor().unwrap_or(1.0);
        let (bw, bh) = (BAR_W * scale, bar_h() * scale);
        let bar = bottom_centre(home, bw, bh, BOTTOM_GAP * scale);
        set_bar_at(bar);
        let at = if mode_now() == PANEL {
            panel_spot(bar, bh, bw, PANEL_H * scale, home)
        } else {
            bar
        };
        let _ = move_to(&w, at);
        let state = app.state::<AppState>();
        let mut eng = crate::commands::lock(&state);
        if eng.recording_run().is_some() {
            if let Err(e) = eng.log_display_changed() {
                eprintln!("warning: could not log displayChanged: {e}");
            }
        }
    });
}

// ---------------------------------------------------------------- show and focus

/// Show the bar again after a capture hid it, or after Show/hide: never
/// activating it (F06-N2, F21 P2-4). In the Fail panel the panel gets the
/// keyboard back, since the tester is typing there.
pub(crate) fn reshow(app: &AppHandle, w: &WebviewWindow) {
    match mode_now() {
        PANEL => {
            native::show(app, w);
            native::take_focus(app, w);
        }
        BAR => native::show(app, w),
        _ => {
            let _ = w.show();
        }
    }
}

/// Show the bar and give it the keyboard (Focus bar, Result menu, a text
/// field in the bar, "Start a quick run?"), remembering the app under test.
pub(crate) fn take_focus(app: &AppHandle, w: &WebviewWindow) {
    remember_previous(app, w);
    if in_bar() {
        native::show(app, w);
        native::take_focus(app, w);
    } else {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Give the keyboard back to the app under test (Esc in focus mode, panel
/// closed, step text saved). Best effort.
pub(crate) fn release_focus(app: &AppHandle, previous: Option<isize>) {
    native::release(app, previous);
}

/// Windows: the foreground window before Testmate takes the keyboard, so it
/// can be given back. Our own window never counts (a Fail from the Result
/// menu is already in Testmate).
fn remember_previous(app: &AppHandle, w: &WebviewWindow) {
    let Some(fg) = crate::hotkeys::focus::remember() else {
        return;
    };
    if Some(fg) == hwnd_of(w) {
        return;
    }
    crate::prefs::keys(&app.state::<AppState>()).previous = Some(fg);
}

/// The Win32 handle of a window (`None` on other systems).
pub(crate) fn hwnd_of(w: &WebviewWindow) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

// ---------------------------------------------------------------- macOS

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use objc2_app_kit::{NSApplication, NSRunningApplication, NSWindowCollectionBehavior, NSWindowStyleMask};
    use objc2_foundation::MainThreadMarker;
    use tauri_nspanel::{CollectionBehavior, ManagerExt, WebviewWindowExt};

    /// Whether the bar may become the key window now. False while it only
    /// shows buttons: a click then never takes typing from the app under test.
    static KEYABLE: AtomicBool = AtomicBool::new(false);

    pub(super) fn keyable() -> bool {
        KEYABLE.load(SeqCst)
    }

    #[allow(unsafe_code)] // the macro defines an Objective-C class
    mod class {
        use super::keyable;

        tauri_nspanel::tauri_panel! {
            panel!(TestmateBarPanel {
                config: {
                    can_become_key_window: keyable(),
                    can_become_main_window: false,
                    is_floating_panel: true,
                    becomes_key_only_if_needed: true,
                    hides_on_deactivate: false,
                    works_when_modal: true
                }
            })
        }
    }
    use class::TestmateBarPanel;

    fn panel(app: &AppHandle) -> Option<tauri_nspanel::PanelHandle<tauri::Wry>> {
        app.get_webview_panel(MAIN).ok()
    }

    /// The window becomes a non-activating panel for the run (once per run).
    pub(super) fn enter(app: &AppHandle) {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            if panel(&a).is_some() {
                return;
            }
            let Some(w) = a.get_webview_window(MAIN) else { return };
            match w.to_panel::<TestmateBarPanel<tauri::Wry>>() {
                Ok(p) => {
                    if let Err(e) = p.add_style_mask(NSWindowStyleMask::NonactivatingPanel) {
                        eprintln!("warning: the bar may take focus: {e}");
                    }
                    // NSFloatingWindowLevel, like the region overlay, so the overlay stays above it.
                    p.set_level(3);
                    p.set_collection_behavior(
                        CollectionBehavior::new()
                            .can_join_all_spaces()
                            .full_screen_auxiliary()
                            .stationary()
                            .ignores_cycle()
                            .value(),
                    );
                }
                Err(e) => eprintln!("warning: the bar stays a normal window: {e}"),
            }
        });
    }

    /// Back to a normal window for Review and Home.
    pub(super) fn leave(app: &AppHandle, _w: &WebviewWindow) {
        KEYABLE.store(false, SeqCst);
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(p) = panel(&a) else { return };
            let mask = p.as_panel().styleMask();
            let _ = p.set_style_mask(mask & !NSWindowStyleMask::NonactivatingPanel);
            p.set_collection_behavior(NSWindowCollectionBehavior::Default);
            let _ = p.to_window();
        });
    }

    /// Order the bar front without making it key or activating Testmate.
    pub(super) fn show(app: &AppHandle, _w: &WebviewWindow) {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || match panel(&a) {
            Some(p) => p.show(),
            None => {
                if let Some(w) = a.get_webview_window(MAIN) {
                    let _ = w.show();
                }
            }
        });
    }

    /// The panel becomes key (typing goes to Testmate) without activating
    /// the app, so the app under test stays frontmost.
    pub(super) fn take_focus(app: &AppHandle, _w: &WebviewWindow) {
        KEYABLE.store(true, SeqCst);
        let a = app.clone();
        let _ = app.run_on_main_thread(move || match panel(&a) {
            Some(p) => p.show_and_make_key(),
            None => {
                if let Some(w) = a.get_webview_window(MAIN) {
                    let _ = w.set_focus();
                }
            }
        });
    }

    /// The panel stops taking keys (back from the Fail panel to the bar).
    pub(super) fn drop_focus(_app: &AppHandle) {
        KEYABLE.store(false, SeqCst);
    }

    /// Give the keyboard back. A panel that never activated Testmate just
    /// resigns key; if Testmate is the active app (it was started from the
    /// full window), it hides for a moment so the previous app comes back.
    pub(super) fn release(app: &AppHandle, _previous: Option<isize>) {
        KEYABLE.store(false, SeqCst);
        let a = app.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = app.run_on_main_thread(move || {
            let active = NSRunningApplication::currentApplication().isActive();
            match panel(&a) {
                Some(p) => {
                    p.resign_key_window();
                    if !active && p.as_panel().isKeyWindow() {
                        // Still key: ordering it out hands the keys back to
                        // the active app; it comes straight back, not key.
                        p.hide();
                        p.show();
                    }
                    if active {
                        let _ = a.hide();
                    }
                    let _ = tx.send(active);
                }
                None => {
                    let _ = a.hide();
                    let _ = tx.send(true);
                }
            }
        });
        if !rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false) {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                NSApplication::sharedApplication(mtm).unhideWithoutActivation();
            }
            match panel(&a) {
                Some(p) => p.show(),
                None => {
                    if let Some(w) = a.get_webview_window(MAIN) {
                        // Shown again without taking the keyboard focus back.
                        let _ = w.set_focusable(false);
                        let _ = w.show();
                        let _ = w.set_focusable(true);
                    }
                }
            }
        });
    }

    /// For the selftest and tests: the class answers "no key" by default.
    #[cfg(test)]
    pub(super) fn keyable_now() -> bool {
        keyable()
    }
}

// ---------------------------------------------------------------- Windows

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod native {
    use super::*;

    const SW_SHOWNOACTIVATE: i32 = 4;
    const HWND_TOPMOST: isize = -1;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;

    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    /// `WS_EX_NOACTIVATE`: a click never activates the bar.
    pub(super) fn enter(app: &AppHandle) {
        if let Some(w) = app.get_webview_window(MAIN) {
            let _ = w.set_focusable(false);
        }
    }

    pub(super) fn leave(_app: &AppHandle, w: &WebviewWindow) {
        let _ = w.set_focusable(true);
    }

    /// `SW_SHOWNOACTIVATE` + topmost without activation, never `SW_SHOW`.
    pub(super) fn show(app: &AppHandle, w: &WebviewWindow) {
        let Some(h) = hwnd_of(w) else {
            let _ = w.show();
            return;
        };
        let _ = app.run_on_main_thread(move || {
            // SAFETY: a live top-level window handle from tao; a stale one only makes the calls fail.
            unsafe {
                ShowWindow(h, SW_SHOWNOACTIVATE);
                SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        });
    }

    pub(super) fn take_focus(_app: &AppHandle, w: &WebviewWindow) {
        let _ = w.set_focusable(true);
        let _ = w.set_focus();
    }

    pub(super) fn drop_focus(app: &AppHandle) {
        if let Some(w) = app.get_webview_window(MAIN) {
            let _ = w.set_focusable(false);
        }
    }

    pub(super) fn release(app: &AppHandle, previous: Option<isize>) {
        if let Some(h) = previous {
            // SAFETY: a handle from GetForegroundWindow; a stale one only makes the call fail.
            let _ = unsafe { SetForegroundWindow(h) };
        }
        if in_bar() {
            drop_focus(app);
        }
    }
}

// ---------------------------------------------------------------- others (Linux builds, CI)

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod native {
    use super::*;

    pub(super) fn enter(_app: &AppHandle) {}
    pub(super) fn leave(_app: &AppHandle, _w: &WebviewWindow) {}
    pub(super) fn show(_app: &AppHandle, w: &WebviewWindow) {
        let _ = w.show();
    }
    pub(super) fn take_focus(_app: &AppHandle, w: &WebviewWindow) {
        let _ = w.set_focus();
    }
    pub(super) fn drop_focus(_app: &AppHandle) {}
    pub(super) fn release(_app: &AppHandle, _previous: Option<isize>) {}
}

/// Saved positions as a map, for the tests.
#[cfg(test)]
fn as_map(p: &Positions) -> std::collections::BTreeMap<String, (f64, f64)> {
    p.spots.iter().map(|s| (s.layout.clone(), (s.x, s.y))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, x: f64, w: f64, h: f64, scale: f64) -> Screen {
        Screen {
            name: name.into(),
            size: (w as u32, h as u32),
            scale,
            work: Area { x, y: 0.0, w, h },
        }
    }

    /// F06-12: one key per desk, whatever order the system lists monitors in;
    /// another resolution or scale is another layout.
    #[test]
    fn layout_key_is_the_sorted_monitor_list() {
        let a = screen("Built-in", 0.0, 2880.0, 1800.0, 2.0);
        let b = screen("DELL U2720Q", 2880.0, 3840.0, 2160.0, 1.5);
        assert_eq!(layout_key(&[a.clone(), b.clone()]), layout_key(&[b.clone(), a.clone()]));
        assert_eq!(layout_key(std::slice::from_ref(&a)), "Built-in:2880x1800@200");
        let mut b2 = b.clone();
        b2.scale = 2.0;
        assert_ne!(layout_key(&[a.clone(), b]), layout_key(&[a, b2]));
    }

    /// AC-M03.N1: a bar on a monitor that was unplugged is off screen and goes
    /// back to bottom-centre of the main screen; one still on a screen stays.
    #[test]
    fn a_bar_on_an_unplugged_monitor_comes_back_to_the_main_screen() {
        let laptop = screen("Built-in", 0.0, 2880.0, 1800.0, 2.0);
        let external = screen("DELL", 2880.0, 3840.0, 2160.0, 1.0);
        let saved = Some((4000.0, 1900.0)); // on the external monitor
        let (w, h) = (960.0, 224.0);
        let size = (w, h, 48.0);
        assert_eq!(
            bar_spot(saved, size, &[laptop.clone(), external], laptop.work),
            (4000.0, 1900.0)
        );
        let back = bar_spot(saved, size, std::slice::from_ref(&laptop), laptop.work);
        assert_eq!(back, ((2880.0 - 960.0) / 2.0, 1800.0 - 224.0 - 48.0));
        assert!(on_screen(
            Area {
                x: back.0,
                y: back.1,
                w,
                h
            },
            &[laptop]
        ));
    }

    /// A bar only a sliver of which is on a screen counts as off screen; one
    /// dragged half off an edge, still usable, stays where it is.
    #[test]
    fn on_screen_needs_a_usable_part_of_the_bar() {
        let s = [screen("A", 0.0, 1920.0, 1080.0, 1.0)];
        let bar = |x, y| Area {
            x,
            y,
            w: 480.0,
            h: 112.0,
        };
        assert!(on_screen(bar(100.0, 100.0), &s));
        assert!(on_screen(bar(1700.0, 100.0), &s), "220 px still on screen");
        assert!(!on_screen(bar(1900.0, 100.0), &s), "20 px is not enough to use it");
        assert!(!on_screen(bar(100.0, 1060.0), &s), "under the taskbar");
        assert!(!on_screen(bar(100.0, 100.0), &[]), "no monitors");
    }

    /// F06-N4: the panel grows upward from the bar and stays inside the work
    /// area; the bar's place is unchanged for the way back.
    #[test]
    fn the_panel_grows_up_from_the_bar_inside_the_work_area() {
        let work = Area {
            x: 0.0,
            y: 25.0,
            w: 1920.0,
            h: 1015.0,
        };
        assert_eq!(panel_spot((700.0, 900.0), 112.0, 480.0, 360.0, work), (700.0, 652.0));
        // Near the top: pushed down so the panel fits.
        assert_eq!(panel_spot((700.0, 40.0), 112.0, 480.0, 360.0, work), (700.0, 25.0));
        // Off the right edge: pulled in.
        assert_eq!(panel_spot((1800.0, 900.0), 112.0, 480.0, 360.0, work).0, 1440.0);
    }

    /// Positions are kept per layout, the newest wins, at most 16 layouts,
    /// and a damaged file means no saved places, never an error.
    #[test]
    fn positions_are_kept_per_layout_and_capped() {
        let mut p = Positions::default();
        p.put("a", 1.0, 2.0);
        p.put("b", 3.0, 4.0);
        p.put("a", 5.0, 6.0);
        assert_eq!(p.get("a"), Some((5.0, 6.0)));
        assert_eq!(p.spots.last().map(|s| s.layout.as_str()), Some("a"), "most recent last");
        for i in 0..20 {
            p.put(&format!("l{i}"), 0.0, 0.0);
        }
        assert_eq!(p.spots.len(), MAX_LAYOUTS);
        assert_eq!(p.get("a"), None, "the oldest went first");
        let back = Positions::parse(&serde_json::to_vec(&p).unwrap());
        assert_eq!(as_map(&back), as_map(&p));
        assert_eq!(Positions::parse(b"{not json"), Positions::default());
    }

    /// F06-6 (AC-M03.1): the bar window is 480 × 112.
    /// ★ FD-13, PO 7: with AI apps allowed the bar is 134 px from the
    /// start, before any app calls, so the AI apps row never resizes it;
    /// 112 otherwise. A state change resizes at most once: repeating the
    /// same state is no change. (Guard: `bar_height`; old code: a fixed
    /// 112.)
    #[test]
    fn bar_height_reserved_when_ai_apps_allowed() {
        assert_eq!(bar_height(true), 134.0);
        assert_eq!(bar_height(false), BAR_H);
        assert!(agent_row_change(true), "off → on");
        assert_eq!(bar_h(), 134.0);
        assert!(!agent_row_change(true), "on again: no second resize");
        assert!(agent_row_change(false), "on → off");
        assert_eq!(bar_h(), 112.0);
        assert!(!agent_row_change(false));
    }

    #[test]
    fn the_bar_is_480_by_112() {
        assert_eq!((BAR_W, BAR_H), (480.0, 112.0));
    }

    /// F06-N1 / F21-3: the main window accepts the first click (no click is
    /// swallowed on an inactive bar) and is protected before its first paint.
    #[test]
    fn main_window_config_accepts_the_first_click_and_is_protected_from_the_start() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let main = conf["app"]["windows"]
            .as_array()
            .and_then(|ws| ws.iter().find(|w| w["label"] == "main"))
            .cloned()
            .unwrap();
        assert_eq!(main["acceptFirstMouse"], true);
        assert_eq!(main["contentProtected"], true);
    }

    /// The bar panel never takes keys unless Testmate asks for them.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_bar_panel_is_not_key_by_default() {
        assert!(!native::keyable_now());
    }
}
