//! App state: the open run, its event writer, and every action the UI can
//! take. Each action is checked by `testmate_core::Run`, appended to the log
//! (flushed to disk), and only then applied (PRD M7). Nothing here touches
//! a window, so the whole flow runs in tests and `--selftest`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use serde::{Deserialize, Serialize, Serializer};
use testmate_core::eventlog::{read_log, Actor, EventKind, EventWriter, LOG_FILE};
use testmate_core::host::{CaptureRequest, Capturer, Clock, Storage};
use testmate_core::import::{self, ImportError, ImportReport};
use testmate_core::model::*;
use testmate_core::naming;
use testmate_core::precheck::{space_verdict, Space, DISK_FULL_MESSAGE};
use testmate_core::report::{self, Report};
use testmate_core::run::{Removed, ResultInput, RunError, RunState};
use testmate_core::sanitize::{client_display, ClientDisplay};
use testmate_core::timefmt::TimeStyle;

use crate::settings::{ReportImages, Settings, StampClock};
use testmate_core::Run;
use uuid::Uuid;

use crate::capture::CaptureError;
use crate::export::{self, ExportError};
use crate::storage::{create_private_dir, write_file_atomic, FsStorage, StorageError};

/// Anything an action can fail with. The UI shows the message as is.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AppError {
    #[error("{}", run_message(.0))]
    Run(#[from] RunError),
    /// Any other file error (disk full becomes [`AppError::DiskFull`]).
    #[error(transparent)]
    Storage(StorageError),
    /// A save that failed for another reason than a full disk (F12-4):
    /// the whole tester-facing sentence, no path or OS text.
    #[error("{0}")]
    Log(String),
    #[error(transparent)]
    Import(#[from] ImportError),
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error("No run is open.")]
    NoRun,
    #[error("No test case file is loaded.")]
    NoImport,
    #[error("There is no case {0:?} in the file.")]
    NoCase(String),
    #[error("{DISK_FULL_MESSAGE}")]
    DiskFull,
    /// Disk full on a status, note or draft save (F12-5): not the capture text.
    #[error("{SAVE_DISK_FULL}")]
    SaveDiskFull,
    /// F12-1: the run's save file can't be read or doesn't start a run.
    #[error("{DAMAGED_RUN}")]
    Damaged,
    /// QA P7 Q2-3: the image file is there but is not a PNG; the viewer
    /// shows PNG evidence only. Sent as `{code: "not_png", message}` so the
    /// viewer doesn't call it missing.
    #[error("{NOT_PNG}")]
    NotPng,
    #[error("{JIRA_KEY_FORMAT}")]
    BadJiraKey,
    #[error("That run was not found.")]
    UnknownRun,
    #[error("No such image.")]
    NoImage,
    #[error("Nothing failed or was blocked, so there is nothing to retest.")]
    NothingToRetest,
    /// F16 P2-3: a retest is made only from an ended run.
    #[error("Finish this run before you retest it.")]
    RetestActive,
    #[error("This run has not been exported yet.")]
    NotExported,
    /// E14 (K-R3 copy `busy`).
    #[error("{BUSY}")]
    Busy,
    /// `run_delete` refused or failed (F02): `<code>: <text>`, see [`DeleteError`].
    #[error("{0}")]
    Delete(DeleteError),
    #[error("{0}")]
    Other(String),
}

/// The U8 key rule's message (the mock copies it).
pub(crate) const JIRA_KEY_FORMAT: &str = "Use the format ABC-123: project key in capitals, dash, number.";
/// E11.
pub(crate) const API_ALREADY_ATTACHED: &str = "That call is already attached to this step.";
/// U11.
pub(crate) const TESTER_EMPTY: &str = "Tester can't be empty.";

/// F09-2: a mark sent from a view that no longer matches the step.
pub(crate) const STALE_MARK: &str = "The step changed; nothing was marked.";

/// F05 P2-3: a case's Jira cell becomes a clean key (from a browse link,
/// `QA 1423` or lower case), or is dropped with an import note.
fn clean_jira_keys(report: &mut ImportReport) {
    for c in &mut report.cases {
        let Some(raw) = c.jira_key.take() else {
            continue;
        };
        c.jira_key = jira_key_from_cell(&raw);
        if c.jira_key.is_none() && !raw.trim().is_empty() {
            report.notes.push(import::Note {
                row: 0,
                text: format!(
                    "{}: Jira key \"{}\" is not in the ABC-123 format; ignored.",
                    c.case_id,
                    raw.trim()
                ),
            });
        }
    }
}

/// K-R3 copy `busy`: an edit or a second upload while a run is uploading.
pub(crate) const BUSY: &str = "This run is uploading. Try again when it's done.";

/// The OS name of the Trash, for every delete text (F02-P2-5): "Recycle Bin"
/// on Windows, "Trash" elsewhere.
pub(crate) fn trash_word() -> &'static str {
    if cfg!(windows) {
        "Recycle Bin"
    } else {
        "Trash"
    }
}

/// Why `run_delete` refused or stopped (F02-1, F02-3, P2-7). The error string
/// is `<code>: <text>`; the UI shows the text after the first `": "`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DeleteError {
    /// `open`: the run is open in the app.
    Open,
    /// `busy`: an upload, an export or a bug create of the run is in flight.
    Busy,
    /// `queued`: the run (or one of its bugs) waits in the Jira queue.
    Queued,
    /// `trash`: the first move (the run's own folder) failed; nothing changed.
    Trash { folder: PathBuf, reason: String },
    /// `partial`: the run went to the Trash, its report folder did not and
    /// is still at `folder`. The run is no longer listed.
    Partial { folder: PathBuf, reason: String },
}

impl DeleteError {
    /// The stable code the UI can branch on.
    pub(crate) fn code(&self) -> &'static str {
        match self {
            DeleteError::Open => "open",
            DeleteError::Busy => "busy",
            DeleteError::Queued => "queued",
            DeleteError::Trash { .. } => "trash",
            DeleteError::Partial { .. } => "partial",
        }
    }

    /// The tester-facing sentence (no code).
    pub(crate) fn text(&self) -> String {
        let t = trash_word();
        match self {
            DeleteError::Open => "Finish or close this run first.".into(),
            DeleteError::Busy => "This run is uploading or exporting. Try again when it's done.".into(),
            DeleteError::Queued => {
                "Cancel the upload first: this run is waiting to upload to Jira. Remove it from the queue, then delete the run."
                    .into()
            }
            DeleteError::Trash { folder, reason } => format!(
                "Could not move the run to the {t}: {reason}. Nothing was deleted. The run is still in {}.",
                folder.display()
            ),
            DeleteError::Partial { folder, reason } => format!(
                "The run was moved to the {t}, but its report folder could not be: {reason}. The reports are still in {}.",
                folder.display()
            ),
        }
    }
}

impl std::fmt::Display for DeleteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.text())
    }
}

impl From<StorageError> for AppError {
    /// Disk full gets the friendly message, not the OS text (F10-21).
    fn from(e: StorageError) -> Self {
        if e.is_disk_full() {
            AppError::DiskFull
        } else {
            AppError::Storage(e)
        }
    }
}

/// F12-5: disk full on a save that is not a capture.
pub(crate) const SAVE_DISK_FULL: &str = "Disk almost full: free some space, then try again. Nothing was lost.";
/// QA P7 Q2-3: an evidence file that is not a PNG (the viewer reads PNG only).
pub(crate) const NOT_PNG: &str = "Testmate can only show PNG screenshots, and this file is not one.";
/// F12-1: a run whose save file is damaged or unreadable (Resume, Review).
pub(crate) const DAMAGED_RUN: &str =
    "This run can't be opened: its save file is damaged. Use Show folder to see its screenshots.";

/// A failed log append in tester words: disk full gets the neutral
/// disk-full text (F10-21, F12-5); anything else says what went wrong
/// without the path or the OS text (F12-4), which go to the app log.
fn log_error(e: testmate_core::eventlog::LogError<StorageError>) -> AppError {
    match e {
        testmate_core::eventlog::LogError::Storage(se) if se.is_disk_full() => AppError::SaveDiskFull,
        e => {
            eprintln!("save failed: {e}");
            let reason = match &e {
                testmate_core::eventlog::LogError::Storage(StorageError::Io { source, .. }) => {
                    crate::storage::save_failure_reason(source)
                }
                _ => "the change could not be written",
            };
            AppError::Log(format!(
                "Couldn't save that change: {reason}. Nothing before it was lost. Try again."
            ))
        }
    }
}

fn run_message(e: &RunError) -> String {
    // Sentence case for the tester, from the core's message.
    let s = e.to_string();
    let mut c = s.chars();
    match c.next() {
        Some(f) if s.ends_with('.') => format!("{}{}", f.to_uppercase(), c.as_str()),
        Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
        None => s,
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            // Import errors are structured so the UI can act on them (column
            // mapping); `message` is the same sentence as the plain string.
            AppError::Import(e) => {
                use serde::ser::SerializeStruct;
                let mut st = s.serialize_struct("ImportError", 3)?;
                st.serialize_field("code", e.code())?;
                st.serialize_field("message", &e.to_string())?;
                st.serialize_field("details", &e.details())?;
                st.end()
            }
            AppError::NotPng => {
                use serde::ser::SerializeStruct;
                let mut st = s.serialize_struct("NotPng", 2)?;
                st.serialize_field("code", "not_png")?;
                st.serialize_field("message", NOT_PNG)?;
                st.end()
            }
            other => s.serialize_str(&other.to_string()),
        }
    }
}

/// Result type of every action.
pub(crate) type AppResult<T> = Result<T, AppError>;

// ---------------------------------------------------------------- views
// Shapes follow docs/dev/ipc-contract.md. Fields marked `serde(skip)` are
// for Rust callers (tests, selftest) and never reach the UI.

/// Contract word for a step status.
pub(crate) fn status_word(s: StepStatus) -> &'static str {
    match s {
        StepStatus::Pass => "pass",
        StepStatus::Fail => "fail",
        StepStatus::Blocked => "blocked",
        StepStatus::Skipped => "skipped",
        StepStatus::NotRun => "notRun",
    }
}

/// Contract word for an overall result.
pub(crate) fn overall_word(o: OverallResult) -> &'static str {
    match o {
        OverallResult::Passed => "passed",
        OverallResult::Failed => "failed",
        OverallResult::Blocked => "blocked",
        OverallResult::Incomplete => "incomplete",
    }
}

const CATEGORIES: [(BlockedCategory, &str); 5] = [
    (BlockedCategory::EnvironmentDown, "environment"),
    (BlockedCategory::TestData, "testData"),
    (BlockedCategory::OtpCaptcha, "otpCaptcha"),
    (BlockedCategory::ThirdParty, "thirdParty"),
    (BlockedCategory::Other, "other"),
];

/// Contract word for a Fail severity (F10-16): `critical`, `major`, `minor`, `trivial`.
pub(crate) fn severity_word(s: Severity) -> &'static str {
    match s {
        Severity::Critical => "critical",
        Severity::Major => "major",
        Severity::Minor => "minor",
        Severity::Trivial => "trivial",
    }
}

/// Parse a Fail severity word from the UI; "" is none, anything unknown an error.
pub(crate) fn parse_severity(s: Option<&str>) -> AppResult<Option<Severity>> {
    match s.map(str::trim).filter(|w| !w.is_empty()) {
        None => Ok(None),
        Some(w) => Severity::ALL
            .into_iter()
            .find(|v| severity_word(*v) == w)
            .map(Some)
            .ok_or_else(|| AppError::Other(format!("unknown severity {w}"))),
    }
}

/// Contract word for a Blocked category (`None` for the core-only "Blocked by failure").
pub(crate) fn category_word(c: BlockedCategory) -> Option<&'static str> {
    CATEGORIES.iter().find(|(k, _)| *k == c).map(|(_, w)| *w)
}

/// One image as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageView {
    pub evidence_id: Uuid,
    /// `Fig 3.2`
    pub fig: String,
    /// `Fig 3.2 · 14:41:08 +05:30`
    pub caption: String,
    /// Captured by an AI app (FD-16, ipc-contract Section L).
    pub by_agent: Option<ClientDisplay>,
}

/// The AI-app mark on a step result (FD-21, ipc-contract `AgentMark`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentMarkView {
    pub client: ClientDisplay,
    pub confirmed: bool,
    pub rejected: bool,
}

/// One Agent activity row (FD-23, ipc-contract `ActivityRow`). `action` is
/// a tool name: data for the UI, which turns it into words. It is never in
/// any text an AI app can read back (PO 6).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActivityView {
    pub at: String,
    pub client: ClientDisplay,
    pub action: String,
    pub step_id: Option<String>,
    pub code: Option<String>,
    pub count: u32,
}

/// One step as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StepView {
    pub id: String,
    pub number: usize,
    pub text: String,
    pub expected: String,
    /// Test data from the file.
    pub data: String,
    pub status: &'static str,
    pub actual: String,
    pub reason: String,
    pub blocked_category: Option<&'static str>,
    /// The Fail severity (F10-16), `null` when none was chosen.
    pub severity: Option<&'static str>,
    pub attempts: usize,
    pub images: Vec<ImageView>,
    /// The name or the status was corrected in Review.
    pub edited_in_review: bool,
    pub name_edited: bool,
    /// The wording before the first Review rename (F13 P2-3), else "".
    pub original_text: String,
    /// Status corrections, oldest first.
    pub changes: Vec<ChangeView>,
    /// Attached API calls (spec I4).
    pub api_calls: Vec<ApiCallView>,
    /// The attached console excerpt, relative to the run folder.
    pub console_file: Option<String>,
    /// Logged or linked Jira bugs, plus queued ones (K4).
    pub bugs: Vec<BugView>,
    /// Unsaved Fail/Blocked/Skip text (U3).
    pub draft: Option<DraftView>,
    /// The result an AI app set, and whether the tester decided (FD-21).
    pub agent: Option<AgentMarkView>,
    /// The AI app that added the step.
    pub added_by: Option<ClientDisplay>,
    /// The step note (an AI app's `step_set_status.note`), else "".
    pub note: String,
    /// The AI app that wrote the note.
    pub note_by: Option<ClientDisplay>,
}

/// One bug on a step (contract K: `{key, summary, status, created, at, queued}`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BugView {
    /// Empty for a queued bug that is not created yet.
    pub key: String,
    pub summary: String,
    /// Jira status at link time.
    pub status: String,
    pub created: bool,
    pub at: String,
    /// "Bug queued (not created)".
    pub queued: bool,
    /// The draft's uuid for a queued bug.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bug_uuid: Option<Uuid>,
}

/// A step's unsaved panel text.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftView {
    pub status: &'static str,
    pub text: String,
    pub category: Option<&'static str>,
}

/// Something removed in Review that Restore brings back (E6).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemovedView {
    /// `image` or `step`.
    pub kind: &'static str,
    /// Evidence ID or step ID.
    pub id: Uuid,
    pub label: String,
    pub at: String,
}

/// An attached API call on a step.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiCallView {
    pub evidence_id: Uuid,
    /// The extension's call ID, so the API calls tab can mark the row
    /// "Attached" (F10-8). `null` for calls attached before 0.9.
    pub call_id: Option<String>,
    pub method: String,
    pub url: String,
    /// HTTP status, 0 when there was no response.
    pub status: u16,
    pub file: String,
}

/// A step that has a result but no screenshot.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NoEvidenceView {
    pub number: usize,
    pub text: String,
    pub status: &'static str,
}

/// One status change: a Review correction or a change on the bar during
/// the run (F09 P2-1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChangeView {
    /// `14:32 +05:30`
    pub at: String,
    pub from: &'static str,
    pub to: &'static str,
    /// `review` or `run`.
    pub source: &'static str,
    /// The earlier actual result or reason, else "".
    pub was: String,
    /// Why it was changed in Review (F13-2), else "".
    pub reason: String,
}

/// The mark Undo can take back (F09-1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LastMarkView {
    pub step_id: String,
    /// 1-based step number.
    pub number: usize,
    /// The status the mark set (UI word: `pass`, `fail`, …).
    pub status: &'static str,
    /// Log sequence number of the mark: newer marks have higher numbers.
    pub seq: u64,
}

/// Environment fields of Run setup.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct EnvView {
    pub base_url: String,
    pub build: String,
    pub browser: String,
    pub test_account: String,
    /// Filled in by the app (F05-13): `1512×982 @2x`. `run_start` takes the
    /// UI's value, else the window's monitor.
    pub screen: String,
    /// Filled in by the app (F05-13): BCP 47 such as `en-IN`. `run_start`
    /// takes the UI's value (`navigator.language`), else the OS setting.
    pub locale: String,
    /// The environment's name, such as `staging` (F05-14, F20).
    pub environment: String,
}

/// The open run.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunView {
    pub run_id: Uuid,
    pub quick: bool,
    pub case_id: String,
    pub title: String,
    pub tester: String,
    pub env: EnvView,
    pub jira_key: String,
    pub retest_of: Option<Uuid>,
    /// Index into `steps`; `steps.len()` when a Quick run has no current step.
    pub cursor: usize,
    pub steps: Vec<StepView>,
    pub state: &'static str,
    pub overall: &'static str,
    pub can_finish: bool,
    pub image_count: usize,
    /// Set after Resume when lines of the log were damaged (AC-M07.N1).
    pub notice: Option<String>,
    /// Version of the last export, if any.
    pub exported_version: Option<u32>,
    /// A name, status or image changed after the last export.
    pub changed_since_export: bool,
    /// Display times (`2:32 PM IST`) the run was reopened, oldest first.
    pub reopened_at: Vec<String>,
    /// Steps with Pass, Fail or Blocked but no screenshot (G2).
    pub steps_without_evidence: Vec<NoEvidenceView>,
    #[serde(skip)]
    pub finished: bool,
    /// Removed images and deleted steps, with Restore (E6).
    pub removed: Vec<RemovedView>,
    /// Changed since the last export (e6.edited).
    pub edited_since_export: bool,
    /// An upload or export of this run is running (E14).
    pub busy: bool,
    /// The mark Undo can take back now, if any (F09-1).
    pub last_mark: Option<LastMarkView>,
    /// Steps with a kept image and no result (F04-8): when > 0, Finish asks
    /// "Mark captured steps Passed / Leave as Not run".
    pub captured_unmarked: usize,
    /// The overall result by the step results alone (EC-7.03: differs
    /// from `overall` while an override is in force).
    pub overall_rule: &'static str,
    /// The overall result when the run last ended (F13 P2-6), if it did.
    pub overall_at_end: Option<&'static str>,
    /// The Review override in force: result word and reason (EC-7.03).
    pub override_result: Option<&'static str>,
    pub override_reason: String,
    /// "The override to Passed no longer applies: step 2 is Fail." when a
    /// stored override is not in force.
    pub override_notice: Option<String>,
    /// `run_set_status` / `review_set_status` recorded nothing: the step
    /// already had exactly that result (F09-2, F13 P2-1). Only sent when true.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mark_unchanged: bool,
    /// Agent activity, newest first (FD-23).
    pub activity: Vec<ActivityView>,
}

fn s(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

/// The AI app names a run mentions: the look-alike hash (S-5) compares a
/// name with these.
fn agent_names(run: &Run) -> Vec<&str> {
    let mut names: Vec<&str> = run
        .steps
        .iter()
        .flat_map(|s| {
            [
                s.agent_result.as_deref().map(|a| a.client.as_str()),
                s.added_by.as_deref(),
                s.note_by.as_deref(),
            ]
        })
        .flatten()
        .chain(run.evidence.iter().filter_map(|e| e.by_agent.as_deref()))
        .chain(run.activity.iter().map(|a| a.client.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Build the view of a run.
pub(crate) fn view(run: &Run, style: &TimeStyle) -> RunView {
    let names = agent_names(run);
    let who = |raw: &str| client_display(raw, &names);
    let steps = run
        .steps
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let a = st.current_attempt();
            StepView {
                id: st.step_id.to_string(),
                number: i + 1,
                text: st.text.clone(),
                expected: s(&st.expected),
                data: s(&st.test_data),
                status: status_word(st.status()),
                actual: a.map(|a| s(&a.actual)).unwrap_or_default(),
                reason: a.map(|a| s(&a.reason)).unwrap_or_default(),
                blocked_category: a.and_then(|a| a.blocked_category).and_then(category_word),
                severity: a
                    .filter(|a| a.status == StepStatus::Fail)
                    .and_then(|a| a.severity)
                    .map(severity_word),
                attempts: st.attempts.len(),
                edited_in_review: st.name_edited || st.changes.iter().any(|c| c.source == ChangeSource::Review),
                name_edited: st.name_edited,
                original_text: s(&st.original_text),
                changes: st
                    .changes
                    .iter()
                    .map(|c| ChangeView {
                        at: style.time(&c.at),
                        from: status_word(c.from),
                        to: status_word(c.to),
                        source: match c.source {
                            ChangeSource::Review => "review",
                            ChangeSource::Run => "run",
                        },
                        was: s(&c.was),
                        reason: s(&c.reason),
                    })
                    .collect(),
                api_calls: run
                    .evidence
                    .iter()
                    .filter(|e| e.step_id == st.step_id && !e.removed && e.kind == EvidenceKind::Api)
                    .filter_map(|e| {
                        let a = e.api.as_ref()?;
                        Some(ApiCallView {
                            evidence_id: e.id,
                            call_id: a.call_id.clone(),
                            method: a.method.clone(),
                            url: a.url.clone(),
                            status: a.status,
                            file: e.file.clone(),
                        })
                    })
                    .collect(),
                console_file: run
                    .evidence
                    .iter()
                    .rfind(|e| e.step_id == st.step_id && !e.removed && e.kind == EvidenceKind::Console)
                    .map(|e| e.file.clone()),
                images: run
                    .images_of(st.step_id)
                    .enumerate()
                    .map(|(k, e)| ImageView {
                        evidence_id: e.id,
                        fig: format!("Fig {}.{}", i + 1, k + 1),
                        caption: format!("Fig {}.{} · {}", i + 1, k + 1, style.time_s(&e.captured_at)),
                        by_agent: e.by_agent.as_deref().map(who),
                    })
                    .collect(),
                bugs: st
                    .bugs
                    .iter()
                    .map(|b| BugView {
                        key: b.key.clone(),
                        summary: b.summary.clone(),
                        status: b.status.clone(),
                        created: b.created,
                        at: style.time(&b.at),
                        queued: false,
                        bug_uuid: None,
                    })
                    .collect(),
                draft: st.draft.as_ref().map(|d| DraftView {
                    status: status_word(d.status),
                    text: d.text.clone(),
                    category: d.category.and_then(category_word),
                }),
                agent: st.agent_result.as_deref().map(|a| AgentMarkView {
                    client: who(&a.client),
                    confirmed: a.confirmed_by.is_some(),
                    rejected: a.rejected_at.is_some(),
                }),
                added_by: st.added_by.as_deref().map(who),
                note: st.note.clone(),
                note_by: st.note_by.as_deref().map(who),
            }
        })
        .collect();
    let env = &run.header.environment;
    // F04 P2-2: the Quick-run slot is the cursor at `steps.len()`.
    let cursor = if run.header.quick && run.is_active() && run.needs_step_for_capture() {
        run.steps.len()
    } else {
        run.cursor.min(run.steps.len().saturating_sub(1))
    };
    RunView {
        run_id: run.header.id,
        quick: run.header.quick,
        case_id: run.header.case.case_id.clone(),
        title: run.header.case.title.clone(),
        tester: run.header.tester.clone(),
        env: EnvView {
            base_url: s(&env.base_url),
            build: s(&env.build),
            browser: s(&env.browser),
            test_account: s(&env.test_account),
            screen: s(&env.screen),
            locale: s(&env.locale),
            environment: s(&env.name),
        },
        jira_key: s(&run.header.case.jira_key),
        retest_of: run.header.retest_of,
        cursor,
        steps,
        state: if run.is_active() { "active" } else { "ended" },
        overall: overall_word(run.overall()),
        can_finish: run.finish().is_ok(),
        image_count: run.image_count(),
        notice: None,
        exported_version: (run.report_version > 0).then_some(run.report_version),
        changed_since_export: run.changed_since_export,
        reopened_at: run.reopened_at.iter().map(|t| style.time(t)).collect(),
        steps_without_evidence: run
            .steps
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                // Only results the tester set count: auto-Blocked steps after
                // a stopping failure have nothing to capture (G2).
                matches!(s.status(), StepStatus::Pass | StepStatus::Fail | StepStatus::Blocked)
                    && !s.auto_blocked()
                    && run.images_of(s.step_id).next().is_none()
            })
            .map(|(i, s)| NoEvidenceView {
                number: i + 1,
                text: s.text.clone(),
                status: status_word(s.status()),
            })
            .collect(),
        finished: run.state == RunState::Finished,
        removed: run
            .removed()
            .into_iter()
            .map(|r| match r {
                Removed::Image { evidence, at } => {
                    let n = run
                        .steps
                        .iter()
                        .position(|s| s.step_id == evidence.step_id)
                        .map_or(0, |i| i + 1);
                    RemovedView {
                        kind: "image",
                        id: evidence.id,
                        label: format!("Step {n} image · {}", style.time_s(&evidence.captured_at)),
                        at: style.time(&at),
                    }
                }
                // F13-13: named, not numbered: the number at delete time goes
                // stale as soon as another step is deleted or restored.
                Removed::Step(d) => RemovedView {
                    kind: "step",
                    id: d.step.step_id,
                    label: removed_step_label(&d.text),
                    at: style.time(&d.at),
                },
            })
            .collect(),
        edited_since_export: run.report_version > 0 && run.changed_since_export,
        busy: false,
        last_mark: run.last_mark.as_ref().filter(|_| run.is_active()).and_then(|m| {
            let i = run.steps.iter().position(|s| s.step_id == m.step_id)?;
            Some(LastMarkView {
                step_id: m.step_id.to_string(),
                number: i + 1,
                status: status_word(m.status),
                seq: m.seq,
            })
        }),
        captured_unmarked: run.captured_unmarked().len(),
        overall_rule: overall_word(run.rule_overall()),
        overall_at_end: run.overall_at_end.map(overall_word),
        override_result: run.override_in_force().map(|o| overall_word(o.result)),
        override_reason: run.override_in_force().map(|o| o.reason.clone()).unwrap_or_default(),
        override_notice: match (&run.overall_override, run.override_in_force()) {
            (Some(o), None) => Some(format!(
                "The override to {} no longer applies: step {} is Fail.",
                o.result.as_str(),
                run.first_failed().unwrap_or(0)
            )),
            _ => None,
        },
        mark_unchanged: false,
        activity: run
            .activity
            .iter()
            .rev()
            .map(|a| ActivityView {
                at: style.time(&a.at),
                client: who(&a.client),
                action: a.action.clone(),
                step_id: a.step_id.map(|i| i.to_string()),
                code: a.code.clone(),
                count: a.count,
            })
            .collect(),
    }
}

/// A case in the import report.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaseView {
    pub case_id: String,
    pub title: String,
    pub steps: usize,
    /// The case's Jira key from the file, cleaned (F05-5, P2-3): Run setup
    /// fills the field on pick with no IPC. "" when there is none.
    pub jira_key: String,
}

/// A row that could not be imported.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BadRowView {
    pub row: usize,
    pub reason: String,
}

/// Something to know about a loaded file that dropped no row (EC-2.05 duplicate IDs).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportNoteView {
    pub row: usize,
    pub text: String,
}

/// The import report for Run setup (AC-M01.N1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportView {
    pub file_name: String,
    pub cases: Vec<CaseView>,
    pub bad_rows: Vec<BadRowView>,
    pub notes: Vec<ImportNoteView>,
    /// `.txt`/`.md` prose lines skipped on purpose (not bad rows).
    pub ignored_lines: usize,
}

/// `run_start` arguments. Paths never come from the UI; a case is picked by
/// its ID in the file the app opened. `caseId: null` is a Quick run.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct StartRequest {
    pub case_id: Option<String>,
    pub tester: String,
    pub env: EnvView,
    pub jira_key: Option<String>,
    /// Quick-run title (not in the contract; defaults to `untitled_<date>_<time>`).
    pub title: Option<String>,
}

/// After a capture.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaptureOutcome {
    pub run: RunView,
    /// `Saved Fig 2.1`
    pub toast: String,
    /// Low-disk warning, if any.
    pub warning: Option<String>,
    /// The step's previous image when the new one is identical (G3).
    pub duplicate_of: Option<Uuid>,
    /// Over 99% of the image is black (AC-M05.N1).
    pub mostly_black: bool,
    /// The new image, for the toast thumbnail and Undo (AC-M05.5).
    pub evidence_id: Uuid,
    /// `2.1`
    #[serde(skip)]
    pub fig: String,
}

/// `run_setup_defaults` answer (U1, F05-2 precedence).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetupDefaults {
    pub title: String,
    pub jira_key: String,
    pub tester: String,
    /// Base URL and browser (build and account are always ""), plus the
    /// app's own `screen` and `locale` (F05-13).
    pub env: EnvView,
    /// Where each prefilled value came from: key (`tester`, `baseUrl`,
    /// `browser`, `environment`) → `settings`, `lastRun`, `project`
    /// (trusted testmate.yml) or `config` (`--config`). Keys with no value
    /// are left out.
    pub sources: std::collections::BTreeMap<&'static str, &'static str>,
    /// For each field filled from a file (`project` or `config` source):
    /// the label Run setup shows beside it, "From testmate.yml" (F20).
    pub source_labels: std::collections::BTreeMap<&'static str, String>,
    /// The OS line the report will carry (F05-13).
    pub os: String,
    /// Echo of the request, so the UI drops an answer for an older pick (F05-6).
    pub case_id: Option<String>,
    pub request_id: Option<u64>,
}

/// Run defaults from a `run:` block (F05-14, F20): in a trusted project
/// `testmate.yml` or a `--config` file. Not a Settings key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ProjectRun {
    pub base_url: Option<String>,
    pub browser: Option<String>,
    pub environment: Option<String>,
    /// The file's name (`testmate.yml`, `team.yml`), for the Run setup
    /// label "From testmate.yml" (F20).
    pub file: Option<String>,
}

/// `run_finish {capturedUnmarked}` (F04-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CapturedUnmarked {
    /// Leave them Not run (the default).
    #[default]
    Leave,
    /// Mark each Pass before finishing.
    Pass,
}

/// A Review decision on an AI app's result (FD-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    Confirm,
    Reject,
    Unreject,
}

/// An agent actor tried a human-only action (never reachable from MCP).
pub(crate) const HUMAN_ONLY: &str = "Only the tester can do this in Testmate.";

/// What a mark from the bar carries besides the result (F09-2).
#[derive(Debug, Clone, Default)]
pub(crate) struct MarkOptions {
    /// The status the UI showed for the step when the tester clicked. A
    /// different status now means the view was stale: nothing is marked.
    pub expect_status: Option<StepStatus>,
    /// Move to the next Not run step after a mark that was recorded.
    pub advance: bool,
}

/// The F05-6/F05-13 extras of `run_setup_defaults`.
#[derive(Debug, Clone, Default)]
pub(crate) struct DefaultsRequest {
    pub case_id: Option<String>,
    /// `Some(true)` for the Quick-run setup; `None` = the loaded file, if any.
    pub quick: Option<bool>,
    pub request_id: Option<u64>,
    /// The window's monitor, from the command (`1512×982 @2x`).
    pub screen: Option<String>,
}

/// A Quick-run step name the app wrote before 0.9 ("Step 3"): treated as
/// unnamed (F04-1, F04-7).
pub(crate) fn is_default_step_name(text: &str) -> bool {
    let t = text.trim();
    t.is_empty()
        || t.strip_prefix("Step ")
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// `1512×982 @2x` from a monitor's physical size and scale (F05-13).
pub(crate) fn screen_text(width: u32, height: u32, scale: f64) -> String {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (f64::from(width) / scale).round();
    let h = (f64::from(height) / scale).round();
    let x = format!("{scale:.2}");
    let x = x.trim_end_matches('0').trim_end_matches('.');
    format!("{w}×{h} @{x}x")
}

/// The OS locale as BCP 47 (`en_IN.UTF-8` → `en-IN`) from the usual
/// environment variables; "" when none is set (F05-13). The UI sends
/// `navigator.language`, which is preferred.
pub(crate) fn env_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|v| v.split(['.', '@']).next().unwrap_or("").replace('_', "-"))
        .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
        .unwrap_or_default()
}

/// Files written by an export.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportView {
    pub folder: String,
    /// File name of the PDF report.
    pub report_name: String,
    pub overall: &'static str,
    pub version: u32,
    pub files: usize,
    /// Low-disk warning (addition to the contract).
    pub warning: Option<String>,
    /// E3: older reports that still show a removed image; the UI asks, then
    /// calls `export_trash_answer`. The manifest is written after that.
    pub trash_prompt: Option<TrashPrompt>,
    pub export_id: Option<Uuid>,
    /// Fields the PDF shows with "?" (K1).
    pub glyph_notice: Vec<export::pdf::GlyphNotice>,
    /// One plain line when the PDF can't show some characters (P2-5), else null.
    pub glyph_warning: Option<String>,
    /// The Done screen's file labels (U5).
    pub labels: ExportLabels,
    /// File names of this version's Word and PDF reports ("" when that
    /// format is off), for Done's Open Word / Open PDF (F14-7).
    #[serde(rename = "docxName")]
    pub docx: String,
    #[serde(rename = "pdfName")]
    pub pdf: String,
    #[serde(skip)]
    pub run: RunView,
}

/// Count of Not run steps for the confirm prompt.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotRunCount {
    pub not_run: usize,
}

/// Export answer: a confirm prompt for Not run steps, or the files.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ExportResult {
    /// AC-M08.N1: the tester must confirm.
    #[serde(rename_all = "camelCase")]
    NeedsConfirm { needs_confirm: NotRunCount },
    /// Files were written.
    Done(Box<ExportView>),
}

/// `export_run`'s answer to the tester's window (ipc-contract Section L):
/// the export, or how many AI app results are not confirmed (FD-24).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum UiExport {
    #[serde(rename_all = "camelCase")]
    NeedsAgentConfirm {
        needs_agent_confirm: usize,
    },
    Result(ExportResult),
}

/// What the open retest repeats (`retest_info`, F16-3, P2-1).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RetestInfo {
    pub run_id: Uuid,
    /// False when the earlier run is no longer on this computer.
    pub found: bool,
    /// `18 Dec 2026, 14:05 IST`
    pub started_at: String,
    pub overall: Option<&'static str>,
    pub quick: bool,
    /// The earlier run's steps with their images ("Earlier run" references,
    /// never copied into the new run's evidence).
    pub steps: Vec<EarlierStep>,
}

/// One step of the earlier run (F16 P2-1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EarlierStep {
    pub number: usize,
    pub text: String,
    pub status: &'static str,
    pub images: Vec<ImageView>,
}

/// One row of Recent runs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecentRun {
    pub run_id: Uuid,
    pub case_id: String,
    pub title: String,
    /// `18 Dec 2026 14:05 +05:30`
    pub started_at: String,
    pub state: &'static str,
    pub overall: Option<&'static str>,
    /// For the delete confirmation: "N steps, M screenshots, K reports".
    pub steps: usize,
    pub screenshots: usize,
    /// Report versions exported (each is a Word and a PDF file).
    pub reports: u32,
    /// The report folder that moves to the Trash with the run (F02-2): the
    /// run's last export folder, only when it exists and its manifest names
    /// the run. `None` when there is nothing to move.
    pub export_folder: Option<String>,
    /// Word and PDF files in `export_folder` now (F02-2: the real count;
    /// older versions may have gone to the Trash at E3).
    pub report_files: u32,
    /// Jira state for the "Not uploaded" chip (spec J2).
    pub jira: RecentJira,
    /// Uploading or exporting now (E14): Home disables its actions.
    pub busy: bool,
    /// The earlier run this one retests (F16-3), else null.
    pub retest_of: Option<Uuid>,
    /// The current step index (F12-7: "Step 3 of 5" on an active row).
    pub cursor: usize,
    /// When the last change was saved (F12-7): `8:47 AM IST` today, else
    /// with the date. Empty for a damaged run.
    pub last_saved_at: String,
    #[serde(skip)]
    pub started_ms: i64,
    /// When the run started, with its offset (MCP `runs_list` sends RFC 3339).
    #[serde(skip)]
    pub started: Stamp,
    /// The run's `rev` (MCP `runs_list`); 0 for a damaged run.
    #[serde(skip)]
    pub rev: u64,
}

/// A run's Jira state on Home.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecentJira {
    pub issue_key: String,
    /// `uploaded`, `queued` (set from the queue by the caller) or `none`.
    pub state: &'static str,
}

impl RecentJira {
    /// From the run's log: the last upload, else the case's issue key.
    pub(crate) fn of(run: &Run) -> Self {
        match run.jira_uploads.last() {
            Some(u) => RecentJira {
                issue_key: u.issue_key.clone(),
                state: "uploaded",
            },
            None => RecentJira {
                issue_key: run.header.case.jira_key.clone().unwrap_or_default(),
                state: "none",
            },
        }
    }
}

// ---------------------------------------------------------------- engine

struct Loaded {
    run: Run,
    writer: EventWriter<FsStorage>,
}

impl Loaded {
    fn dir(&self) -> &Path {
        self.writer.storage().root()
    }
}

type FreeSpace = Box<dyn Fn(&Path) -> Option<u64> + Send>;

/// Free bytes on the volume of `path` (its nearest existing ancestor).
/// Why "Agent cases.md" takes no more cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentCasesRoom {
    /// 500 cases or 1 MB.
    Full,
    /// Not enough free disk space for the rewrite.
    Disk,
}

pub(crate) fn free_space_of(path: &Path) -> Option<u64> {
    let mut p = Some(path);
    while let Some(cur) = p {
        if cur.exists() {
            return fs4::available_space(cur).ok();
        }
        p = cur.parent();
    }
    None
}

/// In-flight guards (E14, K-R1 item 18): one per run ID (uploads and
/// exports) and one per bug uuid (`bug:<uuid>`). Shared by clones, so a
/// guard can be held after the engine lock is released.
#[derive(Debug, Clone, Default)]
pub(crate) struct Busy(std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>);

impl Busy {
    fn set(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<String>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Take the guard for `key`, or `None` while someone else holds it.
    pub(crate) fn try_take(&self, key: &str) -> Option<BusyGuard> {
        self.set().insert(key.to_string()).then(|| BusyGuard {
            busy: self.clone(),
            key: key.to_string(),
        })
    }

    pub(crate) fn is_busy(&self, key: &str) -> bool {
        self.set().contains(key)
    }
}

/// Held from prepare to the end of an upload; released on drop, also on an
/// error or a panic.
#[derive(Debug)]
pub(crate) struct BusyGuard {
    busy: Busy,
    key: String,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.busy.set().remove(&self.key);
    }
}

/// The busy key of a bug draft.
pub(crate) fn bug_busy_key(bug_uuid: Uuid) -> String {
    format!("bug:{bug_uuid}")
}

/// A bug to link to a step (K4): logged by Testmate (`created`) or existing.
#[derive(Debug, Clone, Default)]
pub(crate) struct BugLink {
    pub key: String,
    pub summary: String,
    /// Jira status name now.
    pub status: String,
    pub created: bool,
    pub bug_uuid: Option<Uuid>,
}

/// Moves a folder to the OS Trash. Shared, so a delete can run it after the
/// engine lock is released (F02-13).
type Trasher = Arc<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// The real OS Trash. On macOS it uses `NSFileManager` (`trashItemAtURL`),
/// not the crate's default Finder/AppleScript route, so there is no "wants to
/// control Finder" prompt (F02-P2-2). Windows keeps the Recycle Bin
/// (`RecycleItem`).
pub(crate) fn os_trash(p: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut ctx = trash::TrashContext::default();
        ctx.set_delete_method(DeleteMethod::NsFileManager);
        ctx.delete(p).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        trash::delete(p).map_err(|e| e.to_string())
    }
}

/// The run's report folder, if it exists and its manifest names the run.
/// Only such a folder is ever moved with the run.
fn export_folder_of(run: &Run, run_id: &str) -> Option<PathBuf> {
    run.last_export.as_ref().map(|e| PathBuf::from(&e.folder)).filter(|f| {
        std::fs::read_to_string(f.join(testmate_core::manifest::MANIFEST_FILE)).is_ok_and(|m| m.contains(run_id))
    })
}

/// Word and PDF files directly in `folder`.
fn report_file_count(folder: &Path) -> u32 {
    std::fs::read_dir(folder).map_or(0, |rd| {
        rd.flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter(|e| {
                Path::new(&e.file_name())
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("docx") || x.eq_ignore_ascii_case("pdf"))
            })
            .count() as u32
    })
}

/// A checked delete (F02): the run's busy guard is held, so no upload or
/// export of it can start, and [`DeletePlan::run`] needs no engine lock.
pub(crate) struct DeletePlan {
    /// The run ID in canonical form (as the queue and busy keys use it).
    pub(crate) run_id: String,
    live: PathBuf,
    export: Option<PathBuf>,
    trasher: Trasher,
    _guard: BusyGuard,
}

impl DeletePlan {
    /// The run's own folder first: if that fails nothing has changed and the
    /// run stays listed. Then its report folder: if that fails the run is
    /// gone but the reports are still whole, and the error names where
    /// (F02-3).
    pub(crate) fn run(self) -> Result<(), DeleteError> {
        (self.trasher)(&self.live).map_err(|reason| DeleteError::Trash {
            folder: self.live.clone(),
            reason,
        })?;
        if let Some(export) = &self.export {
            (self.trasher)(export).map_err(|reason| DeleteError::Partial {
                folder: export.clone(),
                reason,
            })?;
        }
        Ok(())
    }
}

/// A committed event, for the UI's live update (`run-changed`, L-E3 E3):
/// the run, its `rev` after the event, and who made it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunChanged {
    pub(crate) run_id: String,
    pub(crate) rev: u64,
    pub(crate) actor: Actor,
}

/// The Tauri event the UI listens to for live run updates (ipc-contract
/// "Section L").
pub(crate) const RUN_CHANGED_EVENT: &str = "run-changed";

impl RunChanged {
    /// `{runId, rev, actor: "human" | {client: ClientName}}`. The name goes
    /// through `sanitize::client_display`; the raw name never reaches the
    /// UI (S-1..S-5). P2 passes the other app names for the S-5 hash.
    pub(crate) fn payload(&self, others: &[&str]) -> serde_json::Value {
        let actor = match &self.actor {
            Actor::Human => serde_json::json!("human"),
            other => serde_json::json!({
                "client": other.display(others).unwrap_or_else(|| testmate_core::sanitize::client_display("", others)),
            }),
        };
        serde_json::json!({ "runId": self.run_id, "rev": self.rev, "actor": actor })
    }
}

/// Called after each committed event (`Engine::with_notify`). It must not
/// touch `AppState`: it runs with the engine lock held (L-E1 should-fix 10).
pub(crate) type Notify = Box<dyn Fn(&RunChanged) + Send>;

pub(crate) struct Engine {
    runs_dir: PathBuf,
    results_dir: PathBuf,
    clock: Box<dyn Clock + Send>,
    os: String,
    free_space: FreeSpace,
    imported: Option<(String, ImportReport)>,
    active: Option<Loaded>,
    time_style: Box<dyn Fn() -> TimeStyle + Send>,
    trasher: Trasher,
    settings: Settings,
    /// A run shown in the Jira privacy check that is not the open one.
    peek: Option<String>,
    /// In-flight uploads and exports (E14).
    busy: Busy,
    /// Bug drafts that sit in the Jira queue (set by the Jira side).
    queued_bugs: std::collections::HashSet<Uuid>,
    /// An export waiting for the trash answer (E3).
    pending_export: Option<PendingExport>,
    /// `run:` defaults of a trusted testmate.yml (F05-14).
    project_run: Option<ProjectRun>,
    /// `run:` defaults of the `--config` file (F20).
    cli_run: Option<ProjectRun>,
    /// Restore notices by run ID (F12-3, P2-3): every view of that run
    /// carries its notice until the tester dismisses it.
    notices: std::collections::HashMap<String, String>,
    /// Who the next events are by: human, except inside [`Engine::acting`].
    actor: Actor,
    /// The `run-changed` sender (set in `main.rs`).
    notify: Option<Notify>,
    /// Test case files opened this session, by app-issued ID (MCP
    /// `cases_list`, `run_start`; file names only, never paths).
    opened: crate::mcp::read_tools::OpenedFiles,
}

impl Engine {
    /// Live runs go in `runs_dir`; exports in `results_dir`.
    pub(crate) fn new(runs_dir: PathBuf, results_dir: PathBuf, clock: Box<dyn Clock + Send>, os: String) -> Self {
        Engine {
            runs_dir,
            results_dir,
            clock,
            os,
            free_space: Box::new(free_space_of),
            imported: None,
            active: None,
            time_style: Box::new(TimeStyle::default),
            trasher: Arc::new(os_trash),
            settings: Settings::default(),
            peek: None,
            busy: Busy::default(),
            queued_bugs: std::collections::HashSet::new(),
            pending_export: None,
            project_run: None,
            cli_run: None,
            notices: std::collections::HashMap::new(),
            actor: Actor::Human,
            notify: None,
            opened: Default::default(),
        }
    }

    /// Send `run-changed` after each committed event.
    pub(crate) fn with_notify(mut self, f: Notify) -> Self {
        self.notify = Some(f);
        self
    }

    /// Run `f` with every event it commits made by `actor` (an AI app
    /// through MCP). The actor is human again afterwards, also when `f`
    /// fails or panics (the engine lock recovers from poisoning, so a
    /// panic must not leave the next human event marked as an agent's).
    /// UI commands never call this, so they stay unchanged.
    // Called by `mcp::dispatch` from P2 on; tests use it now.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn acting<T>(&mut self, actor: Actor, f: impl FnOnce(&mut Engine) -> AppResult<T>) -> AppResult<T> {
        self.actor = actor;
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        self.actor = Actor::Human;
        match out {
            Ok(r) => r,
            Err(p) => std::panic::resume_unwind(p),
        }
    }

    /// Who the next event is by (tests).
    #[cfg(test)]
    pub(crate) fn actor(&self) -> &Actor {
        &self.actor
    }

    fn notify(&self, run: &Run) {
        if let Some(f) = &self.notify {
            f(&RunChanged {
                run_id: run.header.id.to_string(),
                rev: run.rev,
                actor: self.actor.clone(),
            });
        }
    }

    /// The `run:` defaults of the trusted project file and of `--config`
    /// (F05-14, F20). An untrusted project file gives `None`.
    pub(crate) fn set_run_defaults(&mut self, project: Option<ProjectRun>, cli: Option<ProjectRun>) {
        self.project_run = project;
        self.cli_run = cli;
    }

    // ---- views, busy guard and the bug API (spec K4, E14) ----

    /// The view of a run with the engine's state: busy and queued bugs.
    pub(crate) fn view_of(&self, run: &Run) -> RunView {
        let style = (self.time_style)();
        let mut v = view(run, &style);
        v.busy = self.busy.is_busy(&run.header.id.to_string());
        v.notice = self.notices.get(&run.header.id.to_string()).cloned();
        for d in run
            .bug_drafts
            .iter()
            .filter(|d| !d.resolved && self.queued_bugs.contains(&d.bug_uuid))
        {
            if let Some(sv) = v.steps.iter_mut().find(|s| s.id == d.step_id.to_string()) {
                sv.bugs.push(BugView {
                    key: String::new(),
                    summary: d
                        .fields
                        .get("summary")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    status: String::new(),
                    created: false,
                    at: style.time(&d.at),
                    queued: true,
                    bug_uuid: Some(d.bug_uuid),
                });
            }
        }
        v
    }

    fn open_view(&self) -> AppResult<RunView> {
        Ok(self.view_of(self.run()?))
    }

    /// The shared busy registry (clone it to hold a guard without the engine lock).
    pub(crate) fn busy(&self) -> Busy {
        self.busy.clone()
    }

    /// E14: take the in-flight guard of a run. A second upload or export of
    /// the same run is refused with [`BUSY`] while it is held.
    pub(crate) fn busy_guard(&self, run_id: &str) -> AppResult<BusyGuard> {
        self.busy.try_take(run_id).ok_or(AppError::Busy)
    }

    /// E14: the guard of one bug draft (Bug queue items).
    pub(crate) fn bug_busy_guard(&self, bug_uuid: Uuid) -> AppResult<BusyGuard> {
        self.busy.try_take(&bug_busy_key(bug_uuid)).ok_or(AppError::Busy)
    }

    /// Refuse an edit of the open run while it is uploading (K-R2 item 18).
    fn ensure_not_busy(&self) -> AppResult<()> {
        match &self.active {
            Some(l) if self.busy.is_busy(&l.run.header.id.to_string()) => Err(AppError::Busy),
            _ => Ok(()),
        }
    }

    /// The Jira side tells which bug drafts are in its queue, so the bar,
    /// Review and the report show "Bug queued (not created)".
    pub(crate) fn set_queued_bugs(&mut self, uuids: impl IntoIterator<Item = Uuid>) {
        self.queued_bugs = uuids.into_iter().collect();
    }

    /// Log a `BugDraft` in a run (open or not) before a Jira create
    /// (K-R1 item 1). Log it again with `post_sent: true` right before the POST.
    pub(crate) fn bug_draft(
        &mut self,
        run_id: &str,
        step_id: Uuid,
        bug_uuid: Uuid,
        fields: serde_json::Value,
        post_sent: bool,
    ) -> AppResult<()> {
        self.with_run(run_id, |e| {
            let kind = e.run()?.bug_draft(step_id, bug_uuid, fields, post_sent)?;
            e.commit(kind)
        })
    }

    /// Record a logged or linked bug on a step. Refused: an invalid key
    /// (U8) or the same bug twice on the step (b.dup).
    pub(crate) fn bug_linked(&mut self, run_id: &str, step_id: Uuid, bug: &BugLink) -> AppResult<RunView> {
        self.with_run(run_id, |e| {
            let kind = e
                .run()?
                .link_bug(step_id, &bug.key, &bug.summary, &bug.status, bug.created, bug.bug_uuid)?;
            e.commit(kind)?;
            e.open_view()
        })
    }

    /// "Remove from this step": local only; the Jira link stays (b.unlink).
    pub(crate) fn bug_unlink(&mut self, run_id: &str, step_id: Uuid, key: &str) -> AppResult<RunView> {
        self.with_run(run_id, |e| {
            let kind = e.run()?.unlink_bug(step_id, key)?;
            e.commit(kind)?;
            e.open_view()
        })
    }

    /// The computer's time style now.
    pub(crate) fn style(&self) -> TimeStyle {
        (self.time_style)()
    }

    /// The app clock now.
    pub(crate) fn now(&self) -> Stamp {
        self.clock.now()
    }

    /// The open run's ID while it is active (the extension records it).
    pub(crate) fn recording_run(&self) -> Option<String> {
        self.active
            .as_ref()
            .filter(|l| l.run.is_active())
            .map(|l| l.run.header.id.to_string())
    }

    /// The recording run for MCP `testmate_status`: its ID, title and the
    /// tester's current step ID (FD-12: the status names the tester's step).
    pub(crate) fn recording_summary(&self) -> Option<(String, String, Option<String>)> {
        let l = self.active.as_ref().filter(|l| l.run.is_active())?;
        let step = l.run.steps.get(l.run.cursor).map(|s| s.step_id.to_string());
        Some((l.run.header.id.to_string(), l.run.header.case.title.clone(), step))
    }

    /// The settings in use (Settings screen).
    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Use new settings (already validated and saved by the caller).
    pub(crate) fn set_settings(&mut self, s: Settings) {
        self.settings = s;
    }

    /// Where reports go: the Settings folder, else the default results folder.
    pub(crate) fn output_root(&self) -> PathBuf {
        let root = self.settings.output_dir.trim();
        if root.is_empty() {
            self.results_dir.clone()
        } else {
            PathBuf::from(root)
        }
    }

    /// The path the next report of the open run would get, or of a sample
    /// run when none is open: built by the same code as the export, so the
    /// Settings preview equals the real path (AC-M13.R2).
    pub(crate) fn preview_path(&self) -> AppResult<String> {
        let ext = if self.settings.format_pdf { "pdf" } else { "docx" };
        if let Some(l) = &self.active {
            if let Some(info) = &l.run.last_export {
                let p = PathBuf::from(&info.folder).join(naming::versioned(&info.stem, l.run.report_version + 1, ext));
                return Ok(p.display().to_string());
            }
        }
        let run = match &self.active {
            Some(l) => l.run.clone(),
            None => self.sample_run()?,
        };
        let (rel, stem) = self.run_names(&run, run.overall())?;
        let folder = export::free_run_folder(&self.output_root(), &rel);
        Ok(folder.join(naming::versioned(&stem, 1, ext)).display().to_string())
    }

    /// Run folder (relative) and file stem from Settings. With the flat
    /// layout the folder takes the file stem.
    fn run_names(&self, run: &Run, overall: OverallResult) -> AppResult<(String, String)> {
        let s = &self.settings;
        let folder = s.folder_layout.pattern().unwrap_or(&s.file_name_pattern);
        Ok(report::names(run, overall, folder, &s.file_name_pattern).map_err(ExportError::from)?)
    }

    fn sample_run(&self) -> AppResult<Run> {
        let header = RunHeader {
            id: Uuid::nil(),
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            retest_of: None,
            quick: false,
            case: TestCase {
                case_id: "TC-014".into(),
                title: "Place an order as a guest".into(),
                ..Default::default()
            },
            tester: if self.settings.tester.trim().is_empty() {
                "Tester".into()
            } else {
                self.settings.tester.trim().to_string()
            },
            environment: Environment::default(),
            source_file: None,
        };
        let first = testmate_core::eventlog::Event {
            seq: 0,
            at: self.clock.now(),
            actor: Actor::Human,
            kind: Run::start(header),
        };
        Ok(Run::replay(std::slice::from_ref(&first))?)
    }

    /// Report-image options from Settings: the stamp text uses the capture
    /// time in the chosen clock (F1 or fixed 12/24-hour).
    fn stamp_text(&self, at: &Stamp) -> Option<(String, crate::settings::StampPosition)> {
        let st = &self.settings;
        if !st.stamp {
            return None;
        }
        let mut style = (self.time_style)();
        match st.stamp_clock {
            StampClock::System => {}
            StampClock::H24 => style.hour12 = false,
            StampClock::H12 => style.hour12 = true,
        }
        Some((style.date_time_s(at), st.stamp_position))
    }

    /// Read the computer's time format each time a view is built (F1).
    pub(crate) fn with_time_style(mut self, f: impl Fn() -> TimeStyle + Send + 'static) -> Self {
        self.time_style = Box::new(f);
        self
    }

    /// Replace "move to Trash" (tests and the selftest use a temp folder
    /// and plain removal).
    pub(crate) fn with_trasher(mut self, f: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static) -> Self {
        self.trasher = Arc::new(f);
        self
    }

    /// Delete a run from Recent runs (F3) in one go: [`Self::prepare_delete`]
    /// then [`DeletePlan::run`]. `run_delete` splits the two so the Trash
    /// moves run without the engine lock. Returns the new list. Tests only.
    #[cfg(test)]
    pub(crate) fn delete_run(&mut self, run_id: &str) -> AppResult<Vec<RecentRun>> {
        self.prepare_delete(run_id)?.run().map_err(AppError::Delete)?;
        Ok(self.list_runs())
    }

    /// Check a delete and take the run's busy guard (F02-1). Refused for the
    /// open run, and while an upload, an export or a bug create of the run is
    /// in flight. The Jira queue check (P2-7) is the caller's: the engine
    /// doesn't see the queue.
    pub(crate) fn prepare_delete(&mut self, run_id: &str) -> AppResult<DeletePlan> {
        if self
            .active
            .as_ref()
            .is_some_and(|l| l.run.header.id.to_string() == run_id)
        {
            return Err(AppError::Delete(DeleteError::Open));
        }
        let dir = self.run_dir(run_id)?;
        if !dir.is_dir() {
            return Err(AppError::UnknownRun);
        }
        let run = crate::storage::read_run_log(&dir)
            .ok()
            .flatten()
            .and_then(|t| Run::replay(&read_log(&t).events).ok());
        // Canonical form, as the busy keys and the queue use it.
        let key = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let guard = self.busy.try_take(&key).ok_or(AppError::Delete(DeleteError::Busy))?;
        let bug_busy = run.as_ref().is_some_and(|r| {
            r.bug_drafts
                .iter()
                .any(|d| self.busy.is_busy(&bug_busy_key(d.bug_uuid)))
        });
        if bug_busy {
            return Err(AppError::Delete(DeleteError::Busy));
        }
        Ok(DeletePlan {
            export: run.as_ref().and_then(|r| export_folder_of(r, &key)),
            run_id: key,
            live: dir,
            trasher: self.trasher.clone(),
            _guard: guard,
        })
    }

    /// Replace the free-space probe (tests mock it).
    #[cfg(test)]
    pub(crate) fn with_free_space(mut self, f: impl Fn(&Path) -> Option<u64> + Send + 'static) -> Self {
        self.free_space = Box::new(f);
        self
    }

    /// The results folder.
    pub(crate) fn results_dir(&self) -> &Path {
        &self.results_dir
    }

    /// A default quick-run title, `Quick run 14:05` in the tester's clock
    /// style (AC-M02.1, spec G5: file names add the date and time).
    pub(crate) fn quick_title(&self) -> String {
        let now = self.clock.now();
        format!("Quick run {}", (self.time_style)().clock(&now, false))
    }

    fn loaded(&self) -> AppResult<&Loaded> {
        self.active.as_ref().ok_or(AppError::NoRun)
    }

    fn run(&self) -> AppResult<&Run> {
        Ok(&self.loaded()?.run)
    }

    /// The open run, if any.
    pub(crate) fn current(&self) -> Option<RunView> {
        self.active.as_ref().map(|l| self.view_of(&l.run))
    }

    /// Log an event, then apply it (check → append → apply).
    fn commit(&mut self, kind: EventKind) -> AppResult<()> {
        let at = self.clock.now();
        let l = self.active.as_mut().ok_or(AppError::NoRun)?;
        let ev = l.writer.append(at, &self.actor, kind).map_err(log_error)?;
        l.run.apply(&ev);
        if let Some(l) = &self.active {
            self.notify(&l.run);
        }
        Ok(())
    }

    fn check_space(&self, path: &Path) -> AppResult<Option<String>> {
        match (self.free_space)(path).map(space_verdict) {
            Some(Space::Full { .. }) => Err(AppError::DiskFull),
            Some(s) => Ok(s.warning()),
            None => Ok(None),
        }
    }

    // ---- import and start ----

    /// Read and parse a test case file the app opened (M1). Needs no engine,
    /// so callers run it before taking the app state lock (F03-9).
    #[cfg(test)]
    pub(crate) fn parse_file(path: &Path) -> AppResult<(String, ImportReport)> {
        Self::parse_file_mapped(path, None)
    }

    /// [`Engine::parse_file`] with the column-mapping dialog's choice (EC-2.04).
    pub(crate) fn parse_file_mapped(
        path: &Path,
        mapping: Option<&import::ColumnMapping>,
    ) -> AppResult<(String, ImportReport)> {
        let bytes = std::fs::read(path).map_err(|e| ImportError::Read(format!("{}: {e}", path.display())))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let report = import::import_bytes_mapped(&name, &bytes, mapping)?;
        Ok((name, report))
    }

    /// Import from bytes (tests, samples).
    pub(crate) fn import_bytes(&mut self, name: &str, bytes: &[u8]) -> AppResult<ImportView> {
        let report = import::import_bytes(name, bytes)?;
        Ok(self.set_import(name.to_string(), report))
    }

    /// Keep a parsed file as the one Run setup starts from; return its view.
    pub(crate) fn set_import(&mut self, name: String, mut report: ImportReport) -> ImportView {
        clean_jira_keys(&mut report);
        let v = ImportView {
            file_name: name.clone(),
            cases: report
                .cases
                .iter()
                .map(|c| CaseView {
                    case_id: c.case_id.clone(),
                    title: c.title.clone(),
                    steps: c.steps.len(),
                    jira_key: c.jira_key.clone().unwrap_or_default(),
                })
                .collect(),
            bad_rows: report
                .bad_rows
                .iter()
                .map(|b| BadRowView {
                    row: b.row,
                    reason: b.reason.clone(),
                })
                .collect(),
            notes: report
                .notes
                .iter()
                .map(|n| ImportNoteView {
                    row: n.row,
                    text: n.text.clone(),
                })
                .collect(),
            ignored_lines: report.ignored_lines,
        };
        self.opened.register(&name, &report);
        self.imported = Some((name, report));
        v
    }

    /// The test case files opened this session (MCP `cases_list`).
    pub(crate) fn opened_files(&self) -> &crate::mcp::read_tools::OpenedFiles {
        &self.opened
    }

    /// Start a run from Run setup.
    pub(crate) fn start(&mut self, req: StartRequest) -> AppResult<RunView> {
        self.start_inner(req, false)
    }

    /// [`Self::start`]; `agent` lets the tester be empty (an AI app's run
    /// before any tester name is known: the report says "Not recorded").
    fn start_inner(&mut self, req: StartRequest, agent: bool) -> AppResult<RunView> {
        use testmate_core::limits::{check, clean as limit, Field};
        let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        for v in [
            &req.env.base_url,
            &req.env.build,
            &req.env.browser,
            &req.env.test_account,
            &req.env.screen,
            &req.env.locale,
            &req.env.environment,
        ] {
            check(Field::Env, v).map_err(|e| AppError::Other(e.to_string()))?;
        }
        if let Some(t) = &req.title {
            check(Field::Title, t).map_err(|e| AppError::Other(e.to_string()))?;
        }
        // U8: trim, capitals, then the core rule. The field is the truth
        // (F05 P2-1): a sent key replaces the file's, and "" means no key.
        let jira_sent = req.jira_key.is_some();
        let jira = match clean(req.jira_key) {
            Some(k) => Some(normalize_jira_key(&k).ok_or(AppError::BadJiraKey)?),
            None => None,
        };
        let quick = req.case_id.is_none();
        let (mut case, source) = if quick {
            let title = clean(req.title).unwrap_or_else(|| self.quick_title());
            (
                TestCase {
                    case_id: "QUICK".into(),
                    title,
                    ..Default::default()
                },
                None,
            )
        } else {
            let (name, rep) = self.imported.as_ref().ok_or(AppError::NoImport)?;
            let id = req.case_id.unwrap_or_default();
            let c = rep
                .cases
                .iter()
                .find(|c| c.case_id == id)
                .cloned()
                .ok_or(AppError::NoCase(id))?;
            (c, Some(name.clone()))
        };
        if jira_sent {
            case.jira_key = jira;
        }
        // E8/U11: every typed value is trimmed and checked; nothing is cut.
        let tester = limit(Field::Tester, &req.tester).map_err(|e| AppError::Other(e.to_string()))?;
        let tester = match tester {
            Some(t) => t,
            None if agent => String::new(),
            None => return Err(AppError::Other(TESTER_EMPTY.into())),
        };
        let header = RunHeader {
            id: Uuid::new_v4(),
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            retest_of: None,
            quick,
            case,
            tester,
            environment: Environment {
                os: Some(self.os.clone()).filter(|s| !s.is_empty()),
                base_url: clean(Some(req.env.base_url)),
                build: clean(Some(req.env.build)),
                browser: clean(Some(req.env.browser)),
                test_account: clean(Some(req.env.test_account)),
                // F05-13: filled in by the app.
                screen: clean(Some(req.env.screen)),
                locale: clean(Some(req.env.locale)).or_else(|| clean(Some(env_locale()))),
                name: clean(Some(req.env.environment)),
                ..Default::default()
            },
            source_file: source,
        };
        self.begin(header)
    }

    /// `run_setup_defaults` (U1) with the F05-2 / F20 precedence: the case's
    /// own title and Jira key; tester = Settings, else the newest run; base
    /// URL, browser and environment = the newest run of the same test file
    /// (Quick runs: of a Quick run), else a trusted testmate.yml `run:`
    /// block, else the `--config` `run:` block, else empty.
    /// Reads only the first line of each run's log (F05-5).
    #[cfg(test)]
    pub(crate) fn setup_defaults(&self, case_id: Option<&str>) -> AppResult<SetupDefaults> {
        self.setup_defaults_for(&DefaultsRequest {
            case_id: case_id.map(str::to_string),
            ..Default::default()
        })
    }

    /// `run_setup_defaults` with the request extras (F05-6, F05-13).
    pub(crate) fn setup_defaults_for(&self, req: &DefaultsRequest) -> AppResult<SetupDefaults> {
        let case = match req.case_id.as_deref() {
            Some(id) => {
                let (_, rep) = self.imported.as_ref().ok_or(AppError::NoImport)?;
                Some(
                    rep.cases
                        .iter()
                        .find(|c| c.case_id == id)
                        .cloned()
                        .ok_or_else(|| AppError::NoCase(id.to_string()))?,
                )
            }
            None => None,
        };
        let headers = self.run_headers();
        let mut sources = std::collections::BTreeMap::new();
        let settings_tester = self.settings.tester.trim().to_string();
        let tester = if !settings_tester.is_empty() {
            sources.insert("tester", "settings");
            settings_tester
        } else if let Some(h) = headers.first().filter(|h| !h.tester.trim().is_empty()) {
            sources.insert("tester", "lastRun");
            h.tester.clone()
        } else {
            String::new()
        };
        let quick = req.quick.unwrap_or(req.case_id.is_none() && self.imported.is_none());
        let file = if quick {
            None
        } else {
            self.imported.as_ref().map(|(n, _)| n.as_str())
        };
        let same = headers.iter().find(|h| {
            if quick {
                h.quick
            } else {
                !h.quick && h.source_file.as_deref() == file
            }
        });
        // F20-5: a Quick run uses no project file, so it never takes the
        // loaded (or another) project's `run:` defaults; `--config` still counts.
        let project = if quick {
            ProjectRun::default()
        } else {
            self.project_run.clone().unwrap_or_default()
        };
        let cli = self.cli_run.clone().unwrap_or_default();
        let label = |r: &ProjectRun, fallback: &str| format!("From {}", r.file.as_deref().unwrap_or(fallback));
        let (project_label, cli_label) = (label(&project, "testmate.yml"), label(&cli, "--config"));
        let mut pick =
            |key: &'static str, last: Option<&Option<String>>, proj: &Option<String>, conf: &Option<String>| {
                let nonempty = |v: &Option<String>| {
                    v.as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_string)
                };
                if let Some(v) = last.and_then(nonempty) {
                    sources.insert(key, "lastRun");
                    v
                } else if let Some(v) = nonempty(proj) {
                    sources.insert(key, "project");
                    v
                } else if let Some(v) = nonempty(conf) {
                    sources.insert(key, "config");
                    v
                } else {
                    String::new()
                }
            };
        let base_url = pick(
            "baseUrl",
            same.map(|h| &h.environment.base_url),
            &project.base_url,
            &cli.base_url,
        );
        let browser = pick(
            "browser",
            same.map(|h| &h.environment.browser),
            &project.browser,
            &cli.browser,
        );
        let environment = pick(
            "environment",
            same.map(|h| &h.environment.name),
            &project.environment,
            &cli.environment,
        );
        Ok(SetupDefaults {
            title: case.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
            jira_key: case.and_then(|c| c.jira_key).unwrap_or_default(),
            tester,
            env: EnvView {
                base_url,
                browser,
                // U1: account and build are cleared for each run.
                build: String::new(),
                test_account: String::new(),
                screen: req.screen.clone().unwrap_or_default(),
                locale: env_locale(),
                environment,
            },
            source_labels: sources
                .iter()
                .filter_map(|(k, s)| match *s {
                    "project" => Some((*k, project_label.clone())),
                    "config" => Some((*k, cli_label.clone())),
                    _ => None,
                })
                .collect(),
            sources,
            os: self.os.clone(),
            case_id: req.case_id.clone(),
            request_id: req.request_id,
        })
    }

    /// Every run's header, newest first, from the first line of its log
    /// only (no replay: F05-5).
    fn run_headers(&self) -> Vec<RunHeader> {
        use std::io::BufRead;
        let Ok(rd) = std::fs::read_dir(&self.runs_dir) else {
            return Vec::new();
        };
        let mut out: Vec<(i64, RunHeader)> = rd
            .flatten()
            .filter(|e| Uuid::parse_str(&e.file_name().to_string_lossy()).is_ok())
            .filter_map(|e| {
                let f = std::fs::File::open(e.path().join(LOG_FILE)).ok()?;
                let mut line = String::new();
                std::io::BufReader::new(f).read_line(&mut line).ok()?;
                let ev = testmate_core::eventlog::parse_event(line.trim_end()).ok()?;
                match ev.kind {
                    EventKind::RunStarted { header, .. } => Some((ev.at.utc_ms, *header)),
                    _ => None,
                }
            })
            .collect();
        out.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        out.into_iter().map(|(_, h)| h).collect()
    }

    fn begin(&mut self, header: RunHeader) -> AppResult<RunView> {
        std::fs::create_dir_all(&self.runs_dir).map_err(|e| StorageError::Io {
            path: self.runs_dir.clone(),
            source: e,
        })?;
        let dir = self.runs_dir.join(header.id.to_string());
        create_private_dir(&dir).map_err(|e| StorageError::Io {
            path: dir.clone(),
            source: e,
        })?;
        let mut storage = FsStorage::new(&dir);
        storage.create_dir_new("images")?;
        let mut writer = EventWriter::new(storage, 0);
        let first = writer
            .append(self.clock.now(), &self.actor, Run::start(header))
            .map_err(log_error)?;
        let run = Run::replay(std::slice::from_ref(&first))?;
        self.notify(&run);
        self.active = Some(Loaded { run, writer });
        Ok(self.view_of(&self.loaded()?.run))
    }

    // ---- resume, recent runs ----

    fn run_dir(&self, run_id: &str) -> AppResult<PathBuf> {
        let id = Uuid::parse_str(run_id).map_err(|_| AppError::UnknownRun)?;
        Ok(self.runs_dir.join(id.to_string()))
    }

    /// Open a run from disk (Resume or Review). A damaged line is dropped,
    /// the log is repaired so new lines append cleanly (an event glued to
    /// a torn line is kept, F12 P2-2), and the tester is told what was
    /// recovered (AC-M07.N1) until they dismiss it (F12-3, P2-3). A log
    /// that can't be read or doesn't start a run says so in tester words
    /// (F12-1).
    pub(crate) fn open(&mut self, run_id: &str) -> AppResult<RunView> {
        if let Some(l) = &self.active {
            if l.run.header.id.to_string() == run_id {
                return Ok(self.view_of(&l.run));
            }
        }
        let dir = self.run_dir(run_id)?;
        if !dir.is_dir() {
            return Err(AppError::UnknownRun);
        }
        let text = match crate::storage::read_run_log(&dir) {
            Ok(Some(t)) => t,
            Ok(None) => return Err(AppError::Damaged),
            Err(e) => {
                eprintln!("run {run_id} could not be read: {e}");
                return Err(AppError::Damaged);
            }
        };
        let rec = read_log(&text);
        let run = Run::replay(&rec.events).map_err(|_| AppError::Damaged)?;
        let mut storage = FsStorage::new(&dir);
        if testmate_core::eventlog::needs_repair(&text, &rec) {
            storage.write_atomic(LOG_FILE, testmate_core::eventlog::repaired(&text, &rec).as_bytes())?;
        }
        if let Some(n) = restore_notice(&rec, &run) {
            self.notices.insert(run.header.id.to_string(), n);
        }
        let writer = EventWriter::new(storage, run.last_seq + 1);
        self.active = Some(Loaded { run, writer });
        Ok(self.view_of(&self.loaded()?.run))
    }

    /// `run_notice_dismiss`: the tester read the restore notice (F12-3).
    pub(crate) fn dismiss_notice(&mut self, run_id: &str) {
        let key = Uuid::parse_str(run_id).map_or_else(|_| run_id.to_string(), |u| u.to_string());
        self.notices.remove(&key);
    }

    /// The live folder of a run, for Show folder on a damaged row (F12-1).
    pub(crate) fn run_folder(&self, run_id: &str) -> AppResult<PathBuf> {
        let dir = self.run_dir(run_id)?;
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(AppError::UnknownRun)
        }
    }

    /// Every run in the live-runs folder: active runs first, then newest
    /// first (F12-7). A run whose log can't be read or doesn't start a run
    /// is still listed, as `damaged` (F12-1): never hidden.
    pub(crate) fn list_runs(&self) -> Vec<RecentRun> {
        let Ok(rd) = std::fs::read_dir(&self.runs_dir) else {
            return Vec::new();
        };
        let style = (self.time_style)();
        let now = self.clock.now();
        let mut out: Vec<RecentRun> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let id = Uuid::parse_str(&name).ok()?;
                if !e.path().is_dir() {
                    return None;
                }
                let text = crate::storage::read_run_log(&e.path()).ok().flatten();
                let rec = text.as_deref().map(read_log);
                let Some((run, rec)) = rec.and_then(|rec| Run::replay(&rec.events).ok().map(|r| (r, rec))) else {
                    return Some(self.damaged_row(id, &e.path(), &style));
                };
                let state = if run.last_export.is_some() {
                    "exported"
                } else if run.is_active() {
                    "active"
                } else {
                    "ended"
                };
                let last = rec.events.last().map_or(run.started_at, |ev| ev.at);
                let last_saved_at = if testmate_core::timefmt::date(&last) == testmate_core::timefmt::date(&now) {
                    style.time(&last)
                } else {
                    style.date_time(&last)
                };
                Some(RecentRun {
                    run_id: run.header.id,
                    case_id: run.header.case.case_id.clone(),
                    title: run.header.case.title.clone(),
                    started_at: style.date_time(&run.started_at),
                    steps: run.steps.len(),
                    screenshots: run.image_count(),
                    reports: run.report_version,
                    report_files: 0,
                    export_folder: export_folder_of(&run, &run.header.id.to_string()).map(|f| f.display().to_string()),
                    jira: RecentJira::of(&run),
                    busy: self.busy.is_busy(&run.header.id.to_string()),
                    retest_of: run.header.retest_of,
                    state,
                    overall: (!run.is_active()).then(|| overall_word(run.overall())),
                    cursor: run.cursor,
                    last_saved_at,
                    started_ms: run.started_at.utc_ms,
                    started: run.started_at,
                    rev: run.rev,
                })
            })
            .collect();
        out.sort_by_key(|r| (r.state != "active", std::cmp::Reverse(r.started_ms)));
        for r in &mut out {
            r.report_files = r
                .export_folder
                .as_deref()
                .map_or(0, |f| report_file_count(Path::new(f)));
        }
        out
    }

    /// A Home row for a run that can't be restored (F12-1): the date the
    /// folder was made and its screenshots on disk, so the tester can find
    /// the files (Show folder) or delete it.
    fn damaged_row(&self, id: Uuid, dir: &Path, style: &TimeStyle) -> RecentRun {
        let made = std::fs::metadata(dir)
            .and_then(|m| m.created().or_else(|_| m.modified()))
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let at = Stamp {
            utc_ms: made,
            ..self.clock.now()
        };
        let screenshots = std::fs::read_dir(dir.join("images")).map_or(0, |rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                    !n.starts_with('.') && (n.ends_with(".png") || n.ends_with(".jpg"))
                })
                .count()
        });
        RecentRun {
            run_id: id,
            case_id: String::new(),
            title: String::new(),
            started_at: style.date_time(&at),
            state: "damaged",
            overall: None,
            steps: 0,
            screenshots,
            reports: 0,
            export_folder: None,
            report_files: 0,
            jira: RecentJira {
                issue_key: String::new(),
                state: "none",
            },
            busy: self.busy.is_busy(&id.to_string()),
            retest_of: None,
            cursor: 0,
            last_saved_at: String::new(),
            started_ms: made,
            started: at,
            rev: 0,
        }
    }

    /// A run by ID: the open one, else read from disk.
    pub(crate) fn load_run(&self, run_id: &str) -> AppResult<Run> {
        if let Some(l) = &self.active {
            if l.run.header.id.to_string() == run_id {
                return Ok(l.run.clone());
            }
        }
        let dir = self.run_dir(run_id)?;
        let text = crate::storage::read_run_log(&dir)
            .ok()
            .flatten()
            .ok_or(AppError::UnknownRun)?;
        Ok(Run::replay(&read_log(&text).events)?)
    }

    /// Run `f` with `run_id` as the open run, then put the open run back.
    /// Lets Jira export and log a run from Home without closing Review.
    pub(crate) fn with_run<T>(&mut self, run_id: &str, f: impl FnOnce(&mut Engine) -> AppResult<T>) -> AppResult<T> {
        if self
            .active
            .as_ref()
            .is_some_and(|l| l.run.header.id.to_string() == run_id)
        {
            return f(self);
        }
        let saved = self.active.take();
        let out = self.open(run_id).and_then(|_| f(self));
        self.active = saved;
        out
    }

    /// EC-4.21: write a failed capture to the open run's log, with the
    /// reason the tester was shown. Nothing when no active run is open.
    pub(crate) fn log_capture_failed(&mut self, reason: &str, region: bool) -> AppResult<()> {
        if !self.active.as_ref().is_some_and(|l| l.run.is_active()) {
            return Ok(());
        }
        self.commit(EventKind::CaptureFailed {
            reason: reason.to_string(),
            region,
        })
    }

    /// Log that a saved region box no longer fits the displays (AC-M05.4,
    /// EC-4.05). The auditor sees why the region was drawn again.
    pub(crate) fn log_display_changed(&mut self) -> AppResult<()> {
        self.commit(EventKind::DisplayChanged)
    }

    /// Log a Jira upload in a run's session.jsonl (spec J2 step 5).
    pub(crate) fn log_jira_upload(&mut self, run_id: &str, kind: EventKind) -> AppResult<()> {
        self.with_run(run_id, |e| e.commit(kind))
    }

    /// Let `evidence_thumb` also read images of this run (the privacy check
    /// from Home shows a run that is not open).
    pub(crate) fn set_peek(&mut self, run_id: Option<String>) {
        self.peek = run_id;
    }

    /// Drop the open run from memory (Home); its files stay. An unanswered
    /// trash prompt keeps the older reports.
    pub(crate) fn close(&mut self) {
        self.settle_pending();
        self.active = None;
    }

    /// Finish an export whose trash prompt was never answered: the older
    /// reports are kept and the manifest is written.
    fn settle_pending(&mut self) {
        if let Some(p) = self.pending_export.take() {
            let run_id = p.run_id.to_string();
            if let Err(e) = self.with_run(&run_id, move |e| e.finish_export(p.finish)) {
                eprintln!("export of {run_id} could not be finished: {e}");
            }
        }
    }

    /// At start: finish exports whose trash moves were interrupted (K-R2
    /// item 10): the moves are completed, then the manifest is written.
    /// Also an export that crashed after `exportDone` but before the
    /// manifest (F12 P2-4): its folder still has the in-progress marker.
    pub(crate) fn recover_exports(&mut self) {
        for r in self.list_runs() {
            let id = r.run_id.to_string();
            if self.pending_export.as_ref().is_some_and(|p| p.run_id == r.run_id) || self.busy.is_busy(&id) {
                continue;
            }
            let Ok(run) = self.load_run(&id) else { continue };
            let Some(info) = run.last_export.clone() else { continue };
            let folder = PathBuf::from(&info.folder);
            if !folder.join(export::TRASH_PENDING).exists() && !folder.join(export::IN_PROGRESS).exists() {
                continue;
            }
            if folder.join(export::IN_PROGRESS).exists() {
                let stems = self.result_stems(&run, std::slice::from_ref(&info.stem));
                export::remove_unrecorded_reports(&folder, &stems, run.report_version);
            }
            export::recover_folder(&folder, &*self.trasher);
            let finish = FinishExport {
                folder: folder.clone(),
                version: run.report_version,
                excluded: std::collections::HashSet::new(),
                docx_name: String::new(),
                pdf_name: String::new(),
                warning: None,
                glyphs: Vec::new(),
            };
            if let Err(e) = self.with_run(&id, move |e| e.finish_export(finish)) {
                eprintln!("export of {id} could not be finished: {e}");
            }
        }
    }

    /// One report file of the open run's last export (F14-7): `what` is
    /// "docx" or "pdf". Refused when that file was not written.
    pub(crate) fn output_file_of_current(&self, what: &str) -> AppResult<PathBuf> {
        let run = self.run()?;
        let info = run.last_export.as_ref().ok_or(AppError::NotExported)?;
        let (ext, name) = match what {
            "docx" => ("docx", "Word"),
            "pdf" => ("pdf", "PDF"),
            other => return Err(AppError::Other(format!("unknown output {other}"))),
        };
        let path = PathBuf::from(&info.folder).join(naming::versioned(&info.stem, run.report_version, ext));
        if !path.exists() {
            return Err(AppError::Other(format!(
                "This export has no {name} report. Turn on {name} in Settings → Output and reports, then export again."
            )));
        }
        Ok(path)
    }

    /// Every stem this run's reports can have: `known` plus the name for
    /// each overall result (F12 P2-4 cleanup after a crashed export).
    fn result_stems(&self, run: &Run, known: &[String]) -> Vec<String> {
        let mut out = known.to_vec();
        for r in [
            OverallResult::Passed,
            OverallResult::Failed,
            OverallResult::Blocked,
            OverallResult::Incomplete,
        ] {
            if let Ok((_, st)) = self.run_names(run, r) {
                if !out.contains(&st) {
                    out.push(st);
                }
            }
        }
        out
    }

    /// Output folder and latest PDF of the open run.
    pub(crate) fn output_of_current(&self) -> AppResult<(PathBuf, PathBuf)> {
        let id = self.run()?.header.id.to_string();
        self.output_of(&id)
    }

    /// Output folder and latest PDF of a run, for Open folder / Open report.
    pub(crate) fn output_of(&self, run_id: &str) -> AppResult<(PathBuf, PathBuf)> {
        let run = match &self.active {
            Some(l) if l.run.header.id.to_string() == run_id => l.run.clone(),
            _ => {
                let dir = self.run_dir(run_id)?;
                let text = crate::storage::read_run_log(&dir)
                    .ok()
                    .flatten()
                    .ok_or(AppError::UnknownRun)?;
                Run::replay(&read_log(&text).events)?
            }
        };
        let info = run.last_export.as_ref().ok_or(AppError::NotExported)?;
        let folder = PathBuf::from(&info.folder);
        let pdf = folder.join(naming::versioned(&info.stem, run.report_version, "pdf"));
        let docx = folder.join(naming::versioned(&info.stem, run.report_version, "docx"));
        // With PDF turned off in Settings, the Word file is the report.
        let report = if pdf.exists() || !docx.exists() { pdf } else { docx };
        Ok((folder, report))
    }

    // ---- the capture loop ----

    /// Capture full screen as Settings say (one image, or one per screen
    /// with "All screens") into the current step (AC-M05.1).
    pub(crate) fn capture<C: Capturer<Error = CaptureError>>(&mut self, cap: &mut C) -> AppResult<CaptureOutcome> {
        self.capture_as(cap, self.full_capture_mode())
    }

    /// The mode of a full-screen capture as Settings say.
    pub(crate) fn full_capture_mode(&self) -> CaptureMode {
        if self.settings.capture_screen == crate::settings::ScreenChoice::All {
            CaptureMode::AllScreens
        } else {
            CaptureMode::FullScreen
        }
    }

    /// Ok when Capture may run now (an active run with a step, or a Quick run).
    pub(crate) fn can_capture(&self) -> AppResult<()> {
        let l = self.loaded()?;
        if !l.run.is_active() {
            return Err(RunError::Ended.into());
        }
        if !l.run.header.quick && l.run.current_step().is_none() {
            return Err(RunError::NoSuchStep.into());
        }
        Ok(())
    }

    /// Capture with `mode`, recorded on each image. Every image the capturer
    /// returns becomes evidence of the current step, in display order.
    pub(crate) fn capture_as<C: Capturer<Error = CaptureError>>(
        &mut self,
        cap: &mut C,
        mode: CaptureMode,
    ) -> AppResult<CaptureOutcome> {
        self.can_capture()?;
        let (dir, quick) = {
            let l = self.loaded()?;
            (l.dir().to_path_buf(), l.run.header.quick)
        };
        let warning = self.check_space(&dir)?;
        let images = cap.capture(&CaptureRequest {
            mode,
            delay_ms: 0,
            region: None,
        })?;
        if images.is_empty() {
            return Err(CaptureError::NoMonitor.into());
        }
        if quick && self.run()?.needs_step_for_capture() {
            // F04-1 / P2-2: on the empty slot a capture adds an unnamed step
            // at the end; "Step N" is only a display fallback.
            let run = self.run()?;
            let after = run.steps.last().map(|s| s.step_id);
            let kind = run.add_step(after, String::new())?;
            self.commit(kind)?;
        }
        let step_id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        self.save_images(step_id, images, mode, warning)
    }

    /// An AI app's capture (`run_capture`, FD-12): the images go on the step
    /// the app named, never the tester's current one, and the cursor stays.
    /// The caller took the shot (same keep-out path as a human capture).
    pub(crate) fn capture_on_step(
        &mut self,
        step_id: &str,
        images: Vec<testmate_core::host::CapturedImage>,
        mode: CaptureMode,
    ) -> AppResult<CaptureOutcome> {
        let id = Self::step_uuid(step_id)?;
        let dir = self.loaded()?.dir().to_path_buf();
        self.run()?.next_image(id)?;
        let warning = self.check_space(&dir)?;
        if images.is_empty() {
            return Err(CaptureError::NoMonitor.into());
        }
        self.save_images(id, images, mode, warning)
    }

    /// Save captured images as evidence of `step_id`, in display order.
    fn save_images(
        &mut self,
        step_id: Uuid,
        images: Vec<testmate_core::host::CapturedImage>,
        mode: CaptureMode,
        warning: Option<String>,
    ) -> AppResult<CaptureOutcome> {
        let mut previous = self.run()?.images_of(step_id).last().map(|e| e.sha256.clone());
        let mut first: Option<(Uuid, Option<Uuid>)> = None;
        let mut figs = Vec::new();
        let mut mostly_black = false;
        for img in images {
            let (attempt, _) = self.run()?.next_image(step_id)?;
            // F14-16: `images/step-03_fig-3.2_<id>.png`, numbered as now.
            let id = Uuid::new_v4();
            let number = self
                .run()?
                .steps
                .iter()
                .position(|s| s.step_id == step_id)
                .map_or(0, |i| i + 1);
            let fig = self.run()?.images_of(step_id).count() + 1;
            let rel = naming::image_file_name(number, fig, &id);
            let prev_id = self.run()?.images_of(step_id).last().map(|e| e.id);
            let l = self.active.as_mut().ok_or(AppError::NoRun)?;
            mostly_black |= img.mostly_black;
            let sha256 = l.writer.storage_mut().write_new_hashed(&rel, &img.png)?;
            let duplicate_of = prev_id.filter(|_| previous.as_deref() == Some(sha256.as_str()));
            previous = Some(sha256.clone());
            let kind = l.run.add_evidence(Evidence {
                id,
                step_id,
                attempt,
                file: rel,
                kind: EvidenceKind::Screenshot,
                captured_at: img.shutter,
                mode: Some(mode),
                display_id: Some(img.display_id).filter(|d| !d.is_empty()),
                rect: Some(img.rect),
                scale: Some(img.scale),
                sha256,
                imported: false,
                import_source: None,
                removed: false,
                excluded_from_upload: false,
                api: None,
                console_entries: None,
                by_agent: None,
            })?;
            self.commit(kind)?;
            if first.is_none() {
                first = Some((id, duplicate_of));
            }
            if let Some((n, k)) = self.run()?.figure_of(id) {
                figs.push(format!("{n}.{k}"));
            }
        }
        let (evidence_id, duplicate_of) = first.ok_or(CaptureError::NoMonitor)?;
        let fig = figs.first().cloned().unwrap_or_default();
        let run = self.run()?;
        Ok(CaptureOutcome {
            run: self.view_of(run),
            toast: if mostly_black {
                crate::capture::MOSTLY_BLACK_MESSAGE.to_string()
            } else if duplicate_of.is_some() {
                "Same as the previous screenshot".to_string()
            } else if figs.len() > 1 {
                format!(
                    "Saved Fig {}–{} ({} screens)",
                    fig,
                    figs.last().cloned().unwrap_or_default(),
                    figs.len()
                )
            } else {
                format!("Saved Fig {fig}")
            },
            warning,
            duplicate_of,
            mostly_black,
            evidence_id,
            fig,
        })
    }

    /// `api_attach`: save the chosen calls (`files/step-<id>_api-K.json`) and,
    /// with `console`, the console entries from 30 s before the first call to
    /// 5 s after the last (`files/step-<id>_console.txt`) as evidence of the
    /// step (spec I4). Their hashes go in the manifest at export.
    pub(crate) fn attach_api(
        &mut self,
        step_id: &str,
        calls: &[testmate_core::api::CallRecord],
        console: Option<&testmate_core::api::Ring<testmate_core::api::ConsoleRecord>>,
    ) -> AppResult<RunView> {
        self.attach_api_picked(step_id, calls, console, None)
    }

    /// [`Engine::attach_api`]; with `console_ids` the console file holds
    /// exactly the entries the tester ticked (F11-7), not the time window.
    pub(crate) fn attach_api_picked(
        &mut self,
        step_id: &str,
        calls: &[testmate_core::api::CallRecord],
        console: Option<&testmate_core::api::Ring<testmate_core::api::ConsoleRecord>>,
        console_ids: Option<&[String]>,
    ) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        if calls.is_empty() && console.is_none() {
            return Err(AppError::Other("Choose at least one call to attach.".into()));
        }
        // E11: a call already on this step is refused; the same call twice
        // in one request counts once.
        let mut seen = std::collections::HashSet::new();
        let calls: Vec<&testmate_core::api::CallRecord> = calls.iter().filter(|c| seen.insert(&c.head.id)).collect();
        let attached = self.run()?.evidence.iter().any(|e| {
            e.step_id == id
                && !e.removed
                && e.api
                    .as_ref()
                    .and_then(|a| a.call_id.as_ref())
                    .is_some_and(|c| seen.contains(c))
        });
        if attached {
            return Err(AppError::Other(API_ALREADY_ATTACHED.into()));
        }
        let style = (self.time_style)();
        let now = self.clock.now();
        for c in &calls {
            let (attempt, _) = self.run()?.next_image(id)?;
            let k = self
                .run()?
                .evidence
                .iter()
                .filter(|e| e.step_id == id && e.kind == EvidenceKind::Api)
                .count() as u32
                + 1;
            let rel = naming::api_name(&id, k);
            let pretty = serde_json::from_str::<serde_json::Value>(&c.json)
                .and_then(|v| serde_json::to_string_pretty(&v))
                .unwrap_or_else(|_| c.json.clone());
            let api = testmate_core::model::ApiInfo {
                method: c.head.method.clone(),
                url: c.head.url.clone(),
                status: c.head.status,
                error: c.head.error.clone(),
                at_ms: c.at_ms,
                call_id: Some(c.head.id.clone()),
            };
            self.add_file_evidence(
                id,
                attempt,
                rel,
                pretty.as_bytes(),
                EvidenceKind::Api,
                Some(api),
                None,
                now,
            )?;
        }
        if let Some(ring) = console {
            let to = calls.iter().map(|c| c.at_ms).max().unwrap_or(now.utc_ms) + 5_000;
            let from = calls.iter().map(|c| c.at_ms).min().unwrap_or(now.utc_ms) - 30_000;
            let entries = match console_ids {
                Some(ids) => testmate_core::api::console_picked(ring, ids),
                None => testmate_core::api::console_window(ring, from, to),
            };
            let mut text = String::new();
            for e in &entries {
                let at = Stamp {
                    utc_ms: e.at_ms,
                    utc_offset_min: now.utc_offset_min,
                    monotonic_ms: 0,
                };
                let place = match (&e.entry.url, e.entry.line) {
                    (Some(u), Some(l)) => format!("  ({u}:{})", l + 1),
                    (Some(u), None) => format!("  ({u})"),
                    _ => String::new(),
                };
                text.push_str(&format!(
                    "{}  {:<7} {:<10} {}{place}\n",
                    style.time_s(&at),
                    e.entry.level,
                    e.entry.source,
                    e.entry.text.replace('\n', "\n    ")
                ));
            }
            if entries.is_empty() {
                text.push_str("No console errors or warnings in this time window.\n");
            }
            let (attempt, _) = self.run()?.next_image(id)?;
            let n = self
                .run()?
                .evidence
                .iter()
                .filter(|e| e.step_id == id && e.kind == EvidenceKind::Console)
                .count();
            let rel = if n == 0 {
                naming::console_name(&id)
            } else {
                naming::console_name(&id).replace("_console.txt", &format!("_console-{}.txt", n + 1))
            };
            let count = u32::try_from(entries.len()).unwrap_or(u32::MAX);
            self.add_file_evidence(
                id,
                attempt,
                rel,
                text.as_bytes(),
                EvidenceKind::Console,
                None,
                Some(count),
                now,
            )?;
        }
        self.open_view()
    }

    #[allow(clippy::too_many_arguments)]
    fn add_file_evidence(
        &mut self,
        step_id: Uuid,
        attempt: u32,
        rel: String,
        bytes: &[u8],
        kind: EvidenceKind,
        api: Option<testmate_core::model::ApiInfo>,
        console_entries: Option<u32>,
        at: Stamp,
    ) -> AppResult<()> {
        let l = self.active.as_mut().ok_or(AppError::NoRun)?;
        let sha256 = l.writer.storage_mut().write_new_hashed(&rel, bytes)?;
        let ev = l.run.add_evidence(Evidence {
            id: Uuid::new_v4(),
            step_id,
            attempt,
            file: rel,
            kind,
            captured_at: at,
            mode: None,
            display_id: None,
            rect: None,
            scale: None,
            sha256,
            imported: false,
            import_source: None,
            removed: false,
            excluded_from_upload: false,
            api,
            console_entries,
            by_agent: None,
        })?;
        self.commit(ev)
    }

    fn step_uuid(s: &str) -> AppResult<Uuid> {
        Uuid::parse_str(s).map_err(|_| RunError::NoSuchStep.into())
    }

    /// Pass / Fail / Blocked / Skip (AC-M06.1). Errors come from the core.
    /// `step_edit`: set a step name (Quick-run bar or Review). Empty text
    /// leaves a Quick-run step unnamed (the UI shows "Step N", F04-1) and is
    /// refused otherwise.
    pub(crate) fn edit_step(&mut self, step_id: &str, text: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        let text = text.trim().to_string();
        if run.step(id).is_some_and(|s| s.text == text) {
            return self.open_view();
        }
        let kind = run.set_step_text(id, text)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `review_set_status`: correct a status in Review (same rules as
    /// Pass/Fail/…, plus the F13-2 reason rule). The same status and text
    /// again records nothing (`markUnchanged`, P2-1).
    pub(crate) fn correct_status(
        &mut self,
        step_id: &str,
        status: StepStatus,
        input: ResultInput,
        review_reason: Option<String>,
    ) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Self::step_uuid(step_id)?;
        if self.run()?.status_unchanged(id, status, &input) {
            let mut v = self.open_view()?;
            v.mark_unchanged = true;
            return Ok(v);
        }
        let kind = self.run()?.correct_status(id, status, input, review_reason)?;
        self.commit(kind)?;
        self.open_view()
    }

    pub(crate) fn set_status(&mut self, step_id: &str, status: StepStatus, input: ResultInput) -> AppResult<RunView> {
        self.mark(step_id, status, input, &MarkOptions::default())
    }

    /// `run_set_status` with the F09-2 guard: the same result again records
    /// nothing (`markUnchanged`), and a stale view (`expectStatus` differs
    /// from the step's status now) marks nothing. With `advance`, a recorded
    /// mark moves to the next Not run step in the same call.
    pub(crate) fn mark(
        &mut self,
        step_id: &str,
        status: StepStatus,
        input: ResultInput,
        opts: &MarkOptions,
    ) -> AppResult<RunView> {
        self.mark_with(step_id, status, input, None, opts)
    }

    /// [`Engine::mark`] with the Fail severity (F10-16; dropped for any
    /// other status). A change of severity alone is recorded.
    pub(crate) fn mark_with(
        &mut self,
        step_id: &str,
        status: StepStatus,
        input: ResultInput,
        severity: Option<Severity>,
        opts: &MarkOptions,
    ) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        if !run.is_active() {
            return Err(RunError::Ended.into());
        }
        let current = run.step(id).ok_or(RunError::NoSuchStep)?.status();
        if run.status_unchanged_with(id, status, &input, severity) {
            let mut v = self.open_view()?;
            v.mark_unchanged = true;
            return Ok(v);
        }
        if opts.expect_status.is_some_and(|e| e != current) {
            return Err(AppError::Other(STALE_MARK.into()));
        }
        let kind = run.set_status_with(id, status, input, severity)?;
        self.commit(kind)?;
        if opts.advance {
            let run = self.run()?;
            if let Some(i) = run.steps.iter().position(|s| s.step_id == id) {
                if run.cursor == i {
                    if let Some(t) = run.advance_target(i) {
                        let kind = run.navigate(t)?;
                        self.commit(kind)?;
                    }
                }
            }
        }
        self.open_view()
    }

    /// `run_override {result, reason}`: set the overall result by hand in
    /// Review (EC-7.03); `result: None` clears it.
    pub(crate) fn override_overall(&mut self, result: Option<OverallResult>, reason: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let kind = self.run()?.override_overall(result, reason)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `run_undo_mark {stepId}`: take back the last mark of this step
    /// (F09-1). The cursor goes back to the step.
    pub(crate) fn undo_mark(&mut self, step_id: &str) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.undo_mark(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// Retry step (AC-M06.3).
    pub(crate) fn retry_step(&mut self) -> AppResult<RunView> {
        let id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        let kind = self.run()?.retry_step(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `run_add_step` with an optional `afterStepId` (Review "＋ Add a step
    /// here"). An ended run is reopened first.
    pub(crate) fn add_step_after(&mut self, text: &str, after_step_id: Option<&str>) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let text = text.trim();
        let run = self.run()?;
        if text.is_empty() && !run.header.quick {
            return Err(AppError::Other("Type what the step does.".into()));
        }
        let after = match after_step_id {
            Some(s) => Some(Self::step_uuid(s)?),
            None => None,
        };
        if let Some(a) = after {
            if !run.steps.iter().any(|s| s.step_id == a) {
                return Err(RunError::NoSuchStep.into());
            }
        }
        if !run.is_active() {
            let kind = run.reopen()?;
            self.commit(kind)?;
        }
        let run = self.run()?;
        let after = after.or_else(|| run.current_step().map(|s| s.step_id));
        let kind = run.add_step(after, text.to_string())?;
        self.commit(kind)?;
        self.open_view()
    }

    /// ‹ › navigation.
    pub(crate) fn navigate(&mut self, index: usize) -> AppResult<RunView> {
        let kind = self.run()?.navigate(index)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// Stop run, from the bar (None) or from the Fail panel (the failed
    /// step's 1-based number).
    pub(crate) fn stop(&mut self, from_fail_at: Option<usize>) -> AppResult<RunView> {
        let from = match from_fail_at {
            Some(n) => Some(
                self.run()?
                    .steps
                    .get(n.wrapping_sub(1))
                    .ok_or(RunError::NoSuchStep)?
                    .step_id,
            ),
            None => None,
        };
        let kind = self.run()?.stop(from)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// Finish run (before the last step it works as Stop run).
    /// `run_reopen`: continue testing an ended run. The cursor goes to the
    /// first Not run step; when there is none, an empty step is added after
    /// the last one.
    pub(crate) fn reopen(&mut self) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let kind = self.run()?.reopen()?;
        self.commit(kind)?;
        let run = self.run()?;
        let kind = match run.steps.iter().position(|s| s.status() == StepStatus::NotRun) {
            Some(i) => run.navigate(i)?,
            None => run.add_step(run.steps.last().map(|s| s.step_id), String::new())?,
        };
        self.commit(kind)?;
        self.open_view()
    }

    /// `step_delete`: delete a step in Review (F2); its images leave the run.
    pub(crate) fn delete_step(&mut self, step_id: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.delete_step(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    pub(crate) fn finish(&mut self) -> AppResult<RunView> {
        self.finish_with(CapturedUnmarked::Leave)
    }

    /// `run_finish {capturedUnmarked}`: steps with a screenshot and no
    /// result are marked Pass or left Not run (F04-8).
    pub(crate) fn finish_with(&mut self, captured: CapturedUnmarked) -> AppResult<RunView> {
        // Check first, so a refused Finish deletes nothing.
        self.run()?.finish()?;
        if captured == CapturedUnmarked::Pass {
            for id in self.run()?.captured_unmarked() {
                let kind = self.run()?.set_status(id, StepStatus::Pass, ResultInput::default())?;
                self.commit(kind)?;
            }
        }
        // G4: a Quick run drops empty placeholder steps: Not run, no images
        // and no name. A step the tester named is kept as Not run (F04-7).
        // F13-1: in a case run, the empty step Continue testing added is
        // dropped the same way while it is still unnamed and empty.
        let run = self.run()?;
        let quick = run.header.quick;
        let empty: Vec<Uuid> = run
            .steps
            .iter()
            .filter(|s| {
                s.status() == StepStatus::NotRun
                    && run.images_of(s.step_id).next().is_none()
                    && if quick {
                        is_default_step_name(&s.text)
                    } else {
                        s.added && s.text.trim().is_empty()
                    }
            })
            .map(|s| s.step_id)
            .collect();
        let mut removed = 0;
        for id in empty {
            if let Ok(kind) = self.run()?.delete_step(id) {
                self.commit(kind)?;
                removed += 1;
            }
        }
        let kind = self.run()?.finish()?;
        self.commit(kind)?;
        if removed > 0 {
            let mut v = self.view_of(self.run()?);
            v.notice = Some(if removed == 1 {
                "Removed 1 empty step. Restore it under Removed below.".to_string()
            } else {
                format!("Removed {removed} empty steps. Restore them under Removed below.")
            });
            return Ok(v);
        }
        self.open_view()
    }

    /// Remove an image in Review; the file stays (EC-7.01).
    pub(crate) fn remove_image(&mut self, evidence_id: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let kind = self.run()?.remove_evidence(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `evidence_restore`: put a removed image back (E6). Refused while busy.
    pub(crate) fn restore_image(&mut self, evidence_id: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let kind = self.run()?.restore_evidence(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `step_restore`: put a deleted step back with its images, bugs and
    /// draft (E6). Refused while busy.
    pub(crate) fn restore_step(&mut self, step_id: &str) -> AppResult<RunView> {
        self.ensure_not_busy()?;
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.restore_step(id)?;
        self.commit(kind)?;
        self.open_view()
    }

    /// `draft_save`: keep panel text for a step (U3). The status is not changed.
    pub(crate) fn save_draft(
        &mut self,
        step_id: &str,
        status: StepStatus,
        text: &str,
        category: Option<BlockedCategory>,
    ) -> AppResult<()> {
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        let unchanged = run.step(id).is_some_and(|s| match &s.draft {
            Some(d) => d.status == status && d.text == text && d.category == category,
            None => text.trim().is_empty() && category.is_none(),
        });
        if unchanged {
            return Ok(());
        }
        let kind = run.save_draft(id, status, text, category)?;
        self.commit(kind)
    }

    // ---- AI apps (section L, P4) ----

    /// The open run, if any (the MCP write gates read it).
    pub(crate) fn open_run(&self) -> Option<&Run> {
        self.active.as_ref().map(|l| &l.run)
    }

    /// `run_start` from an AI app (P5): a run of `case` (`None` = a Quick
    /// run) from the opened file named `file`, with Run setup's defaults
    /// (tester from Settings or the newest run; base URL, browser and
    /// environment from the newest run of the same file). The tester's
    /// loaded file is not changed. The caller sets the actor, so the start
    /// event names the app and its `requestId` (L-E3 §8 item 18).
    pub(crate) fn start_for_agent(&mut self, file: &str, case: Option<TestCase>) -> AppResult<RunView> {
        let saved = self.imported.take();
        let case_id = case.as_ref().map(|c| c.case_id.clone());
        self.imported = case.map(|c| {
            (
                file.to_string(),
                ImportReport {
                    cases: vec![c],
                    ..ImportReport::default()
                },
            )
        });
        let out = self
            .setup_defaults_for(&DefaultsRequest {
                case_id: case_id.clone(),
                quick: Some(case_id.is_none()),
                ..DefaultsRequest::default()
            })
            .and_then(|d| {
                self.start_inner(
                    StartRequest {
                        case_id,
                        tester: d.tester,
                        env: d.env,
                        jira_key: None,
                        title: None,
                    },
                    true,
                )
            });
        self.imported = saved;
        out
    }

    /// The file the cases written by AI apps go to: `<data>/Agent cases.md`.
    fn agent_cases_path(&self) -> PathBuf {
        self.runs_dir
            .parent()
            .unwrap_or(&self.runs_dir)
            .join(import::AGENT_CASES_FILE)
    }

    /// Whether "Agent cases.md" can take one more section of about
    /// `adding` bytes (final review 3): under 500 cases and 1 MB, and the
    /// disk can hold the rewritten file with room to spare.
    pub(crate) fn agent_cases_room(&self, adding: usize) -> Result<(), AgentCasesRoom> {
        use testmate_core::limits::{MCP_AGENT_CASES_MAX, MCP_AGENT_CASES_MAX_BYTES};
        /// Free space kept after the rewrite.
        const SPARE_BYTES: u64 = 16 * 1024 * 1024;
        let path = self.agent_cases_path();
        let size = std::fs::metadata(&path).map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
        if size.saturating_add(adding) > MCP_AGENT_CASES_MAX_BYTES {
            return Err(AgentCasesRoom::Full);
        }
        if size > 0 {
            let text = std::fs::read(&path)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            // Every case starts with a `# ` heading; an AI app's text can't
            // add one (import::agent_case_section).
            if text.lines().filter(|l| l.starts_with("# ")).count() >= MCP_AGENT_CASES_MAX {
                return Err(AgentCasesRoom::Full);
            }
        }
        let dir = path.parent().unwrap_or(&path);
        let need = u64::try_from(size.saturating_add(adding))
            .unwrap_or(u64::MAX)
            .saturating_add(SPARE_BYTES);
        if (self.free_space)(dir).is_some_and(|free| free < need) {
            return Err(AgentCasesRoom::Disk);
        }
        Ok(())
    }

    /// `case_create_from_text` (P5): add an AI app's case to "Agent
    /// cases.md" through the real text importer and register the file, so
    /// `cases_list` and `run_start` reach it by ID. The tester's loaded file
    /// is not changed. `by` is the "Written by AI app …" line. Returns the
    /// file's ID, the case's ID and its step count.
    pub(crate) fn add_agent_case(&mut self, title: &str, text: &str, by: &str) -> AppResult<(Uuid, Uuid, usize)> {
        let path = self.agent_cases_path();
        let existing = match std::fs::read(&path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(source) => return Err(StorageError::Io { path, source }.into()),
        };
        let case_id = import::next_agent_case_id(&existing);
        let (section, steps) = import::agent_case_section(&case_id, title, text, by).map_err(|e| match e {
            import::AgentCaseError::TooLong(t) => AppError::Run(RunError::TooLong(t)),
            other => AppError::Other(format!("{other:?}")),
        })?;
        let mut all = existing;
        if !all.is_empty() && !all.ends_with("\n\n") {
            all.push_str(if all.ends_with('\n') { "\n" } else { "\n\n" });
        }
        all.push_str(&section);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|source| StorageError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        write_file_atomic(&path, all.as_bytes(), true)?;
        let mut report = import::import_bytes(import::AGENT_CASES_FILE, all.as_bytes())?;
        clean_jira_keys(&mut report);
        let file_id = self.opened.register(import::AGENT_CASES_FILE, &report);
        let i = report
            .cases
            .iter()
            .position(|c| c.case_id == case_id)
            .ok_or_else(|| AppError::NoCase(case_id.clone()))?;
        let id = self
            .opened
            .get(&file_id.to_string())
            .and_then(|f| f.case_ids.get(i).copied())
            .ok_or(AppError::NoCase(case_id))?;
        Ok((file_id, id, steps))
    }

    /// Whether an upload or export of `run_id` is running (agent writes
    /// only check it, L-E3 §8 item 5).
    pub(crate) fn is_busy(&self, run_id: &str) -> bool {
        self.busy.is_busy(run_id)
    }

    /// Free bytes on the open run's volume, when known (agent captures
    /// need 1 GB, L-E3 §4 `disk`).
    pub(crate) fn run_free_bytes(&self) -> Option<u64> {
        let l = self.active.as_ref()?;
        (self.free_space)(l.dir())
    }

    /// `step_set_status.note` (P1 note): set a step's note. Same text from
    /// the same actor records nothing.
    pub(crate) fn set_note(&mut self, step_id: &str, note: &str) -> AppResult<()> {
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        if !run.is_active() {
            return Err(RunError::Ended.into());
        }
        testmate_core::limits::check(testmate_core::limits::Field::Reason, note).map_err(RunError::from)?;
        let step = run.step(id).ok_or(RunError::NoSuchStep)?;
        if step.note == note && step.note_by.as_deref() == self.actor.client() {
            return Ok(());
        }
        self.commit(EventKind::NoteSet {
            step_id: id,
            note: note.to_string(),
        })
    }

    /// Log an Agent activity row on the open run (FD-23): the action, the
    /// step and the code only, never a payload. Call it inside
    /// [`Engine::acting`]; a human actor logs nothing.
    pub(crate) fn log_activity(&mut self, action: &str, step_id: Option<Uuid>, code: Option<&str>) -> AppResult<()> {
        if self.actor.client().is_none() {
            return Ok(());
        }
        self.commit(EventKind::AgentActivity {
            action: action.to_string(),
            step_id,
            code: code.map(str::to_string),
            count: 1,
        })
    }

    /// The event with `seq` in the open run's log: a repeated `requestId`
    /// is answered from what that request wrote (L-E3 §8 item 18).
    pub(crate) fn event_at(&self, seq: u64) -> Option<testmate_core::eventlog::Event> {
        let l = self.active.as_ref()?;
        let text = crate::storage::read_run_log(l.dir()).ok().flatten()?;
        read_log(&text).events.into_iter().find(|e| e.seq == seq)
    }

    /// Review Confirm, Reject, Undo reject (FD-21). Human only twice over:
    /// only `commands/review.rs` can make the [`HumanOnly`] token, and an
    /// agent actor (inside [`Engine::acting`]) is refused before anything
    /// is written.
    pub(crate) fn decide_result(
        &mut self,
        step_id: &str,
        decision: Decision,
        _human: &crate::commands::review::HumanOnly,
    ) -> AppResult<RunView> {
        if !self.actor.is_human() {
            return Err(AppError::Other(HUMAN_ONLY.into()));
        }
        self.ensure_not_busy()?;
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        let kind = match decision {
            Decision::Confirm => run.confirm_result(id)?,
            Decision::Reject => run.reject_result(id)?,
            Decision::Unreject => run.unreject_result(id)?,
        };
        self.commit(kind)?;
        self.open_view()
    }

    /// Review "Confirm all…" (FD-22): every listed step that still has an
    /// undecided AI result. One that was decided meanwhile is skipped.
    pub(crate) fn confirm_all(
        &mut self,
        step_ids: &[String],
        human: &crate::commands::review::HumanOnly,
    ) -> AppResult<RunView> {
        if step_ids.is_empty() {
            return Err(AppError::Other("Choose at least one step.".into()));
        }
        for id in step_ids {
            match self.decide_result(id, Decision::Confirm, human) {
                Ok(_) | Err(AppError::Run(RunError::NoAgentResult)) => {}
                Err(e) => return Err(e),
            }
        }
        self.open_view()
    }

    /// A small PNG data URL of an image, for Review (CSP allows `data:`).
    #[cfg(test)]
    pub(crate) fn thumbnail(&self, evidence_id: &str) -> AppResult<String> {
        thumbnail_of(self.image_path(evidence_id)?)
    }

    /// The file of an image of the open run, or of the run being peeked at.
    pub(crate) fn image_path(&self, evidence_id: &str) -> AppResult<PathBuf> {
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let in_open = self.active.as_ref().and_then(|l| {
            let e = l.run.evidence.iter().find(|e| e.id == id)?;
            Some(l.writer.storage().resolve(&e.file))
        });
        Ok(match in_open {
            Some(p) => p?,
            None => {
                // The peeked run, else the run the open retest repeats (its
                // "Earlier run" reference images, F16 P2-1; read only).
                let earlier = self
                    .active
                    .as_ref()
                    .and_then(|l| l.run.header.retest_of)
                    .map(|u| u.to_string());
                let run_id = self.peek.clone().or(earlier).ok_or(AppError::NoImage)?;
                let run = self.load_run(&run_id)?;
                let e = run.evidence.iter().find(|e| e.id == id).ok_or(AppError::NoImage)?;
                FsStorage::new(self.run_dir(&run_id)?).resolve(&e.file)?
            }
        })
    }

    /// Retest this case: a new run linked to this one (Glossary: Retest).
    /// Only from an ended run (F16 P2-3). The header is fresh (F16-1, F16-2):
    /// the build typed in the Build sheet (empty = cleared, P2-4), the tester
    /// from Settings (else the earlier run's), and the app version, schema
    /// version and OS of now. The case, Jira key, base URL, browser, test
    /// account and step names (also of a Quick run, P2-1) carry over; no
    /// image does.
    pub(crate) fn retest(&mut self, build: Option<String>) -> AppResult<RunView> {
        use testmate_core::limits::{check, Field};
        let build = build.map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
        if let Some(b) = &build {
            check(Field::Env, b).map_err(|e| AppError::Other(e.to_string()))?;
        }
        let run = self.run()?;
        if run.is_active() {
            return Err(AppError::RetestActive);
        }
        let mut header = run.retest_header(Uuid::new_v4()).ok_or(AppError::NothingToRetest)?;
        let tester = self.settings.tester.trim();
        if !tester.is_empty() {
            header.tester = tester.to_string();
        }
        header.schema_version = SCHEMA_VERSION;
        header.app_version = env!("CARGO_PKG_VERSION").to_string();
        header.environment.os = Some(self.os.clone()).filter(|s| !s.is_empty());
        header.environment.locale = Some(env_locale()).filter(|s| !s.trim().is_empty());
        header.environment.build = build;
        self.begin(header)
    }

    /// `retest_info`: what the open run retests (F16-3, P2-1), for the bar,
    /// Review, Done and the "Earlier run" references. `None` when the open
    /// run is no retest. A deleted earlier run gives `found: false`.
    pub(crate) fn retest_info(&self) -> AppResult<Option<RetestInfo>> {
        let Some(earlier) = self.run()?.header.retest_of else {
            return Ok(None);
        };
        let Ok(run) = self.load_run(&earlier.to_string()) else {
            return Ok(Some(RetestInfo {
                run_id: earlier,
                found: false,
                ..RetestInfo::default()
            }));
        };
        let v = self.view_of(&run);
        Ok(Some(RetestInfo {
            run_id: earlier,
            found: true,
            started_at: (self.time_style)().date_time(&run.started_at),
            overall: Some(overall_word(run.overall())),
            quick: run.header.quick,
            steps: v
                .steps
                .into_iter()
                .map(|s| EarlierStep {
                    number: s.number,
                    text: s.text,
                    status: s.status,
                    images: s.images,
                })
                .collect(),
        }))
    }

    /// The report's readable "Retest of" line (F16-4).
    pub(crate) fn retest_label(&self, earlier: Uuid) -> String {
        match self.load_run(&earlier.to_string()) {
            Ok(run) => {
                let word = overall_word(run.overall());
                let mut cap = word.chars();
                let result = cap
                    .next()
                    .map(|c| c.to_uppercase().chain(cap).collect::<String>())
                    .unwrap_or_default();
                format!(
                    "the run of {} ({result}) · run ID {earlier}",
                    (self.time_style)().date_time(&run.started_at)
                )
            }
            Err(_) => format!("run ID {earlier} (earlier run not on this computer)"),
        }
    }

    // ---- export ----

    /// Export the open run (M8). With Not run steps and no confirm, asks
    /// first (AC-M08.N1). A re-export is a new report version (`_v2`) in the
    /// same folder with the same stem (AC-M13.R5).
    pub(crate) fn export(&mut self, confirm_not_run: bool) -> AppResult<ExportResult> {
        self.export_with(
            confirm_not_run,
            &ExportOptions {
                prompt_trash: true,
                ..ExportOptions::default()
            },
        )
    }

    /// `export_run {confirmNotRun, confirmAgents}` from the tester's window
    /// (FD-24): Not run steps ask first, then results from AI apps that are
    /// not confirmed (`needsAgentConfirm`). Only the tester's window passes
    /// `confirm_agents` (Export anyway); no AI app tool reaches it.
    pub(crate) fn export_ui(&mut self, confirm_not_run: bool, confirm_agents: bool) -> AppResult<UiExport> {
        let run = self.run()?;
        let not_run = run.count(StepStatus::NotRun);
        let agents = run.unconfirmed_agent_results();
        if (not_run == 0 || confirm_not_run) && agents > 0 && !confirm_agents {
            return Ok(UiExport::NeedsAgentConfirm {
                needs_agent_confirm: agents,
            });
        }
        self.export(confirm_not_run).map(UiExport::Result)
    }

    /// Export with Jira options: images and API/console files left out
    /// (placeholders, `excludedFromUpload`), or report images as JPEG (413 fallback).
    ///
    /// The export folder holds `.export-in-progress` until the manifest is
    /// written (K-R2 item 15). Originals of removed images leave the export
    /// folder (E3). With `opts.prompt_trash`, older report versions that
    /// still show a removed image are offered for the Trash before the
    /// manifest is hashed (`trashPrompt`, answered by [`Self::export_trash_answer`]).
    pub(crate) fn export_with(&mut self, confirm_not_run: bool, opts: &ExportOptions) -> AppResult<ExportResult> {
        let root = self.output_root();
        let need_mb = self.export_need_mb();
        self.export_inner(confirm_not_run, opts, need_mb)
            .map_err(|e| export_error(e, &root, need_mb))
    }

    /// Megabytes an export of the open run needs free (F14-20): the
    /// originals once, plus once per report format (each report embeds
    /// every image), plus the space every write keeps free.
    fn export_need_mb(&self) -> u64 {
        let Ok(l) = self.loaded() else {
            return 0;
        };
        let images: u64 = l
            .run
            .evidence
            .iter()
            .filter(|e| !e.removed)
            .filter_map(|e| std::fs::metadata(l.dir().join(&e.file)).ok())
            .map(|m| m.len())
            .sum();
        let formats = u64::from(self.settings.format_docx) + u64::from(self.settings.format_pdf);
        (images * (1 + formats)).div_ceil(1024 * 1024) + testmate_core::precheck::MIN_FREE_TO_WRITE_MB
    }

    fn export_inner(&mut self, confirm_not_run: bool, opts: &ExportOptions, need_mb: u64) -> AppResult<ExportResult> {
        // An unanswered prompt from an earlier export keeps the reports.
        self.settle_pending();
        let not_run = self.run()?.count(StepStatus::NotRun);
        if not_run > 0 && !confirm_not_run {
            return Ok(ExportResult::NeedsConfirm {
                needs_confirm: NotRunCount { not_run },
            });
        }
        let root = self.output_root();
        // Owner-only, like the pre-check (PRD Security: data at rest, F01 N6).
        crate::storage::create_private_dir_all(&root).map_err(|e| ExportError::Io {
            path: root.clone(),
            source: e,
        })?;
        // Refused before anything is written when this export would not fit (F14-20).
        let warning = match (self.free_space)(&root) {
            Some(free) => {
                let free_mb = free / (1024 * 1024);
                if free_mb < need_mb {
                    return Err(ExportError::NoSpace {
                        need_mb: need_mb - free_mb,
                    }
                    .into());
                }
                space_verdict(free).warning()
            }
            None => None,
        };
        let (want_docx, want_pdf) = (self.settings.format_docx, self.settings.format_pdf);
        let jpeg = opts.jpeg || self.settings.report_image_format == ReportImages::Jpeg90;
        let l = self.loaded()?;
        let run = l.run.clone();
        let live = l.dir().to_path_buf();
        let paper = export::layout::Paper::resolve(
            self.settings.paper_size,
            run.header
                .environment
                .locale
                .clone()
                .unwrap_or_else(env_locale)
                .as_str(),
        );
        let report_opts = export::ReportOptions { jpeg, paper };

        // Folder: fixed at the first export. Stem: the first one, with the
        // result as it is now (F13 P2-4), unless the pattern changed since.
        let overall = run.overall();
        let mut stems: Vec<String> = Vec::new();
        let (folder, stem) = match &run.last_export {
            Some(info) => {
                let f = PathBuf::from(&info.folder);
                std::fs::create_dir_all(&f).map_err(export::io_at(&f))?;
                stems.push(info.stem.clone());
                let first = run.first_export_result.unwrap_or(overall);
                let same_pattern = self.run_names(&run, first).is_ok_and(|(_, st)| st == info.stem);
                for r in [
                    OverallResult::Passed,
                    OverallResult::Failed,
                    OverallResult::Blocked,
                    OverallResult::Incomplete,
                ] {
                    if let Ok((_, st)) = self.run_names(&run, r) {
                        if same_pattern && !stems.contains(&st) {
                            stems.push(st);
                        }
                    }
                }
                let stem = if same_pattern {
                    self.run_names(&run, overall)?.1
                } else {
                    info.stem.clone()
                };
                (f, stem)
            }
            None => {
                let (rel, stem) = self.run_names(&run, overall)?;
                // F12 P2-4: a crash during the first export left a half
                // folder of this run: reuse it, never a second `_2` folder.
                let folder = match export::half_export_folder(&root, &rel, &run.header.id.to_string()) {
                    Some(f) => f,
                    None => export::create_run_folder(&root, &rel)?,
                };
                (folder, stem)
            }
        };
        export::recover_folder(&folder, &*self.trasher);
        // A marker left by an export that failed, crashed or was quit at
        // the Trash prompt is stale: this export replaces it (it would
        // otherwise block every later export). Report files the crashed
        // attempt left (never logged) go first, so the version is reused.
        if folder.join(export::IN_PROGRESS).exists() {
            export::remove_unrecorded_reports(&folder, &self.result_stems(&run, &stems), run.report_version);
        }
        write_file_atomic(
            &folder.join(export::IN_PROGRESS),
            export::in_progress_body(&run.header.id.to_string()).as_bytes(),
            true,
        )?;
        // Report version; an existing file (for example open in Word) moves to the next one (EC-8.02).
        if !stems.contains(&stem) {
            stems.push(stem.clone());
        }
        let mut version = run.report_version + 1;
        while stems.iter().any(|st| {
            folder.join(naming::versioned(st, version, "docx")).exists()
                || folder.join(naming::versioned(st, version, "pdf")).exists()
        }) {
            version += 1;
        }

        // Originals: verified against the capture checksum, copied byte for byte.
        let out = FsStorage::new(&folder);
        let src_root = FsStorage::new(&live);
        let mut kept = Vec::new();
        for e in &run.evidence {
            let dst = out.resolve(&e.file)?;
            if e.removed {
                // E3: removed means gone from everything shareable. The
                // original stays in the app-data run folder for Restore.
                if dst.is_file() {
                    std::fs::remove_file(&dst).map_err(export::io_at(&dst))?;
                }
                continue;
            }
            kept.push((e, src_root.resolve(&e.file)?, dst));
        }
        // Read and check the originals on all cores; the bytes are shared
        // by the copy and the report renditions. Each copy is let go as soon
        // as it is written and each rendition input once it is made, so a
        // stamped export does not hold the originals while the reports are
        // made (P2-2).
        let originals: Vec<Arc<Vec<u8>>> = export::par_map(export::STAGE_ORIGINALS, &kept, |(e, src, _)| {
            let label = match run.figure_of(e.id) {
                Some((n, k)) => format!("Fig {n}.{k} (step {n})"),
                None => e.file.rsplit('/').next().unwrap_or(&e.file).to_string(),
            };
            export::read_verified(src, &label, &e.sha256).map(Arc::new)
        })?;
        let mut copies: Vec<(PathBuf, Arc<Vec<u8>>)> = Vec::new();
        let mut images = Vec::new();
        let mut consoles = export::Consoles::new();
        for ((e, _, dst), bytes) in kept.iter().zip(originals) {
            if e.kind == EvidenceKind::Console {
                consoles.insert(e.id, String::from_utf8_lossy(&bytes).into_owned());
            }
            if !dst.exists() {
                copies.push((dst.clone(), Arc::clone(&bytes)));
            }
            if e.is_image() {
                let opts = export::RenditionOptions {
                    stamp: self.stamp_text(&e.captured_at),
                    jpeg,
                };
                images.push((e.id, e.file.as_str(), bytes, opts));
            }
        }

        let mut model = Report::from_run(&run, self.clock.now(), version, &(self.time_style)());
        model.retest_label = run.header.retest_of.map(|id| self.retest_label(id));
        model.withhold(&opts.images, &opts.files);
        // The copies are flushed to disk while the reports are made in
        // memory (a stamp means decode, draw and encode each image: done
        // on all cores); Word and PDF are made side by side.
        let (copied, reports) = std::thread::scope(|s| {
            let copying = s.spawn(move || {
                let slices: Vec<(PathBuf, &[u8])> = copies.iter().map(|(p, b)| (p.clone(), b.as_slice())).collect();
                crate::storage::write_files_atomic(&slices, false)
            });
            let reports = export::renditions(images).map(|renditions| {
                let (model, consoles, report_opts) = (&model, &consoles, &report_opts);
                let renditions = &renditions;
                std::thread::scope(|s| {
                    let pdf = want_pdf
                        .then(|| s.spawn(move || export::pdf::render(model, renditions, consoles, report_opts)));
                    let docx = want_docx.then(|| export::docx::render(model, renditions, consoles, report_opts));
                    let pdf = pdf.map(|j| {
                        j.join()
                            .unwrap_or_else(|_| Err(ExportError::Pdf("the PDF writer stopped".into())))
                    });
                    (docx, pdf)
                })
            });
            let copied = copying.join().unwrap_or_else(|_| {
                Err(StorageError::Io {
                    path: folder.clone(),
                    source: std::io::Error::other("a file writer stopped"),
                })
            });
            (copied, reports)
        });
        copied?;
        let (docx_bytes, pdf_bytes) = reports?;
        // All or nothing for the reports (PO): both are made before either
        // is written, and a failed write removes what this attempt wrote, so
        // the version number is not used up.
        let docx_bytes = docx_bytes.transpose()?;
        let pdf_bytes = pdf_bytes.transpose()?;
        let mut docx_name = String::new();
        let mut pdf_name = String::new();
        let mut glyphs = Vec::new();
        let mut written: Vec<PathBuf> = Vec::new();
        let mut write_report = |name: &str, bytes: &[u8]| -> AppResult<()> {
            let path = folder.join(name);
            match write_report_file(&path, bytes) {
                Ok(()) => {
                    written.push(path);
                    Ok(())
                }
                Err(e) => {
                    for p in &written {
                        let _ = std::fs::remove_file(p);
                    }
                    Err(e)
                }
            }
        };
        if let Some(bytes) = &docx_bytes {
            docx_name = naming::versioned(&stem, version, "docx");
            write_report(&docx_name, bytes)?;
        }
        if let Some(bytes) = &pdf_bytes {
            pdf_name = naming::versioned(&stem, version, "pdf");
            glyphs = export::pdf::missing_glyphs(&model);
            write_report(&pdf_name, bytes)?;
        }
        drop(docx_bytes);
        drop(pdf_bytes);

        self.commit(EventKind::ExportDone {
            result: run.first_export_result.unwrap_or(overall),
            version,
            folder: Some(folder.to_string_lossy().into_owned()),
            stem: Some(stem.clone()),
        })?;

        // The log (now with exportDone) describes the latest version.
        let log_src = live.join(LOG_FILE);
        let log = std::fs::read(&log_src).map_err(export::io_at(&log_src))?;
        write_file_atomic(&folder.join(LOG_FILE), &log, true)?;
        let run = self.run()?;
        let excluded: std::collections::HashSet<String> = run
            .evidence
            .iter()
            .filter(|e| !e.removed && opts.images.contains(&e.id))
            .map(|e| e.file.clone())
            .chain(opts.files.iter().cloned())
            .collect();
        // E3: older report versions here that still show a removed image.
        let older: Vec<PathBuf> = run
            .versions_with_removed_images()
            .into_iter()
            .filter(|v| *v < version)
            .flat_map(|v| {
                stems
                    .iter()
                    .flat_map(|st| ["docx", "pdf"].map(|ext| (st, ext)))
                    .map(|(st, ext)| folder.join(naming::versioned(st, v, ext)))
                    .collect::<Vec<_>>()
            })
            .filter(|p| p.is_file())
            .collect();
        let finish = FinishExport {
            folder,
            version,
            excluded,
            docx_name,
            pdf_name,
            warning,
            glyphs,
        };
        if opts.prompt_trash && !older.is_empty() {
            let id = Uuid::new_v4();
            let mut v = self.export_view(&finish, 0)?;
            v.trash_prompt = Some(TrashPrompt {
                count: older.len(),
                paths: older.iter().map(|p| p.display().to_string()).collect(),
                has_trash: export::has_trash(&finish.folder),
            });
            v.export_id = Some(id);
            let guard = self.busy.try_take(&run.header.id.to_string());
            self.pending_export = Some(PendingExport {
                id,
                run_id: run.header.id,
                paths: older,
                finish,
                _guard: guard,
            });
            return Ok(ExportResult::Done(Box::new(v)));
        }
        self.finish_export(finish)
    }

    /// `export_trash_answer {exportId, choice}` (E3, K-R2 item 10): move the
    /// older reports to the Trash (`trash`), delete them (`delete`, for a
    /// drive with no Trash) or keep them (`keep`); then write the manifest once.
    pub(crate) fn export_trash_answer(&mut self, export_id: &str, choice: &str) -> AppResult<ExportResult> {
        let id = Uuid::parse_str(export_id).map_err(|_| AppError::Other(EXPORT_GONE.into()))?;
        if !matches!(choice, "trash" | "delete" | "keep") {
            return Err(AppError::Other(format!("Unknown choice {choice:?}.")));
        }
        let p = match self.pending_export.take() {
            Some(p) if p.id == id => p,
            other => {
                self.pending_export = other;
                return Err(AppError::Other(EXPORT_GONE.into()));
            }
        };
        if self.run()?.header.id != p.run_id {
            let run_id = p.run_id.to_string();
            return self.with_run(&run_id, move |e| e.answer_trash(p, choice));
        }
        self.answer_trash(p, choice)
    }

    fn answer_trash(&mut self, p: PendingExport, choice: &str) -> AppResult<ExportResult> {
        if choice != "keep" {
            // A crash between the moves and the manifest is finished on the next start.
            export::write_trash_marker(&p.finish.folder, &p.paths)?;
            for path in &p.paths {
                let gone = if choice == "trash" {
                    (self.trasher)(path)
                        .map_err(|e| AppError::Other(format!("Could not move {} to the Trash: {e}", path.display())))
                } else {
                    std::fs::remove_file(path).map_err(|e| AppError::Other(format!("{}: {e}", path.display())))
                };
                if let Err(e) = gone {
                    // Nothing half-done is hidden: keep what is left and say why.
                    let _ = std::fs::remove_file(p.finish.folder.join(export::TRASH_PENDING));
                    self.pending_export = Some(p);
                    return Err(e);
                }
            }
        }
        let out = self.finish_export(p.finish.clone());
        let _ = std::fs::remove_file(p.finish.folder.join(export::TRASH_PENDING));
        out
    }

    /// Hash the folder, write the manifest once, and clear the in-progress marker.
    fn finish_export(&mut self, f: FinishExport) -> AppResult<ExportResult> {
        let run = self.run()?;
        let manifest = export::manifest::write(&f.folder, run, f.version, &f.excluded)?;
        let marker = f.folder.join(export::IN_PROGRESS);
        // Recovery may run after the marker is already gone: that is fine.
        match std::fs::remove_file(&marker) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(export::io_at(&marker)(e).into());
            }
            _ => {}
        }
        Ok(ExportResult::Done(Box::new(
            self.export_view(&f, manifest.files.len() + 1)?,
        )))
    }

    fn export_view(&self, f: &FinishExport, files: usize) -> AppResult<ExportView> {
        let run = self.run()?;
        Ok(ExportView {
            folder: f.folder.to_string_lossy().into_owned(),
            report_name: if f.pdf_name.is_empty() {
                f.docx_name.clone()
            } else {
                f.pdf_name.clone()
            },
            docx: f.docx_name.clone(),
            pdf: f.pdf_name.clone(),
            version: f.version,
            files,
            overall: overall_word(run.overall()),
            warning: f.warning.clone(),
            trash_prompt: None,
            export_id: None,
            glyph_notice: f.glyphs.clone(),
            glyph_warning: export::pdf::glyph_warning(&f.glyphs, !f.docx_name.is_empty()),
            labels: ExportLabels {
                report: match (f.docx_name.is_empty(), f.pdf_name.is_empty()) {
                    (false, false) => "Word and PDF",
                    (true, false) => "PDF",
                    _ => "Word",
                },
            },
            run: self.view_of(run),
        })
    }
}

/// The restore notice in tester words (F12-3, F12-6): changes that could
/// not be read, changes from a newer version, and kept drafts of an active
/// run. `None` when there is nothing to say.
fn restore_notice(rec: &testmate_core::eventlog::Recovered, run: &Run) -> Option<String> {
    let changes = |n: usize| {
        if n == 1 {
            "1 change".to_string()
        } else {
            format!("{n} changes")
        }
    };
    let mut parts: Vec<String> = Vec::new();
    let n = rec.dropped_lines.len();
    if n > 0 {
        parts.push(format!(
            "Run restored after an unexpected close. {} could not be read and {} skipped; everything else is back.",
            changes(n),
            if n == 1 { "was" } else { "were" },
        ));
    }
    if rec.unknown_events > 0 {
        let n = rec.unknown_events;
        parts.push(format!(
            "{} from a newer version of Testmate {} skipped. Update Testmate to see everything in this run.",
            changes(n),
            if n == 1 { "was" } else { "were" },
        ));
    }
    if run.is_active() {
        let drafts: Vec<String> = run
            .steps
            .iter()
            .enumerate()
            .filter(|(_, s)| s.draft.as_ref().is_some_and(|d| !d.text.trim().is_empty()))
            .map(|(i, _)| (i + 1).to_string())
            .collect();
        match drafts.as_slice() {
            [] => {}
            [one] => parts.push(format!("Your unsaved note on step {one} is kept.")),
            [rest @ .., last] => parts.push(format!(
                "Your unsaved notes on steps {} and {last} are kept.",
                rest.join(", ")
            )),
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Export errors in export words with a next step (F14-4): disk full
/// says how much to free (not the capture text), and a folder that refuses
/// writes points at Settings (not the raw OS text).
fn export_error(e: AppError, root: &Path, need_mb: u64) -> AppError {
    let io = match &e {
        AppError::Export(ExportError::Io { path, source })
        | AppError::Export(ExportError::Storage(StorageError::Io { path, source }))
        | AppError::Storage(StorageError::Io { path, source }) => Some((path.as_path(), source)),
        _ => None,
    };
    let full = matches!(e, AppError::DiskFull | AppError::SaveDiskFull);
    if full || io.is_some_and(|(_, s)| crate::storage::io_disk_full(s)) {
        return ExportError::NoSpace { need_mb }.into();
    }
    // EROFS: a read-only volume.
    let refused = |s: &std::io::Error| s.kind() == std::io::ErrorKind::PermissionDenied || s.raw_os_error() == Some(30);
    if io.is_some_and(|(p, s)| refused(s) && p.starts_with(root)) {
        return ExportError::NotWritable {
            folder: root.to_path_buf(),
        }
        .into();
    }
    e
}

/// The part of an export that runs after the trash answer.
#[derive(Debug, Clone)]
pub(crate) struct FinishExport {
    folder: PathBuf,
    version: u32,
    excluded: std::collections::HashSet<String>,
    docx_name: String,
    pdf_name: String,
    warning: Option<String>,
    glyphs: Vec<export::pdf::GlyphNotice>,
}

/// `trashPrompt` of an export result (E3).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrashPrompt {
    pub count: usize,
    pub paths: Vec<String>,
    pub has_trash: bool,
}

/// `labels` of an export result (U5).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportLabels {
    /// "Word", "PDF" or "Word and PDF".
    pub report: &'static str,
}

/// The trash prompt was answered already or belongs to another export.
pub(crate) const EXPORT_GONE: &str = "That export is no longer waiting for an answer. Export again.";

/// An export waiting for the tester's answer to the trash prompt (E3).
/// The run is busy meanwhile, so it can't change under the prompt.
#[derive(Debug)]
pub(crate) struct PendingExport {
    id: Uuid,
    run_id: Uuid,
    paths: Vec<PathBuf>,
    finish: FinishExport,
    _guard: Option<BusyGuard>,
}

/// Options of an export made for a Jira upload (spec J3, J2 413 fallback).
#[derive(Debug, Clone, Default)]
pub(crate) struct ExportOptions {
    /// Images left out: a "Removed before upload" placeholder in the report.
    pub images: std::collections::HashSet<Uuid>,
    /// API and console files (relative paths) left out of the appendix.
    pub files: std::collections::HashSet<String>,
    /// Report images as JPEG 90 whatever Settings say.
    pub jpeg: bool,
    /// Offer older reports that show a removed image for the Trash (E3);
    /// the Done screen's export sets it, Jira's exports keep them.
    pub prompt_trash: bool,
}

/// A PNG data URL of an image file, at most 320 px a side. Needs no engine,
/// so `evidence_thumb` reads and scales the file without holding its lock.
pub(crate) fn thumbnail_of(path: PathBuf) -> AppResult<String> {
    let bytes = std::fs::read(&path).map_err(|source| StorageError::Io { path, source })?;
    // Evidence images are always PNG (captures and stamps write PNG).
    let img = export::decode_png(&bytes).map_err(|e| AppError::Other(e.to_string()))?;
    let small = img.thumbnail(320, 320);
    let mut out = std::io::Cursor::new(Vec::new());
    small
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| AppError::Other(e.to_string()))?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(out.into_inner())
    ))
}

/// `evidence_preview` (F13 P2-8): an image for the full-size viewer, at
/// most `max_px` on its long side. A file within the limit comes back as
/// its own PNG bytes (no decode); a larger one is scaled down and sent as
/// JPEG (quality 90). Raw bytes, never base64.
pub(crate) fn preview_of(path: PathBuf, max_px: u32) -> AppResult<Vec<u8>> {
    let bytes = std::fs::read(&path).map_err(|source| StorageError::Io { path, source })?;
    // The PNG header alone: the format-guessing reader links every enabled
    // decoder (JPEG's ~330 KB) for images the app only ever writes as PNG.
    let (w, h) = export::png_dimensions(&bytes).map_err(|_| AppError::NotPng)?;
    if w.max(h) <= max_px {
        return Ok(bytes);
    }
    let img = export::decode_png(&bytes).map_err(|e| AppError::Other(e.to_string()))?;
    let small = img
        .resize(max_px, max_px, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&small)
        .map_err(|e| AppError::Other(e.to_string()))?;
    Ok(out.into_inner())
}

/// The Removed row of a deleted step (F13-13): its name, which stays true
/// whatever is deleted or restored later.
pub(crate) fn removed_step_label(text: &str) -> String {
    match text.trim() {
        "" => "Step with no name".to_string(),
        t => format!("Step: {t}"),
    }
}

/// Parse a status word from the UI.
pub(crate) fn parse_status(s: &str) -> AppResult<StepStatus> {
    StepStatus::ALL
        .into_iter()
        .find(|st| status_word(*st) == s)
        .ok_or_else(|| AppError::Other(format!("unknown status {s}")))
}

/// Parse a Blocked category word from the UI (`environment`, `testData`…).
pub(crate) fn parse_category(s: &str) -> Option<BlockedCategory> {
    CATEGORIES.iter().find(|(_, w)| *w == s).map(|(c, _)| *c)
}

/// Write one report file (never over an existing one). Tests can make the
/// PDF write fail with [`fail_pdf_writes`].
fn write_report_file(path: &Path, bytes: &[u8]) -> AppResult<()> {
    #[cfg(test)]
    if FAIL_PDF.with(std::cell::Cell::get) && path.extension().is_some_and(|e| e == "pdf") {
        return Err(AppError::Other(format!("{}: injected write failure", path.display())));
    }
    write_file_atomic(path, bytes, false)?;
    Ok(())
}

#[cfg(test)]
thread_local! {
    static FAIL_PDF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Make PDF report writes on this thread fail (tests).
#[cfg(test)]
pub(crate) fn fail_pdf_writes(on: bool) {
    FAIL_PDF.with(|f| f.set(on));
}

#[cfg(test)]
mod tests;

/// Tests for the F04, F05, F09 and F13 review fixes.
#[cfg(test)]
mod review_fix_tests;

/// Tests for the F12 auto-save and Resume fixes.
#[cfg(test)]
mod f12_tests;

/// Tests for the F10 Fail panel fixes and the Fail severity.
#[cfg(test)]
mod f10_tests;

/// Section L (MCP) tests: actors on events, `acting`, `run-changed`, and the
/// ★ tests of P1–P3 (spec-mcp.md L-E3 §5).
#[cfg(test)]
mod agent_tests;
