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
pub const SETTINGS_FILE: &str = "testmate.yml";

/// App colour scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// What Capture takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureChoice {
    #[default]
    Full,
    Region,
    /// The UI asks each time and passes the answer to `run_capture`.
    Ask,
}

/// How "Selected region" picks its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegionMode {
    /// Draw a box at every capture.
    #[default]
    Draw,
    /// Draw once; later captures reuse the saved box with no overlay.
    Fixed,
}

/// The box "Same region every time" reuses, in physical pixels of one display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRegion {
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
pub enum ScreenChoice {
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
pub enum StampPosition {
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
pub enum StampClock {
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
pub enum FolderLayout {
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
    pub fn pattern(self) -> Option<&'static str> {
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
pub enum ReportImages {
    /// Full resolution, lossless.
    #[default]
    Png,
    /// JPEG quality 90: smaller files.
    Jpeg90,
}

/// Every setting, flat, with the names the Settings screen uses. Missing
/// keys take their default, so old files keep loading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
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
        }
    }
}

/// A setting that cannot be saved, with the field it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {message}")]
pub struct FieldError {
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
pub fn validate(s: &Settings) -> Result<(), FieldError> {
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
    Ok(())
}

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
pub fn apply_patch(current: &Settings, patch: &serde_json::Value) -> Result<Settings, FieldError> {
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
const VIEW_ONLY: &[&str] = &[
    "fileNamePreview",
    "version",
    "configError",
    "defaultOutputDir",
    "defaultTester",
];

/// Read `testmate.yml`. A missing file gives defaults; a broken or invalid
/// one gives defaults plus a message with the line (AC-M11.N1).
pub fn load(path: &Path) -> (Settings, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), None),
        Err(e) => {
            return (
                Settings::default(),
                Some(format!("{SETTINGS_FILE} could not be read ({e}); using the defaults.")),
            )
        }
    };
    if text.trim().is_empty() {
        return (Settings::default(), None);
    }
    match serde_yaml_ng::from_str::<Settings>(&text) {
        Ok(s) => match validate(&s) {
            Ok(()) => (s, None),
            Err(e) => (
                Settings::default(),
                Some(format!(
                    "{SETTINGS_FILE}: {e} Using the defaults until you change a setting."
                )),
            ),
        },
        Err(e) => {
            let at = e.location().map(|l| format!(" line {}", l.line())).unwrap_or_default();
            (
                Settings::default(),
                Some(format!(
                    "{SETTINGS_FILE}{at} could not be read: {e}. Using the defaults until you change a setting."
                )),
            )
        }
    }
}

/// Write `testmate.yml` atomically.
pub fn save(path: &Path, s: &Settings) -> Result<(), StorageError> {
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
