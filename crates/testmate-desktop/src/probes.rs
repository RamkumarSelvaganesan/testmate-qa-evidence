//! Probes and one-click fixes for the first-run pre-check (PRD M14).
//!
//! Each probe looks at the machine and returns a [`Status`]; each fix does
//! what `testmate_core::precheck` says for that check, using the vendor's
//! evergreen source when something has to be installed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tauri_plugin_opener::OpenerExt;
use testmate_core::precheck::{self, CheckId, Fix, Status};

/// Where users get help for checks the app cannot fix itself.
const HELP_BASE: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence/blob/main/docs/PRD.md";
/// PRD Hotkeys: Capture, Region, Result menu, Show or hide bar.
const DEFAULT_HOTKEYS: [&str; 4] = [
    "CommandOrControl+Shift+F8",
    "CommandOrControl+Shift+F9",
    "CommandOrControl+Shift+F10",
    "CommandOrControl+Shift+F7",
];

/// Set once the tester has opened the Screen Recording settings from the pre-check.
///
/// macOS only reports a newly granted Screen Recording permission to an app
/// after it restarts, so from then on the fix for that check is a restart.
/// The Screen Recording page of System Settings.
#[cfg(target_os = "macos")]
const SCREEN_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

static SCREEN_SETTINGS_OPENED: AtomicBool = AtomicBool::new(false);

/// True when the Screen Recording fix should now restart the app.
pub fn screen_restart_pending() -> bool {
    SCREEN_SETTINGS_OPENED.load(Ordering::Relaxed)
}

pub struct Context<'a> {
    app: &'a AppHandle,
    home: Option<PathBuf>,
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
    pub fn new(app: &'a AppHandle) -> Self {
        Context {
            app,
            home: app.path().home_dir().ok(),
        }
    }

    /// The default results folder (PRD Configuration: Output folder).
    pub fn output_dir(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join("Testmate QA Evidence Results"))
    }

    pub fn probe(&self, id: CheckId) -> Status {
        match id {
            CheckId::OsVersion => os_version(),
            CheckId::ScreenRecordingPermission => screen_recording(),
            CheckId::WebView2Runtime => webview2(),
            CheckId::OutputFolderWritable => self.output_writable(),
            CheckId::DiskSpace => self.disk_space(),
            CheckId::HotkeysFree => self.hotkeys_free(),
            CheckId::SupportedBrowser => supported_browser(),
            // API evidence (S7) is not built yet, so its browser connection is not
            // checked; no Jira site is set until the tester adds one; update
            // checks are off by default.
            CheckId::NativeHostRegistered
            | CheckId::CompanionExtension
            | CheckId::JiraReachable
            | CheckId::AppUpToDate => Status::Skipped,
        }
    }

    pub fn fix(&self, id: CheckId) -> Result<String, String> {
        let check = precheck::checks_for(platform())
            .into_iter()
            .find(|c| c.id == id)
            .ok_or("this check does not apply here")?;
        match check.fix {
            Fix::OpenSettings { .. } if id == CheckId::ScreenRecordingPermission && screen_restart_pending() => {
                self.app.restart()
            }
            Fix::OpenSettings { target } => {
                if id == CheckId::ScreenRecordingPermission {
                    request_screen_recording();
                    SCREEN_SETTINGS_OPENED.store(true, Ordering::Relaxed);
                }
                self.open(target)?;
                Ok("Opened System Settings. Turn on Testmate QA Evidence, then come back and click Restart.".into())
            }
            Fix::OpenStore { name, url } => {
                self.open(url)?;
                Ok(format!("Opened {name}."))
            }
            Fix::Help { article } => {
                self.open(&format!("{HELP_BASE}#{article}"))?;
                Ok("Opened the help page.".into())
            }
            Fix::Restart => self.app.restart(),
            Fix::InstallLatest {
                name,
                url,
                silent_args,
                signer,
            } => install_latest(name, url, silent_args, signer),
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
    pub fn secondary_fix(&self, id: CheckId) -> Result<String, String> {
        match id {
            CheckId::ScreenRecordingPermission => self.reset_screen_permission(),
            _ => Err("This check has no second action.".into()),
        }
    }

    fn app_action(&self, action: &str) -> Result<String, String> {
        match action {
            "createOutputFolder" => {
                let dir = self.output_dir().ok_or("no home folder found")?;
                std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
                Ok(format!("Created {}.", dir.display()))
            }
            "openHotkeySettings" => match self.hotkeys_free() {
                Status::Ok { .. } => Ok("The capture hotkeys are free now.".into()),
                Status::NeedsAction { detail } => Err(format!(
                    "{detail}. Quit the app that uses the key and press Check again; until then use the bar buttons."
                )),
                other => Err(format!("The hotkeys could not be checked: {other:?}")),
            },
            "resetScreenPermission" => self.reset_screen_permission(),
            other => Err(format!("Unknown fix {other}.")),
        }
    }

    fn output_writable(&self) -> Status {
        let Some(dir) = self.output_dir() else {
            return missing("No home folder found.");
        };
        if !dir.exists() {
            return action(format!("{} does not exist yet. Fix creates it.", dir.display()));
        }
        let probe = dir.join(".testmate-write-test");
        match std::fs::write(&probe, b"ok").and_then(|()| std::fs::remove_file(&probe)) {
            Ok(()) => ok(dir.display().to_string()),
            Err(e) => missing(format!("{} cannot be written: {e}", dir.display())),
        }
    }

    fn disk_space(&self) -> Status {
        let Some(home) = &self.home else {
            return missing("No home folder found.");
        };
        match fs4::available_space(home) {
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

    /// Try to register each default hotkey, then release it straight away.
    fn hotkeys_free(&self) -> Status {
        let gs = self.app.global_shortcut();
        let mut taken = Vec::new();
        for key in DEFAULT_HOTKEYS {
            let Ok(shortcut) = key.parse::<Shortcut>() else {
                taken.push(key.to_string());
                continue;
            };
            if gs.is_registered(shortcut) {
                continue;
            }
            match gs.register(shortcut) {
                Ok(()) => {
                    let _ = gs.unregister(shortcut);
                }
                Err(_) => taken.push(label(key)),
            }
        }
        if taken.is_empty() {
            ok(DEFAULT_HOTKEYS.iter().map(|k| label(k)).collect::<Vec<_>>().join(", "))
        } else {
            action(format!("In use by another app: {}", taken.join(", ")))
        }
    }
}

fn platform() -> precheck::Platform {
    if cfg!(target_os = "windows") {
        precheck::Platform::Windows
    } else {
        precheck::Platform::MacOs
    }
}

/// `CommandOrControl+Shift+F8` → `⌘⇧F8` on macOS, `Ctrl+Shift+F8` on Windows.
fn label(key: &str) -> String {
    if cfg!(target_os = "macos") {
        key.replace("CommandOrControl+", "⌘").replace("Shift+", "⇧")
    } else {
        key.replace("CommandOrControl", "Ctrl")
    }
}

fn os_version() -> Status {
    let info = os_info::get();
    let version = info.version().to_string();
    if cfg!(target_os = "macos") {
        if precheck::meets_min(&version, precheck::MIN_MACOS) {
            ok(format!("macOS {version}"))
        } else {
            Status::Outdated {
                found: format!("macOS {version}"),
                minimum: "macOS 13.0".into(),
            }
        }
    } else if cfg!(target_os = "windows") {
        let build = version
            .split('.')
            .nth(2)
            .and_then(|b| b.parse::<u32>().ok())
            .unwrap_or(0);
        if build >= precheck::MIN_WINDOWS_BUILD {
            ok(format!("Windows {version}"))
        } else {
            Status::Outdated {
                found: format!("Windows {version}"),
                minimum: "Windows 10 1903 (build 18362)".into(),
            }
        }
    } else {
        Status::Skipped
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
    pub fn granted() -> bool {
        // SAFETY: CoreGraphics function with no arguments and no side effects (macOS 10.15+).
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    /// Adds the app to the Screen Recording list and shows the system prompt once.
    pub fn request() {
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
    pub fn cursor() -> Option<(i32, i32)> {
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
pub fn cursor_point(_app: &AppHandle) -> Option<(i32, i32)> {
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

/// True when the app may capture the screen (always true off macOS).
#[cfg(target_os = "macos")]
pub fn screen_recording_granted() -> bool {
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
