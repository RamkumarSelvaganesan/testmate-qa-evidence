//! Free, self-installed browser extension (spec I6) and native-messaging
//! host registration for Chrome and Edge (spec I1).
//!
//! The app bundles `extension/` as a resource and copies it to a fixed
//! per-user folder, which the tester loads once with "Load unpacked". The
//! app's own executable is registered as the native-messaging host: a
//! browser starts it with the extension origin and it runs the host relay.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use testmate_nm_host::{EXTENSION_ID, HOST_NAME};

/// Folder under the home folder that holds the unpacked extension.
pub(crate) const INSTALL_PARENT: &str = "Testmate QA Evidence";
pub(crate) const INSTALL_NAME: &str = "Browser extension";

/// Set when a start-up refresh replaced an older installed copy.
static REFRESHED_AT_START: AtomicBool = AtomicBool::new(false);

/// `extension_install` answer.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstallResult {
    pub path: String,
    pub version: String,
    /// An older copy was replaced: the tester must click Reload in the browser.
    pub updated: bool,
}

/// `extension_status` answer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExtensionStatus {
    /// The app refreshed an older copy at start-up.
    pub updated: bool,
    pub installed: bool,
    pub path: String,
    /// Installed version, if any.
    pub version: Option<String>,
    /// The version the app carries.
    pub bundled_version: Option<String>,
}

/// `~/Testmate QA Evidence/Browser extension` (also under `%USERPROFILE%`).
pub(crate) fn install_dir(home: &Path) -> PathBuf {
    home.join(INSTALL_PARENT).join(INSTALL_NAME)
}

/// The `version` in a folder's `manifest.json`.
pub(crate) fn version_of(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("version")?.as_str().map(str::to_string)
}

/// Compare dotted versions numerically (`0.10.0` > `0.9.1`).
pub(crate) fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect() };
    let (a, b) = (parse(a), parse(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Files that never go to the tester's folder.
fn skipped(name: &str) -> bool {
    matches!(
        name,
        "test" | "tests" | "node_modules" | "package.json" | "package-lock.json" | ".DS_Store"
    ) || name.starts_with('.')
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if skipped(&name.to_string_lossy()) {
            continue;
        }
        let (src, dst) = (entry.path(), to.join(&name));
        if entry.file_type()?.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Copy the bundled extension to `target` when it is missing, older or
/// `force`d. A copy goes to a temp folder first and then replaces the old
/// one, so a failed copy leaves the working version in place.
pub(crate) fn install(bundled: &Path, target: &Path, force: bool) -> Result<InstallResult, String> {
    let version =
        version_of(bundled).ok_or_else(|| format!("The app's extension copy is missing ({}).", bundled.display()))?;
    let installed = version_of(target);
    let stale = installed.as_deref().is_none_or(|v| newer(&version, v));
    if stale || force {
        let parent = target.parent().ok_or("bad extension folder")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let tmp = parent.join(format!(".{INSTALL_NAME}.new"));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_tree(bundled, &tmp).map_err(|e| format!("Could not copy the extension: {e}"))?;
        if target.exists() {
            std::fs::remove_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
        std::fs::rename(&tmp, target).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(InstallResult {
        path: target.display().to_string(),
        version,
        updated: installed.is_some() && stale,
    })
}

/// At start-up: refresh an installed copy that is older than the bundled one.
pub(crate) fn refresh_at_start(bundled: &Path, target: &Path) {
    if version_of(target).is_some() {
        if let Ok(r) = install(bundled, target, false) {
            REFRESHED_AT_START.store(r.updated, Ordering::Relaxed);
        }
    }
}

pub(crate) fn status(bundled: &Path, target: &Path) -> ExtensionStatus {
    let version = version_of(target);
    ExtensionStatus {
        updated: REFRESHED_AT_START.load(Ordering::Relaxed),
        installed: version.is_some(),
        path: target.display().to_string(),
        version,
        bundled_version: version_of(bundled),
    }
}

// ------------------------------------------------------- host registration

/// The host manifest Chrome and Edge read.
pub(crate) fn host_manifest(exe: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "Testmate QA Evidence: records API calls and console errors for test evidence",
        "path": exe.display().to_string(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    })
}

/// Per-browser folders for host manifests (macOS and Linux): the folder of
/// each browser profile root that exists; Chrome's when none exists yet.
#[cfg(not(windows))]
pub(crate) fn manifest_dirs(home: &Path) -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = if cfg!(target_os = "macos") {
        let s = home.join("Library/Application Support");
        vec![s.join("Google/Chrome"), s.join("Microsoft Edge"), s.join("Chromium")]
    } else {
        let c = home.join(".config");
        vec![c.join("google-chrome"), c.join("microsoft-edge"), c.join("chromium")]
    };
    let mut out: Vec<PathBuf> = roots
        .iter()
        .filter(|r| r.is_dir())
        .map(|r| r.join("NativeMessagingHosts"))
        .collect();
    if out.is_empty() {
        out.push(roots[0].join("NativeMessagingHosts"));
    }
    out
}

/// Register `exe` as the host for Chrome, Edge (and Chromium).
#[cfg(not(windows))]
pub(crate) fn register_host(home: &Path, _data: &Path, exe: &Path) -> Result<String, String> {
    let body = serde_json::to_vec_pretty(&host_manifest(exe)).map_err(|e| e.to_string())?;
    let mut done = Vec::new();
    for dir in manifest_dirs(home) {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let f = dir.join(format!("{HOST_NAME}.json"));
        crate::storage::write_file_atomic(&f, &body, true).map_err(|e| e.to_string())?;
        done.push(dir.display().to_string());
    }
    Ok(format!("Browser connection registered in {}.", done.join(", ")))
}

/// True when a host manifest points at `exe`.
#[cfg(not(windows))]
pub(crate) fn host_registered(home: &Path, _data: &Path, exe: &Path) -> bool {
    manifest_dirs(home)
        .iter()
        .any(|d| manifest_points_at(&d.join(format!("{HOST_NAME}.json")), exe))
}

fn manifest_points_at(file: &Path, exe: &Path) -> bool {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v.get("path").and_then(|p| p.as_str()) == Some(&*exe.display().to_string()))
}

#[cfg(windows)]
const REG_KEYS: [&str; 2] = [
    r"HKCU\Software\Google\Chrome\NativeMessagingHosts\io.github.testmate.qaevidence",
    r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\io.github.testmate.qaevidence",
];

#[cfg(windows)]
fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

/// Windows: the manifest in the app data folder, pointed at from HKCU for
/// Chrome and Edge.
#[cfg(windows)]
pub fn register_host(_home: &Path, data: &Path, exe: &Path) -> Result<String, String> {
    let body = serde_json::to_vec_pretty(&host_manifest(exe)).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let f = data.join(format!("{HOST_NAME}.json"));
    crate::storage::write_file_atomic(&f, &body, true).map_err(|e| e.to_string())?;
    let target = f.display().to_string();
    for key in REG_KEYS {
        let out = reg(&["add", key, "/ve", "/t", "REG_SZ", "/d", &target, "/f"]).map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Could not write {key}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    Ok("Browser connection registered for Chrome and Edge.".into())
}

#[cfg(windows)]
pub fn host_registered(_home: &Path, data: &Path, exe: &Path) -> bool {
    let f = data.join(format!("{HOST_NAME}.json"));
    manifest_points_at(&f, exe)
        && REG_KEYS.iter().all(|k| {
            reg(&["query", k, "/ve"]).ok().is_some_and(|o| {
                o.status.success() && String::from_utf8_lossy(&o.stdout).contains(&*f.display().to_string())
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(dir: &Path, version: &str) {
        std::fs::create_dir_all(dir.join("icons")).unwrap();
        std::fs::create_dir_all(dir.join("test")).unwrap();
        std::fs::write(dir.join("manifest.json"), format!("{{\"version\":\"{version}\"}}")).unwrap();
        std::fs::write(dir.join("background.js"), "// v").unwrap();
        std::fs::write(dir.join("icons/16.png"), "png").unwrap();
        std::fs::write(dir.join("test/a.test.js"), "x").unwrap();
        std::fs::write(dir.join("package.json"), "{}").unwrap();
    }

    #[test]
    fn install_copies_once_and_refreshes_older_copies_i6() {
        let tmp = tempfile::tempdir().unwrap();
        let bundled = tmp.path().join("res/extension");
        let target = install_dir(&tmp.path().join("home"));
        bundle(&bundled, "0.1.0");
        let r = install(&bundled, &target, false).unwrap();
        assert_eq!((r.version.as_str(), r.updated), ("0.1.0", false));
        assert!(target.ends_with("Testmate QA Evidence/Browser extension"));
        assert!(target.join("icons/16.png").exists());
        assert!(
            !target.join("test").exists() && !target.join("package.json").exists(),
            "dev files stay out"
        );
        // Same version: nothing to do.
        assert!(!install(&bundled, &target, false).unwrap().updated);
        // A newer bundle replaces the folder and says so.
        bundle(&bundled, "0.2.0");
        let r = install(&bundled, &target, false).unwrap();
        assert!(r.updated);
        assert_eq!(version_of(&target).as_deref(), Some("0.2.0"));
        assert_eq!(status(&bundled, &target).version.as_deref(), Some("0.2.0"));
        assert!(install(&tmp.path().join("missing"), &target, false).is_err());
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("0.10.0", "0.9.1"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1", "0.1.0"));
    }

    #[cfg(not(windows))]
    #[test]
    fn host_manifest_points_at_the_app_for_the_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let exe = home.join("Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence");
        assert!(!host_registered(home, home, &exe));
        register_host(home, home, &exe).unwrap();
        assert!(host_registered(home, home, &exe));
        assert!(
            !host_registered(home, home, Path::new("/other")),
            "a stale path is not registered"
        );
        let file = manifest_dirs(home)[0].join(format!("{HOST_NAME}.json"));
        let m: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(
            m["allowed_origins"][0],
            "chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/"
        );
        assert_eq!(m["type"], "stdio");
    }
}
