//! Full-screen capture from the bar button and the hotkey (AC-M05.1, AC-M05.2).

use super::*;

// ---------------------------------------------------------------- capture

/// How Testmate keeps itself out of its own captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepOut {
    /// Protection in force: windows stay visible and are protected
    /// (macOS `NSWindowSharingNone`, Windows `WDA_EXCLUDEFROMCAPTURE`).
    Protect,
    /// Protection off (the setting, or "Show Testmate in screen shares" for
    /// this run), or a system that can't exclude windows: the bar is hidden
    /// for the capture.
    Hide,
}

/// `WDA_EXCLUDEFROMCAPTURE` needs Windows 10 2004 (build 19041); older
/// builds ignore it and tao drops the error (review F21-1).
pub(crate) const MIN_PROTECT_BUILD: u32 = 19041;

/// Whether this system can leave a window out of captures and shares.
pub(crate) fn protection_supported_on(windows: bool, build: u32) -> bool {
    !windows || build >= MIN_PROTECT_BUILD
}

/// [`protection_supported_on`] for this machine (read once).
pub(crate) fn protection_supported() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let build = probes::windows_build(&os_info::get().version().to_string());
        protection_supported_on(cfg!(target_os = "windows"), build)
    })
}

/// The one protection value every window, capture and Settings save uses
/// (F21 P2-2): the `captureProtection` setting, unless the tester chose
/// "Show Testmate in screen shares (this run)".
pub(crate) fn effective_protection(setting: bool, run_override: bool) -> bool {
    setting && !run_override
}

/// The choice for one capture. Protection that the system can't apply
/// falls back to hiding the windows (F21-1).
pub(crate) fn keep_out(effective: bool, supported: bool) -> KeepOut {
    if effective && supported {
        KeepOut::Protect
    } else {
        KeepOut::Hide
    }
}

/// The run that "Show Testmate in screen shares (this run)" is on for.
/// Memory only: never written, gone at app start, and void once that run is
/// no longer the one recording (Finish, Stop, another run).
static SHARE_OVERRIDE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The override counts only for the run it was chosen in, while it records.
pub(crate) fn override_applies(chosen_for: Option<&str>, recording: Option<&str>) -> bool {
    chosen_for.is_some() && chosen_for == recording
}

fn share_override(app: &AppHandle) -> bool {
    let chosen = SHARE_OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if chosen.is_none() {
        return false;
    }
    let recording = lock(&app.state::<AppState>()).recording_run();
    let on = override_applies(chosen.as_deref(), recording.as_deref());
    if !on {
        // The run ended: the override is gone for good.
        *SHARE_OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
    on
}

fn protection_setting(app: &AppHandle) -> bool {
    lock(&app.state::<AppState>()).settings().capture_protection
}

/// [`effective_protection`] as it is now.
pub(crate) fn effective(app: &AppHandle) -> bool {
    effective_protection(protection_setting(app), share_override(app))
}

/// The content protection last set on the main window: 0 not known yet,
/// 1 off, 2 on. Only this module sets it, so a capture with protection
/// already on makes no window call and skips the 50 ms settle wait.
static MAIN_PROTECTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Set protection through `set` unless `cache` says it is already `on`.
/// Returns whether `set` was called. A failed call leaves the state unknown.
fn protect_cached(cache: &std::sync::atomic::AtomicU8, on: bool, set: impl FnOnce(bool) -> bool) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    let want = if on { 2 } else { 1 };
    if cache.load(SeqCst) == want {
        return false;
    }
    let ok = set(on);
    cache.store(if ok { want } else { 0 }, SeqCst);
    true
}

/// Set the main window's protection; `true` when it changed (or was unknown).
fn protect_main(w: &tauri::WebviewWindow, on: bool) -> bool {
    protect_cached(&MAIN_PROTECTED, on, |on| w.set_content_protected(on).is_ok())
}

/// Apply a protection value to every Testmate window. Off clears it, so
/// system screenshots and shares show the app.
fn apply_protection(app: &AppHandle, on: bool) {
    for w in app.webview_windows().values() {
        if w.label() == "main" {
            protect_main(w, on);
        } else {
            let _ = w.set_content_protected(on);
        }
    }
}

/// Apply [`effective`] to every window: at start, after a Settings save or
/// reset, when the run override changes and when the bar comes or goes.
pub(crate) fn apply_effective(app: &AppHandle) {
    apply_protection(app, effective(app));
}

/// Keep the main window (bar) out of the next capture. Returns whether it
/// was hidden, so [`show_main`] can show it again.
pub(super) fn hide_main(app: &AppHandle) -> bool {
    let Some(w) = main_window(app) else { return false };
    // Read on each capture: a change in Settings or the ⋯ menu applies at once.
    let on = effective(app);
    if keep_out(on, protection_supported()) == KeepOut::Protect {
        // Visible on screen, absent from the image: nothing jumps. Already
        // protected (the usual case): no window call and no wait.
        if protect_main(&w, true) {
            // One frame for the window server to take the new sharing state.
            std::thread::sleep(Duration::from_millis(50));
        }
        return false;
    }
    // Hidden only while Testmate itself captures, so system screenshots and
    // screen sharing still show the app the rest of the time (when off). On a
    // Windows build without WDA_EXCLUDEFROMCAPTURE this is the only way to
    // keep the bar out of the evidence (F21-1).
    if protect_main(&w, true) {
        std::thread::sleep(Duration::from_millis(50));
    }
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

/// Show the bar again after a capture, without taking the keyboard from the
/// app under test (F21 P2-4, F06-N2), and put protection back as it should be.
pub(super) fn show_main(app: &AppHandle, was_hidden: bool) {
    if let Some(w) = main_window(app) {
        if was_hidden {
            crate::bar_window::reshow(app, &w);
        }
        protect_main(&w, effective(app));
    }
}

/// The ⋯ menu state for "Show Testmate in screen shares (this run)".
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProtectionState {
    /// The `captureProtection` setting.
    setting: bool,
    /// The run override is on: Testmate shows in shares until the run ends.
    show_in_shares: bool,
    /// This system can hide Testmate from shares at all (Windows ≥ 19041, macOS).
    supported: bool,
}

/// `protection_override {showInShares?}`: turn the run-only override on or
/// off (needs a recording run), or just read it when the argument is left
/// out. Applied to every window at once.
#[tauri::command]
pub(crate) fn protection_override(app: AppHandle, show_in_shares: Option<bool>) -> AppResult<ProtectionState> {
    if let Some(on) = show_in_shares {
        let run = lock(&app.state::<AppState>()).recording_run();
        if on && run.is_none() {
            return Err(AppError::Other("Start a run first.".into()));
        }
        *SHARE_OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = if on { run } else { None };
        apply_effective(&app);
    }
    Ok(ProtectionState {
        setting: protection_setting(&app),
        show_in_shares: share_override(&app),
        supported: protection_supported(),
    })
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

/// Event: "Ask each time" with no answer yet. The UI shows Full screen /
/// Region and calls `run_capture` with the chosen mode.
pub(crate) const CAPTURE_ASK_EVENT: &str = "capture-ask";

/// What one capture request does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    Full,
    /// `fixed`: "Same region every time" applies; otherwise a new box.
    Region {
        fixed: bool,
    },
    /// "Ask each time" and no mode given: ask the tester, capture nothing.
    Ask,
}

/// The capture decision from the settings and the request's mode. An
/// explicit "region" (⋯ Region, the Ask answer) always draws a new box.
pub(crate) fn decide(s: &crate::settings::Settings, mode: Option<&str>) -> Result<Decision, String> {
    Ok(match mode {
        Some("region") => Decision::Region { fixed: false },
        Some("full") => Decision::Full,
        Some(other) => return Err(format!("Unknown capture mode: {other}")),
        None => match s.capture_mode {
            CaptureChoice::Full => Decision::Full,
            CaptureChoice::Region => Decision::Region {
                fixed: s.region_mode == RegionMode::Fixed,
            },
            CaptureChoice::Ask => Decision::Ask,
        },
    })
}

/// Capture from the bar button or the hotkey. `mode`: `"full"`, `"region"`,
/// or `None` for the Settings choice. `None` when a region selection was
/// cancelled, or when "Ask each time" sent `capture-ask` instead.
pub(super) fn do_capture(app: &AppHandle, mode: Option<&str>) -> AppResult<Option<CaptureOutcome>> {
    let state = app.state::<AppState>();
    let decision = {
        let eng = lock(&state);
        decide(eng.settings(), mode).map_err(AppError::Other)?
    };
    match decision {
        Decision::Ask => {
            let _ = app.emit(CAPTURE_ASK_EVENT, serde_json::json!({}));
            return Ok(None);
        }
        Decision::Region { fixed } => return super::region::region(app, fixed),
        Decision::Full => {}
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
/// `null` when the region selection was cancelled with Esc. It waits its
/// turn behind any capture in progress (one at a time, F08-3).
#[tauri::command]
pub(crate) async fn run_capture(app: AppHandle, mode: Option<String>) -> AppResult<Option<CaptureOutcome>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || super::queue::from_ui(&a, mode))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

/// What an AI app's shot gives the dispatcher.
pub(crate) type AgentShot = AppResult<Option<(Vec<CapturedImage>, CaptureMode)>>;

/// An AI app's screenshot (P4, FD-16, FD-17): the same keep-out path as a
/// human capture (protection on: no window call; a change waits the 50 ms
/// settle; off or an old Windows build: the bar hides and comes back
/// without being activated), then the outline on the captured display.
/// Region is the tester's fixed box only, never the picker (`None` when
/// there is none or it no longer fits).
pub(crate) fn agent_shot(app: &AppHandle, shot: crate::mcp::write_tools::Shot) -> AgentShot {
    let state = app.state::<AppState>();
    let clock = state.clock;
    let (images, mode) = match shot {
        crate::mcp::write_tools::Shot::Full => {
            let mode = lock(&state).full_capture_mode();
            let mut cap = HidingCapturer {
                app: app.clone(),
                inner: screen_capturer(app, &clock),
            };
            let images = cap.capture(&CaptureRequest {
                mode,
                delay_ms: 0,
                region: None,
            })?;
            (images, mode)
        }
        crate::mcp::write_tools::Shot::FixedRegion => match super::region::fixed_region_image(app, &clock)? {
            super::region::FixedImage::Image(img) => (vec![img], CaptureMode::Region),
            _ => return Ok(None),
        },
    };
    if let Some(img) = images.first() {
        super::region::agent_outline(app, img.rect);
    }
    Ok(Some((images, mode)))
}

/// The shutter the dispatcher calls for `run_capture`.
pub(crate) fn agent_shutter(app: &AppHandle) -> crate::mcp::write_tools::Shutter {
    let app = app.clone();
    std::sync::Arc::new(move |shot| super::queue::from_agent(&app, shot))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owner decision: `captureProtection` is on by default; on protects
    /// the windows in place, off hides the bar for the capture.
    /// Round-3 perf: protection already on means no window call (and no
    /// settle wait) per capture; a change or a failed call calls again.
    #[test]
    fn protection_is_set_only_when_it_changes() {
        let cache = std::sync::atomic::AtomicU8::new(0);
        let calls = std::cell::Cell::new(0);
        let set = |ok: bool| {
            let calls = &calls;
            move |_on: bool| {
                calls.set(calls.get() + 1);
                ok
            }
        };
        assert!(protect_cached(&cache, true, set(true)), "unknown at first");
        assert!(!protect_cached(&cache, true, set(true)), "already on");
        assert!(!protect_cached(&cache, true, set(true)));
        assert_eq!(calls.get(), 1);
        assert!(protect_cached(&cache, false, set(true)), "turned off");
        assert!(
            protect_cached(&cache, true, set(false)),
            "on again, but the call failed"
        );
        assert!(protect_cached(&cache, true, set(true)), "a failed call is retried");
        assert_eq!(calls.get(), 4);
    }

    #[test]
    fn capture_protection_is_on_by_default_and_picks_protect_or_hide() {
        let s = crate::settings::Settings::default();
        assert!(s.capture_protection);
        assert_eq!(keep_out(s.capture_protection, true), KeepOut::Protect);
        assert_eq!(keep_out(false, true), KeepOut::Hide);
        let off: crate::settings::Settings = serde_yaml_ng::from_str("captureProtection: false\n").unwrap();
        assert_eq!(keep_out(off.capture_protection, true), KeepOut::Hide);
        let old: crate::settings::Settings = serde_yaml_ng::from_str("theme: dark\n").unwrap();
        assert!(old.capture_protection, "files without the key get the default");
    }

    /// ★ F21-1: Windows 10 1903/1909 (18362, 18363) can't exclude windows from
    /// captures, so protection on falls back to hiding the bar for each
    /// capture; 2004 (19041) and later, Windows 11 and macOS protect.
    #[test]
    fn old_windows_builds_hide_the_bar_instead_of_protecting_it() {
        for build in [18362, 18363, 19040] {
            assert!(!protection_supported_on(true, build), "build {build}");
            assert_eq!(keep_out(true, protection_supported_on(true, build)), KeepOut::Hide);
        }
        for build in [19041, 19045, 22000, 22631, 26100] {
            assert!(protection_supported_on(true, build), "build {build}");
            assert_eq!(keep_out(true, protection_supported_on(true, build)), KeepOut::Protect);
        }
        assert!(protection_supported_on(false, 0), "macOS");
        assert_eq!(keep_out(false, false), KeepOut::Hide);
    }

    /// ★ F21 P2-2: one effective value. "Show Testmate in screen shares (this
    /// run)" turns protection off for every window and makes the next capture
    /// take the Hide path, so the capture can't switch protection back on;
    /// when the run ends (or another run records) protection is back.
    #[test]
    fn the_run_override_wins_until_its_run_ends() {
        let on = override_applies(Some("run-1"), Some("run-1"));
        assert!(on);
        assert!(!effective_protection(true, on), "shown in shares this run");
        assert_eq!(keep_out(effective_protection(true, on), true), KeepOut::Hide);
        // Finish / Stop: no run records any more.
        let after = override_applies(Some("run-1"), None);
        assert!(effective_protection(true, after), "protected again after the run");
        assert_eq!(keep_out(effective_protection(true, after), true), KeepOut::Protect);
        // Another run: the override was for the old one only.
        assert!(!override_applies(Some("run-1"), Some("run-2")));
        assert!(!override_applies(None, Some("run-1")));
        // Setting off: the override changes nothing.
        assert!(!effective_protection(false, false));
    }

    /// The ⋯ menu reads `{setting, showInShares, supported}` (ipc-contract).
    #[test]
    fn protection_state_is_camel_case() {
        let v = serde_json::to_value(ProtectionState {
            setting: true,
            show_in_shares: false,
            supported: true,
        })
        .unwrap();
        assert_eq!(
            v,
            serde_json::json!({"setting": true, "showInShares": false, "supported": true})
        );
    }

    /// "Ask each time" with no mode asks (capture-ask) and captures nothing;
    /// an explicit mode is the answer. Region follows "Same region every time".
    #[test]
    fn capture_decision_asks_only_for_ask_with_no_mode() {
        use crate::settings::Settings;
        let with = |c: CaptureChoice, r: RegionMode| Settings {
            capture_mode: c,
            region_mode: r,
            ..Settings::default()
        };
        let ask = with(CaptureChoice::Ask, RegionMode::Fixed);
        assert_eq!(decide(&ask, None), Ok(Decision::Ask));
        assert_eq!(decide(&ask, Some("full")), Ok(Decision::Full));
        assert_eq!(decide(&ask, Some("region")), Ok(Decision::Region { fixed: false }));
        assert_eq!(decide(&Settings::default(), None), Ok(Decision::Full));
        let fixed = with(CaptureChoice::Region, RegionMode::Fixed);
        assert_eq!(decide(&fixed, None), Ok(Decision::Region { fixed: true }));
        assert_eq!(decide(&fixed, Some("region")), Ok(Decision::Region { fixed: false }));
        let draw = with(CaptureChoice::Region, RegionMode::Draw);
        assert_eq!(decide(&draw, None), Ok(Decision::Region { fixed: false }));
        assert!(decide(&draw, Some("window")).is_err());
    }
}
