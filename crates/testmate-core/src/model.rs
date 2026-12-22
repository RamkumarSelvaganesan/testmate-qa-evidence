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

/// How bad a failure is (F10-16): optional, chosen in the Fail panel, only
/// on a Fail. It is shown in Review, the report and the Jira comment, and
/// picks the Jira priority in Log bug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Critical,
    Major,
    Minor,
    Trivial,
}

impl Severity {
    /// Most severe first (the order of the report counts and the UI list).
    pub const ALL: [Severity; 4] = [Severity::Critical, Severity::Major, Severity::Minor, Severity::Trivial];

    /// The word shown in the UI and the report.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Critical => "Critical",
            Severity::Major => "Major",
            Severity::Minor => "Minor",
            Severity::Trivial => "Trivial",
        }
    }

    /// The IPC word (`critical`, …); `None` for anything else.
    pub fn parse(word: &str) -> Option<Severity> {
        Severity::ALL
            .into_iter()
            .find(|s| s.as_str().eq_ignore_ascii_case(word.trim()))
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
    /// Only on a Fail (F10-16); logs before 0.9 have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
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
    /// The wording before the first such correction (F13 P2-3). Rebuilt on replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_text: Option<String>,
    /// Status corrections made in Review, oldest first. Rebuilt on replay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<StatusChange>,
    /// Jira bugs logged or linked for this step (spec K4, K-R3 rule 11),
    /// oldest first. Rebuilt on replay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bugs: Vec<BugRef>,
    /// Text typed in the Fail, Blocked or Skip panel and not saved yet
    /// (U3, K-R2 item 6). Rebuilt on replay; saving a status clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
    /// The latest result was set by an AI app (spec-mcp.md E4). Rebuilt on
    /// replay from the event actors, never stored in an event.
    /// Boxed: most steps have none, and `Step` sits inside events.
    #[serde(skip)]
    pub agent_result: Option<Box<AgentResult>>,
    /// Raw name of the AI app that added the step (D2 should-fix 5). Rebuilt
    /// on replay.
    #[serde(skip)]
    pub added_by: Option<String>,
    /// Raw name of the AI app that wrote the note last. Rebuilt on replay.
    #[serde(skip)]
    pub note_by: Option<String>,
}

/// A step result set by an AI app (FD-21). Names are raw; show them only
/// through `sanitize::client_display`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentResult {
    /// Raw `clientInfo.name`.
    pub client: String,
    /// The event that set the result; confirm and reject name it.
    pub seq: u64,
    /// What the AI app set, put back by Undo reject.
    pub set: ResultFields,
    /// What the step had before AI apps set it, put back by Reject.
    pub prior: ResultFields,
    /// The step's note before AI apps set the result, and who wrote it
    /// (`None` = the tester); Reject puts it back when an AI app changed it.
    pub prior_note: String,
    pub prior_note_by: Option<String>,
    /// When the tester confirmed it in Testmate.
    pub confirmed_by: Option<Stamp>,
    /// When the tester rejected it (the step shows `prior_*` again).
    pub rejected_at: Option<Stamp>,
}

/// The result part of a step's latest attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultFields {
    pub status: StepStatus,
    pub actual: Option<String>,
    pub blocked_category: Option<BlockedCategory>,
    pub reason: Option<String>,
    pub severity: Option<Severity>,
}

impl ResultFields {
    /// The step's result now; Not run with nothing else when never tried.
    pub fn of(step: &Step) -> Self {
        match step.attempts.last() {
            Some(a) => ResultFields {
                status: a.status,
                actual: a.actual.clone(),
                blocked_category: a.blocked_category,
                reason: a.reason.clone(),
                severity: a.severity,
            },
            None => ResultFields {
                status: StepStatus::NotRun,
                actual: None,
                blocked_category: None,
                reason: None,
                severity: None,
            },
        }
    }

    /// Put this result on the step's latest attempt (one is made when there
    /// is none). Not run leaves the attempt open; any other status closes it
    /// at `at` unless it was closed before. Images stay where they are.
    pub fn put(&self, step: &mut Step, at: Stamp) {
        if step.attempts.is_empty() {
            step.attempts.push(Attempt {
                number: 1,
                status: StepStatus::NotRun,
                actual: None,
                blocked_category: None,
                reason: None,
                severity: None,
                started_at: at,
                finished_at: None,
                evidence_ids: Vec::new(),
            });
        }
        if let Some(a) = step.attempts.last_mut() {
            a.status = self.status;
            a.actual = self.actual.clone();
            a.blocked_category = self.blocked_category;
            a.reason = self.reason.clone();
            a.severity = self.severity.filter(|_| self.status == StepStatus::Fail);
            if self.status == StepStatus::NotRun {
                a.finished_at = None;
            } else {
                a.finished_at.get_or_insert(at);
            }
        }
    }
}

impl AgentResult {
    /// Set by an AI app, still in force, not confirmed: what Finish, Export
    /// and the report count as "not confirmed" (FD-24).
    pub fn unconfirmed(&self) -> bool {
        self.confirmed_by.is_none() && self.rejected_at.is_none()
    }
}

/// A Jira bug on a step, as it was when it was linked (K-R3 rule 11), so
/// the report needs no network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BugRef {
    pub key: String,
    pub summary: String,
    /// Jira status name at link time.
    pub status: String,
    /// Logged by Testmate (true) or an existing bug linked (false).
    pub created: bool,
    /// Link time.
    pub at: Stamp,
    /// The bug draft it came from, for a logged bug.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bug_uuid: Option<Uuid>,
}

/// Unsaved panel text for one step (U3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// Fail, Blocked or Skipped.
    pub status: StepStatus,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<BlockedCategory>,
}

/// Where a status change was made (F09 P2-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeSource {
    /// Corrected in Review (every change logged before 0.9 is one).
    #[default]
    Review,
    /// Changed on the bar while the run was active ("Changed during run").
    Run,
}

/// One status change on a step's latest attempt (audit trail): a Review
/// correction, or a result changed on the bar during the run. Neither is a
/// new attempt; only Retry step adds one (AC-M06.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusChange {
    pub at: Stamp,
    pub from: StepStatus,
    pub to: StepStatus,
    #[serde(default)]
    pub source: ChangeSource,
    /// The earlier actual result or reason ("was: Cart stays 0"), for a
    /// change made during the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// Why the tester changed it in Review (F13-2, P2-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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
            original_text: None,
            changes: Vec::new(),
            bugs: Vec::new(),
            draft: None,
            agent_result: None,
            added_by: None,
            note_by: None,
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
    /// Raw name of the AI app that captured it (E4). Rebuilt on replay
    /// from the event actor, never stored in an event.
    #[serde(skip)]
    pub by_agent: Option<String>,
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
    /// The extension's call ID, so one call is attached to a step once (E11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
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
    /// The environment's name, such as `staging` (F05-14, F20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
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

/// True for a Jira issue key such as `QA-1423` (U8, one rule everywhere):
/// `^[A-Z][A-Z0-9_]+-[1-9][0-9]*$`. Callers normalise first with
/// [`normalize_jira_key`].
pub fn is_jira_key(s: &str) -> bool {
    let Some((project, number)) = s.split_once('-') else {
        return false;
    };
    let mut chars = project.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && project.len() >= 2
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && number.starts_with(|c: char| ('1'..='9').contains(&c))
        && number.chars().all(|c| c.is_ascii_digit())
}

/// The U8 rule: trim, convert to capitals, then [`is_jira_key`]. `None`
/// when the result is not a key.
pub fn normalize_jira_key(s: &str) -> Option<String> {
    let k = s.trim().to_ascii_uppercase();
    is_jira_key(&k).then_some(k)
}

/// A Jira key from a test case file's Jira cell (F05 P2-3): a key in any
/// case (`qa-1423`), a browse link (`https://x.atlassian.net/browse/QA-1423`,
/// also with `?…` or `#…`), or `QA 1423`. `None` when no key is found.
pub fn jira_key_from_cell(s: &str) -> Option<String> {
    let s = s.trim();
    let tail = match s.to_ascii_lowercase().rfind("/browse/") {
        Some(i) => &s[i + "/browse/".len()..],
        None => s,
    };
    let tail = tail.split(['?', '#', '/']).next().unwrap_or("");
    normalize_jira_key(tail).or_else(|| {
        // `QA 1423`: one space instead of the dash.
        let (p, n) = tail.trim().split_once(' ')?;
        normalize_jira_key(&format!("{}-{}", p.trim(), n.trim()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jira_key_format_u8() {
        for ok in [
            "QA-1423",
            "AB-1",
            "X2Y-99",
            "ABCDEFGHIJ-7",
            "MY_PROJ-12",
            "ABCDEFGHIJK-1",
        ] {
            assert!(is_jira_key(ok), "{ok}");
        }
        for bad in [
            "qa-1", "Q-1", "QA1423", "QA-", "QA-12a", "1QA-2", "QA-1-2", "", "QA-0", "QA-012", "_A-1", "QA -1",
        ] {
            assert!(!is_jira_key(bad), "{bad}");
        }
    }

    /// U8-1 ★: " qa-12 " becomes QA-12 and "QA-0" is refused (2de3510
    /// accepted QA-0 and had no normaliser).
    #[test]
    fn jira_key_is_trimmed_and_upper_cased_u8_1() {
        assert_eq!(normalize_jira_key(" qa-12 ").as_deref(), Some("QA-12"));
        assert_eq!(normalize_jira_key("my_proj-3").as_deref(), Some("MY_PROJ-3"));
        assert_eq!(normalize_jira_key("QA-0"), None);
        assert_eq!(normalize_jira_key("  "), None);
    }

    /// F05 P2-3 ★: a browse link or `QA 1423` in the file's Jira column
    /// gives the key; anything else gives none (the old import kept the
    /// cell as is).
    #[test]
    fn jira_key_from_a_file_cell_f05_p2_3() {
        for (cell, key) in [
            ("https://acme.atlassian.net/browse/QA-1423", "QA-1423"),
            ("https://acme.atlassian.net/browse/qa-1423?focusedId=1#c", "QA-1423"),
            ("http://jira.local/jira/browse/MY_PROJ-7/", "MY_PROJ-7"),
            ("QA 1423", "QA-1423"),
            (" qa-12 ", "QA-12"),
        ] {
            assert_eq!(jira_key_from_cell(cell).as_deref(), Some(key), "{cell}");
        }
        for bad in [
            "",
            "see ticket",
            "QA-0",
            "https://acme.atlassian.net/jira/software/projects/QA",
            "QA_1423",
        ] {
            assert_eq!(jira_key_from_cell(bad), None, "{bad}");
        }
    }

    #[test]
    fn status_words_follow_the_glossary() {
        let words: Vec<&str> = StepStatus::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(words, ["Pass", "Fail", "Blocked", "Skipped", "Not run"]);
        assert_eq!(BlockedCategory::OtpCaptcha.as_str(), "OTP/Captcha");
    }

    /// F10-16: four severities, IPC words in lower case, an old attempt
    /// without one still reads.
    #[test]
    fn severity_words_and_old_attempts_f10_16() {
        let words: Vec<&str> = Severity::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(words, ["Critical", "Major", "Minor", "Trivial"]);
        assert_eq!(Severity::parse("major"), Some(Severity::Major));
        assert_eq!(Severity::parse(" Critical "), Some(Severity::Critical));
        assert_eq!(Severity::parse("blocker"), None);
        assert_eq!(serde_json::to_string(&Severity::Trivial).unwrap(), "\"trivial\"");
        let old =
            r#"{"number":1,"status":"Fail","actual":"x","startedAt":{"utcMs":0,"utcOffsetMin":0,"monotonicMs":0}}"#;
        let a: Attempt = serde_json::from_str(old).unwrap();
        assert_eq!(a.severity, None);
        assert!(!serde_json::to_string(&a).unwrap().contains("severity"));
    }
}
