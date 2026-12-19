//! Settings (PRD M11, M13): `testmate.yml` in the app config folder.
//!
//! A file that does not parse starts the app with defaults and reports the
//! line (AC-M11.N1). Every change is validated before it is saved, so a
//! saved file always loads.

use std::path::Path;

use serde::{Deserialize, Serialize};
use testmate_core::naming::Pattern;

use crate::storage::{write_file_atomic, StorageError};

/// The settings file name in the app config folder.
pub(crate) const SETTINGS_FILE: &str = "testmate.yml";

/// App colour scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// What Capture takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CaptureChoice {
    #[default]
    Full,
    Region,
    /// The UI asks each time and passes the answer to `run_capture`.
    Ask,
}

/// How "Selected region" picks its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RegionMode {
    /// Draw a box at every capture.
    #[default]
    Draw,
    /// Draw once; later captures reuse the saved box with no overlay.
    Fixed,
}

/// The box "Same region every time" reuses, in physical pixels of one display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedRegion {
    pub display_id: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
}

impl Eq for SavedRegion {}

/// Which screen a full-screen capture takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ScreenChoice {
    /// The screen the bar is not on (where the app under test is), else the main one.
    #[default]
    AppScreen,
    /// One image per screen.
    All,
    Main,
}

/// Where the date and time stamp goes on a report image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StampPosition {
    /// A strip under the image, so nothing on screen is covered.
    #[default]
    Below,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The stamp's clock: the computer's setting (F1) or a fixed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum StampClock {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

/// The folder of each run inside the output folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FolderLayout {
    /// `{date}/{case}`
    #[default]
    DateCase,
    /// `{case}/{date}`
    CaseDate,
    /// No date or case levels: each run's folder (named like its report)
    /// sits directly in the output folder.
    Flat,
}

impl FolderLayout {
    /// The folder pattern, or `None` for `Flat` (the folder takes the file stem).
    pub(crate) fn pattern(self) -> Option<&'static str> {
        match self {
            FolderLayout::DateCase => Some("{date}/{case}"),
            FolderLayout::CaseDate => Some("{case}/{date}"),
            FolderLayout::Flat => None,
        }
    }
}

/// Image format inside the Word and PDF reports. Originals stay PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ReportImages {
    /// Full resolution, lossless.
    #[default]
    Png,
    /// JPEG quality 90: smaller files.
    Jpeg90,
}

/// Jira API token type (J-R1 item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TokenKind {
    /// Sent to the site itself.
    #[default]
    Classic,
    /// Sent to the api.atlassian.com gateway with the site's cloudId.
    Scoped,
}

/// Global hotkeys (spec J4): Tauri accelerator strings, "" = none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Hotkeys {
    pub capture: String,
    pub region: String,
    pub result_menu: String,
    pub show_hide_bar: String,
    pub pass: String,
    pub fail: String,
    pub blocked: String,
    pub skip: String,
    pub next: String,
    pub previous: String,
    pub undo: String,
    pub focus_bar: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            capture: "CommandOrControl+Shift+F8".into(),
            region: "CommandOrControl+Shift+F9".into(),
            result_menu: "CommandOrControl+Shift+F10".into(),
            show_hide_bar: "CommandOrControl+Shift+F7".into(),
            pass: String::new(),
            fail: String::new(),
            blocked: String::new(),
            skip: String::new(),
            next: String::new(),
            previous: String::new(),
            undo: String::new(),
            focus_bar: String::new(),
        }
    }
}

/// Hotkey action names, in Settings order.
pub(crate) const HOTKEY_ACTIONS: [&str; 12] = [
    "capture",
    "region",
    "resultMenu",
    "showHideBar",
    "pass",
    "fail",
    "blocked",
    "skip",
    "next",
    "previous",
    "undo",
    "focusBar",
];

impl Hotkeys {
    /// The key of an action by its contract name.
    pub(crate) fn get(&self, action: &str) -> Option<&str> {
        let v = match action {
            "capture" => &self.capture,
            "region" => &self.region,
            "resultMenu" => &self.result_menu,
            "showHideBar" => &self.show_hide_bar,
            "pass" => &self.pass,
            "fail" => &self.fail,
            "blocked" => &self.blocked,
            "skip" => &self.skip,
            "next" => &self.next,
            "previous" => &self.previous,
            "undo" => &self.undo,
            "focusBar" => &self.focus_bar,
            _ => return None,
        };
        Some(v.as_str())
    }

    /// Set the key of an action; `false` for an unknown action.
    pub(crate) fn set(&mut self, action: &str, key: &str) -> bool {
        let slot = match action {
            "capture" => &mut self.capture,
            "region" => &mut self.region,
            "resultMenu" => &mut self.result_menu,
            "showHideBar" => &mut self.show_hide_bar,
            "pass" => &mut self.pass,
            "fail" => &mut self.fail,
            "blocked" => &mut self.blocked,
            "skip" => &mut self.skip,
            "next" => &mut self.next,
            "previous" => &mut self.previous,
            "undo" => &mut self.undo,
            "focusBar" => &mut self.focus_bar,
            _ => return false,
        };
        *slot = key.to_string();
        true
    }

    /// `(action, key)` for every action, in Settings order.
    pub(crate) fn pairs(&self) -> Vec<(&'static str, &str)> {
        HOTKEY_ACTIONS.iter().map(|a| (*a, self.get(a).unwrap_or(""))).collect()
    }
}

/// Every setting, flat, with the names the Settings screen uses. Missing
/// keys take their default, so old files keep loading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Settings {
    /// Empty: the OS user name.
    pub tester: String,
    pub theme: Theme,
    pub capture_mode: CaptureChoice,
    pub region_mode: RegionMode,
    /// Set by the first capture in `Fixed` mode; `null` draws again.
    pub fixed_region: Option<SavedRegion>,
    pub capture_screen: ScreenChoice,
    /// Move to the next step after Pass (the UI applies it).
    pub advance_on_pass: bool,
    /// Date and time stamp on report images (never on originals).
    pub stamp: bool,
    pub stamp_position: StampPosition,
    pub stamp_clock: StampClock,
    /// Empty: `~/Testmate QA Evidence Results`.
    pub output_dir: String,
    pub folder_layout: FolderLayout,
    /// Report file name without extension.
    pub file_name_pattern: String,
    pub format_docx: bool,
    pub format_pdf: bool,
    pub report_image_format: ReportImages,
    /// Jira Cloud (spec J1). The token is never here: it is in the OS keychain.
    pub use_jira: bool,
    /// `https://<host>`, nothing else (J-R1 item 2).
    pub jira_site: String,
    pub jira_email: String,
    /// `YYYY-MM-DD` or empty.
    pub jira_token_expiry: String,
    pub jira_token_kind: TokenKind,
    /// The site's cloudId for scoped tokens, read from `_edge/tenant_info`.
    pub jira_cloud_id: String,
    pub jira_attach_images_zip: bool,
    pub jira_attach_api: bool,
    /// Global hotkeys (user file only).
    pub hotkeys: Hotkeys,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            tester: String::new(),
            theme: Theme::System,
            capture_mode: CaptureChoice::Full,
            region_mode: RegionMode::Draw,
            fixed_region: None,
            capture_screen: ScreenChoice::AppScreen,
            advance_on_pass: true,
            stamp: false,
            stamp_position: StampPosition::Below,
            stamp_clock: StampClock::System,
            output_dir: String::new(),
            folder_layout: FolderLayout::DateCase,
            file_name_pattern: testmate_core::naming::DEFAULT_FILE_PATTERN.into(),
            format_docx: true,
            format_pdf: true,
            report_image_format: ReportImages::Png,
            use_jira: false,
            jira_site: String::new(),
            jira_email: String::new(),
            jira_token_expiry: String::new(),
            jira_token_kind: TokenKind::Classic,
            jira_cloud_id: String::new(),
            jira_attach_images_zip: false,
            jira_attach_api: true,
            hotkeys: Hotkeys::default(),
        }
    }
}

/// A setting that cannot be saved, with the field it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {message}")]
pub(crate) struct FieldError {
    /// The camelCase key, e.g. `filePattern`.
    pub field: String,
    pub message: String,
}

fn field(field: &str, message: impl Into<String>) -> FieldError {
    FieldError {
        field: field.into(),
        message: message.into(),
    }
}

/// Check a complete settings value.
pub(crate) fn validate(s: &Settings) -> Result<(), FieldError> {
    Pattern::parse(&s.file_name_pattern, false).map_err(|e| field("fileNamePattern", sentence(&e.to_string())))?;
    if !s.format_docx && !s.format_pdf {
        return Err(field(
            "formats",
            "Keep Word or PDF on: a run needs at least one report.",
        ));
    }
    if !s.output_dir.trim().is_empty() && !Path::new(s.output_dir.trim()).is_absolute() {
        return Err(field("outputDir", "Choose a folder with the folder picker."));
    }
    if s.tester.chars().count() > 80 {
        return Err(field("tester", "Use at most 80 characters."));
    }
    if !s.jira_site.is_empty() {
        let clean = testmate_core::jira::clean_site(&s.jira_site).map_err(|m| field("jiraSite", m))?;
        if clean != s.jira_site {
            return Err(field("jiraSite", format!("Use {clean}.")));
        }
    }
    if !s.jira_token_expiry.is_empty() && parse_date(&s.jira_token_expiry).is_none() {
        return Err(field("jiraTokenExpiry", "Use a date like 2027-06-30."));
    }
    if s.jira_email.chars().count() > 200 {
        return Err(field("jiraEmail", "Use at most 200 characters."));
    }
    Ok(())
}

/// A `YYYY-MM-DD` date.
pub(crate) fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// The Jira tab and Home warning for the entered token expiry (spec J1):
/// 14 days ahead, and "Token expired" once the date has passed.
pub(crate) fn token_warning(expiry: &str, today: chrono::NaiveDate) -> Option<String> {
    let date = parse_date(expiry)?;
    let left = (date - today).num_days();
    if left < 0 {
        Some(TOKEN_EXPIRED.into())
    } else if left <= 14 {
        Some(format!(
            "Your Jira token expires on {} ({left} day{} left): create a new one.",
            date.format("%-d %b %Y"),
            if left == 1 { "" } else { "s" }
        ))
    } else {
        None
    }
}

/// Upload is off while the token has expired.
pub(crate) const TOKEN_EXPIRED: &str = "Token expired: enter a new one";

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}

/// Merge `patch` (a partial settings object from the UI) into `current`,
/// then validate. Keys the screen shows but does not own (`fileNamePreview`,
/// `version`, …) are ignored.
pub(crate) fn apply_patch(current: &Settings, patch: &serde_json::Value) -> Result<Settings, FieldError> {
    let serde_json::Value::Object(p) = patch else {
        return Err(field("patch", "Send an object of settings to change."));
    };
    let mut v = serde_json::to_value(current).map_err(|e| field("patch", e.to_string()))?;
    let serde_json::Value::Object(base) = &mut v else {
        return Err(field("patch", "Settings are not an object."));
    };
    let known: Vec<String> = base.keys().cloned().collect();
    for (k, val) in p {
        if VIEW_ONLY.contains(&k.as_str()) {
            continue;
        }
        if !known.contains(k) {
            return Err(field(k, "Unknown setting."));
        }
        // A trimmed copy of text values, so "  " clears a field.
        let val = match val {
            serde_json::Value::String(t) if k == "jiraSite" && !t.trim().is_empty() => {
                serde_json::Value::String(testmate_core::jira::clean_site(t).map_err(|m| field("jiraSite", m))?)
            }
            serde_json::Value::String(t) => serde_json::Value::String(t.trim().to_string()),
            other => other.clone(),
        };
        base.insert(k.clone(), val);
    }
    let first = p
        .keys()
        .find(|k| !VIEW_ONLY.contains(&k.as_str()))
        .cloned()
        .unwrap_or_default();
    let next: Settings = serde_json::from_value(v).map_err(|e| field(&first, format!("Not a valid value ({e}).")))?;
    validate(&next)?;
    Ok(next)
}

/// Keys of the settings view that are not settings.
pub(crate) const VIEW_ONLY: &[&str] = &[
    "fileNamePreview",
    "version",
    "configError",
    "defaultOutputDir",
    "defaultTester",
    "jiraHasToken",
    "jiraTokenWarning",
    "hotkeyStates",
    "hotkeyFailures",
    "sources",
    "projectConfig",
    "userConfigError",
    "firstKeyCheckDone",
];

/// A user file that failed to parse (J-R2 item 7): it is never
/// overwritten until it is fixed or reset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UserConfigError {
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
}

impl UserConfigError {
    /// The refusal `settings_set` gives while the file is broken.
    pub(crate) fn refusal(&self) -> String {
        match self.line {
            Some(n) => format!("settings: Fix line {n} in {} or Reset.", self.file),
            None => format!("settings: Fix {} or Reset.", self.file),
        }
    }
}

/// What reading the user file gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UserLoad {
    pub settings: Settings,
    /// For `configError` (AC-M11.N1).
    pub notice: Option<String>,
    /// Set when the file did not parse: Settings may not overwrite it.
    pub parse_error: Option<UserConfigError>,
}

/// Read the user `testmate.yml`. A missing file gives defaults; a broken or
/// invalid one gives defaults plus a message with the line (AC-M11.N1).
pub(crate) fn load_user(path: &Path) -> UserLoad {
    let ok = |settings, notice| UserLoad {
        settings,
        notice,
        parse_error: None,
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ok(Settings::default(), None),
        Err(e) => {
            return ok(
                Settings::default(),
                Some(format!("{SETTINGS_FILE} could not be read ({e}); using the defaults.")),
            )
        }
    };
    if text.trim().is_empty() {
        return ok(Settings::default(), None);
    }
    match serde_yaml_ng::from_str::<Settings>(&text) {
        Ok(s) => match validate(&s) {
            Ok(()) => ok(s, None),
            Err(e) => ok(
                Settings::default(),
                Some(format!(
                    "{SETTINGS_FILE}: {e} Using the defaults until you change a setting."
                )),
            ),
        },
        Err(e) => {
            let line = e.location().map(|l| l.line());
            let at = line.map(|l| format!(" line {l}")).unwrap_or_default();
            UserLoad {
                settings: Settings::default(),
                notice: Some(format!(
                    "{SETTINGS_FILE}{at} could not be read: {e}. Using the defaults until you fix it or reset."
                )),
                parse_error: Some(UserConfigError {
                    file: path.display().to_string(),
                    line,
                    message: e.to_string(),
                }),
            }
        }
    }
}

/// [`load_user`] as `(settings, notice)`.
#[cfg(test)]
pub(crate) fn load(path: &Path) -> (Settings, Option<String>) {
    let l = load_user(path);
    (l.settings, l.notice)
}

/// Reset: keep a copy of the current file as `testmate.yml.bak` first (J-R2 item 7).
pub(crate) fn backup(path: &Path) -> Result<(), StorageError> {
    match std::fs::read(path) {
        Ok(bytes) => write_file_atomic(&path.with_extension("yml.bak"), &bytes, true),
        Err(_) => Ok(()),
    }
}

/// Write `testmate.yml` atomically.
pub(crate) fn save(path: &Path, s: &Settings) -> Result<(), StorageError> {
    let body = serde_yaml_ng::to_string(s).unwrap_or_default();
    let text = format!("# Testmate QA Evidence settings. Edit in the app: Home → Settings.\n{body}");
    write_file_atomic(path, text.as_bytes(), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn region_mode_and_fixed_region_patch_and_clear() {
        let d = Settings::default();
        assert_eq!(d.region_mode, RegionMode::Draw);
        assert!(d.fixed_region.is_none());
        let s = apply_patch(&d, &json!({"regionMode": "fixed"})).unwrap();
        assert_eq!(s.region_mode, RegionMode::Fixed);
        let s = apply_patch(
            &s,
            &json!({"fixedRegion": {"displayId": "1", "x": 4, "y": 8, "w": 640, "h": 480, "scale": 2.0}}),
        )
        .unwrap();
        assert_eq!(s.fixed_region.as_ref().map(|r| (r.w, r.h)), Some((640, 480)));
        // "Draw again" sends null.
        let s = apply_patch(&s, &json!({"fixedRegion": null})).unwrap();
        assert!(s.fixed_region.is_none());
        assert!(apply_patch(&s, &json!({"regionMode": "sometimes"})).is_err());
        // Old files without the keys still load.
        let old: Settings = serde_yaml_ng::from_str("captureMode: region\n").unwrap();
        assert_eq!(old.region_mode, RegionMode::Draw);
    }

    #[test]
    fn missing_and_round_trip_ac_m11() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        assert_eq!(load(&path), (Settings::default(), None));
        let s = Settings {
            tester: "Jordan".into(),
            stamp: true,
            report_image_format: ReportImages::Jpeg90,
            stamp_clock: StampClock::H24,
            ..Settings::default()
        };
        save(&path, &s).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("reportImageFormat: jpeg90"), "{text}");
        assert!(text.contains("stampClock: 24h"), "{text}");
        assert_eq!(load(&path), (s, None));
    }

    #[test]
    fn a_broken_file_gives_defaults_and_the_line_ac_m11_n1() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        std::fs::write(&path, "tester: Jordan\ntheme: dark\nformatDocx: [unclosed\n").unwrap();
        let (s, err) = load(&path);
        assert_eq!(s, Settings::default());
        let err = err.unwrap();
        assert!(err.contains("line 3"), "{err}");
        // A file that parses but breaks a rule is refused too.
        std::fs::write(&path, "formatDocx: false\nformatPdf: false\n").unwrap();
        let (s, err) = load(&path);
        assert!(s.format_docx && err.unwrap().contains("formats"));
        // Unknown keys from a newer version are ignored.
        std::fs::write(&path, "theme: dark\nfutureThing: 1\n").unwrap();
        assert_eq!(load(&path).0.theme, Theme::Dark);
    }

    #[test]
    fn patches_merge_and_validate_ac_m13_r2() {
        let s = Settings::default();
        let next = apply_patch(&s, &json!({ "stamp": true, "stampPosition": "topRight" })).unwrap();
        assert!(next.stamp && next.stamp_position == StampPosition::TopRight);
        assert_eq!(next.capture_mode, CaptureChoice::Full, "other keys stay");
        // View-only keys sent back by the screen are ignored.
        assert!(apply_patch(&s, &json!({ "fileNamePreview": "x", "version": "1" })).is_ok());
        let e = apply_patch(&s, &json!({ "fileNamePattern": "{case}_{nope}" })).unwrap_err();
        assert_eq!(e.to_string(), "fileNamePattern: Unknown token {nope}.");
        let e = apply_patch(&next, &json!({ "formatDocx": false, "formatPdf": false })).unwrap_err();
        assert_eq!(e.field, "formats");
        let e = apply_patch(&s, &json!({ "theme": "purple" })).unwrap_err();
        assert_eq!(e.field, "theme");
        let e = apply_patch(&s, &json!({ "outputDir": "relative/folder" })).unwrap_err();
        assert_eq!(e.field, "outputDir");
        let e = apply_patch(&s, &json!({ "colour": "red" })).unwrap_err();
        assert_eq!(e.field, "colour");
        assert_eq!(apply_patch(&s, &json!({ "tester": "  Ana " })).unwrap().tester, "Ana");
        assert!(apply_patch(&s, &json!([1])).is_err());
        for (k, v) in [
            ("captureMode", "ask"),
            ("captureScreen", "all"),
            ("folderLayout", "flat"),
        ] {
            assert!(apply_patch(&s, &json!({ k: v })).is_ok(), "{k}");
        }
    }
}
