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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Active,
    Stopped,
    Finished,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub header: RunHeader,
    pub steps: Vec<Step>,
    pub evidence: Vec<Evidence>,
    pub cursor: usize,
    pub state: RunState,
    pub first_export_result: Option<OverallResult>,
    pub report_version: u32,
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
            steps: steps.clone(),
            evidence: Vec::new(),
            cursor: 0,
            state: RunState::Active,
            first_export_result: None,
            report_version: 0,
            last_seq: first.seq,
        };
        for ev in it {
            run.apply(ev);
        }
        Ok(run)
    }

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

    pub fn current_step(&self) -> Option<&Step> {
        self.steps.get(self.cursor)
    }

    /// Check a result for a step (AC-M06.1).
    pub fn set_status(&self, step_id: Uuid, status: StepStatus, input: ResultInput) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        self.step_index(step_id)?;
        match status {
            StepStatus::NotRun => return Err(RunError::NotRunByHand),
            StepStatus::Fail if !non_empty(&input.actual) => return Err(RunError::ActualRequired("Fail")),
            StepStatus::Blocked if !non_empty(&input.actual) => return Err(RunError::ActualRequired("Blocked")),
            StepStatus::Blocked if input.blocked_category.is_none() => return Err(RunError::CategoryRequired),
            StepStatus::Skipped if !non_empty(&input.reason) => return Err(RunError::ReasonRequired),
            _ => {}
        }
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

    pub fn remove_evidence(&self, id: Uuid) -> Result<EventKind, RunError> {
        self.ensure_active()?;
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
                    if i + 1 < self.steps.len() {
                        self.cursor = i + 1;
                    }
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
            }
            EventKind::RunFinished => self.state = RunState::Finished,
            EventKind::ExportDone { result, version } => {
                self.first_export_result.get_or_insert(*result);
                self.report_version = *version;
            }
            EventKind::ClockChanged { .. } | EventKind::DisplayChanged => {}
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
    fn pass_moves_cursor_and_overall_follows_rule() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        assert_eq!(d.run.cursor, 1);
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
