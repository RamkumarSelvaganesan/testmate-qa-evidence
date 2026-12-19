//! First-run pre-check (PRD M14).
//!
//! The core owns the list of checks, which ones block a first capture, and
//! what each one-click fix does. The host probes the machine and runs the
//! fixes. Every fix installs from an evergreen source (the vendor's "latest"
//! channel or store listing), never a version pinned in the app, so a fix made
//! today does not leave an old component behind for future updates.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    MacOs,
    Windows,
    Browser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckId {
    OsVersion,
    ScreenRecordingPermission,
    WebView2Runtime,
    OutputFolderWritable,
    DiskSpace,
    HotkeysFree,
    SupportedBrowser,
    CompanionExtension,
    NativeHostRegistered,
    JiraReachable,
    AppUpToDate,
}

/// How much a failed check matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Need {
    /// Capture cannot work without it; Start is disabled until it passes.
    Required,
    /// A feature is off until it passes (API evidence, Jira upload).
    ForFeature(Feature),
    /// Advice only.
    Recommended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    ApiEvidence,
    JiraUpload,
}

/// What clicking Fix does. Hosts must use the evergreen source given here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fix {
    /// Open an OS settings page; the tester grants the permission there.
    OpenSettings { target: &'static str },
    /// Download the vendor's always-latest installer, verify its signature,
    /// run it silently, then check again.
    InstallLatest {
        name: &'static str,
        url: &'static str,
        silent_args: &'static str,
        signer: &'static str,
    },
    /// Open the store page; the store keeps it up to date afterwards.
    OpenStore { name: &'static str, url: &'static str },
    /// Something the app does itself (register the native host, make a folder).
    AppAction { action: &'static str },
    /// Restart the app (macOS applies Screen Recording only after a restart).
    Restart,
    /// No automatic fix; show the help article.
    Help { article: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: CheckId,
    pub title: &'static str,
    pub need: Need,
    pub fix: Fix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    Ok {
        detail: String,
    },
    Missing {
        detail: String,
    },
    Outdated {
        found: String,
        minimum: String,
    },
    NeedsAction {
        detail: String,
    },
    /// The check does not apply (for example Jira when no Jira site is set).
    Skipped,
    /// The probe itself failed; treated like Missing but shows the error.
    Error {
        message: String,
    },
}

impl Status {
    pub fn passed(&self) -> bool {
        matches!(self, Status::Ok { .. } | Status::Skipped)
    }
}

/// Evergreen WebView2 bootstrapper: always installs the current runtime.
pub const WEBVIEW2_BOOTSTRAPPER: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
pub const MIN_MACOS: (u32, u32) = (13, 0);
/// Windows 10 1903 (build 18362) is the first with Windows.Graphics.Capture.
pub const MIN_WINDOWS_BUILD: u32 = 18362;
pub const MIN_FREE_DISK_MB: u64 = 100;
/// Under this, a capture or an export is refused so nothing is half-written.
pub const MIN_FREE_TO_WRITE_MB: u64 = 20;

/// What to do with the free space on the volume about to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "camelCase")]
pub enum Space {
    /// Enough room.
    Ok,
    /// Under [`MIN_FREE_DISK_MB`]: go ahead, but warn the tester.
    Low { free_mb: u64 },
    /// Under [`MIN_FREE_TO_WRITE_MB`]: refuse the write.
    Full { free_mb: u64 },
}

/// The message shown when a write is refused for lack of space.
pub const DISK_FULL_MESSAGE: &str = "Disk almost full: free space to keep capturing; nothing was lost.";

/// Judge free space before each capture and export (EC-1.08).
pub fn space_verdict(free_bytes: u64) -> Space {
    let free_mb = free_bytes / (1024 * 1024);
    if free_mb < MIN_FREE_TO_WRITE_MB {
        Space::Full { free_mb }
    } else if free_mb < MIN_FREE_DISK_MB {
        Space::Low { free_mb }
    } else {
        Space::Ok
    }
}

impl Space {
    /// The warning to show for Low, if any.
    pub fn warning(&self) -> Option<String> {
        match self {
            Space::Low { free_mb } => Some(format!("Low disk space: {free_mb} MB free. Free some space soon.")),
            _ => None,
        }
    }
}

/// The checks for one platform, in the order they are shown.
pub fn checks_for(platform: Platform) -> Vec<Check> {
    let mut v = Vec::new();
    match platform {
        Platform::MacOs => {
            v.push(Check {
                id: CheckId::OsVersion,
                title: "macOS 13 Ventura or later",
                need: Need::Required,
                fix: Fix::Help {
                    article: "supported-systems",
                },
            });
            v.push(Check {
                id: CheckId::ScreenRecordingPermission,
                title: "Screen Recording permission",
                need: Need::Required,
                fix: Fix::OpenSettings {
                    target: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
                },
            });
        }
        Platform::Windows => {
            v.push(Check {
                id: CheckId::OsVersion,
                title: "Windows 10 version 1903 or later, or Windows 11",
                need: Need::Required,
                fix: Fix::Help {
                    article: "supported-systems",
                },
            });
            v.push(Check {
                id: CheckId::WebView2Runtime,
                title: "Microsoft Edge WebView2 Runtime",
                need: Need::Required,
                fix: Fix::InstallLatest {
                    name: "WebView2 Runtime (Evergreen)",
                    url: WEBVIEW2_BOOTSTRAPPER,
                    silent_args: "/silent /install",
                    signer: "Microsoft Corporation",
                },
            });
        }
        Platform::Browser => {}
    }
    if platform != Platform::Browser {
        v.push(Check {
            id: CheckId::OutputFolderWritable,
            title: "Results folder can be written",
            need: Need::Required,
            fix: Fix::AppAction {
                action: "createOutputFolder",
            },
        });
        v.push(Check {
            id: CheckId::DiskSpace,
            title: "At least 100 MB free for results",
            need: Need::Recommended,
            // The OS storage page, where space can be freed (F01 P6).
            fix: Fix::OpenSettings {
                target: if platform == Platform::Windows {
                    "ms-settings:storagesense"
                } else {
                    "x-apple.systempreferences:com.apple.settings.Storage"
                },
            },
        });
        v.push(Check {
            id: CheckId::HotkeysFree,
            title: "Capture hotkeys are free",
            need: Need::Recommended,
            fix: Fix::AppAction {
                action: "openHotkeySettings",
            },
        });
        v.push(Check {
            id: CheckId::SupportedBrowser,
            title: "Chrome or Edge installed",
            need: Need::ForFeature(Feature::ApiEvidence),
            fix: Fix::OpenStore {
                name: "Google Chrome",
                url: "https://www.google.com/chrome/",
            },
        });
        v.push(Check {
            id: CheckId::NativeHostRegistered,
            title: "Browser connection registered",
            need: Need::ForFeature(Feature::ApiEvidence),
            fix: Fix::AppAction {
                action: "registerNativeHost",
            },
        });
    }
    v.push(Check {
        id: CheckId::CompanionExtension,
        title: "Testmate browser extension",
        need: Need::ForFeature(Feature::ApiEvidence),
        // Free and self-installed (spec I6): copy the bundled extension and
        // show the "Load unpacked" steps.
        fix: Fix::AppAction {
            action: "installExtension",
        },
    });
    v.push(Check {
        id: CheckId::JiraReachable,
        title: "Jira site reachable",
        need: Need::ForFeature(Feature::JiraUpload),
        fix: Fix::AppAction {
            action: "openJiraSettings",
        },
    });
    if platform != Platform::Browser {
        v.push(Check {
            id: CheckId::AppUpToDate,
            title: "Testmate QA Evidence is up to date",
            need: Need::Recommended,
            fix: Fix::AppAction {
                action: "checkForUpdates",
            },
        });
    }
    v
}

/// Only the checks that block a first capture, in screen order. Start-up
/// uses these to decide whether the pre-check must open.
pub fn required_checks(platform: Platform) -> Vec<Check> {
    checks_for(platform)
        .into_iter()
        .filter(|c| c.need == Need::Required)
        .collect()
}

/// Compare a dotted version such as `13.4.1` with a minimum `(major, minor)`.
pub fn meets_min(version: &str, min: (u32, u32)) -> bool {
    let mut it = version.split('.').map(|p| p.trim().parse::<u32>().unwrap_or(0));
    let major = it.next().unwrap_or(0);
    let minor = it.next().unwrap_or(0);
    (major, minor) >= min
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// True when every Required check passed: capture can start.
    pub ready: bool,
    pub blocking: Vec<CheckId>,
    pub features_off: Vec<Feature>,
    pub advice: Vec<CheckId>,
}

/// Decide what the pre-check screen shows from the probe results.
pub fn summarize(checks: &[Check], results: &[(CheckId, Status)]) -> Summary {
    let status_of = |id: CheckId| results.iter().find(|(c, _)| *c == id).map(|(_, s)| s);
    let mut s = Summary::default();
    for c in checks {
        let passed = status_of(c.id).is_some_and(Status::passed);
        if passed {
            continue;
        }
        match c.need {
            Need::Required => s.blocking.push(c.id),
            Need::ForFeature(f) => {
                if !s.features_off.contains(&f) {
                    s.features_off.push(f);
                }
            }
            Need::Recommended => s.advice.push(c.id),
        }
    }
    s.ready = s.blocking.is_empty();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> Status {
        Status::Ok { detail: String::new() }
    }

    #[test]
    fn windows_installs_webview2_from_the_evergreen_bootstrapper() {
        let checks = checks_for(Platform::Windows);
        let wv = checks.iter().find(|c| c.id == CheckId::WebView2Runtime).unwrap();
        assert_eq!(wv.need, Need::Required);
        assert!(matches!(wv.fix, Fix::InstallLatest { url, .. } if url == WEBVIEW2_BOOTSTRAPPER));
    }

    #[test]
    fn macos_has_no_webview2_and_needs_screen_recording() {
        let ids: Vec<CheckId> = checks_for(Platform::MacOs).iter().map(|c| c.id).collect();
        assert!(!ids.contains(&CheckId::WebView2Runtime));
        assert!(ids.contains(&CheckId::ScreenRecordingPermission));
    }

    #[test]
    fn only_required_checks_block_and_features_are_grouped() {
        let checks = checks_for(Platform::MacOs);
        let mut results: Vec<(CheckId, Status)> = checks.iter().map(|c| (c.id, ok())).collect();
        let s = summarize(&checks, &results);
        assert!(s.ready && s.blocking.is_empty() && s.features_off.is_empty());

        for (id, st) in results.iter_mut() {
            match id {
                CheckId::ScreenRecordingPermission => {
                    *st = Status::NeedsAction {
                        detail: "not granted".into(),
                    }
                }
                CheckId::CompanionExtension | CheckId::NativeHostRegistered => {
                    *st = Status::Missing { detail: String::new() }
                }
                CheckId::JiraReachable => *st = Status::Skipped,
                CheckId::DiskSpace => {
                    *st = Status::Error {
                        message: "probe failed".into(),
                    }
                }
                _ => {}
            }
        }
        let s = summarize(&checks, &results);
        assert!(!s.ready);
        assert_eq!(s.blocking, vec![CheckId::ScreenRecordingPermission]);
        assert_eq!(s.features_off, vec![Feature::ApiEvidence]);
        assert_eq!(s.advice, vec![CheckId::DiskSpace]);
    }

    #[test]
    fn a_check_with_no_result_counts_as_not_passed() {
        let checks = checks_for(Platform::Windows);
        let s = summarize(&checks, &[]);
        assert!(!s.ready);
        assert!(s.blocking.contains(&CheckId::WebView2Runtime));
    }

    #[test]
    fn free_space_thresholds_ec_1_08() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(space_verdict(5 * MB), Space::Full { free_mb: 5 });
        assert_eq!(space_verdict(19 * MB), Space::Full { free_mb: 19 });
        assert_eq!(space_verdict(20 * MB), Space::Low { free_mb: 20 });
        assert_eq!(space_verdict(99 * MB), Space::Low { free_mb: 99 });
        assert_eq!(space_verdict(100 * MB), Space::Ok);
        assert!(space_verdict(50 * MB).warning().is_some());
        assert!(space_verdict(500 * MB).warning().is_none());
    }

    #[test]
    fn disk_space_is_recommended_only_and_says_100_mb() {
        for p in [Platform::MacOs, Platform::Windows] {
            let c = checks_for(p).into_iter().find(|c| c.id == CheckId::DiskSpace).unwrap();
            assert_eq!(c.need, Need::Recommended);
            assert!(c.title.contains("100 MB"));
            // P6: opens the OS storage page, not a help link that does not exist.
            assert!(
                matches!(c.fix, Fix::OpenSettings { target } if target.contains("torage")),
                "{:?}",
                c.fix
            );
        }
    }

    // P10: start-up probes only these, so no hotkey is registered and no
    // browser is looked up just to open Home.
    #[test]
    fn required_checks_are_the_blocking_ones_only() {
        for p in [Platform::MacOs, Platform::Windows] {
            let req = required_checks(p);
            assert!(req.iter().all(|c| c.need == Need::Required));
            let ids: Vec<CheckId> = req.iter().map(|c| c.id).collect();
            assert!(ids.contains(&CheckId::OsVersion) && ids.contains(&CheckId::OutputFolderWritable));
            assert!(!ids.contains(&CheckId::HotkeysFree) && !ids.contains(&CheckId::DiskSpace));
            let all = checks_for(p);
            let blocking = summarize(&all, &[]).blocking;
            assert_eq!(ids, blocking, "same set as the full report's blockers");
        }
    }

    #[test]
    fn version_minimums() {
        assert!(meets_min("13.0", MIN_MACOS));
        assert!(meets_min("15.2.1", MIN_MACOS));
        assert!(!meets_min("12.7.6", MIN_MACOS));
        assert!(!meets_min("garbage", MIN_MACOS));
    }
}
