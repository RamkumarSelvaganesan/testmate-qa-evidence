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
}

impl Step {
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
