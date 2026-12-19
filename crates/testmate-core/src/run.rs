//! One run: commands are checked here, turned into events, written to the
//! log by the caller, then applied. Replaying the log rebuilds the same run.

use uuid::Uuid;

use crate::eventlog::{Event, EventKind};
use crate::model::*;
use crate::result::overall_result;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunError {
    #[error("the run has ended")]
    Ended,
    #[error("no such step")]
    NoSuchStep,
    #[error("{0} needs an actual result")]
    ActualRequired(&'static str),
    #[error("Blocked needs a reason category")]
    CategoryRequired,
    #[error("Skipped needs a reason")]
    ReasonRequired,
    #[error("Not run cannot be set by hand")]
    NotRunByHand,
    #[error("finish needs at least one capture in a quick run")]
    QuickRunEmpty,
    #[error("the log does not start with runStarted")]
    NoHeader,
    #[error("no such evidence")]
    NoSuchEvidence,
    #[error("there is no step {0}")]
    NoSuchIndex(usize),
    #[error("a run needs at least one step")]
    LastStep,
    #[error("the run is still active")]
    StillActive,
    #[error("a step needs a name")]
    EmptyStepText,
}

/// Where the first export wrote the report, reused by later report versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportInfo {
    /// Absolute output folder of the run.
    pub folder: String,
    /// File stem fixed at the first export, for example `TC-014_Place-an-order_Failed_2026-12-18_1441`.
    pub stem: String,
}

/// One upload of a report version to Jira (spec J2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JiraUpload {
    pub issue_key: String,
    pub report_version: u32,
    pub attachment_ids: Vec<String>,
    pub comment_id: Option<String>,
}

/// A step deleted in Review, kept for the report audit.
#[derive(Debug, Clone, PartialEq)]
pub struct DeletedStep {
    pub text: String,
    pub at: Stamp,
    /// Images that left the run with it.
    pub images: usize,
}

/// Run lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Active,
    Stopped,
    Finished,
}

/// One run rebuilt from its events.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub header: RunHeader,
    /// Time of the `runStarted` event.
    pub started_at: Stamp,
    /// Time the run was stopped or finished.
    pub ended_at: Option<Stamp>,
    /// Folder and stem of the first export, once there is one.
    pub last_export: Option<ExportInfo>,
    pub steps: Vec<Step>,
    pub evidence: Vec<Evidence>,
    pub cursor: usize,
    pub state: RunState,
    pub first_export_result: Option<OverallResult>,
    pub report_version: u32,
    /// A step name, status or image changed after the last export.
    pub changed_since_export: bool,
    /// Times the run was reopened after it ended, oldest first.
    pub reopened_at: Vec<Stamp>,
    /// Steps deleted in Review, oldest first.
    pub deleted_steps: Vec<DeletedStep>,
    /// Uploads to Jira, oldest first.
    pub jira_uploads: Vec<JiraUpload>,
    pub last_seq: u64,
}

/// What the tester wants to record for the current step.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResultInput {
    pub actual: Option<String>,
    pub blocked_category: Option<BlockedCategory>,
    pub reason: Option<String>,
}

fn non_empty(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|v| !v.trim().is_empty())
}

impl Run {
    /// The first event of a new run. Steps get their stable IDs here.
    pub fn start(header: RunHeader) -> EventKind {
        let steps = header.case.steps.iter().map(Step::from_spec).collect();
        EventKind::RunStarted {
            header: Box::new(header),
            steps,
        }
    }

    /// Rebuild a run from its events.
    pub fn replay(events: &[Event]) -> Result<Run, RunError> {
        let mut it = events.iter();
        let first = it.next().ok_or(RunError::NoHeader)?;
        let EventKind::RunStarted { header, steps } = &first.kind else {
            return Err(RunError::NoHeader);
        };
        let mut run = Run {
            header: (**header).clone(),
            started_at: first.at,
            ended_at: None,
            last_export: None,
            steps: steps.clone(),
            evidence: Vec::new(),
            cursor: 0,
            state: RunState::Active,
            first_export_result: None,
            report_version: 0,
            changed_since_export: false,
            reopened_at: Vec::new(),
            deleted_steps: Vec::new(),
            jira_uploads: Vec::new(),
            last_seq: first.seq,
        };
        for ev in it {
            run.apply(ev);
        }
        Ok(run)
    }

    /// Overall result of the run by the M6 rule.
    pub fn overall(&self) -> OverallResult {
        overall_result(self.steps.iter().map(Step::status))
    }

    fn step_index(&self, id: Uuid) -> Result<usize, RunError> {
        self.steps
            .iter()
            .position(|s| s.step_id == id)
            .ok_or(RunError::NoSuchStep)
    }

    fn ensure_active(&self) -> Result<(), RunError> {
        if self.state == RunState::Active {
            Ok(())
        } else {
            Err(RunError::Ended)
        }
    }

    /// The step under the cursor, if any.
    pub fn current_step(&self) -> Option<&Step> {
        self.steps.get(self.cursor)
    }

    /// True while the run accepts captures and results.
    pub fn is_active(&self) -> bool {
        self.state == RunState::Active
    }

    /// Number of steps with this status.
    pub fn count(&self, status: StepStatus) -> usize {
        self.steps.iter().filter(|s| s.status() == status).count()
    }

    /// Evidence still attached (not removed) to a step, in capture order.
    pub fn images_of(&self, step_id: Uuid) -> impl Iterator<Item = &Evidence> {
        self.evidence
            .iter()
            .filter(move |e| e.step_id == step_id && !e.removed && e.is_image())
    }

    /// Images kept in the whole run.
    pub fn image_count(&self) -> usize {
        self.evidence.iter().filter(|e| !e.removed && e.is_image()).count()
    }

    /// Move the cursor with ‹ › (EC-5.05).
    pub fn navigate(&self, index: usize) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        if index >= self.steps.len() {
            return Err(RunError::NoSuchIndex(index));
        }
        Ok(EventKind::Navigated { index })
    }

    /// For a new capture on a step: the attempt it belongs to and the file
    /// number `k` for `images/step-<id>_k.png`. `k` counts removed images
    /// too, so a file name is never reused.
    pub fn next_image(&self, step_id: Uuid) -> Result<(u32, u32), RunError> {
        self.ensure_active()?;
        let i = self.step_index(step_id)?;
        let attempt = self.steps[i].attempts.last().map_or(1, |a| a.number);
        let k = self.evidence.iter().filter(|e| e.step_id == step_id).count() as u32 + 1;
        Ok((attempt, k))
    }

    /// Check a new piece of evidence before it is logged.
    pub fn add_evidence(&self, evidence: Evidence) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        self.step_index(evidence.step_id)?;
        Ok(EventKind::EvidenceAdded { evidence })
    }

    /// The figure label `N.K` of an image: step number and its place among the
    /// step's kept images (both 1-based).
    pub fn figure_of(&self, evidence_id: Uuid) -> Option<(usize, usize)> {
        let ev = self.evidence.iter().find(|e| e.id == evidence_id && !e.removed)?;
        let n = self.step_index(ev.step_id).ok()? + 1;
        let k = self.images_of(ev.step_id).position(|e| e.id == evidence_id)? + 1;
        Some((n, k))
    }

    /// The rules every hand-set status follows (AC-M06.1).
    fn check_result(status: StepStatus, input: &ResultInput) -> Result<(), RunError> {
        match status {
            StepStatus::NotRun => Err(RunError::NotRunByHand),
            StepStatus::Fail if !non_empty(&input.actual) => Err(RunError::ActualRequired("Fail")),
            StepStatus::Blocked if !non_empty(&input.actual) => Err(RunError::ActualRequired("Blocked")),
            StepStatus::Blocked if input.blocked_category.is_none() => Err(RunError::CategoryRequired),
            StepStatus::Skipped if !non_empty(&input.reason) => Err(RunError::ReasonRequired),
            _ => Ok(()),
        }
    }

    /// Delete a step (Review), active or ended. The only step left stays.
    pub fn delete_step(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        self.step_index(step_id)?;
        if self.steps.len() <= 1 {
            return Err(RunError::LastStep);
        }
        Ok(EventKind::StepDeleted { step_id })
    }

    /// Continue testing an ended run (Stopped or Finished). Statuses are kept.
    pub fn reopen(&self) -> Result<EventKind, RunError> {
        if self.state == RunState::Active {
            return Err(RunError::StillActive);
        }
        Ok(EventKind::RunReopened)
    }

    /// Set a step's text: the Quick-run bar field or a correction in Review.
    /// Allowed while active and after the run ended. Empty text is refused.
    pub fn set_step_text(&self, step_id: Uuid, text: String) -> Result<EventKind, RunError> {
        self.step_index(step_id)?;
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(RunError::EmptyStepText);
        }
        Ok(EventKind::StepTextSet { step_id, text })
    }

    /// Correct a status in Review: the same rules as `set_status`, allowed
    /// after the run ended, and the attempt count does not change.
    pub fn correct_status(&self, step_id: Uuid, status: StepStatus, input: ResultInput) -> Result<EventKind, RunError> {
        let i = self.step_index(step_id)?;
        Self::check_result(status, &input)?;
        Ok(EventKind::StatusCorrected {
            step_id,
            from: self.steps[i].status(),
            to: status,
            actual: input.actual,
            reason: input.reason,
            category: if status == StepStatus::Blocked {
                input.blocked_category
            } else {
                None
            },
        })
    }

    /// Check a result for a step (AC-M06.1).
    pub fn set_status(&self, step_id: Uuid, status: StepStatus, input: ResultInput) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        self.step_index(step_id)?;
        Self::check_result(status, &input)?;
        Ok(EventKind::StatusSet {
            step_id,
            status,
            actual: input.actual,
            blocked_category: if status == StepStatus::Blocked {
                input.blocked_category
            } else {
                None
            },
            reason: input.reason,
        })
    }

    /// Retry step: a new attempt on the same step (AC-M06.3).
    pub fn retry_step(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        let i = self.step_index(step_id)?;
        let number = self.steps[i].attempts.len() as u32 + 1;
        Ok(EventKind::AttemptStarted { step_id, number })
    }

    /// Add an unplanned step after another one (or at the end).
    pub fn add_step(&self, after: Option<Uuid>, text: String) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        if let Some(a) = after {
            self.step_index(a)?;
        }
        let mut step = Step::from_spec(&StepSpec {
            text,
            ..Default::default()
        });
        step.added = true;
        Ok(EventKind::StepAdded { after, step })
    }

    /// A capture in a quick run with no current step creates a step (AC-M02.2).
    pub fn needs_step_for_capture(&self) -> bool {
        self.header.quick && self.current_step().is_none_or(|s| s.status() != StepStatus::NotRun)
    }

    /// Remove an image (Review or the bar). Allowed after the run ended,
    /// because Review comes after Finish (EC-7.01); the file is kept.
    pub fn remove_evidence(&self, id: Uuid) -> Result<EventKind, RunError> {
        if !self.evidence.iter().any(|e| e.id == id && !e.removed) {
            return Err(RunError::NoSuchEvidence);
        }
        Ok(EventKind::EvidenceRemoved { id })
    }

    /// Stop run. From the Fail panel the step must already be Fail with an
    /// actual result, and the remaining steps become Blocked.
    pub fn stop(&self, from_fail_at: Option<Uuid>) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        if let Some(id) = from_fail_at {
            let i = self.step_index(id)?;
            let att = self.steps[i].current_attempt();
            if !att.is_some_and(|a| a.status == StepStatus::Fail && non_empty(&a.actual)) {
                return Err(RunError::ActualRequired("Stop run from the Fail panel"));
            }
        }
        Ok(EventKind::RunStopped { from_fail_at })
    }

    /// Finish run. Before the last step it works as Stop run (from the bar).
    pub fn finish(&self) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        if self.header.quick && !self.evidence.iter().any(|e| !e.removed) {
            return Err(RunError::QuickRunEmpty);
        }
        let last_done = self.steps.last().is_none_or(|s| s.status() != StepStatus::NotRun);
        if self.cursor + 1 < self.steps.len() && !last_done {
            return Ok(EventKind::RunStopped { from_fail_at: None });
        }
        Ok(EventKind::RunFinished)
    }

    /// Header for a retest: a new run with the earlier run's Failed and
    /// Blocked steps, every step reset. Returns None when nothing failed.
    pub fn retest_header(&self, new_id: Uuid) -> Option<RunHeader> {
        if !self
            .steps
            .iter()
            .any(|s| matches!(s.status(), StepStatus::Fail | StepStatus::Blocked))
        {
            return None;
        }
        // The PRD retests whole cases; a run holds one case, so the retest
        // keeps every step of that case and resets it.
        let mut case = self.header.case.clone();
        case.steps = self
            .steps
            .iter()
            .map(|s| StepSpec {
                text: s.text.clone(),
                expected: s.expected.clone(),
                test_data: s.test_data.clone(),
            })
            .collect();
        Some(RunHeader {
            id: new_id,
            retest_of: Some(self.header.id),
            case,
            ..self.header.clone()
        })
    }

    /// Apply an event that has been written to the log.
    pub fn apply(&mut self, ev: &Event) {
        self.last_seq = ev.seq;
        match &ev.kind {
            EventKind::RunStarted { .. } => {}
            EventKind::AttemptStarted { step_id, number } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].attempts.push(Attempt {
                        number: *number,
                        status: StepStatus::NotRun,
                        actual: None,
                        blocked_category: None,
                        reason: None,
                        started_at: ev.at,
                        finished_at: None,
                        evidence_ids: Vec::new(),
                    });
                    self.cursor = i;
                }
            }
            EventKind::StatusSet {
                step_id,
                status,
                actual,
                blocked_category,
                reason,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    if step.attempts.last().is_none_or(|a| a.finished_at.is_some()) {
                        let number = step.attempts.len() as u32 + 1;
                        step.attempts.push(Attempt {
                            number,
                            status: StepStatus::NotRun,
                            actual: None,
                            blocked_category: None,
                            reason: None,
                            started_at: ev.at,
                            finished_at: None,
                            evidence_ids: Vec::new(),
                        });
                    }
                    let a = step.attempts.last_mut().expect("attempt exists");
                    a.status = *status;
                    a.actual = actual.clone();
                    a.blocked_category = *blocked_category;
                    a.reason = reason.clone();
                    a.finished_at = Some(ev.at);
                    // The cursor stays: the UI moves on with `Navigated`
                    // after Pass or Skip; Fail and Blocked stay for Retry.
                }
            }
            EventKind::StepAdded { after, step } => {
                let at = match after {
                    Some(a) => self.step_index(*a).map(|i| i + 1).unwrap_or(self.steps.len()),
                    None => self.steps.len(),
                };
                self.steps.insert(at, step.clone());
                self.cursor = at;
            }
            EventKind::NoteSet { step_id, note } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].note = note.clone();
                }
            }
            EventKind::StepDataSet { step_id, data } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].step_data = data.clone();
                }
            }
            EventKind::EvidenceAdded { evidence } => {
                if let Ok(i) = self.step_index(evidence.step_id) {
                    if let Some(a) = self.steps[i].attempts.iter_mut().find(|a| a.number == evidence.attempt) {
                        a.evidence_ids.push(evidence.id);
                    }
                }
                self.evidence.push(evidence.clone());
            }
            EventKind::EvidenceRemoved { id } => {
                if let Some(e) = self.evidence.iter_mut().find(|e| e.id == *id) {
                    e.removed = true;
                }
                self.changed_since_export = self.report_version > 0;
            }
            EventKind::StepTextSet { step_id, text } => {
                let active = self.state == RunState::Active;
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    // Naming a step that is still being tested is authoring
                    // (Quick-run bar); renaming a done step is a correction.
                    if step.text != *text && (!active || step.status() != StepStatus::NotRun) {
                        step.name_edited = true;
                        self.changed_since_export = self.report_version > 0;
                    }
                    step.text = text.clone();
                }
            }
            EventKind::StatusCorrected {
                step_id,
                from,
                to,
                actual,
                reason,
                category,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    if step.attempts.is_empty() {
                        step.attempts.push(Attempt {
                            number: 1,
                            status: StepStatus::NotRun,
                            actual: None,
                            blocked_category: None,
                            reason: None,
                            started_at: ev.at,
                            finished_at: None,
                            evidence_ids: Vec::new(),
                        });
                    }
                    if let Some(a) = step.attempts.last_mut() {
                        a.status = *to;
                        a.actual = actual.clone();
                        a.reason = reason.clone();
                        a.blocked_category = *category;
                        a.finished_at.get_or_insert(ev.at);
                    }
                    step.changes.push(StatusChange {
                        at: ev.at,
                        from: *from,
                        to: *to,
                    });
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::Navigated { index } => {
                if *index < self.steps.len() {
                    self.cursor = *index;
                }
            }
            EventKind::RunStopped { from_fail_at } => {
                let from = from_fail_at.and_then(|id| self.step_index(id).ok());
                let reason = from.map(|i| format!("Blocked by failure at step {}", i + 1));
                for (i, step) in self.steps.iter_mut().enumerate() {
                    if step.status() != StepStatus::NotRun || from.is_some_and(|f| i <= f) {
                        continue;
                    }
                    if let Some(r) = &reason {
                        step.attempts.push(Attempt {
                            number: step.attempts.len() as u32 + 1,
                            status: StepStatus::Blocked,
                            actual: None,
                            blocked_category: Some(BlockedCategory::BlockedByFailure),
                            reason: Some(r.clone()),
                            started_at: ev.at,
                            finished_at: Some(ev.at),
                            evidence_ids: Vec::new(),
                        });
                    }
                }
                self.state = RunState::Stopped;
                self.ended_at = Some(ev.at);
            }
            EventKind::RunFinished => {
                self.state = RunState::Finished;
                self.ended_at = Some(ev.at);
            }
            EventKind::StepDeleted { step_id } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = self.steps.remove(i);
                    let mut images = 0;
                    for e in self.evidence.iter_mut().filter(|e| e.step_id == *step_id) {
                        if !e.removed {
                            images += 1;
                        }
                        e.removed = true;
                    }
                    self.deleted_steps.push(DeletedStep {
                        text: step.text,
                        at: ev.at,
                        images,
                    });
                    // The current step deleted: the next one, else the previous one.
                    if i < self.cursor || (i == self.cursor && i == self.steps.len()) {
                        self.cursor = self.cursor.saturating_sub(1);
                    }
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::RunReopened => {
                self.state = RunState::Active;
                self.ended_at = None;
                self.reopened_at.push(ev.at);
                self.changed_since_export = self.report_version > 0;
            }
            EventKind::ExportDone {
                result,
                version,
                folder,
                stem,
            } => {
                self.first_export_result.get_or_insert(*result);
                self.report_version = *version;
                self.changed_since_export = false;
                if let (None, Some(folder), Some(stem)) = (&self.last_export, folder, stem) {
                    self.last_export = Some(ExportInfo {
                        folder: folder.clone(),
                        stem: stem.clone(),
                    });
                }
            }
            EventKind::JiraUploaded {
                issue_key,
                report_version,
                attachment_ids,
                comment_id,
            } => self.jira_uploads.push(JiraUpload {
                issue_key: issue_key.clone(),
                report_version: *report_version,
                attachment_ids: attachment_ids.clone(),
                comment_id: comment_id.clone(),
            }),
            EventKind::ClockChanged { .. } | EventKind::DisplayChanged | EventKind::Unknown => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eventlog::Event;

    fn at(n: i64) -> Stamp {
        Stamp {
            utc_ms: 1_800_000_000_000 + n,
            utc_offset_min: 330,
            monotonic_ms: n as u64,
        }
    }

    fn header(quick: bool, steps: &[&str]) -> RunHeader {
        RunHeader {
            id: Uuid::new_v4(),
            schema_version: SCHEMA_VERSION,
            app_version: "0.1.0".into(),
            retest_of: None,
            quick,
            case: TestCase {
                case_id: "TC-014".into(),
                title: "Place an order as a guest".into(),
                steps: steps
                    .iter()
                    .map(|t| StepSpec {
                        text: (*t).into(),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            },
            tester: "Tester".into(),
            environment: Environment::default(),
            source_file: None,
        }
    }

    /// Minimal driver: check, "write", apply — like the app does.
    struct Driver {
        run: Run,
        log: Vec<Event>,
    }

    impl Driver {
        fn new(h: RunHeader) -> Self {
            let first = Event {
                seq: 0,
                at: at(0),
                kind: Run::start(h),
            };
            let run = Run::replay(std::slice::from_ref(&first)).unwrap();
            Driver { run, log: vec![first] }
        }
        fn exec(&mut self, kind: EventKind) {
            let ev = Event {
                seq: self.log.len() as u64,
                at: at(self.log.len() as i64),
                kind,
            };
            self.run.apply(&ev);
            self.log.push(ev);
        }
        fn id(&self, i: usize) -> Uuid {
            self.run.steps[i].step_id
        }
    }

    fn fail(actual: &str) -> ResultInput {
        ResultInput {
            actual: Some(actual.into()),
            ..Default::default()
        }
    }

    #[test]
    fn fail_needs_actual_and_blocked_needs_category() {
        let d = Driver::new(header(false, &["a", "b"]));
        let id = d.id(0);
        assert_eq!(
            d.run.set_status(id, StepStatus::Fail, ResultInput::default()),
            Err(RunError::ActualRequired("Fail"))
        );
        assert_eq!(
            d.run.set_status(id, StepStatus::Blocked, fail("down")),
            Err(RunError::CategoryRequired)
        );
        assert_eq!(
            d.run.set_status(id, StepStatus::Skipped, ResultInput::default()),
            Err(RunError::ReasonRequired)
        );
        assert_eq!(
            d.run.set_status(id, StepStatus::NotRun, ResultInput::default()),
            Err(RunError::NotRunByHand)
        );
    }

    #[test]
    fn status_keeps_the_cursor_and_overall_follows_rule() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert_eq!(
            d.run.cursor, 0,
            "the UI moves on with run_go (contract: run_set_status never moves the cursor)"
        );
        assert_eq!(d.run.overall(), OverallResult::Incomplete);
        let e = d
            .run
            .set_status(d.id(1), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert_eq!(d.run.overall(), OverallResult::Passed);
    }

    #[test]
    fn stop_from_fail_blocks_the_rest_with_reason() {
        let mut d = Driver::new(header(false, &["a", "b", "c", "d"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert!(d.run.stop(Some(d.id(1))).is_err(), "step 2 is not Fail yet");
        let e = d
            .run
            .set_status(d.id(1), StepStatus::Fail, fail("500 on confirm"))
            .unwrap();
        d.exec(e);
        let e = d.run.stop(Some(d.id(1))).unwrap();
        d.exec(e);
        assert_eq!(d.run.state, RunState::Stopped);
        assert_eq!(d.run.steps[2].status(), StepStatus::Blocked);
        assert_eq!(
            d.run.steps[3].current_attempt().unwrap().reason.as_deref(),
            Some("Blocked by failure at step 2")
        );
        assert_eq!(d.run.overall(), OverallResult::Failed);
    }

    #[test]
    fn stop_from_bar_leaves_rest_not_run() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d.run.stop(None).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[1].status(), StepStatus::NotRun);
        assert_eq!(d.run.overall(), OverallResult::Incomplete);
        assert_eq!(
            d.run.set_status(d.id(0), StepStatus::Pass, ResultInput::default()),
            Err(RunError::Ended)
        );
    }

    #[test]
    fn retry_adds_attempt_and_last_attempt_wins() {
        let mut d = Driver::new(header(false, &["a"]));
        let e = d.run.set_status(d.id(0), StepStatus::Fail, fail("timeout")).unwrap();
        d.exec(e);
        let e = d.run.retry_step(d.id(0)).unwrap();
        d.exec(e);
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].attempts.len(), 2);
        assert_eq!(d.run.steps[0].status(), StepStatus::Pass);
        assert_eq!(d.run.overall(), OverallResult::Passed);
    }

    #[test]
    fn quick_run_cannot_finish_without_capture() {
        let d = Driver::new(header(true, &[]));
        assert_eq!(d.run.finish(), Err(RunError::QuickRunEmpty));
    }

    #[test]
    fn quick_run_needs_a_step_only_when_the_current_one_has_a_status_ac_m02_2() {
        let mut d = Driver::new(header(true, &[]));
        assert!(d.run.needs_step_for_capture(), "no step yet");
        let e = d.run.add_step(None, "Step 1".into()).unwrap();
        d.exec(e);
        assert!(!d.run.needs_step_for_capture(), "step 1 is Not run");
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert!(d.run.needs_step_for_capture(), "step 1 has a status");
        let plain = Driver::new(header(false, &["a"]));
        assert!(!plain.run.needs_step_for_capture(), "never in a planned run");
    }

    #[test]
    fn start_and_end_times_survive_replay() {
        let mut d = Driver::new(header(false, &["a"]));
        assert_eq!(d.run.started_at, at(0));
        assert_eq!(d.run.ended_at, None);
        let e = d.run.finish().unwrap();
        d.exec(e);
        assert_eq!(d.run.ended_at, Some(at(1)));
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    #[test]
    fn review_corrects_status_after_the_run_ended_without_a_new_attempt() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let (a, b) = (d.id(0), d.id(1));
        let e = d.run.set_status(a, StepStatus::Fail, fail("500 error")).unwrap();
        d.exec(e);
        let e = d.run.set_status(b, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        let e = d.run.finish().unwrap();
        d.exec(e);
        assert_eq!(d.run.overall(), OverallResult::Failed);
        assert_eq!(
            d.run.correct_status(a, StepStatus::NotRun, ResultInput::default()),
            Err(RunError::NotRunByHand),
            "a step nobody tested cannot be un-tested"
        );
        assert_eq!(
            d.run.correct_status(a, StepStatus::Blocked, fail("down")),
            Err(RunError::CategoryRequired),
            "same rules as set_status"
        );
        let e = d
            .run
            .correct_status(a, StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        let st = &d.run.steps[0];
        assert_eq!((st.status(), st.attempts.len()), (StepStatus::Pass, 1));
        assert_eq!(st.attempts[0].actual, None);
        assert_eq!(
            st.changes,
            vec![StatusChange {
                at: at(4),
                from: StepStatus::Fail,
                to: StepStatus::Pass
            }]
        );
        assert_eq!(d.run.overall(), OverallResult::Passed);
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    #[test]
    fn step_text_edit_marks_a_done_step_only() {
        let mut d = Driver::new(header(true, &[]));
        let e = d.run.add_step(None, String::new()).unwrap();
        d.exec(e);
        let id = d.id(0);
        assert_eq!(d.run.set_step_text(id, "  ".into()), Err(RunError::EmptyStepText));
        let e = d.run.set_step_text(id, " Open the cart ".into()).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].text, "Open the cart");
        assert!(
            !d.run.steps[0].name_edited,
            "naming the current step in the bar is not an edit"
        );
        let e = d.run.set_status(id, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        let e = d.run.stop(None).unwrap();
        d.exec(e);
        let e = d.run.set_step_text(id, "Open the basket".into()).unwrap();
        d.exec(e);
        assert!(d.run.steps[0].name_edited);
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    #[test]
    fn changes_after_export_are_flagged_until_the_next_export() {
        let mut d = Driver::new(header(false, &["a"]));
        let id = d.id(0);
        let e = d.run.set_status(id, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        d.exec(EventKind::ExportDone {
            result: OverallResult::Passed,
            version: 1,
            folder: Some("f".into()),
            stem: Some("s".into()),
        });
        assert!(!d.run.changed_since_export);
        let e = d.run.correct_status(
            id,
            StepStatus::Skipped,
            ResultInput {
                reason: Some("not needed".into()),
                ..Default::default()
            },
        );
        d.exec(e.unwrap());
        assert!(d.run.changed_since_export);
        d.exec(EventKind::ExportDone {
            result: OverallResult::Incomplete,
            version: 2,
            folder: None,
            stem: None,
        });
        assert!(!d.run.changed_since_export);
        assert_eq!(d.run.report_version, 2);
    }

    #[test]
    fn old_log_without_review_fields_replays() {
        let first = Event {
            seq: 0,
            at: at(0),
            kind: Run::start(header(false, &["Open the home page"])),
        };
        let line0 = serde_json::to_string(&first).unwrap();
        assert!(
            !line0.contains("nameEdited") && !line0.contains("\"changes\""),
            "defaults are not written"
        );
        let id = match &first.kind {
            EventKind::RunStarted { steps, .. } => steps[0].step_id,
            _ => unreachable!(),
        };
        let second = Event {
            seq: 1,
            at: at(1),
            kind: EventKind::StatusSet {
                step_id: id,
                status: StepStatus::Pass,
                actual: None,
                blocked_category: None,
                reason: None,
            },
        };
        let text = format!("{line0}\n{}\n", serde_json::to_string(&second).unwrap());
        let rec = crate::eventlog::read_log(&text);
        assert!(rec.dropped_lines.is_empty(), "{:?}", rec.dropped_lines);
        let run = Run::replay(&rec.events).unwrap();
        assert_eq!(run.steps[0].status(), StepStatus::Pass);
        assert!(!run.steps[0].name_edited && run.steps[0].changes.is_empty());
        assert!(!run.changed_since_export);
    }

    #[test]
    fn reopen_keeps_statuses_and_allows_new_steps() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        assert_eq!(d.run.reopen(), Err(RunError::StillActive));
        let (a, b) = (d.id(0), d.id(1));
        let e = d.run.set_status(a, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        let e = d.run.set_status(b, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        let e = d.run.finish().unwrap();
        d.exec(e);
        assert!(d.run.add_step(Some(b), "c".into()).is_err(), "ended");
        d.exec(EventKind::ExportDone {
            result: OverallResult::Passed,
            version: 1,
            folder: Some("f".into()),
            stem: Some("s".into()),
        });
        let e = d.run.reopen().unwrap();
        d.exec(e);
        assert!(d.run.is_active() && d.run.ended_at.is_none());
        assert_eq!(d.run.reopened_at, vec![at(5)]);
        assert!(d.run.changed_since_export);
        assert_eq!(d.run.steps[0].status(), StepStatus::Pass);
        let e = d.run.add_step(Some(a), "a2".into()).unwrap();
        d.exec(e);
        assert_eq!((d.run.steps[1].text.as_str(), d.run.cursor), ("a2", 1));
        let e = d.run.stop(None).unwrap();
        d.exec(e);
        let e = d.run.reopen().unwrap();
        d.exec(e);
        assert_eq!(d.run.reopened_at.len(), 2);
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    #[test]
    fn old_log_without_reopen_replays_and_the_event_is_a_plain_tag() {
        let ev = Event {
            seq: 3,
            at: at(3),
            kind: EventKind::RunReopened,
        };
        let line = serde_json::to_string(&ev).unwrap();
        assert!(line.contains("runReopened"), "{line}");
        let mut d = Driver::new(header(false, &["a"]));
        let e = d.run.stop(None).unwrap();
        d.exec(e);
        let old = Run::replay(&d.log).unwrap();
        assert!(old.reopened_at.is_empty() && !old.is_active());
    }

    #[test]
    fn delete_step_moves_the_cursor_and_keeps_one_step_ec_f2() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        let (a, b, c) = (d.id(0), d.id(1), d.id(2));
        d.exec(EventKind::Navigated { index: 1 });
        // Current step deleted: the next one becomes current.
        let e = d.run.delete_step(b).unwrap();
        d.exec(e);
        assert_eq!((d.run.steps.len(), d.run.cursor, d.run.steps[1].step_id), (2, 1, c));
        // The last step, current: the previous one becomes current.
        let e = d.run.delete_step(c).unwrap();
        d.exec(e);
        assert_eq!((d.run.steps.len(), d.run.cursor), (1, 0));
        assert_eq!(d.run.delete_step(a), Err(RunError::LastStep));
        assert_eq!(d.run.deleted_steps.len(), 2);
        assert_eq!(d.run.deleted_steps[0].text, "b");
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    #[test]
    fn delete_before_the_cursor_and_after_export() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        let a = d.id(0);
        d.exec(EventKind::Navigated { index: 2 });
        let e = d.run.finish().unwrap();
        d.exec(e);
        d.exec(EventKind::ExportDone {
            result: OverallResult::Incomplete,
            version: 1,
            folder: Some("f".into()),
            stem: Some("s".into()),
        });
        let e = d.run.delete_step(a).unwrap();
        d.exec(e);
        assert_eq!(d.run.cursor, 1, "still on step c");
        assert!(d.run.changed_since_export, "allowed after the run ended");
    }

    #[test]
    fn old_log_has_no_deleted_steps() {
        let d = Driver::new(header(false, &["a"]));
        let line = serde_json::to_string(&d.log[0]).unwrap();
        let rec = crate::eventlog::read_log(&format!("{line}\n"));
        let run = Run::replay(&rec.events).unwrap();
        assert!(run.deleted_steps.is_empty());
        let ev = serde_json::to_string(&EventKind::StepDeleted { step_id: d.id(0) }).unwrap();
        assert!(ev.contains("stepDeleted"), "{ev}");
    }

    #[test]
    fn finish_before_last_step_is_stop() {
        let d = Driver::new(header(false, &["a", "b", "c"]));
        assert_eq!(d.run.finish().unwrap(), EventKind::RunStopped { from_fail_at: None });
    }

    #[test]
    fn retest_is_a_new_linked_run_and_none_when_passed() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        let e = d
            .run
            .set_status(d.id(1), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert!(d.run.retest_header(Uuid::new_v4()).is_none());

        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d.run.set_status(d.id(0), StepStatus::Fail, fail("x")).unwrap();
        d.exec(e);
        let new_id = Uuid::new_v4();
        let h = d.run.retest_header(new_id).unwrap();
        assert_eq!(h.retest_of, Some(d.run.header.id));
        assert_eq!(h.id, new_id);
        assert_eq!(h.case.steps.len(), 2);
    }

    #[test]
    fn replay_rebuilds_the_same_run() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        let e = d.run.add_step(Some(d.id(0)), "extra".into()).unwrap();
        d.exec(e);
        let e = d
            .run
            .set_status(
                d.id(1),
                StepStatus::Skipped,
                ResultInput {
                    reason: Some("n/a".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        d.exec(e);
        let lines: String = d.log.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        let rec = crate::eventlog::read_log(&lines);
        assert!(rec.dropped_lines.is_empty());
        assert_eq!(Run::replay(&rec.events).unwrap(), d.run);
    }

    #[test]
    fn torn_last_line_is_dropped_and_rest_recovered() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        let mut text: String = d.log.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        text.push_str("{\"seq\":2,\"at\":{\"utcMs\":1");
        let rec = crate::eventlog::read_log(&text);
        assert_eq!(rec.dropped_lines, vec![3]);
        assert_eq!(Run::replay(&rec.events).unwrap(), d.run);
    }
}
