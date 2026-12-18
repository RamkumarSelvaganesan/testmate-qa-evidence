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
use testmate_core::{timefmt, Run};
use uuid::Uuid;

use crate::capture::CaptureError;
use crate::export::{self, ExportError, Renditions};
use crate::storage::{create_private_dir, sha256_hex, write_file_atomic, FsStorage, StorageError};

/// Anything an action can fail with. The UI shows the message as is.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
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
pub type AppResult<T> = Result<T, AppError>;

// ---------------------------------------------------------------- views
// Shapes follow docs/dev/ipc-contract.md. Fields marked `serde(skip)` are
// for Rust callers (tests, selftest) and never reach the UI.

/// Contract word for a step status.
pub fn status_word(s: StepStatus) -> &'static str {
    match s {
        StepStatus::Pass => "pass",
        StepStatus::Fail => "fail",
        StepStatus::Blocked => "blocked",
        StepStatus::Skipped => "skipped",
        StepStatus::NotRun => "notRun",
    }
}

/// Contract word for an overall result.
pub fn overall_word(o: OverallResult) -> &'static str {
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
pub fn category_word(c: BlockedCategory) -> Option<&'static str> {
    CATEGORIES.iter().find(|(k, _)| *k == c).map(|(_, w)| *w)
}

/// One image as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageView {
    pub evidence_id: Uuid,
    /// `Fig 3.2`
    pub fig: String,
    /// `Fig 3.2 · 14:41:08 +05:30`
    pub caption: String,
}

/// One step as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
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
}

/// One status correction made in Review.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeView {
    /// `14:32 +05:30`
    pub at: String,
    pub from: &'static str,
    pub to: &'static str,
}

/// Environment fields of Run setup.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnvView {
    pub base_url: String,
    pub build: String,
    pub browser: String,
    pub test_account: String,
}

/// The open run.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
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
    /// Display times (`14:32 +05:30`) the run was reopened, oldest first.
    pub reopened_at: Vec<String>,
    #[serde(skip)]
    pub finished: bool,
}

fn s(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

/// Build the view of a run.
pub fn view(run: &Run) -> RunView {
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
                        at: timefmt::hm_with_offset(&c.at),
                        from: status_word(c.from),
                        to: status_word(c.to),
                    })
                    .collect(),
                images: run
                    .images_of(st.step_id)
                    .enumerate()
                    .map(|(k, e)| ImageView {
                        evidence_id: e.id,
                        fig: format!("Fig {}.{}", i + 1, k + 1),
                        caption: format!(
                            "Fig {}.{} · {}",
                            i + 1,
                            k + 1,
                            timefmt::time_with_offset(&e.captured_at)
                        ),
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
        reopened_at: run.reopened_at.iter().map(timefmt::hm_with_offset).collect(),
        finished: run.state == RunState::Finished,
    }
}

/// A case in the import report.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseView {
    pub case_id: String,
    pub title: String,
    pub steps: usize,
}

/// A row that could not be imported.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BadRowView {
    pub row: usize,
    pub reason: String,
}

/// The import report for Run setup (AC-M01.N1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportView {
    pub file_name: String,
    pub cases: Vec<CaseView>,
    pub bad_rows: Vec<BadRowView>,
}

/// `run_start` arguments. Paths never come from the UI; a case is picked by
/// its ID in the file the app opened. `caseId: null` is a Quick run.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartRequest {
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
pub struct CaptureOutcome {
    pub run: RunView,
    /// `Saved Fig 2.1`
    pub toast: String,
    /// Low-disk warning, if any.
    pub warning: Option<String>,
    /// `2.1`
    #[serde(skip)]
    pub fig: String,
}

/// Files written by an export.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportView {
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
pub struct NotRunCount {
    pub not_run: usize,
}

/// Export answer: a confirm prompt for Not run steps, or the files.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ExportResult {
    /// AC-M08.N1: the tester must confirm.
    #[serde(rename_all = "camelCase")]
    NeedsConfirm { needs_confirm: NotRunCount },
    /// Files were written.
    Done(Box<ExportView>),
}

/// One row of Recent runs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentRun {
    pub run_id: Uuid,
    pub case_id: String,
    pub title: String,
    /// `18 Dec 2026 14:05 +05:30`
    pub started_at: String,
    pub state: &'static str,
    pub overall: Option<&'static str>,
    #[serde(skip)]
    pub started_ms: i64,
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
pub fn free_space_of(path: &Path) -> Option<u64> {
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
pub struct Engine {
    runs_dir: PathBuf,
    results_dir: PathBuf,
    clock: Box<dyn Clock + Send>,
    os: String,
    free_space: FreeSpace,
    imported: Option<(String, ImportReport)>,
    active: Option<Loaded>,
}

impl Engine {
    /// Live runs go in `runs_dir`; exports in `results_dir`.
    pub fn new(runs_dir: PathBuf, results_dir: PathBuf, clock: Box<dyn Clock + Send>, os: String) -> Self {
        Engine {
            runs_dir,
            results_dir,
            clock,
            os,
            free_space: Box::new(free_space_of),
            imported: None,
            active: None,
        }
    }

    /// Replace the free-space probe (tests mock it).
    #[cfg(test)]
    pub fn with_free_space(mut self, f: impl Fn(&Path) -> Option<u64> + Send + 'static) -> Self {
        self.free_space = Box::new(f);
        self
    }

    /// The results folder.
    pub fn results_dir(&self) -> &Path {
        &self.results_dir
    }

    /// A default quick-run title, `untitled_<date>_<time>` (AC-M02.1).
    pub fn quick_title(&self) -> String {
        let now = self.clock.now();
        format!("untitled_{}_{}", timefmt::date(&now), timefmt::hhmm(&now))
    }

    fn loaded(&self) -> AppResult<&Loaded> {
        self.active.as_ref().ok_or(AppError::NoRun)
    }

    fn run(&self) -> AppResult<&Run> {
        Ok(&self.loaded()?.run)
    }

    /// The open run, if any.
    pub fn current(&self) -> Option<RunView> {
        self.active.as_ref().map(|l| view(&l.run))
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
    pub fn import_file(&mut self, path: &Path) -> AppResult<ImportView> {
        let bytes = std::fs::read(path).map_err(|e| ImportError::Read(format!("{}: {e}", path.display())))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.import_bytes(&name, &bytes)
    }

    /// Import from bytes (tests, samples).
    pub fn import_bytes(&mut self, name: &str, bytes: &[u8]) -> AppResult<ImportView> {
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
    pub fn start(&mut self, req: StartRequest) -> AppResult<RunView> {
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
        Ok(view(&self.loaded()?.run))
    }

    // ---- resume, recent runs ----

    fn run_dir(&self, run_id: &str) -> AppResult<PathBuf> {
        let id = Uuid::parse_str(run_id).map_err(|_| AppError::UnknownRun)?;
        Ok(self.runs_dir.join(id.to_string()))
    }

    /// Open a run from disk (Resume or Review). A damaged line is dropped,
    /// the log is repaired so new lines append cleanly, and the tester is
    /// told what was recovered (AC-M07.N1).
    pub fn open(&mut self, run_id: &str) -> AppResult<RunView> {
        if let Some(l) = &self.active {
            if l.run.header.id.to_string() == run_id {
                return Ok(view(&l.run));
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
        let writer = EventWriter::new(storage, run.last_seq + 1);
        self.active = Some(Loaded { run, writer });
        let mut v = view(&self.loaded()?.run);
        v.notice = recovered;
        Ok(v)
    }

    /// Every run in the live-runs folder, newest first.
    pub fn list_runs(&self) -> Vec<RecentRun> {
        let Ok(rd) = std::fs::read_dir(&self.runs_dir) else {
            return Vec::new();
        };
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
                    started_at: timefmt::display(&run.started_at),
                    state,
                    overall: (!run.is_active()).then(|| overall_word(run.overall())),
                    started_ms: run.started_at.utc_ms,
                })
            })
            .collect();
        out.sort_by_key(|r| std::cmp::Reverse(r.started_ms));
        out
    }

    /// Drop the open run from memory (Home); its files stay.
    pub fn close(&mut self) {
        self.active = None;
    }

    /// Output folder and latest PDF of the open run.
    pub fn output_of_current(&self) -> AppResult<(PathBuf, PathBuf)> {
        let id = self.run()?.header.id.to_string();
        self.output_of(&id)
    }

    /// Output folder and latest PDF of a run, for Open folder / Open report.
    pub fn output_of(&self, run_id: &str) -> AppResult<(PathBuf, PathBuf)> {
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
        Ok((folder, pdf))
    }

    // ---- the capture loop ----

    /// Capture one image for the current step (M5). In a quick run a
    /// capture with no current step first adds a step (AC-M02.2).
    pub fn capture<C: Capturer<Error = CaptureError>>(&mut self, cap: &mut C) -> AppResult<CaptureOutcome> {
        let (dir, quick) = {
            let l = self.loaded()?;
            if !l.run.is_active() {
                return Err(RunError::Ended.into());
            }
            if !l.run.header.quick && l.run.current_step().is_none() {
                return Err(RunError::NoSuchStep.into());
            }
            (l.dir().to_path_buf(), l.run.header.quick)
        };
        let warning = self.check_space(&dir)?;
        let img = cap
            .capture(&CaptureRequest {
                mode: CaptureMode::FullScreen,
                delay_ms: 0,
                region: None,
            })?
            .into_iter()
            .next()
            .ok_or(CaptureError::NoMonitor)?;
        if quick && self.run()?.needs_step_for_capture() {
            let run = self.run()?;
            let n = run.steps.len() + 1;
            let after = run.current_step().map(|s| s.step_id);
            let kind = run.add_step(after, format!("Step {n}"))?;
            self.commit(kind)?;
        }
        let step_id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        let (attempt, k) = self.run()?.next_image(step_id)?;
        let rel = naming::image_name(&step_id, k);
        let l = self.active.as_mut().ok_or(AppError::NoRun)?;
        let sha256 = l.writer.storage_mut().write_new_hashed(&rel, &img.png)?;
        let id = Uuid::new_v4();
        let kind = l.run.add_evidence(Evidence {
            id,
            step_id,
            attempt,
            file: rel,
            kind: EvidenceKind::Screenshot,
            captured_at: img.shutter,
            mode: Some(CaptureMode::FullScreen),
            display_id: Some(img.display_id).filter(|d| !d.is_empty()),
            rect: Some(img.rect),
            scale: Some(img.scale),
            sha256,
            imported: false,
            import_source: None,
            removed: false,
            excluded_from_upload: false,
        })?;
        self.commit(kind)?;
        let run = self.run()?;
        let fig = run.figure_of(id).map_or_else(String::new, |(n, k)| format!("{n}.{k}"));
        Ok(CaptureOutcome {
            run: view(run),
            toast: format!("Saved Fig {fig}"),
            warning,
            fig,
        })
    }

    fn step_uuid(s: &str) -> AppResult<Uuid> {
        Uuid::parse_str(s).map_err(|_| RunError::NoSuchStep.into())
    }

    /// Pass / Fail / Blocked / Skip (AC-M06.1). Errors come from the core.
    /// `step_edit`: set a step name (Quick-run bar or Review). Empty text
    /// falls back to "Step N" in a Quick run and is refused otherwise.
    pub fn edit_step(&mut self, step_id: &str, text: &str) -> AppResult<RunView> {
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
        Ok(view(self.run()?))
    }

    /// `review_set_status`: correct a status in Review (same rules as Pass/Fail/…).
    pub fn correct_status(&mut self, step_id: &str, status: StepStatus, input: ResultInput) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.correct_status(id, status, input)?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    pub fn set_status(&mut self, step_id: &str, status: StepStatus, input: ResultInput) -> AppResult<RunView> {
        let id = Self::step_uuid(step_id)?;
        let kind = self.run()?.set_status(id, status, input)?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    /// Retry step (AC-M06.3).
    pub fn retry_step(&mut self) -> AppResult<RunView> {
        let id = self.run()?.current_step().ok_or(RunError::NoSuchStep)?.step_id;
        let kind = self.run()?.retry_step(id)?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    /// `run_add_step` with an optional `afterStepId` (Review "＋ Add a step
    /// here"). An ended run is reopened first.
    pub fn add_step_after(&mut self, text: &str, after_step_id: Option<&str>) -> AppResult<RunView> {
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
        Ok(view(self.run()?))
    }

    /// ‹ › navigation.
    pub fn navigate(&mut self, index: usize) -> AppResult<RunView> {
        let kind = self.run()?.navigate(index)?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    /// Stop run, from the bar (None) or from the Fail panel (the failed
    /// step's 1-based number).
    pub fn stop(&mut self, from_fail_at: Option<usize>) -> AppResult<RunView> {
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
        Ok(view(self.run()?))
    }

    /// Finish run (before the last step it works as Stop run).
    /// `run_reopen`: continue testing an ended run. The cursor goes to the
    /// first Not run step; when there is none, an empty step is added after
    /// the last one.
    pub fn reopen(&mut self) -> AppResult<RunView> {
        let kind = self.run()?.reopen()?;
        self.commit(kind)?;
        let run = self.run()?;
        let kind = match run.steps.iter().position(|s| s.status() == StepStatus::NotRun) {
            Some(i) => run.navigate(i)?,
            None => run.add_step(run.steps.last().map(|s| s.step_id), String::new())?,
        };
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    pub fn finish(&mut self) -> AppResult<RunView> {
        let kind = self.run()?.finish()?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    /// Remove an image in Review; the file stays (EC-7.01).
    pub fn remove_image(&mut self, evidence_id: &str) -> AppResult<RunView> {
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let kind = self.run()?.remove_evidence(id)?;
        self.commit(kind)?;
        Ok(view(self.run()?))
    }

    /// A small PNG data URL of an image, for Review (CSP allows `data:`).
    pub fn thumbnail(&self, evidence_id: &str) -> AppResult<String> {
        let id = Uuid::parse_str(evidence_id).map_err(|_| AppError::NoImage)?;
        let l = self.loaded()?;
        let e = l.run.evidence.iter().find(|e| e.id == id).ok_or(AppError::NoImage)?;
        let path = l.writer.storage().resolve(&e.file)?;
        let bytes = std::fs::read(&path).map_err(|source| StorageError::Io { path, source })?;
        let img = image::load_from_memory(&bytes).map_err(|e| AppError::Other(e.to_string()))?;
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

    /// Retest failed cases: a new run linked to this one (Glossary: Retest).
    pub fn retest(&mut self) -> AppResult<RunView> {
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
    pub fn export(&mut self, confirm_not_run: bool) -> AppResult<ExportResult> {
        let not_run = self.run()?.count(StepStatus::NotRun);
        if not_run > 0 && !confirm_not_run {
            return Ok(ExportResult::NeedsConfirm {
                needs_confirm: NotRunCount { not_run },
            });
        }
        std::fs::create_dir_all(&self.results_dir).map_err(|e| ExportError::Io {
            path: self.results_dir.clone(),
            source: e,
        })?;
        let warning = self.check_space(&self.results_dir)?;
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
                let (rel, stem) = report::default_names(&run, overall).map_err(ExportError::from)?;
                (export::create_run_folder(&self.results_dir, &rel)?, stem)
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
        let mut renditions = Renditions::new();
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
            renditions.insert(e.id, export::rendition(&e.file, &bytes)?);
        }

        let model = Report::from_run(&run, self.clock.now(), version);
        let docx_name = naming::versioned(&stem, version, "docx");
        let pdf_name = naming::versioned(&stem, version, "pdf");
        write_file_atomic(
            &folder.join(&docx_name),
            &export::docx::render(&model, &renditions)?,
            false,
        )?;
        write_file_atomic(
            &folder.join(&pdf_name),
            &export::pdf::render(&model, &renditions)?,
            false,
        )?;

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
        let manifest = export::manifest::write(&folder, run, version)?;

        Ok(ExportResult::Done(Box::new(ExportView {
            folder: folder.to_string_lossy().into_owned(),
            report_name: pdf_name.clone(),
            docx: docx_name,
            pdf: pdf_name,
            version,
            files: manifest.files.len() + 1,
            overall: overall_word(run.overall()),
            warning,
            run: view(run),
        })))
    }
}

/// Parse a status word from the UI.
pub fn parse_status(s: &str) -> AppResult<StepStatus> {
    StepStatus::ALL
        .into_iter()
        .find(|st| status_word(*st) == s)
        .ok_or_else(|| AppError::Other(format!("unknown status {s}")))
}

/// Parse a Blocked category word from the UI (`environment`, `testData`…).
pub fn parse_category(s: &str) -> Option<BlockedCategory> {
    CATEGORIES.iter().find(|(_, w)| *w == s).map(|(c, _)| *c)
}

#[cfg(test)]
mod tests;
