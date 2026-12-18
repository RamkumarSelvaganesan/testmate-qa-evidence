//! Data model (PRD, Appendix E: Data model and output folder).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A moment in time as the core records it: UTC milliseconds, the UTC offset
/// in force at that moment, and a monotonic reading for ordering and
/// clock-change detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stamp {
    pub utc_ms: i64,
    pub utc_offset_min: i16,
    pub monotonic_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StepStatus {
    Pass,
    Fail,
    Blocked,
    Skipped,
    #[serde(rename = "Not run")]
    NotRun,
}

impl StepStatus {
    /// The Glossary word for the status.
    pub fn as_str(self) -> &'static str {
        match self {
            StepStatus::Pass => "Pass",
            StepStatus::Fail => "Fail",
            StepStatus::Blocked => "Blocked",
            StepStatus::Skipped => "Skipped",
            StepStatus::NotRun => "Not run",
        }
    }

    pub const ALL: [StepStatus; 5] = [
        StepStatus::Pass,
        StepStatus::Fail,
        StepStatus::Blocked,
        StepStatus::Skipped,
        StepStatus::NotRun,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverallResult {
    Passed,
    Failed,
    Blocked,
    Incomplete,
}

impl OverallResult {
    pub fn as_str(self) -> &'static str {
        match self {
            OverallResult::Passed => "Passed",
            OverallResult::Failed => "Failed",
            OverallResult::Blocked => "Blocked",
            OverallResult::Incomplete => "Incomplete",
        }
    }
}

/// Blocked reason category (Glossary: Blocked reason).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockedCategory {
    #[serde(rename = "Environment down")]
    EnvironmentDown,
    #[serde(rename = "Test data")]
    TestData,
    #[serde(rename = "OTP/Captcha")]
    OtpCaptcha,
    #[serde(rename = "Third party")]
    ThirdParty,
    Other,
    /// Set by the core when a run is stopped from the Fail panel.
    #[serde(rename = "Blocked by failure")]
    BlockedByFailure,
}

impl BlockedCategory {
    /// The word shown in the UI and the report.
    pub fn as_str(self) -> &'static str {
        match self {
            BlockedCategory::EnvironmentDown => "Environment down",
            BlockedCategory::TestData => "Test data",
            BlockedCategory::OtpCaptcha => "OTP/Captcha",
            BlockedCategory::ThirdParty => "Third party",
            BlockedCategory::Other => "Other",
            BlockedCategory::BlockedByFailure => "Blocked by failure",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCase {
    pub case_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preconditions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postconditions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jira_key: Option<String>,
    pub steps: Vec<StepSpec>,
}

/// A planned step as imported from a file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepSpec {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_data: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub number: u32,
    pub status: StepStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_category: Option<BlockedCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub started_at: Stamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<Stamp>,
    #[serde(default)]
    pub evidence_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Stable ID: file names use it, so inserting or reordering steps never renames a file.
    pub step_id: Uuid,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_data: Option<String>,
    /// Key-value pairs such as an order ID, entered while testing.
    #[serde(default)]
    pub step_data: Vec<(String, String)>,
    #[serde(default)]
    pub note: String,
    /// True for a step added during the run (not in the test case file).
    #[serde(default)]
    pub added: bool,
    #[serde(default)]
    pub defect_keys: Vec<String>,
    pub attempts: Vec<Attempt>,
    /// The name was corrected after the step was done (Review). Rebuilt on replay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_edited: bool,
    /// Status corrections made in Review, oldest first. Rebuilt on replay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<StatusChange>,
}

/// One status correction made in Review (audit trail).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusChange {
    pub at: Stamp,
    pub from: StepStatus,
    pub to: StepStatus,
}

impl Step {
    /// Blocked by the app when an earlier failure stopped the run (not a
    /// status the tester chose: those always carry an actual result).
    pub fn auto_blocked(&self) -> bool {
        self.attempts.last().is_some_and(|a| {
            a.status == StepStatus::Blocked
                && a.blocked_category == Some(BlockedCategory::BlockedByFailure)
                && a.actual.is_none()
        })
    }

    pub fn from_spec(spec: &StepSpec) -> Self {
        Step {
            step_id: Uuid::new_v4(),
            text: spec.text.clone(),
            expected: spec.expected.clone(),
            test_data: spec.test_data.clone(),
            step_data: Vec::new(),
            note: String::new(),
            added: false,
            defect_keys: Vec::new(),
            attempts: Vec::new(),
            name_edited: false,
            changes: Vec::new(),
        }
    }

    /// The step status is the last attempt's; a step never tried is Not run.
    pub fn status(&self) -> StepStatus {
        self.attempts.last().map_or(StepStatus::NotRun, |a| a.status)
    }

    pub fn current_attempt(&self) -> Option<&Attempt> {
        self.attempts.last()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EvidenceKind {
    Screenshot,
    File,
    Api,
    Console,
    /// A kind added by a later version: kept in the log, left out of reports.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    FullScreen,
    ActiveWindow,
    Region,
    AllScreens,
    FullPage,
}

/// A rectangle in physical pixels on one display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub id: Uuid,
    pub step_id: Uuid,
    pub attempt: u32,
    /// Path relative to the run folder, for example `images/step-<id>_1.png`.
    pub file: String,
    pub kind: EvidenceKind,
    /// Shutter time.
    pub captured_at: Stamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<CaptureMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<Rect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    pub sha256: String,
    #[serde(default)]
    pub imported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_source: Option<String>,
    #[serde(default)]
    pub removed: bool,
    #[serde(default)]
    pub excluded_from_upload: bool,
    /// For API evidence: what the report table shows (spec I4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api: Option<ApiInfo>,
    /// For console evidence: how many entries the file holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console_entries: Option<u32>,
}

/// One attached API call, as listed in the report (spec I4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiInfo {
    pub method: String,
    /// Masked URL.
    pub url: String,
    /// HTTP status, 0 when there was no response.
    pub status: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// When the call started, on the app's clock (ms since the Unix epoch).
    pub at_ms: i64,
}

impl Evidence {
    /// A picture shown as a figure (screenshot or attached image), not API
    /// or console evidence or a kind from a later version.
    pub fn is_image(&self) -> bool {
        matches!(self.kind, EvidenceKind::Screenshot | EvidenceKind::File)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub os: Option<String>,
    pub screen: Option<String>,
    pub locale: Option<String>,
    pub base_url: Option<String>,
    pub build: Option<String>,
    pub commit_sha: Option<String>,
    pub test_account: Option<String>,
    pub test_account_role: Option<String>,
    pub region: Option<String>,
    pub currency: Option<String>,
    pub browser: Option<String>,
    pub browser_version: Option<String>,
    pub viewport: Option<String>,
    pub test_data: Option<String>,
    pub test_data_reset: Option<bool>,
}

/// The fixed part of a run, written once in the `runStarted` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunHeader {
    pub id: Uuid,
    pub schema_version: u32,
    pub app_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retest_of: Option<Uuid>,
    pub quick: bool,
    pub case: TestCase,
    pub tester: String,
    pub environment: Environment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
}

pub const SCHEMA_VERSION: u32 = 1;

/// True for a Jira issue key such as `QA-1423`: a project key of 2–10
/// capital letters or digits starting with a letter, a dash, a number (EC-3.03).
pub fn is_jira_key(s: &str) -> bool {
    let Some((project, number)) = s.split_once('-') else {
        return false;
    };
    let mut chars = project.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && (2..=10).contains(&project.len())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jira_key_format_ec_3_03() {
        for ok in ["QA-1423", "AB-1", "X2Y-99", "ABCDEFGHIJ-7"] {
            assert!(is_jira_key(ok), "{ok}");
        }
        for bad in [
            "qa-1",
            "Q-1",
            "QA1423",
            "QA-",
            "QA-12a",
            "1QA-2",
            "ABCDEFGHIJK-1",
            "QA-1-2",
            "",
        ] {
            assert!(!is_jira_key(bad), "{bad}");
        }
    }

    #[test]
    fn status_words_follow_the_glossary() {
        let words: Vec<&str> = StepStatus::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(words, ["Pass", "Fail", "Blocked", "Skipped", "Not run"]);
        assert_eq!(BlockedCategory::OtpCaptcha.as_str(), "OTP/Captcha");
    }
}
