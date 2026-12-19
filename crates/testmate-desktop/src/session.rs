//! App state: the open run, its event writer, and every action the UI can
//! take. Each action is checked by `testmate_core::Run`, appended to the log
//! (flushed to disk), and only then applied (PRD M7). Nothing here touches
//! a window, so the whole flow runs in tests and `--selftest`.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize, Serializer};
use testmate_core::eventlog::{read_log, EventKind, EventWriter, LOG_FILE};
use testmate_core::host::{CaptureRequest, Capturer, Clock, Storage};
use testmate_core::import::{self, ImportError, ImportReport};
use testmate_core::model::*;
use testmate_core::naming;
use testmate_core::precheck::{space_verdict, Space, DISK_FULL_MESSAGE};
use testmate_core::report::{self, Report};
use testmate_core::run::{ResultInput, RunError, RunState};
use testmate_core::timefmt::TimeStyle;

use crate::settings::{ReportImages, Settings, StampClock};
use testmate_core::Run;
use uuid::Uuid;

use crate::capture::CaptureError;
use crate::export::{self, ExportError, Renditions};
use crate::storage::{create_private_dir, sha256_hex, write_file_atomic, FsStorage, StorageError};

/// Anything an action can fail with. The UI shows the message as is.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AppError {
    #[error("{}", run_message(.0))]
    Run(#[from] RunError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("The step could not be saved, so it was not applied: {0}")]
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
    #[error("Use the format ABC-123 for the Jira key: project key, dash, number.")]
    BadJiraKey,
    #[error("That run was not found.")]
    UnknownRun,
    #[error("No such image.")]
    NoImage,
    #[error("Nothing failed or was blocked, so there is nothing to retest.")]
    NothingToRetest,
    #[error("This run has not been exported yet.")]
    NotExported,
    #[error("{0}")]
    Other(String),
}

fn run_message(e: &RunError) -> String {
    // Sentence case for the tester, from the core's message.
    let s = e.to_string();
    let mut c = s.chars();
    match c.next() {
        Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
        None => s,
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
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
    pub attempts: usize,
    pub images: Vec<ImageView>,
    /// The name or the status was corrected in Review.
    pub edited_in_review: bool,
    pub name_edited: bool,
    /// Status corrections, oldest first.
    pub changes: Vec<ChangeView>,
    /// Attached API calls (spec I4).
    pub api_calls: Vec<ApiCallView>,
    /// The attached console excerpt, relative to the run folder.
    pub console_file: Option<String>,
}

/// An attached API call on a step.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiCallView {
    pub evidence_id: Uuid,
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

/// One status correction made in Review.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChangeView {
    /// `14:32 +05:30`
    pub at: String,
    pub from: &'static str,
    pub to: &'static str,
}

/// Environment fields of Run setup.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct EnvView {
    pub base_url: String,
    pub build: String,
    pub browser: String,
    pub test_account: String,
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
}

fn s(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

/// Build the view of a run.
pub(crate) fn view(run: &Run, style: &TimeStyle) -> RunView {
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
                attempts: st.attempts.len(),
                edited_in_review: st.name_edited || !st.changes.is_empty(),
                name_edited: st.name_edited,
                changes: st
                    .changes
                    .iter()
                    .map(|c| ChangeView {
                        at: style.time(&c.at),
                        from: status_word(c.from),
                        to: status_word(c.to),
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
                    })
                    .collect(),
            }
        })
        .collect();
    let env = &run.header.environment;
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
    }
}

/// A case in the import report.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaseView {
    pub case_id: String,
    pub title: String,
    pub steps: usize,
}

/// A row that could not be imported.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BadRowView {
    pub row: usize,
    pub reason: String,
}

/// The import report for Run setup (AC-M01.N1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportView {
    pub file_name: String,
    pub cases: Vec<CaseView>,
    pub bad_rows: Vec<BadRowView>,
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
    #[serde(skip)]
    pub docx: String,
    #[serde(skip)]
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
    /// Jira state for the "Not uploaded" chip (spec J2).
    pub jira: RecentJira,
    #[serde(skip)]
    pub started_ms: i64,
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

/// The app's state behind a mutex in `tauri::State`.
/// Moves a folder to the OS Trash.
type Trasher = Box<dyn Fn(&Path) -> Result<(), String> + Send>;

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
            trasher: Box::new(|p| trash::delete(p).map_err(|e| e.to_string())),
            settings: Settings::default(),
            peek: None,
        }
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

    /// Replace "move to Trash" (tests use a temp folder and plain removal).
    #[cfg(test)]
    pub(crate) fn with_trasher(mut self, f: impl Fn(&Path) -> Result<(), String> + Send + 'static) -> Self {
        self.trasher = Box::new(f);
        self
    }

    /// Delete a run from Recent runs (F3): its export folder and its live
    /// folder go to the OS Trash. The open run is refused. Returns the new list.
    pub(crate) fn delete_run(&mut self, run_id: &str) -> AppResult<Vec<RecentRun>> {
        if self
            .active
            .as_ref()
            .is_some_and(|l| l.run.header.id.to_string() == run_id)
        {
            return Err(AppError::Other("Finish or close this run first.".into()));
        }
        let dir = self.run_dir(run_id)?;
        if !dir.is_dir() {
            return Err(AppError::UnknownRun);
        }
        let export = std::fs::read_to_string(dir.join(LOG_FILE))
            .ok()
            .and_then(|t| Run::replay(&read_log(&t).events).ok())
            .and_then(|r| r.last_export)
            .map(|e| PathBuf::from(e.folder))
            // Only a folder this run exported to: its manifest names the run.
            .filter(|f| {
                std::fs::read_to_string(f.join(testmate_core::manifest::MANIFEST_FILE))
                    .is_ok_and(|m| m.contains(run_id))
            });
        // Export folder first: if it fails, the run stays in the list.
        for folder in export.iter().chain(std::iter::once(&dir)) {
            (self.trasher)(folder)
                .map_err(|e| AppError::Other(format!("Could not move {} to the Trash: {e}", folder.display())))?;
        }
        Ok(self.list_runs())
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

    /// A default quick-run title, `untitled_<date>_<time>` (AC-M02.1).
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
        self.active.as_ref().map(|l| view(&l.run, &(self.time_style)()))
    }

    /// Log an event, then apply it (check → append → apply).
    fn commit(&mut self, kind: EventKind) -> AppResult<()> {
        let at = self.clock.now();
        let l = self.active.as_mut().ok_or(AppError::NoRun)?;
        let ev = l.writer.append(at, kind).map_err(|e| AppError::Log(e.to_string()))?;
        l.run.apply(&ev);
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

    /// Import a test case file the app opened (M1).
    pub(crate) fn import_file(&mut self, path: &Path) -> AppResult<ImportView> {
        let bytes = std::fs::read(path).map_err(|e| ImportError::Read(format!("{}: {e}", path.display())))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.import_bytes(&name, &bytes)
    }

    /// Import from bytes (tests, samples).
    pub(crate) fn import_bytes(&mut self, name: &str, bytes: &[u8]) -> AppResult<ImportView> {
        let report = import::import_bytes(name, bytes)?;
        let v = ImportView {
            file_name: name.to_string(),
            cases: report
                .cases
                .iter()
                .map(|c| CaseView {
                    case_id: c.case_id.clone(),
                    title: c.title.clone(),
                    steps: c.steps.len(),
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
        };
        self.imported = Some((name.to_string(), report));
        Ok(v)
    }

    /// Start a run from Run setup.
    pub(crate) fn start(&mut self, req: StartRequest) -> AppResult<RunView> {
        let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let jira = clean(req.jira_key);
        if jira.as_deref().is_some_and(|k| !is_jira_key(k)) {
            return Err(AppError::BadJiraKey);
        }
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
        if jira.is_some() {
            case.jira_key = jira;
        }
        let header = RunHeader {
            id: Uuid::new_v4(),
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            retest_of: None,
            quick,
            case,
            tester: req.tester.trim().to_string(),
            environment: Environment {
                os: Some(self.os.clone()).filter(|s| !s.is_empty()),
                base_url: clean(Some(req.env.base_url)),
                build: clean(Some(req.env.build)),
                browser: clean(Some(req.env.browser)),
                test_account: clean(Some(req.env.test_account)),
                ..Default::default()
            },
            source_file: source,
        };
        self.begin(header)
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
            .append(self.clock.now(), Run::start(header))
            .map_err(|e| AppError::Log(e.to_string()))?;
        let run = Run::replay(std::slice::from_ref(&first))?;
        self.active = Some(Loaded { run, writer });
        Ok(view(&self.loaded()?.run, &(self.time_style)()))
    }

    // ---- resume, recent runs ----

    fn run_dir(&self, run_id: &str) -> AppResult<PathBuf> {
        let id = Uuid::parse_str(run_id).map_err(|_| AppError::UnknownRun)?;
        Ok(self.runs_dir.join(id.to_string()))
    }

    /// Open a run from disk (Resume or Review). A damaged line is dropped,
    /// the log is repaired so new lines append cleanly, and the tester is
    /// told what was recovered (AC-M07.N1).
    pub(crate) fn open(&mut self, run_id: &str) -> AppResult<RunView> {
        if let Some(l) = &self.active {
            if l.run.header.id.to_string() == run_id {
                return Ok(view(&l.run, &(self.time_style)()));
            }
        }
        let dir = self.run_dir(run_id)?;
        let mut storage = FsStorage::new(&dir);
        let text = storage.read_to_string(LOG_FILE)?.ok_or(AppError::UnknownRun)?;
        let rec = read_log(&text);
        let run = Run::replay(&rec.events)?;
        let mut recovered = None;
        if !rec.dropped_lines.is_empty() || !text.ends_with('\n') {
            let good: String = text
                .lines()
                .enumerate()
                .filter(|(i, l)| !l.trim().is_empty() && !rec.dropped_lines.contains(&(i + 1)))
                .map(|(_, l)| format!("{l}\n"))
                .collect();
            storage.write_atomic(LOG_FILE, good.as_bytes())?;
        }
        if !rec.dropped_lines.is_empty() {
            let lines: Vec<String> = rec.dropped_lines.iter().map(ToString::to_string).collect();
            let n = rec.dropped_lines.len();
            recovered = Some(format!(
                "{n} damaged line{} {} dropped when the run was restored (line {}); {} saved actions before it are back.",
                if n == 1 { "" } else { "s" },
                if n == 1 { "was" } else { "were" },
                lines.join(", "),
                rec.events.len()
            ));
        }
        if rec.unknown_events > 0 {
            let n = rec.unknown_events;
            let note = format!(
                "{n} saved action{} from a newer version of the app {} skipped. Update the app to see everything in this run.",
                if n == 1 { "" } else { "s" },
                if n == 1 { "was" } else { "were" },
            );
            recovered = Some(match recovered {
                Some(r) => format!("{r} {note}"),
                None => note,
            });
        }
        let writer = EventWriter::new(storage, run.last_seq + 1);
        self.active = Some(Loaded { run, writer });
        let mut v = view(&self.loaded()?.run, &(self.time_style)());
        v.notice = recovered;
        Ok(v)
    }

    /// Every run in the live-runs folder, newest first.
    pub(crate) fn list_runs(&self) -> Vec<RecentRun> {
        let Ok(rd) = std::fs::read_dir(&self.runs_dir) else {
            return Vec::new();
        };
        let style = (self.time_style)();
        let mut out: Vec<RecentRun> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                Uuid::parse_str(&name).ok()?;
                let text = std::fs::read_to_string(e.path().join(LOG_FILE)).ok()?;
                let run = Run::replay(&read_log(&text).events).ok()?;
                let state = if run.last_export.is_some() {
                    "exported"
                } else if run.is_active() {
                    "active"
                } else {
                    "ended"
                };
                Some(RecentRun {
                    run_id: run.header.id,
                    case_id: run.header.case.case_id.clone(),
                    title: run.header.case.title.clone(),
                    started_at: style.date_time(&run.started_at),
                    steps: run.steps.len(),
                    screenshots: run.image_count(),
                    reports: run.report_version,
                    jira: RecentJira::of(&run),
                    state,
                    overall: (!run.is_active()).then(|| overall_word(run.overall())),
                    started_ms: run.started_at.utc_ms,
                })
            })
            .collect();
        out.sort_by_key(|r| std::cmp::Reverse(r.started_ms));
        out
    }

    /// A run by ID: the open one, else read from disk.
    pub(crate) fn load_run(&self, run_id: &str) -> AppResult<Run> {
        if let Some(l) = &self.active {
            if l.run.header.id.to_string() == run_id {
                return Ok(l.run.clone());
            }
        }
        let dir = self.run_dir(run_id)?;
        let text = std::fs::read_to_string(dir.join(LOG_FILE)).map_err(|_| AppError::UnknownRun)?;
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

    /// Log a Jira upload in a run's session.jsonl (spec J2 step 5).
    pub(crate) fn log_jira_upload(&mut self, run_id: &str, kind: EventKind) -> AppResult<()> {
        self.with_run(run_id, |e| e.commit(kind))
    }

    /// Let `evidence_thumb` also read images of this run (the privacy check
    /// from Home shows a run that is not open).
    pub(crate) fn set_peek(&mut self, run_id: Option<String>) {
        self.peek = run_id;
    }

    /// Drop the open run from memory (Home); its files stay.
    pub(crate) fn close(&mut self) {
        self.active = None;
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
                let text = std::fs::read_to_string(dir.join(LOG_FILE)).map_err(|_| AppError::UnknownRun)?;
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
            let run = self.run()?;
            let n = run.steps.len() + 1;
            let after = run.current_step().map(|s| s.step_id);
            let kind = run.add_step(after, format!("Step {n}"))?;
            self.commit(kind)?;
        }
        let step_id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        let mut previous = self.run()?.images_of(step_id).last().map(|e| e.sha256.clone());
        let mut first: Option<(Uuid, Option<Uuid>)> = None;
        let mut figs = Vec::new();
        let mut mostly_black = false;
        for img in images {
            let (attempt, k) = self.run()?.next_image(step_id)?;
            let rel = naming::image_name(&step_id, k);
            let prev_id = self.run()?.images_of(step_id).last().map(|e| e.id);
            let l = self.active.as_mut().ok_or(AppError::NoRun)?;
            mostly_black |= img.mostly_black;
            let sha256 = l.writer.storage_mut().write_new_hashed(&rel, &img.png)?;
            let id = Uuid::new_v4();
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
            run: view(run, &(self.time_style)()),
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
        let id = Self::step_uuid(step_id)?;
        if calls.is_empty() && console.is_none() {
            return Err(AppError::Other("Choose at least one call to attach.".into()));
        }
        let style = (self.time_style)();
        let now = self.clock.now();
        for c in calls {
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
            let entries = testmate_core::api::console_window(ring, from, to);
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
        Ok(view(self.run()?, &style))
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
        })?;
        self.commit(ev)
    }

    fn step_uuid(s: &str) -> AppResult<Uuid> {
        Uuid::parse_str(s).map_err(|_| RunError::NoSuchStep.into())
    }

    /// Pass / Fail / Blocked / Skip (AC-M06.1). Errors come from the core.
    /// `step_edit`: set a step name (Quick-run bar or Review). Empty text
    /// falls back to "Step N" in a Quick run and is refused otherwise.
    pub(crate) fn edit_step(&mut self, step_id: &str, text: &str) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let run = self.run()?;
        let mut text = text.trim().to_string();
        if text.is_empty() && run.header.quick {
            let n = run
                .steps
                .iter()
                .position(|s| s.step_id == id)
                .ok_or(RunError::NoSuchStep)?;
            text = format!("Step {}", n + 1);
        }
        let kind = run.set_step_text(id, text)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// `review_set_status`: correct a status in Review (same rules as Pass/Fail/…).
    pub(crate) fn correct_status(
        &mut self,
        step_id: &str,
        status: StepStatus,
        input: ResultInput,
    ) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.correct_status(id, status, input)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    pub(crate) fn set_status(&mut self, step_id: &str, status: StepStatus, input: ResultInput) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.set_status(id, status, input)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// Retry step (AC-M06.3).
    pub(crate) fn retry_step(&mut self) -> AppResult<RunView> {
        let id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        let kind = self.run()?.retry_step(id)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// `run_add_step` with an optional `afterStepId` (Review "＋ Add a step
    /// here"). An ended run is reopened first.
    pub(crate) fn add_step_after(&mut self, text: &str, after_step_id: Option<&str>) -> AppResult<RunView> {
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
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// ‹ › navigation.
    pub(crate) fn navigate(&mut self, index: usize) -> AppResult<RunView> {
        let kind = self.run()?.navigate(index)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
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
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// Finish run (before the last step it works as Stop run).
    /// `run_reopen`: continue testing an ended run. The cursor goes to the
    /// first Not run step; when there is none, an empty step is added after
    /// the last one.
    pub(crate) fn reopen(&mut self) -> AppResult<RunView> {
        let kind = self.run()?.reopen()?;
        self.commit(kind)?;
        let run = self.run()?;
        let kind = match run.steps.iter().position(|s| s.status() == StepStatus::NotRun) {
            Some(i) => run.navigate(i)?,
            None => run.add_step(run.steps.last().map(|s| s.step_id), String::new())?,
        };
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// `step_delete`: delete a step in Review (F2); its images leave the run.
    pub(crate) fn delete_step(&mut self, step_id: &str) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.delete_step(id)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
    }

    pub(crate) fn finish(&mut self) -> AppResult<RunView> {
        // Check first, so a refused Finish deletes nothing.
        self.run()?.finish()?;
        // G4: a Quick run drops empty placeholder steps (Not run, no images).
        let run = self.run()?;
        let empty: Vec<Uuid> = if run.header.quick {
            run.steps
                .iter()
                .filter(|s| s.status() == StepStatus::NotRun && run.images_of(s.step_id).next().is_none())
                .map(|s| s.step_id)
                .collect()
        } else {
            Vec::new()
        };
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
            let mut v = view(self.run()?, &(self.time_style)());
            v.notice = Some(format!(
                "Removed {removed} empty step{}",
                if removed == 1 { "" } else { "s" }
            ));
            return Ok(v);
        }
        Ok(view(self.run()?, &(self.time_style)()))
    }

    /// Remove an image in Review; the file stays (EC-7.01).
    pub(crate) fn remove_image(&mut self, evidence_id: &str) -> AppResult<RunView> {
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let kind = self.run()?.remove_evidence(id)?;
        self.commit(kind)?;
        Ok(view(self.run()?, &(self.time_style)()))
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
                let run_id = self.peek.as_deref().ok_or(AppError::NoImage)?;
                let run = self.load_run(run_id)?;
                let e = run.evidence.iter().find(|e| e.id == id).ok_or(AppError::NoImage)?;
                FsStorage::new(self.run_dir(run_id)?).resolve(&e.file)?
            }
        })
    }

    /// Retest failed cases: a new run linked to this one (Glossary: Retest).
    pub(crate) fn retest(&mut self) -> AppResult<RunView> {
        let header = self
            .run()?
            .retest_header(Uuid::new_v4())
            .ok_or(AppError::NothingToRetest)?;
        self.begin(header)
    }

    // ---- export ----

    /// Export the open run (M8). With Not run steps and no confirm, asks
    /// first (AC-M08.N1). A re-export is a new report version (`_v2`) in the
    /// same folder with the same stem (AC-M13.R5).
    pub(crate) fn export(&mut self, confirm_not_run: bool) -> AppResult<ExportResult> {
        self.export_with(confirm_not_run, &ExportOptions::default())
    }

    /// Export with Jira options: images and API/console files left out
    /// (placeholders, `excludedFromUpload`), or report images as JPEG (413 fallback).
    pub(crate) fn export_with(&mut self, confirm_not_run: bool, opts: &ExportOptions) -> AppResult<ExportResult> {
        let not_run = self.run()?.count(StepStatus::NotRun);
        if not_run > 0 && !confirm_not_run {
            return Ok(ExportResult::NeedsConfirm {
                needs_confirm: NotRunCount { not_run },
            });
        }
        let root = self.output_root();
        std::fs::create_dir_all(&root).map_err(|e| ExportError::Io {
            path: root.clone(),
            source: e,
        })?;
        let warning = self.check_space(&root)?;
        let (want_docx, want_pdf) = (self.settings.format_docx, self.settings.format_pdf);
        let jpeg = opts.jpeg || self.settings.report_image_format == ReportImages::Jpeg90;
        let l = self.loaded()?;
        let run = l.run.clone();
        let live = l.dir().to_path_buf();

        // Folder and stem: fixed at the first export.
        let overall = run.overall();
        let (folder, stem) = match &run.last_export {
            Some(info) => {
                let f = PathBuf::from(&info.folder);
                std::fs::create_dir_all(&f).map_err(export::io_at(&f))?;
                (f, info.stem.clone())
            }
            None => {
                let (rel, stem) = self.run_names(&run, overall)?;
                (export::create_run_folder(&root, &rel)?, stem)
            }
        };
        // Report version; an existing file (for example open in Word) moves to the next one (EC-8.02).
        let mut version = run.report_version + 1;
        while folder.join(naming::versioned(&stem, version, "docx")).exists()
            || folder.join(naming::versioned(&stem, version, "pdf")).exists()
        {
            version += 1;
        }

        // Originals: verified against the capture checksum, copied byte for byte.
        let out = FsStorage::new(&folder);
        let mut images = Vec::new();
        let mut consoles = export::Consoles::new();
        for e in run.evidence.iter().filter(|e| !e.removed) {
            let src = FsStorage::new(&live).resolve(&e.file)?;
            let bytes = std::fs::read(&src).map_err(export::io_at(&src))?;
            if sha256_hex(&bytes) != e.sha256 {
                return Err(ExportError::Integrity(e.file.clone()).into());
            }
            let dst = out.resolve(&e.file)?;
            if !dst.exists() {
                write_file_atomic(&dst, &bytes, false)?;
            }
            if e.kind == EvidenceKind::Console {
                consoles.insert(e.id, String::from_utf8_lossy(&bytes).into_owned());
            }
            if e.is_image() {
                let opts = export::RenditionOptions {
                    stamp: self.stamp_text(&e.captured_at),
                    jpeg,
                };
                images.push((e.id, e.file.as_str(), bytes, opts));
            }
        }
        // A stamp means decode, draw and encode each image: done on all cores.
        let renditions: Renditions = export::renditions(images)?;

        let mut model = Report::from_run(&run, self.clock.now(), version, &(self.time_style)());
        model.withhold(&opts.images, &opts.files);
        let mut docx_name = String::new();
        let mut pdf_name = String::new();
        if want_docx {
            docx_name = naming::versioned(&stem, version, "docx");
            write_file_atomic(
                &folder.join(&docx_name),
                &export::docx::render(&model, &renditions, &consoles, jpeg)?,
                false,
            )?;
        }
        if want_pdf {
            pdf_name = naming::versioned(&stem, version, "pdf");
            write_file_atomic(
                &folder.join(&pdf_name),
                &export::pdf::render(&model, &renditions, &consoles, jpeg)?,
                false,
            )?;
        }

        self.commit(EventKind::ExportDone {
            result: run.first_export_result.unwrap_or(overall),
            version,
            folder: Some(folder.to_string_lossy().into_owned()),
            stem: Some(stem),
        })?;

        // The log (now with exportDone) and the manifest describe the latest version.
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
        let manifest = export::manifest::write(&folder, run, version, &excluded)?;

        Ok(ExportResult::Done(Box::new(ExportView {
            folder: folder.to_string_lossy().into_owned(),
            report_name: if pdf_name.is_empty() {
                docx_name.clone()
            } else {
                pdf_name.clone()
            },
            docx: docx_name,
            pdf: pdf_name,
            version,
            files: manifest.files.len() + 1,
            overall: overall_word(run.overall()),
            warning,
            run: view(run, &(self.time_style)()),
        })))
    }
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

#[cfg(test)]
mod tests;
