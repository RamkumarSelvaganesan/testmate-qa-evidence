//! Probes and one-click fixes for the first-run pre-check (PRD M14).
//!
//! Each probe looks at the machine and returns a [`Status`]; each fix does
//! what `testmate_core::precheck` says for that check, using the vendor's
//! evergreen source when something has to be installed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use testmate_core::precheck::{self, CheckId, Fix, Status};

use crate::commands::AppState;
use crate::hotkeys::Registrar;
use crate::settings::Hotkeys;

/// Where users get help for checks the app cannot fix itself: the public
/// releases page (the code repository is private, so its links 404).
const HELP_BASE: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases";

/// The help page for a `Fix::Help` article.
pub(crate) fn help_url(article: &str) -> String {
    let anchor = match article {
        // The download table lists the supported systems.
        "supported-systems" => "#download",
        _ => "#help-and-feedback",
    };
    format!("{HELP_BASE}{anchor}")
}

/// Set once the tester has opened the Screen Recording settings from the pre-check.
///
/// macOS only reports a newly granted Screen Recording permission to an app
/// after it restarts, so from then on the fix for that check is a restart.
/// The Screen Recording page of System Settings.
#[cfg(target_os = "macos")]
const SCREEN_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

static SCREEN_SETTINGS_OPENED: AtomicBool = AtomicBool::new(false);

/// True when the Screen Recording fix should now restart the app.
pub(crate) fn screen_restart_pending() -> bool {
    SCREEN_SETTINGS_OPENED.load(Ordering::Relaxed)
}

pub(crate) struct Context<'a> {
    app: &'a AppHandle,
    home: Option<PathBuf>,
    /// The results folder in use: Settings → Output folder, else the default.
    output: Option<PathBuf>,
}

fn ok(detail: impl Into<String>) -> Status {
    Status::Ok { detail: detail.into() }
}

fn missing(detail: impl Into<String>) -> Status {
    Status::Missing { detail: detail.into() }
}

fn action(detail: impl Into<String>) -> Status {
    Status::NeedsAction { detail: detail.into() }
}

impl<'a> Context<'a> {
    pub(crate) fn new(app: &'a AppHandle) -> Self {
        let home = app.path().home_dir().ok();
        // The folder the exports use (P2): the one set in Settings, else the
        // default. Without the app state (never in the app) the default.
        let in_use = app
            .try_state::<AppState>()
            .map(|s| crate::commands::lock(&s).output_root());
        let output = results_folder(in_use, home.as_deref());
        Context { app, home, output }
    }

    /// The results folder in use (PRD Configuration: Output folder).
    pub(crate) fn output_dir(&self) -> Option<PathBuf> {
        self.output.clone()
    }

    pub(crate) fn probe(&self, id: CheckId) -> Status {
        match id {
            CheckId::OsVersion => os_version(),
            CheckId::ScreenRecordingPermission => screen_recording(),
            CheckId::WebView2Runtime => webview2(),
            CheckId::OutputFolderWritable => self.output_writable(),
            CheckId::DiskSpace => self.disk_space(),
            CheckId::HotkeysFree => self.hotkeys_free(),
            CheckId::SupportedBrowser => supported_browser(),
            CheckId::NativeHostRegistered => self.native_host(),
            CheckId::CompanionExtension => self.companion_extension(),
            // No Jira site is set until the tester adds one; update checks are
            // off by default.
            CheckId::JiraReachable | CheckId::AppUpToDate => Status::Skipped,
        }
    }

    pub(crate) fn fix(&self, id: CheckId) -> Result<String, String> {
        let check = precheck::checks_for(platform())
            .into_iter()
            .find(|c| c.id == id)
            .ok_or("this check does not apply here")?;
        match check.fix {
            Fix::OpenSettings { .. } if id == CheckId::ScreenRecordingPermission && screen_restart_pending() => {
                self.app.restart()
            }
            Fix::OpenSettings { target } if id == CheckId::DiskSpace => {
                self.open(target)?;
                Ok("Opened the storage settings.".into())
            }
            Fix::OpenSettings { target } => {
                if id == CheckId::ScreenRecordingPermission {
                    request_screen_recording();
                    SCREEN_SETTINGS_OPENED.store(true, Ordering::Relaxed);
                }
                self.open(target)?;
                // The row's detail now says what to do next (P8).
                Ok("Opened System Settings.".into())
            }
            Fix::OpenStore { name, url } => {
                self.open(url)?;
                Ok(format!("Opened {name}."))
            }
            Fix::Help { article } => {
                self.open(&help_url(article))?;
                Ok("Opened the help page.".into())
            }
            Fix::Restart => self.app.restart(),
            Fix::InstallLatest {
                name,
                url,
                silent_args,
                signer,
            } => install_latest(name, url, silent_args, signer),
            // A folder that fails after the probe tried to create it is
            // not fixed by trying again: pick another one (N1).
            Fix::AppAction { .. } if id == CheckId::OutputFolderWritable => match self.output_writable() {
                s if s.passed() => Ok(format!(
                    "{} is ready.",
                    self.output_dir().map(|d| d.display().to_string()).unwrap_or_default()
                )),
                _ => self.choose_output_folder(),
            },
            Fix::AppAction { action } => self.app_action(action),
        }
    }

    fn open(&self, url: &str) -> Result<(), String> {
        self.app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
    }

    /// A stale Screen Recording entry (left by an earlier build with another
    /// signature) shows the switch on while macOS still refuses: remove the
    /// entry, add the app again and open the settings page.
    #[cfg(target_os = "macos")]
    fn reset_screen_permission(&self) -> Result<String, String> {
        let id = self.app.config().identifier.clone();
        let status = std::process::Command::new("/usr/bin/tccutil")
            .args(["reset", "ScreenCapture", &id])
            .status()
            .map_err(|e| format!("Could not reset the permission: {e}"))?;
        if !status.success() {
            return Err(format!(
                "Could not reset the permission (tccutil exited with {status})."
            ));
        }
        request_screen_recording();
        SCREEN_SETTINGS_OPENED.store(true, Ordering::Relaxed);
        self.open(SCREEN_SETTINGS)?;
        Ok("Permission reset. In System Settings turn Testmate QA Evidence on again, then come back and click Restart.".into())
    }

    #[cfg(not(target_os = "macos"))]
    fn reset_screen_permission(&self) -> Result<String, String> {
        Err("Screen Recording permission is a macOS setting; this computer does not use it.".into())
    }

    /// Run the second action of a row (`secondaryFix`).
    pub(crate) fn secondary_fix(&self, id: CheckId) -> Result<String, String> {
        match id {
            CheckId::ScreenRecordingPermission => self.reset_screen_permission(),
            CheckId::OutputFolderWritable => self.choose_output_folder(),
            _ => Err("This check has no second action.".into()),
        }
    }

    /// "Choose folder…" (P18): the folder picker, then save it as the
    /// output folder. Cancel changes nothing and says nothing.
    fn choose_output_folder(&self) -> Result<String, String> {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = self
            .app
            .dialog()
            .file()
            .set_title("Save reports to")
            .blocking_pick_folder()
        else {
            return Ok(String::new());
        };
        let path = picked.into_path().map_err(|e| e.to_string())?;
        let state = self.app.try_state::<AppState>().ok_or("The app is still starting.")?;
        let shown = path.display().to_string();
        crate::prefs::update_user(&state, |s| s.output_dir = shown.clone()).map_err(|e| e.to_string())?;
        Ok(format!("Reports now go to {shown}."))
    }

    fn app_action(&self, action: &str) -> Result<String, String> {
        match action {
            "createOutputFolder" => {
                let dir = self.output_dir().ok_or("no home folder found")?;
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("Could not create {}: {e}. Choose another folder.", dir.display()))?;
                Ok(format!("Created {}.", dir.display()))
            }
            // The UI opens Settings → Capture → Hotkeys itself (P3); this
            // answer is for a caller that asks the backend.
            "openHotkeySettings" => Ok("Change the keys in Settings → Capture → Hotkeys.".into()),
            "resetScreenPermission" => self.reset_screen_permission(),
            "registerNativeHost" => {
                let (home, data, exe) = self.host_paths().ok_or("no home folder found")?;
                crate::ext::register_host(&home, &data, &exe)
            }
            "installExtension" => {
                let target = crate::commands::extension_dir(self.app).map_err(|e| e.to_string())?;
                let r = crate::ext::install(&crate::commands::bundled_extension(self.app), &target, false)?;
                let _ = self.app.opener().open_path(r.path.clone(), None::<&str>);
                Ok(format!(
                    "The extension {} is in {}. In Chrome or Edge open the extensions page, turn on Developer mode, click Load unpacked and choose that folder.",
                    r.version, r.path
                ))
            }
            other => Err(format!("Unknown fix {other}.")),
        }
    }

    fn host_paths(&self) -> Option<(PathBuf, PathBuf, PathBuf)> {
        let home = self.app.path().home_dir().ok()?;
        let data = testmate_nm_host::app_data_dir().or_else(|| self.app.path().app_local_data_dir().ok())?;
        Some((home, data, std::env::current_exe().ok()?))
    }

    /// The app is registered as the browsers' native-messaging host.
    fn native_host(&self) -> Status {
        match self.host_paths() {
            Some((home, data, exe)) if crate::ext::host_registered(&home, &data, &exe) => ok("Registered"),
            Some(_) => action("Not registered for this copy of the app. Fix registers it for Chrome and Edge."),
            None => missing("No home folder found."),
        }
    }

    /// A browser with the extension is connected, else whether it is installed.
    fn companion_extension(&self) -> Status {
        if let Some(hub) = self.app.try_state::<std::sync::Arc<crate::nm::Hub>>() {
            let on = hub.connected_browsers();
            if !on.is_empty() {
                return ok(format!("Connected: {}", on.join(", ")));
            }
        }
        let Ok(dir) = crate::commands::extension_dir(self.app) else {
            return missing("No home folder found.");
        };
        match crate::ext::version_of(&dir) {
            Some(v) => action(format!(
                "Version {v} is in {}, but no browser is connected. Load it with Developer mode → Load unpacked, then keep the browser open.",
                dir.display()
            )),
            None => missing("Not installed. Fix copies it to your home folder and shows how to load it."),
        }
    }

    fn output_writable(&self) -> Status {
        match self.output_dir() {
            Some(dir) => folder_status(&dir),
            None => missing("No home folder found."),
        }
    }

    /// Free space where the reports go (the nearest folder that exists).
    fn disk_space(&self) -> Status {
        let Some(at) = self
            .output_dir()
            .as_deref()
            .and_then(existing_ancestor)
            .or_else(|| self.home.clone())
        else {
            return missing("No home folder found.");
        };
        match fs4::available_space(&at) {
            Ok(bytes) => {
                let mb = bytes / (1024 * 1024);
                if mb >= precheck::MIN_FREE_DISK_MB {
                    ok(format!("{:.1} GB free", bytes as f64 / 1e9))
                } else {
                    missing(format!("Only {mb} MB free; 100 MB recommended"))
                }
            }
            Err(e) => Status::Error { message: e.to_string() },
        }
    }

    /// The tester's own hotkeys (P3): a key the app could not register, or
    /// one that another app holds now, is reported.
    fn hotkeys_free(&self) -> Status {
        let Some(state) = self.app.try_state::<AppState>() else {
            return Status::Skipped;
        };
        let hk = crate::prefs::prefs(&state).merged.settings.hotkeys.clone();
        let conflicts = crate::prefs::keys(&state).conflicts.clone();
        hotkeys_status(&hk, &conflicts, &mut crate::hotkeys::AppRegistrar(self.app))
    }
}

/// Probe the assigned keys. A key that is ours already is free; one in
/// `conflicts` failed to register; any other is registered and released at
/// once to see whether another app holds it.
pub(crate) fn hotkeys_status(hk: &Hotkeys, conflicts: &BTreeSet<String>, reg: &mut dyn Registrar) -> Status {
    let shown = |k: &str| crate::hotkeys::parse(k).map_or_else(|_| k.to_string(), |sc| crate::hotkeys::display(&sc));
    let mut free = Vec::new();
    let mut taken = Vec::new();
    for (action, key) in hk.pairs() {
        if key.is_empty() {
            continue;
        }
        let ok = if conflicts.contains(action) {
            false
        } else if reg.is_ours(key) {
            true
        } else if reg.register(key) {
            reg.unregister(key);
            true
        } else {
            false
        };
        let item = format!("{} {}", crate::hotkeys::label(action), shown(key));
        if ok {
            free.push(item);
        } else {
            taken.push(item);
        }
    }
    if !taken.is_empty() {
        action(format!("In use by another app: {}", taken.join(", ")))
    } else if free.is_empty() {
        ok("No hotkeys set. Use the bar buttons.")
    } else {
        ok(free.join(", "))
    }
}

/// The results folder can be written (P1): a missing folder is created
/// (exports create it anyway), then a test file is written and removed.
pub(crate) fn folder_status(dir: &Path) -> Status {
    if !dir.exists() {
        // An unplugged drive or a missing network share (N5): say so, and
        // never make a folder under /Volumes for it.
        if drive_missing(dir) {
            return missing(format!(
                "The drive for {} is not connected. Connect it, or choose another folder.",
                dir.display()
            ));
        }
        // Owner-only, as the PRD asks for output folders (N6).
        if let Err(e) = crate::storage::create_private_dir_all(dir) {
            return missing(format!("{} cannot be created: {e}", dir.display()));
        }
    }
    let probe = dir.join(".testmate-write-test");
    match std::fs::write(&probe, b"ok").and_then(|()| std::fs::remove_file(&probe)) {
        Ok(()) => ok(dir.display().to_string()),
        Err(e) => missing(format!("{} cannot be written: {e}", dir.display())),
    }
}

/// The folder the pre-check checks: the one exports use (Settings → Output
/// folder, else the engine's default), or the default under home before the
/// app state exists.
fn results_folder(in_use: Option<PathBuf>, home: Option<&Path>) -> Option<PathBuf> {
    in_use.or_else(|| home.map(|h| h.join("Testmate QA Evidence Results")))
}

/// True when the folder's drive or share is not there: on macOS the nearest
/// existing parent is `/Volumes` itself; on Windows not even the drive or
/// `\\server\share` root exists.
fn drive_missing(dir: &Path) -> bool {
    match existing_ancestor(dir) {
        None => dir.is_absolute(),
        Some(a) => a == Path::new("/Volumes"),
    }
}

/// The path itself or its nearest parent that exists.
fn existing_ancestor(p: &Path) -> Option<PathBuf> {
    p.ancestors().find(|a| a.exists()).map(Path::to_path_buf)
}

fn platform() -> precheck::Platform {
    if cfg!(target_os = "windows") {
        precheck::Platform::Windows
    } else {
        precheck::Platform::MacOs
    }
}

fn os_version() -> Status {
    let info = os_info::get();
    let version = info.version().to_string();
    if cfg!(target_os = "macos") {
        let found = os_name(true, &version);
        if precheck::meets_min(&version, precheck::MIN_MACOS) {
            ok(found)
        } else {
            Status::Outdated {
                found,
                minimum: "macOS 13.0".into(),
            }
        }
    } else if cfg!(target_os = "windows") {
        let found = os_name(false, &version);
        if windows_build(&version) >= precheck::MIN_WINDOWS_BUILD {
            ok(found)
        } else {
            Status::Outdated {
                found,
                minimum: "Windows 10 1903 (build 18362)".into(),
            }
        }
    } else {
        Status::Skipped
    }
}

/// `10.0.22631` → 22631.
pub(crate) fn windows_build(version: &str) -> u32 {
    version
        .split('.')
        .nth(2)
        .and_then(|b| b.parse::<u32>().ok())
        .unwrap_or(0)
}

/// `macOS 15.2` (a `.0` patch is dropped) or `Windows 11 (build 22631)`.
fn os_name(mac: bool, version: &str) -> String {
    if mac {
        let v = version
            .strip_suffix(".0")
            .filter(|v| v.contains('.'))
            .unwrap_or(version);
        format!("macOS {v}")
    } else {
        let build = windows_build(version);
        let name = if build >= 22000 { "Windows 11" } else { "Windows 10" };
        if build == 0 {
            format!("Windows {version}")
        } else {
            format!("{name} (build {build})")
        }
    }
}

/// The label at the top of the pre-check (P12): `macOS 15.2 · Apple
/// silicon`, `Windows 11 (build 22631) · 64-bit`.
pub(crate) fn os_label_for(mac: bool, version: &str, arch: Option<&str>) -> String {
    let arm = matches!(arch, Some("arm64" | "aarch64" | "ARM64"));
    let chip = match (mac, arm) {
        (true, true) => "Apple silicon",
        (true, false) => "Intel",
        (false, true) => "ARM64",
        (false, false) => "64-bit",
    };
    format!("{} · {chip}", os_name(mac, version))
}

/// This computer's label for the pre-check.
pub(crate) fn os_label() -> String {
    let info = os_info::get();
    if cfg!(target_os = "macos") || cfg!(target_os = "windows") {
        os_label_for(
            cfg!(target_os = "macos"),
            &info.version().to_string(),
            info.architecture(),
        )
    } else {
        info.to_string()
    }
}

fn supported_browser() -> Status {
    let candidates: Vec<(&str, PathBuf)> = if cfg!(target_os = "macos") {
        vec![
            ("Chrome", PathBuf::from("/Applications/Google Chrome.app")),
            ("Edge", PathBuf::from("/Applications/Microsoft Edge.app")),
        ]
    } else {
        let pf = std::env::var("ProgramFiles").unwrap_or_default();
        let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        vec![
            ("Chrome", Path::new(&pf).join(r"Google\Chrome\Application\chrome.exe")),
            (
                "Chrome",
                Path::new(&local).join(r"Google\Chrome\Application\chrome.exe"),
            ),
            ("Edge", Path::new(&pf86).join(r"Microsoft\Edge\Application\msedge.exe")),
            ("Edge", Path::new(&pf).join(r"Microsoft\Edge\Application\msedge.exe")),
        ]
    };
    let mut found: Vec<&str> = candidates.iter().filter(|(_, p)| p.exists()).map(|(n, _)| *n).collect();
    found.dedup();
    if found.is_empty() {
        missing("Neither Chrome nor Edge was found. API evidence needs one of them.")
    } else {
        ok(found.join(" and "))
    }
}

// ---------- macOS: Screen Recording permission ----------

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod screen {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
    }

    /// True when the app may capture the screen. Reads the TCC state only.
    pub(super) fn granted() -> bool {
        // SAFETY: CoreGraphics function with no arguments and no side effects (macOS 10.15+).
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    /// Adds the app to the Screen Recording list and shows the system prompt once.
    pub(super) fn request() {
        // SAFETY: CoreGraphics function with no arguments (macOS 10.15+); the result is re-read by `granted`.
        let _ = unsafe { CGRequestScreenCaptureAccess() };
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *const std::ffi::c_void) -> *mut std::ffi::c_void;
        fn CGEventGetLocation(event: *const std::ffi::c_void) -> CGPoint;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const std::ffi::c_void);
    }

    /// Mouse pointer in global display points (top-left origin), the space
    /// the capture library uses to find a display.
    pub(super) fn cursor() -> Option<(i32, i32)> {
        // SAFETY: a NULL source is allowed; the event is checked for NULL and
        // released exactly once with CFRelease (Create rule).
        unsafe {
            let e = CGEventCreate(std::ptr::null());
            if e.is_null() {
                return None;
            }
            let p = CGEventGetLocation(e);
            CFRelease(e);
            Some((p.x.floor() as i32, p.y.floor() as i32))
        }
    }
}

/// The mouse pointer in the capture library's coordinates: global points on
/// macOS, physical pixels on Windows.
#[cfg(target_os = "macos")]
pub(crate) fn cursor_point(_app: &AppHandle) -> Option<(i32, i32)> {
    screen::cursor()
}

/// The mouse pointer in the capture library's coordinates: global points on
/// macOS, physical pixels on Windows.
#[cfg(not(target_os = "macos"))]
pub fn cursor_point(app: &AppHandle) -> Option<(i32, i32)> {
    app.cursor_position()
        .ok()
        .map(|p| (p.x.floor() as i32, p.y.floor() as i32))
}

/// Centre of `w` in the capture library's coordinates (global points on
/// macOS, physical pixels elsewhere): which screen the bar is on.
pub(crate) fn window_centre(w: &tauri::WebviewWindow) -> Option<(i32, i32)> {
    let pos = w.outer_position().ok()?;
    let size = w.outer_size().ok()?;
    let (cx, cy) = (
        f64::from(pos.x) + f64::from(size.width) / 2.0,
        f64::from(pos.y) + f64::from(size.height) / 2.0,
    );
    let k = if cfg!(target_os = "macos") {
        w.scale_factor().ok().filter(|s| *s > 0.0)?
    } else {
        1.0
    };
    Some(((cx / k).round() as i32, (cy / k).round() as i32))
}

/// True when the app may capture the screen (always true off macOS).
#[cfg(target_os = "macos")]
pub(crate) fn screen_recording_granted() -> bool {
    screen::granted()
}

/// True when the app may capture the screen (always true off macOS).
#[cfg(not(target_os = "macos"))]
pub fn screen_recording_granted() -> bool {
    true
}

#[cfg(target_os = "macos")]
fn screen_recording() -> Status {
    if screen::granted() {
        ok("Granted")
    } else {
        action("Not granted yet. Fix opens System Settings; turn on Testmate QA Evidence, then restart the app.")
    }
}

#[cfg(target_os = "macos")]
fn request_screen_recording() {
    screen::request();
}

#[cfg(not(target_os = "macos"))]
fn screen_recording() -> Status {
    Status::Skipped
}

#[cfg(not(target_os = "macos"))]
fn request_screen_recording() {}

// ---------- Time format and zone (F1) ----------

use testmate_core::timefmt::is_zone_abbreviation;

/// The computer's time style now: 12/24-hour, short zone name, offset.
pub(crate) fn system_time_style() -> testmate_core::timefmt::TimeStyle {
    let offset_min = i16::try_from(chrono::Local::now().offset().local_minus_utc() / 60).unwrap_or(0);
    testmate_core::timefmt::TimeStyle {
        hour12: clockfmt::hour12(),
        zone_label: clockfmt::zone_label().filter(|l| is_zone_abbreviation(l)),
        offset_min,
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod clockfmt {
    use std::ffi::{c_char, c_void, CStr, CString};

    type Ref = *const c_void;
    const UTF8: u32 = 0x0800_0100;
    const SHORT_STANDARD: isize = 1;
    const SHORT_DAYLIGHT: isize = 3;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFPreferencesAnyApplication: Ref;
        static kCFBooleanTrue: Ref;
        fn CFPreferencesCopyAppValue(key: Ref, app: Ref) -> Ref;
        fn CFLocaleCopyCurrent() -> Ref;
        fn CFLocaleCreate(alloc: Ref, id: Ref) -> Ref;
        fn CFDateFormatterCreateDateFormatFromTemplate(alloc: Ref, tmpl: Ref, options: usize, locale: Ref) -> Ref;
        fn CFStringCreateWithCString(alloc: Ref, s: *const c_char, encoding: u32) -> Ref;
        fn CFStringGetCString(s: Ref, buf: *mut c_char, size: isize, encoding: u32) -> bool;
        fn CFTimeZoneResetSystem();
        fn CFTimeZoneCopySystem() -> Ref;
        fn CFAbsoluteTimeGetCurrent() -> f64;
        fn CFTimeZoneIsDaylightSavingTime(tz: Ref, at: f64) -> bool;
        fn CFTimeZoneCopyLocalizedName(tz: Ref, style: isize, locale: Ref) -> Ref;
        fn CFTimeZoneCopyAbbreviation(tz: Ref, at: f64) -> Ref;
        fn CFRelease(cf: Ref);
    }

    /// An owned CF object, released once.
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: every `Owned` holds a +1 reference from a Create/Copy call.
                unsafe { CFRelease(self.0) }
            }
        }
    }

    fn cf_string(s: &str) -> Option<Owned> {
        let c = CString::new(s).ok()?;
        // SAFETY: a valid NUL-terminated UTF-8 string; the result is owned (Create rule).
        let r = unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) };
        (!r.is_null()).then_some(Owned(r))
    }

    fn to_string(s: &Owned) -> Option<String> {
        let mut buf = [0 as c_char; 128];
        // SAFETY: `s` is a CFString; the buffer length is passed and NUL-terminated on success.
        let ok = unsafe { CFStringGetCString(s.0, buf.as_mut_ptr(), buf.len() as isize, UTF8) };
        // SAFETY: on success the buffer holds a NUL-terminated string.
        ok.then(|| unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
    }

    fn global_pref_true(key: &str) -> bool {
        let Some(k) = cf_string(key) else { return false };
        // SAFETY: reads the global preferences domain; the result (if any) is owned (Copy rule).
        let v = Owned(unsafe { CFPreferencesCopyAppValue(k.0, kCFPreferencesAnyApplication) });
        // SAFETY: kCFBooleanTrue is a constant singleton; pointer comparison is how CFBoolean is compared.
        !v.0.is_null() && v.0 == unsafe { kCFBooleanTrue }
    }

    /// The System Settings "24-hour time" switch (stored as
    /// AppleICUForce24HourTime / AppleICUForce12HourTime), else the locale's
    /// hour pattern from the "j" template ("h a" = 12-hour, "HH" = 24-hour).
    pub(super) fn hour12() -> bool {
        if global_pref_true("AppleICUForce24HourTime") {
            return false;
        }
        if global_pref_true("AppleICUForce12HourTime") {
            return true;
        }
        let Some(tmpl) = cf_string("j") else { return false };
        // SAFETY: Copy/Create functions; both results are owned and released by `Owned`.
        let locale = Owned(unsafe { CFLocaleCopyCurrent() });
        let fmt = Owned(unsafe { CFDateFormatterCreateDateFormatFromTemplate(std::ptr::null(), tmpl.0, 0, locale.0) });
        if fmt.0.is_null() {
            return false;
        }
        to_string(&fmt).is_some_and(|p| p.contains('h') || p.contains('K'))
    }

    /// English locales whose CLDR data has short names for their own zones
    /// (IST, BST, CET, AEST, SGT…). Tried after the current locale, because
    /// e.g. en_US only names US zones and shows India as GMT+5:30.
    const NAME_LOCALES: [&str; 8] = ["en_IN", "en_GB", "en_IE", "en_AU", "en_NZ", "en_SG", "en_CA", "en_ZA"];

    /// The zone's short name: current locale, then the locales above, then
    /// the zone's abbreviation (e.g. IST).
    pub(super) fn zone_label() -> Option<String> {
        // SAFETY: CoreFoundation calls; Copy results are owned and released by `Owned`.
        unsafe {
            CFTimeZoneResetSystem();
            let tz = Owned(CFTimeZoneCopySystem());
            if tz.0.is_null() {
                return None;
            }
            let now = CFAbsoluteTimeGetCurrent();
            let style = if CFTimeZoneIsDaylightSavingTime(tz.0, now) {
                SHORT_DAYLIGHT
            } else {
                SHORT_STANDARD
            };
            let locale = Owned(CFLocaleCopyCurrent());
            let short = Owned(CFTimeZoneCopyLocalizedName(tz.0, style, locale.0));
            let named = if short.0.is_null() { None } else { to_string(&short) };
            if let Some(n) = named.filter(|n| testmate_core::timefmt::is_zone_abbreviation(n)) {
                return Some(n);
            }
            for id in NAME_LOCALES {
                let Some(cf_id) = cf_string(id) else { continue };
                let loc = Owned(CFLocaleCreate(std::ptr::null(), cf_id.0));
                if loc.0.is_null() {
                    continue;
                }
                let n = Owned(CFTimeZoneCopyLocalizedName(tz.0, style, loc.0));
                if let Some(n) = (!n.0.is_null()).then(|| to_string(&n)).flatten() {
                    if testmate_core::timefmt::is_zone_abbreviation(&n) {
                        return Some(n);
                    }
                }
            }
            let abbr = Owned(CFTimeZoneCopyAbbreviation(tz.0, now));
            if abbr.0.is_null() {
                None
            } else {
                to_string(&abbr)
            }
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod clockfmt {
    const LOCALE_STIMEFORMAT: u32 = 0x1003;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocaleInfoEx(locale: *const u16, lc_type: u32, data: *mut u16, len: i32) -> i32;
    }

    /// The user's short time format, e.g. `h:mm:ss tt` (12-hour) or `HH:mm:ss`.
    fn time_format() -> Option<String> {
        let mut buf = [0u16; 80];
        // SAFETY: NULL = LOCALE_NAME_USER_DEFAULT; the buffer length is passed in UTF-16 units.
        let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_STIMEFORMAT, buf.as_mut_ptr(), buf.len() as i32) };
        (n > 1).then(|| String::from_utf16_lossy(&buf[..(n as usize - 1)]))
    }

    /// 12-hour when the pattern uses `h` (24-hour uses `H`).
    pub fn hour12() -> bool {
        time_format().is_some_and(|f| testmate_core::timefmt::windows_pattern_is_12h(&f))
    }

    /// Windows has no short zone names ("India Standard Time"), so the
    /// formatter shows `UTC+05:30`.
    pub fn zone_label() -> Option<String> {
        None
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod clockfmt {
    pub fn hour12() -> bool {
        false
    }
    pub fn zone_label() -> Option<String> {
        None
    }
}

// ---------- Windows: WebView2 ----------

#[cfg(target_os = "windows")]
fn webview2() -> Status {
    match tauri::webview_version() {
        Ok(v) => ok(format!("WebView2 {v}")),
        Err(e) => missing(format!("WebView2 Runtime not found: {e}")),
    }
}

#[cfg(not(target_os = "windows"))]
fn webview2() -> Status {
    Status::Skipped
}

/// Download the vendor's evergreen installer, check its signature, run it silently.
#[cfg(target_os = "windows")]
fn install_latest(name: &str, url: &str, silent_args: &str, signer: &str) -> Result<String, String> {
    use std::process::Command;
    let path = std::env::temp_dir().join("testmate-webview2-bootstrapper.exe");
    let bytes = reqwest::blocking::get(url)
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .map_err(|e| format!("Could not download {name}. Check the network and try again. ({e})"))?;
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let script = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -like '*O={}*') {{ exit 0 }} else {{ exit 1 }}",
        path.display(),
        signer
    );
    let verified = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if !verified {
        let _ = std::fs::remove_file(&path);
        return Err(format!(
            "The {name} download is not signed by {signer}, so it was not run."
        ));
    }
    let status = Command::new(&path)
        .args(silent_args.split_whitespace())
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    if status.success() {
        Ok(format!("{name} is installed. Checking again."))
    } else {
        Err(format!("The {name} installer stopped with code {:?}.", status.code()))
    }
}

#[cfg(not(target_os = "windows"))]
fn install_latest(name: &str, _url: &str, _silent_args: &str, _signer: &str) -> Result<String, String> {
    Err(format!("{name} is only installed on Windows."))
}

#[cfg(test)]
mod time_style_tests {
    use super::*;

    #[test]
    fn this_computer_style_is_readable() {
        let s = system_time_style();
        println!("system time style: {s:?}");
        if let Some(l) = &s.zone_label {
            assert!(is_zone_abbreviation(l));
        }
    }
}

#[cfg(test)]
mod precheck_probe_tests {
    use super::*;

    /// Keys "held by another app" fail to register; the rest succeed.
    struct FakeReg {
        held: Vec<&'static str>,
        ours: Vec<&'static str>,
        tried: Vec<String>,
    }

    impl Registrar for FakeReg {
        fn is_ours(&self, accel: &str) -> bool {
            self.ours.contains(&accel)
        }
        fn register(&mut self, accel: &str) -> bool {
            self.tried.push(accel.to_string());
            !self.held.contains(&accel)
        }
        fn unregister(&mut self, _accel: &str) {}
    }

    fn detail(s: &Status) -> &str {
        match s {
            Status::Ok { detail } | Status::NeedsAction { detail } | Status::Missing { detail } => detail,
            _ => "",
        }
    }

    // ★ P3: the probe checks the tester's own keys, not the defaults.
    #[test]
    fn hotkeys_probe_checks_the_configured_keys() {
        let hk = Hotkeys {
            region: "CommandOrControl+Shift+F12".into(),
            ..Hotkeys::default()
        };
        let mut reg = FakeReg {
            held: vec!["CommandOrControl+Shift+F12"],
            ours: vec![],
            tried: vec![],
        };
        let s = hotkeys_status(&hk, &BTreeSet::new(), &mut reg);
        assert!(matches!(s, Status::NeedsAction { .. }), "{s:?}");
        assert!(detail(&s).contains("Region"), "{s:?}");
        assert!(detail(&s).contains("F12"), "{s:?}");
        assert!(
            !reg.tried.iter().any(|k| k == "CommandOrControl+Shift+F9"),
            "the default Region key is not probed"
        );
    }

    #[test]
    fn hotkeys_probe_reports_keys_that_failed_at_start_and_skips_ours() {
        let hk = Hotkeys::default();
        let mut reg = FakeReg {
            held: vec![],
            ours: vec!["CommandOrControl+Shift+F8"],
            tried: vec![],
        };
        let conflicts: BTreeSet<String> = ["resultMenu".to_string()].into();
        let s = hotkeys_status(&hk, &conflicts, &mut reg);
        assert!(matches!(s, Status::NeedsAction { .. }), "{s:?}");
        assert!(detail(&s).contains("Result menu"), "{s:?}");
        assert!(
            !reg.tried.iter().any(|k| k == "CommandOrControl+Shift+F8"),
            "a key we hold is not re-registered"
        );

        let all_free = hotkeys_status(&hk, &BTreeSet::new(), &mut reg);
        assert!(matches!(all_free, Status::Ok { .. }), "{all_free:?}");
    }

    // ★ P1: a missing results folder is created, so a new install is not blocked.
    #[test]
    fn a_missing_results_folder_is_created_and_passes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Testmate QA Evidence Results");
        let s = folder_status(&dir);
        assert!(s.passed(), "{s:?}");
        assert!(dir.is_dir());
        assert!(!dir.join(".testmate-write-test").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_created_is_missing() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let locked = tmp.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        // Root can write anywhere; the check only means something for a user.
        let root = std::fs::write(locked.join("x"), b"x").is_ok();
        let s = folder_status(&locked.join("Results"));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        if root {
            return;
        }
        assert!(matches!(s, Status::Missing { .. }), "{s:?}");
        assert!(detail(&s).contains("cannot be created"), "{s:?}");
    }

    // ★ P2: the folder set in Settings is the one checked.
    #[test]
    fn the_folder_set_in_settings_is_checked() {
        let custom = PathBuf::from("/Volumes/Team/Evidence");
        assert_eq!(
            results_folder(Some(custom.clone()), Some(Path::new("/Users/demo"))),
            Some(custom)
        );
        assert_eq!(
            results_folder(None, Some(Path::new("/Users/demo"))),
            Some(PathBuf::from("/Users/demo/Testmate QA Evidence Results"))
        );
    }

    // ★ N5: an unplugged drive says so instead of "Permission denied".
    #[cfg(target_os = "macos")]
    #[test]
    fn a_missing_drive_says_it_is_not_connected() {
        let dir = Path::new("/Volumes/Testmate-No-Such-Drive-7f3a/Evidence");
        let s = folder_status(dir);
        assert!(matches!(s, Status::Missing { .. }), "{s:?}");
        assert!(detail(&s).contains("is not connected"), "{s:?}");
        assert!(!Path::new("/Volumes/Testmate-No-Such-Drive-7f3a").exists());
        let tmp = tempfile::tempdir().unwrap();
        assert!(!drive_missing(&tmp.path().join("new/Evidence")));
    }

    // ★ N6: the results folder the pre-check creates is owner-only.
    #[cfg(unix)]
    #[test]
    fn a_created_results_folder_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Results");
        assert!(folder_status(&dir).passed());
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{mode:o}");
    }

    #[test]
    fn disk_space_uses_the_nearest_existing_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let deep = tmp.path().join("a/b/c");
        assert_eq!(existing_ancestor(&deep).as_deref(), Some(tmp.path()));
    }

    // ★ P6: help links open the public releases page, never the private code repo.
    #[test]
    fn help_links_go_to_the_public_releases_page() {
        for a in ["supported-systems", "anything-else"] {
            let u = help_url(a);
            assert!(
                u.starts_with("https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases#"),
                "{u}"
            );
            assert!(!u.contains("/blob/"), "{u}");
        }
        assert!(help_url("supported-systems").ends_with("#download"));
    }

    // ★ P12: a readable OS label.
    #[test]
    fn os_label_is_readable() {
        assert_eq!(
            os_label_for(true, "15.2.0", Some("arm64")),
            "macOS 15.2 · Apple silicon"
        );
        assert_eq!(os_label_for(true, "13.6.1", Some("x86_64")), "macOS 13.6.1 · Intel");
        assert_eq!(os_label_for(true, "15.0.0", None), "macOS 15.0 · Intel");
        assert_eq!(
            os_label_for(false, "10.0.22631", Some("x86_64")),
            "Windows 11 (build 22631) · 64-bit"
        );
        assert_eq!(
            os_label_for(false, "10.0.19045", Some("x86_64")),
            "Windows 10 (build 19045) · 64-bit"
        );
        assert_eq!(os_name(true, "15.2.0"), "macOS 15.2");
    }
}
