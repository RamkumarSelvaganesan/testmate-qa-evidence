//! One run: commands are checked here, turned into events, written to the
//! log by the caller, then applied. Replaying the log rebuilds the same run.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::eventlog::{Event, EventKind};
use crate::limits::{self, Field, TooLong};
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
    #[error("{0}")]
    TooLong(#[from] TooLong),
    /// b.dup (K-R3 copy).
    #[error("{0} is already linked to this step")]
    AlreadyLinked(String),
    #[error("{0} is not on this step")]
    NotLinked(String),
    #[error("Use the format ABC-123: project key in capitals, dash, number.")]
    BadJiraKey,
    #[error("that was not removed")]
    NotRemoved,
    #[error("restore its step first")]
    StepIsDeleted,
    #[error("a draft is kept only for Fail, Blocked or Skip")]
    DraftStatus,
    /// F09-1: no mark of this step can be undone now.
    #[error("Nothing to undo")]
    NothingToUndo,
    /// F13-2 / P2-5.
    #[error(
        "Say why the result changed: a reason is needed when a Fail, Blocked or Not run step becomes Pass or Skipped."
    )]
    ReviewReasonRequired,
    /// EC-7.03: an override needs a reason.
    #[error("Say why you are setting the overall result.")]
    OverrideReasonRequired,
    /// EC-7.03: Passed while a step is Fail.
    #[error("The overall result can't be Passed while step {0} is Fail.")]
    OverridePassedWithFail(usize),
    /// FD-21: confirm or reject needs a result an AI app set and nobody
    /// decided yet.
    #[error("This result was not set by an AI app, or it is already decided.")]
    NoAgentResult,
    /// FD-21: Undo reject needs a rejected AI result.
    #[error("Nothing to undo")]
    NotRejected,
}

/// The overall result set by hand in Review (EC-7.03).
#[derive(Debug, Clone, PartialEq)]
pub struct OverallOverride {
    pub result: OverallResult,
    pub reason: String,
    pub at: Stamp,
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

/// A step deleted in Review, kept for the report audit and for Restore (E6).
#[derive(Debug, Clone, PartialEq)]
pub struct DeletedStep {
    pub text: String,
    pub at: Stamp,
    /// Images that left the run with it.
    pub images: usize,
    /// The step as it was, with its bugs and draft.
    pub step: Step,
    /// Its place in the run when it was deleted.
    pub index: usize,
    /// Evidence the delete removed (not images removed before it).
    pub evidence_ids: Vec<Uuid>,
}

/// A bug draft logged before a Jira create (K-R1 item 1, K-R3 rule 12).
#[derive(Debug, Clone, PartialEq)]
pub struct BugDraftRec {
    pub step_id: Uuid,
    pub bug_uuid: Uuid,
    pub fields: serde_json::Value,
    /// The create POST was sent at least once: the outcome may be unknown.
    pub post_sent: bool,
    pub at: Stamp,
    /// A `BugLinked` with this uuid was logged.
    pub resolved: bool,
}

/// Something removed in Review that can be restored (E6, K-R3 rule 6).
#[derive(Debug, Clone, PartialEq)]
pub enum Removed<'a> {
    Image { evidence: &'a Evidence, at: Stamp },
    Step(&'a DeletedStep),
}

/// The last mark of a step that Undo can take back (F09-1). Rebuilt on
/// replay; any later status event, retry, stop, finish, reopen, step delete
/// or restore clears it.
#[derive(Debug, Clone, PartialEq)]
pub struct LastMark {
    pub step_id: Uuid,
    /// Sequence number of the mark's event.
    pub seq: u64,
    /// The status the mark set.
    pub status: StepStatus,
    /// The latest attempt before the mark; `None` when the mark created it.
    pub prev: Option<Attempt>,
    pub prev_draft: Option<Draft>,
    /// The mark pushed a "Changed during run" line.
    pub change: bool,
    /// The step's AI result before the mark, put back by Undo (E4).
    pub prev_agent: Option<Box<AgentResult>>,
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
    /// Bug drafts by uuid, oldest first (K4).
    pub bug_drafts: Vec<BugDraftRec>,
    /// Images in each exported report version (E3): version → evidence IDs.
    pub export_images: Vec<(u32, Vec<Uuid>)>,
    /// When each image was removed on its own (not by a step delete).
    pub removed_at: Vec<(Uuid, Stamp)>,
    /// The mark Undo can take back (F09-1).
    pub last_mark: Option<LastMark>,
    /// The overall result when the run last ended (Finish or Stop), for
    /// "Overall result changed in Review: A → B" (F13 P2-6).
    pub overall_at_end: Option<OverallResult>,
    /// Set by hand in Review (EC-7.03); see [`Run::override_in_force`].
    pub overall_override: Option<OverallOverride>,
    pub last_seq: u64,
    /// `seq` of the last event that changes state: every event but
    /// `agentActivity` (L-E3 E3). Agents send it back as `expectedRev`.
    pub rev: u64,
    /// `requestId` of agent writes → `rev` after that write, so a repeated
    /// call writes nothing, even after a crash (L-E3 §8 item 18).
    pub agent_requests: BTreeMap<String, u64>,
    /// Agent activity (FD-23): what AI apps did and were refused, oldest
    /// first. The same refusal from the same app within 60 s merges into
    /// one row (`count`). Rebuilt on replay from the event actors.
    pub activity: Vec<ActivityRec>,
}

/// One Agent activity row (FD-23). Never a payload: the action (a tool
/// name, data for the UI only), the step and the result code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityRec {
    /// The latest time the row was counted.
    pub at: Stamp,
    /// Raw `clientInfo.name`; show it only through `sanitize::client_display`.
    pub client: String,
    pub action: String,
    pub step_id: Option<Uuid>,
    /// `None` = done; else a code from `mcp-codes.json`.
    pub code: Option<String>,
    pub count: u32,
}

/// Refusals of one kind merge into one row within this window (FD-23).
pub const ACTIVITY_MERGE_MS: i64 = 60_000;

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

/// The actual result or reason an attempt had, for "(was: …)".
fn was_text(a: &Attempt) -> Option<String> {
    [&a.actual, &a.reason]
        .into_iter()
        .flatten()
        .map(|t| t.trim())
        .find(|t| !t.is_empty())
        .map(str::to_string)
}

/// A step an AI app added (FD-12: the tester's cursor stays put).
fn step_added_by_agent(ev: &Event) -> bool {
    ev.actor.client().is_some()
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
            bug_drafts: Vec::new(),
            export_images: Vec::new(),
            removed_at: Vec::new(),
            last_mark: None,
            overall_at_end: None,
            overall_override: None,
            last_seq: first.seq,
            rev: first.seq,
            agent_requests: BTreeMap::new(),
            activity: Vec::new(),
        };
        if let Some(r) = first.actor.request_id() {
            run.agent_requests.insert(r.to_string(), first.seq);
        }
        for ev in it {
            run.apply(ev);
        }
        Ok(run)
    }

    /// Overall result of the run: a Review override in force (EC-7.03),
    /// else the M6 rule.
    pub fn overall(&self) -> OverallResult {
        self.override_in_force()
            .map_or_else(|| self.rule_overall(), |o| o.result)
    }

    /// Overall result by the M6 rule alone.
    pub fn rule_overall(&self) -> OverallResult {
        overall_result(self.steps.iter().map(Step::status))
    }

    /// The override, unless a step is Fail now and it says Passed (then it
    /// no longer applies and the UI says so).
    pub fn override_in_force(&self) -> Option<&OverallOverride> {
        self.overall_override
            .as_ref()
            .filter(|o| !(o.result == OverallResult::Passed && self.first_failed().is_some()))
    }

    /// 1-based number of the first Fail step.
    pub fn first_failed(&self) -> Option<usize> {
        self.steps
            .iter()
            .position(|s| s.status() == StepStatus::Fail)
            .map(|i| i + 1)
    }

    /// Set (`Some`) or clear (`None`) the overall result in Review with a
    /// reason (EC-7.03). Only after the run ended.
    pub fn override_overall(&self, result: Option<OverallResult>, reason: &str) -> Result<EventKind, RunError> {
        if self.state == RunState::Active {
            return Err(RunError::StillActive);
        }
        let reason = reason.trim();
        if let Some(r) = result {
            if reason.is_empty() {
                return Err(RunError::OverrideReasonRequired);
            }
            limits::check(Field::Reason, reason)?;
            if r == OverallResult::Passed {
                if let Some(n) = self.first_failed() {
                    return Err(RunError::OverridePassedWithFail(n));
                }
            }
        }
        Ok(EventKind::OverallOverridden {
            result,
            reason: if result.is_some() {
                reason.to_string()
            } else {
                String::new()
            },
        })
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

    /// Move the cursor with ‹ › (EC-5.05). In a Quick run `steps.len()` is
    /// the empty slot after the last step, where the next Capture adds a
    /// step (F04 P2-2).
    pub fn navigate(&self, index: usize) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        if index > self.max_cursor() {
            return Err(RunError::NoSuchIndex(index));
        }
        Ok(EventKind::Navigated { index })
    }

    /// The highest cursor: the last step, or the empty slot in a Quick run.
    fn max_cursor(&self) -> usize {
        if self.header.quick {
            self.steps.len()
        } else {
            self.steps.len().saturating_sub(1)
        }
    }

    /// The cursor is on a Quick run's empty slot (F04 P2-2).
    pub fn on_slot(&self) -> bool {
        self.header.quick && self.cursor >= self.steps.len()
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
        limits::check(Field::Actual, input.actual.as_deref().unwrap_or(""))?;
        limits::check(Field::Reason, input.reason.as_deref().unwrap_or(""))?;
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
    /// Allowed while active and after the run ended. Empty text is refused,
    /// except in a Quick run, where an unnamed step shows "Step N" only as a
    /// display fallback (F04-1).
    pub fn set_step_text(&self, step_id: Uuid, text: String) -> Result<EventKind, RunError> {
        self.step_index(step_id)?;
        let text = text.trim().to_string();
        if text.is_empty() && !self.header.quick {
            return Err(RunError::EmptyStepText);
        }
        limits::check(Field::StepText, &text)?;
        Ok(EventKind::StepTextSet { step_id, text })
    }

    /// Correct a status in Review: the same rules as `set_status`, allowed
    /// after the run ended, and the attempt count does not change. Leaving
    /// Fail, Blocked or Not run for Pass or Skipped needs `review_reason`
    /// (a Skipped reason also counts) (F13-2, P2-5). Callers check
    /// [`Run::status_unchanged`] first: a correction that changes nothing
    /// is not logged (P2-1).
    pub fn correct_status(
        &self,
        step_id: Uuid,
        status: StepStatus,
        input: ResultInput,
        review_reason: Option<String>,
    ) -> Result<EventKind, RunError> {
        let i = self.step_index(step_id)?;
        Self::check_result(status, &input)?;
        let review_reason = review_reason.map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
        limits::check(Field::Reason, review_reason.as_deref().unwrap_or(""))?;
        let from = self.steps[i].status();
        let needs_reason = matches!(from, StepStatus::Fail | StepStatus::Blocked | StepStatus::NotRun)
            && matches!(status, StepStatus::Pass | StepStatus::Skipped);
        let skip_reason = status == StepStatus::Skipped && non_empty(&input.reason);
        if needs_reason && review_reason.is_none() && !skip_reason {
            return Err(RunError::ReviewReasonRequired);
        }
        Ok(EventKind::StatusCorrected {
            step_id,
            from,
            to: status,
            actual: input.actual,
            reason: input.reason,
            category: if status == StepStatus::Blocked {
                input.blocked_category
            } else {
                None
            },
            review_reason,
        })
    }

    /// Check a result for a step (AC-M06.1). A step whose latest attempt
    /// already has a result is changed in place (`StatusChanged`, "Changed
    /// during run"); only Retry step starts a new attempt (AC-M06.3, F09 P2-1).
    pub fn set_status(&self, step_id: Uuid, status: StepStatus, input: ResultInput) -> Result<EventKind, RunError> {
        self.set_status_with(step_id, status, input, None)
    }

    /// [`Run::set_status`] with the Fail severity (F10-16). A severity on
    /// any other status is dropped: only a Fail has one.
    pub fn set_status_with(
        &self,
        step_id: Uuid,
        status: StepStatus,
        input: ResultInput,
        severity: Option<Severity>,
    ) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        let severity = severity.filter(|_| status == StepStatus::Fail);
        let i = self.step_index(step_id)?;
        Self::check_result(status, &input)?;
        let blocked_category = if status == StepStatus::Blocked {
            input.blocked_category
        } else {
            None
        };
        match self.steps[i].attempts.last() {
            Some(a) if a.finished_at.is_some() => Ok(EventKind::StatusChanged {
                step_id,
                from: a.status,
                to: status,
                actual: input.actual,
                blocked_category,
                reason: input.reason,
                severity,
            }),
            _ => Ok(EventKind::StatusSet {
                step_id,
                status,
                actual: input.actual,
                blocked_category,
                reason: input.reason,
                severity,
            }),
        }
    }

    /// True when `set_status` would record exactly what the step already
    /// has (a double click, a second P): the caller logs nothing (F09-2).
    pub fn status_unchanged(&self, step_id: Uuid, status: StepStatus, input: &ResultInput) -> bool {
        self.status_unchanged_inner(step_id, status, input, None)
    }

    /// [`Run::status_unchanged`] that also compares the Fail severity
    /// (F10-16): changing only the severity is a change.
    pub fn status_unchanged_with(
        &self,
        step_id: Uuid,
        status: StepStatus,
        input: &ResultInput,
        severity: Option<Severity>,
    ) -> bool {
        let severity = severity.filter(|_| status == StepStatus::Fail);
        self.status_unchanged_inner(step_id, status, input, Some(severity))
    }

    fn status_unchanged_inner(
        &self,
        step_id: Uuid,
        status: StepStatus,
        input: &ResultInput,
        severity: Option<Option<Severity>>,
    ) -> bool {
        let norm = |v: &Option<String>| {
            v.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        };
        let Ok(i) = self.step_index(step_id) else {
            return false;
        };
        let category = if status == StepStatus::Blocked {
            input.blocked_category
        } else {
            None
        };
        self.steps[i].attempts.last().is_some_and(|a| {
            a.finished_at.is_some()
                && a.status == status
                && norm(&a.actual) == norm(&input.actual)
                && norm(&a.reason) == norm(&input.reason)
                && a.blocked_category == category
                && severity.is_none_or(|sev| a.severity == sev)
        })
    }

    /// Undo the last mark of a step (F09-1): only while the run is active
    /// and nothing else changed the step's result since.
    pub fn undo_mark(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        self.ensure_active()?;
        match &self.last_mark {
            Some(m) if m.step_id == step_id && self.step_index(step_id).is_ok() => {
                Ok(EventKind::StatusReverted { step_id })
            }
            _ => Err(RunError::NothingToUndo),
        }
    }

    /// The step after `index` to move to after a mark (F09-9): the next Not
    /// run step after it, else in a Quick run the empty slot when `index` is
    /// the last step. `None` = stay.
    pub fn advance_target(&self, index: usize) -> Option<usize> {
        let next = self
            .steps
            .iter()
            .enumerate()
            .skip(index + 1)
            .find(|(_, s)| s.status() == StepStatus::NotRun)
            .map(|(i, _)| i);
        next.or_else(|| (self.header.quick && index + 1 == self.steps.len()).then_some(self.steps.len()))
    }

    /// Steps with at least one kept image and no result (F04-8): Finish asks
    /// whether to mark them Passed.
    pub fn captured_unmarked(&self) -> Vec<Uuid> {
        self.steps
            .iter()
            .filter(|s| s.status() == StepStatus::NotRun && self.images_of(s.step_id).next().is_some())
            .map(|s| s.step_id)
            .collect()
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
        limits::check(Field::StepText, &text)?;
        let mut step = Step::from_spec(&StepSpec {
            text,
            ..Default::default()
        });
        step.added = true;
        Ok(EventKind::StepAdded { after, step })
    }

    /// A capture in a quick run on the empty slot after the last step
    /// creates a step at the end (AC-M02.2, F04 P2-2). A capture on a step
    /// the tester went back to with ‹ adds to that step.
    pub fn needs_step_for_capture(&self) -> bool {
        self.header.quick && self.current_step().is_none()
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

    /// Header for a retest: a new run with the earlier run's steps (their
    /// names too, also for a Quick run), every step reset. The build and
    /// commit are cleared (K-R2 17, F16-1); the caller sets the tester, app
    /// version and OS of now (F16-2). Returns None when nothing failed.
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
        let mut environment = self.header.environment.clone();
        environment.build = None;
        environment.commit_sha = None;
        Some(RunHeader {
            id: new_id,
            retest_of: Some(self.header.id),
            case,
            environment,
            ..self.header.clone()
        })
    }

    // ---- bugs, drafts and restore (spec K4, K5 E6, U3) ----

    /// A step by ID, also a deleted one (for bug drafts of a deleted step).
    pub fn step(&self, id: Uuid) -> Option<&Step> {
        self.steps.iter().find(|s| s.step_id == id)
    }

    /// Log a bug draft before a Jira create. The step must exist. Allowed
    /// after the run ended (Review).
    pub fn bug_draft(
        &self,
        step_id: Uuid,
        bug_uuid: Uuid,
        fields: serde_json::Value,
        post_sent: bool,
    ) -> Result<EventKind, RunError> {
        self.step_index(step_id)?;
        Ok(EventKind::BugDraft {
            step_id,
            bug_uuid,
            fields,
            post_sent,
        })
    }

    /// The newest bug draft of a step with no `BugLinked` yet (K-R2 item 5):
    /// reopening the form reuses it, with the same uuid.
    pub fn unresolved_bug_draft(&self, step_id: Uuid) -> Option<&BugDraftRec> {
        self.bug_drafts
            .iter()
            .rev()
            .find(|d| d.step_id == step_id && !d.resolved)
    }

    /// A bug draft by uuid.
    pub fn bug_draft_by_uuid(&self, bug_uuid: Uuid) -> Option<&BugDraftRec> {
        self.bug_drafts.iter().find(|d| d.bug_uuid == bug_uuid)
    }

    /// Link a bug to a step (logged or existing). The key follows the U8
    /// rule; the same bug twice on one step is refused (b.dup). One bug may
    /// be on several steps.
    #[allow(clippy::too_many_arguments)]
    pub fn link_bug(
        &self,
        step_id: Uuid,
        key: &str,
        summary: &str,
        status: &str,
        created: bool,
        bug_uuid: Option<Uuid>,
    ) -> Result<EventKind, RunError> {
        let i = self.step_index(step_id)?;
        let key = normalize_jira_key(key).ok_or(RunError::BadJiraKey)?;
        if self.steps[i].bugs.iter().any(|b| b.key == key) {
            return Err(RunError::AlreadyLinked(key));
        }
        Ok(EventKind::BugLinked {
            step_id,
            key,
            summary: limits::shorten_utf16(summary, Field::BugSummary.max()),
            status: status.trim().to_string(),
            created,
            bug_uuid,
        })
    }

    /// "Remove from this step" (local only).
    pub fn unlink_bug(&self, step_id: Uuid, key: &str) -> Result<EventKind, RunError> {
        let i = self.step_index(step_id)?;
        let key = key.trim().to_ascii_uppercase();
        if !self.steps[i].bugs.iter().any(|b| b.key == key) {
            return Err(RunError::NotLinked(key));
        }
        Ok(EventKind::BugUnlinked { step_id, key })
    }

    /// Keep panel text as a draft (U3). Fail, Blocked or Skipped only; text
    /// over the field's limit is refused, never cut. Empty text clears.
    pub fn save_draft(
        &self,
        step_id: Uuid,
        status: StepStatus,
        text: &str,
        category: Option<BlockedCategory>,
    ) -> Result<EventKind, RunError> {
        self.step_index(step_id)?;
        let field = match status {
            StepStatus::Fail | StepStatus::Blocked => Field::Actual,
            StepStatus::Skipped => Field::Reason,
            _ => return Err(RunError::DraftStatus),
        };
        limits::check(field, text)?;
        Ok(EventKind::DraftSaved {
            step_id,
            status,
            text: text.to_string(),
            category: if status == StepStatus::Blocked { category } else { None },
        })
    }

    /// Put a removed image back (E6). An image of a deleted step comes back
    /// with its step.
    pub fn restore_evidence(&self, id: Uuid) -> Result<EventKind, RunError> {
        let e = self
            .evidence
            .iter()
            .find(|e| e.id == id)
            .ok_or(RunError::NoSuchEvidence)?;
        if !e.removed {
            return Err(RunError::NotRemoved);
        }
        if self.step_index(e.step_id).is_err() {
            return Err(RunError::StepIsDeleted);
        }
        Ok(EventKind::EvidenceRestored { id })
    }

    /// Put a deleted step back (E6).
    pub fn restore_step(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        if !self.deleted_steps.iter().any(|d| d.step.step_id == step_id) {
            return Err(RunError::NotRemoved);
        }
        Ok(EventKind::StepRestored { step_id })
    }

    /// Images and steps removed in Review that can be restored, oldest first.
    pub fn removed(&self) -> Vec<Removed<'_>> {
        let mut out: Vec<(Stamp, Removed<'_>)> = self
            .removed_at
            .iter()
            .filter_map(|(id, at)| {
                let e = self.evidence.iter().find(|e| e.id == *id)?;
                (e.removed && e.is_image() && self.step_index(e.step_id).is_ok())
                    .then_some((*at, Removed::Image { evidence: e, at: *at }))
            })
            .chain(self.deleted_steps.iter().map(|d| (d.at, Removed::Step(d))))
            .collect();
        out.sort_by_key(|(at, _)| at.utc_ms);
        out.into_iter().map(|(_, r)| r).collect()
    }

    /// Report versions whose files show an image that is removed now (E3).
    pub fn versions_with_removed_images(&self) -> Vec<u32> {
        let removed: std::collections::HashSet<Uuid> =
            self.evidence.iter().filter(|e| e.removed).map(|e| e.id).collect();
        self.export_images
            .iter()
            .filter(|(_, ids)| ids.iter().any(|id| removed.contains(id)))
            .map(|(v, _)| *v)
            .collect()
    }

    /// Steps whose result an AI app set and the tester has not confirmed
    /// or rejected (FD-24: Finish and Export ask about them).
    pub fn unconfirmed_agent_results(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.agent_result.as_deref().is_some_and(AgentResult::unconfirmed))
            .count()
    }

    fn open_agent_result(&self, step_id: Uuid) -> Result<&AgentResult, RunError> {
        let i = self.step_index(step_id)?;
        self.steps[i]
            .agent_result
            .as_deref()
            .filter(|a| a.unconfirmed())
            .ok_or(RunError::NoAgentResult)
    }

    /// Review Confirm (FD-21). Human only: the caller logs it with the human
    /// actor; replay ignores it from anyone else. Also on an ended run.
    pub fn confirm_result(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        let a = self.open_agent_result(step_id)?;
        Ok(EventKind::ResultConfirmed { step_id, seq: a.seq })
    }

    /// Review Reject (FD-21): the step gets back the result it had before AI
    /// apps set it. Human only.
    pub fn reject_result(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        let a = self.open_agent_result(step_id)?;
        let step = &self.steps[self.step_index(step_id)?];
        // The note goes back too when an AI app wrote the one there now; a
        // note the tester wrote after the AI result stays (final review 4).
        let note = (step.note_by.is_some() && step.note != a.prior_note).then(|| a.prior_note.clone());
        Ok(EventKind::ResultRejected {
            step_id,
            reject_of: a.seq,
            status: a.prior.status,
            actual: a.prior.actual.clone(),
            blocked_category: a.prior.blocked_category,
            reason: a.prior.reason.clone(),
            note,
            severity: a.prior.severity,
        })
    }

    /// Undo of Reject (the 8 s toast): the AI result is back, not confirmed.
    /// Human only.
    pub fn unreject_result(&self, step_id: Uuid) -> Result<EventKind, RunError> {
        let i = self.step_index(step_id)?;
        let a = self.steps[i]
            .agent_result
            .as_ref()
            .filter(|a| a.rejected_at.is_some())
            .ok_or(RunError::NotRejected)?;
        Ok(EventKind::ResultUnrejected {
            step_id,
            reject_of: a.seq,
        })
    }

    /// What Reject would put back if this event is an AI write: the result
    /// from before the first AI write still open; a confirmed or rejected AI
    /// result is the tester's now, so the step's current result.
    fn prior_result(&self, step_id: Uuid) -> Option<ResultFields> {
        let step = &self.steps[self.step_index(step_id).ok()?];
        match &step.agent_result {
            Some(a) if a.unconfirmed() => Some(a.prior.clone()),
            _ => Some(ResultFields::of(step)),
        }
    }

    /// After a result event: an agent sets an unconfirmed AI result (a later
    /// agent write replaces it, so an old confirm no longer covers it); any
    /// other actor clears it (E4 replay rules).
    fn mark_result(&mut self, ev: &Event, step_id: Uuid, prior: Option<ResultFields>) {
        let Ok(i) = self.step_index(step_id) else {
            return;
        };
        let step = &mut self.steps[i];
        // The note from before the first AI write still open (the AI app's
        // own note comes in a later event of the same call).
        let (prior_note, prior_note_by) = match &step.agent_result {
            Some(a) if a.unconfirmed() => (a.prior_note.clone(), a.prior_note_by.clone()),
            _ => (step.note.clone(), step.note_by.clone()),
        };
        step.agent_result = match (ev.actor.client(), prior) {
            (Some(client), Some(prior)) => Some(Box::new(AgentResult {
                client: client.to_string(),
                seq: ev.seq,
                set: ResultFields::of(step),
                prior,
                prior_note,
                prior_note_by,
                confirmed_by: None,
                rejected_at: None,
            })),
            _ => None,
        };
    }

    /// Agent activity (FD-23): agent writes and the `agentActivity` events.
    /// A refusal merges into the newest row when the app, action and code
    /// are the same and it came within [`ACTIVITY_MERGE_MS`].
    fn note_activity(&mut self, ev: &Event) {
        let Some(client) = ev.actor.client() else {
            return;
        };
        let (action, step_id, code, count) = match &ev.kind {
            EventKind::StatusSet { step_id, .. } | EventKind::StatusChanged { step_id, .. } => {
                ("step_set_status", Some(*step_id), None, 1)
            }
            EventKind::StepAdded { step, .. } => ("step_add", Some(step.step_id), None, 1),
            EventKind::EvidenceAdded { evidence } => ("run_capture", Some(evidence.step_id), None, 1),
            EventKind::AgentActivity {
                action,
                step_id,
                code,
                count,
            } => (action.as_str(), *step_id, code.clone(), (*count).max(1)),
            _ => return,
        };
        if let Some(last) = self.activity.last_mut() {
            if code.is_some()
                && last.code == code
                && last.action == action
                && last.client == client
                && ev.at.utc_ms.saturating_sub(last.at.utc_ms) < ACTIVITY_MERGE_MS
            {
                last.count = last.count.saturating_add(count);
                last.at = ev.at;
                return;
            }
        }
        self.activity.push(ActivityRec {
            at: ev.at,
            client: client.to_string(),
            action: action.to_string(),
            step_id,
            code,
            count,
        });
    }

    /// After a mark on a Quick run's last step with the cursor on it, the
    /// cursor goes to the empty slot (the bar showed the slot there before
    /// 0.9 too, so old logs replay the same).
    fn slot_after_mark(&mut self, i: usize) {
        if self.header.quick && self.state == RunState::Active && i + 1 == self.steps.len() && self.cursor == i {
            self.cursor = self.steps.len();
        }
    }

    /// Apply an event that has been written to the log.
    pub fn apply(&mut self, ev: &Event) {
        self.last_seq = ev.seq;
        // FD-21: confirm, reject and undo-reject only from a person.
        if ev.is_refused_human_only() {
            return;
        }
        if ev.kind.moves_rev() {
            self.rev = ev.seq;
            if let Some(r) = ev.actor.request_id() {
                self.agent_requests.insert(r.to_string(), ev.seq);
            }
        }
        let result_of = match &ev.kind {
            EventKind::StatusSet { step_id, .. }
            | EventKind::StatusChanged { step_id, .. }
            | EventKind::StatusCorrected { step_id, .. }
            | EventKind::AttemptStarted { step_id, .. } => Some((*step_id, self.prior_result(*step_id))),
            _ => None,
        };
        // Undo covers only the newest mark, and only until something else
        // changes results or the run's shape.
        let cleared = if matches!(
            ev.kind,
            EventKind::AttemptStarted { .. }
                | EventKind::StatusCorrected { .. }
                | EventKind::RunStopped { .. }
                | EventKind::RunFinished
                | EventKind::RunReopened
                | EventKind::StepDeleted { .. }
                | EventKind::StepRestored { .. }
                | EventKind::StatusReverted { .. }
                | EventKind::ResultRejected { .. }
                | EventKind::ResultUnrejected { .. }
        ) {
            self.last_mark.take()
        } else {
            None
        };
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
                        severity: None,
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
                severity,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    let created = step.attempts.last().is_none_or(|a| a.finished_at.is_some());
                    self.last_mark = Some(LastMark {
                        step_id: *step_id,
                        seq: ev.seq,
                        status: *status,
                        prev: if created { None } else { step.attempts.last().cloned() },
                        prev_draft: step.draft.clone(),
                        change: false,
                        prev_agent: step.agent_result.clone(),
                    });
                    if created {
                        let number = step.attempts.len() as u32 + 1;
                        step.attempts.push(Attempt {
                            number,
                            status: StepStatus::NotRun,
                            actual: None,
                            blocked_category: None,
                            reason: None,
                            severity: None,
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
                    a.severity = severity.filter(|_| *status == StepStatus::Fail);
                    a.finished_at = Some(ev.at);
                    step.draft = None;
                    // The cursor stays: the UI moves on with `Navigated`
                    // after Pass or Skip; Fail and Blocked stay for Retry.
                    self.slot_after_mark(i);
                }
            }
            EventKind::StatusChanged {
                step_id,
                from,
                to,
                actual,
                blocked_category,
                reason,
                severity,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    let Some(a) = step.attempts.last_mut() else {
                        return;
                    };
                    let prev = a.clone();
                    let was = was_text(&prev);
                    a.status = *to;
                    a.actual = actual.clone();
                    a.blocked_category = *blocked_category;
                    a.reason = reason.clone();
                    a.severity = severity.filter(|_| *to == StepStatus::Fail);
                    a.finished_at = Some(ev.at);
                    step.changes.push(StatusChange {
                        at: ev.at,
                        from: *from,
                        to: *to,
                        source: ChangeSource::Run,
                        was,
                        reason: None,
                    });
                    self.last_mark = Some(LastMark {
                        step_id: *step_id,
                        seq: ev.seq,
                        status: *to,
                        prev: Some(prev),
                        prev_draft: step.draft.take(),
                        change: true,
                        prev_agent: step.agent_result.clone(),
                    });
                    self.changed_since_export = self.report_version > 0;
                    self.slot_after_mark(i);
                }
            }
            EventKind::StatusReverted { step_id } => {
                // `last_mark` was taken above.
                if let (Some(m), Ok(i)) = (cleared, self.step_index(*step_id)) {
                    if m.step_id == *step_id {
                        let step = &mut self.steps[i];
                        match m.prev {
                            Some(p) => {
                                if let Some(a) = step.attempts.last_mut() {
                                    a.status = p.status;
                                    a.actual = p.actual;
                                    a.blocked_category = p.blocked_category;
                                    a.reason = p.reason;
                                    a.severity = p.severity;
                                    a.finished_at = p.finished_at;
                                }
                            }
                            None => {
                                step.attempts.pop();
                            }
                        }
                        if m.change {
                            step.changes.pop();
                        }
                        step.draft = m.prev_draft;
                        step.agent_result = m.prev_agent;
                        self.cursor = i;
                        self.changed_since_export = self.report_version > 0;
                    }
                }
            }
            EventKind::StepAdded { after, step } => {
                let at = match after {
                    Some(a) => self.step_index(*a).map(|i| i + 1).unwrap_or(self.steps.len()),
                    None => self.steps.len(),
                };
                let mut step = step.clone();
                step.added_by = ev.actor.client().map(str::to_string);
                self.steps.insert(at, step);
                if step_added_by_agent(ev) {
                    // FD-12: the tester stays on their step.
                    if at <= self.cursor {
                        self.cursor += 1;
                    }
                } else {
                    self.cursor = at;
                }
            }
            EventKind::NoteSet { step_id, note } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].note = note.clone();
                    self.steps[i].note_by = ev.actor.client().map(str::to_string);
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
                let mut evidence = evidence.clone();
                evidence.by_agent = ev.actor.client().map(str::to_string);
                self.evidence.push(evidence);
            }
            EventKind::EvidenceRemoved { id } => {
                if let Some(e) = self.evidence.iter_mut().find(|e| e.id == *id) {
                    e.removed = true;
                    self.removed_at.retain(|(r, _)| r != id);
                    self.removed_at.push((*id, ev.at));
                }
                self.changed_since_export = self.report_version > 0;
            }
            EventKind::EvidenceRestored { id } => {
                if let Some(e) = self.evidence.iter_mut().find(|e| e.id == *id) {
                    e.removed = false;
                    self.removed_at.retain(|(r, _)| r != id);
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::StepRestored { step_id } => {
                if let Some(pos) = self.deleted_steps.iter().position(|d| d.step.step_id == *step_id) {
                    let d = self.deleted_steps.remove(pos);
                    let on_slot = self.on_slot();
                    let at = d.index.min(self.steps.len());
                    self.steps.insert(at, d.step);
                    for e in self.evidence.iter_mut().filter(|e| d.evidence_ids.contains(&e.id)) {
                        e.removed = false;
                    }
                    if on_slot || (at <= self.cursor && self.cursor + 1 < self.steps.len()) {
                        self.cursor += 1;
                    }
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::BugDraft {
                step_id,
                bug_uuid,
                fields,
                post_sent,
            } => match self.bug_drafts.iter_mut().find(|d| d.bug_uuid == *bug_uuid) {
                Some(d) => {
                    d.fields = fields.clone();
                    // Once sent, always "maybe created".
                    d.post_sent |= *post_sent;
                }
                None => self.bug_drafts.push(BugDraftRec {
                    step_id: *step_id,
                    bug_uuid: *bug_uuid,
                    fields: fields.clone(),
                    post_sent: *post_sent,
                    at: ev.at,
                    resolved: false,
                }),
            },
            EventKind::BugLinked {
                step_id,
                key,
                summary,
                status,
                created,
                bug_uuid,
            } => {
                if let Some(u) = bug_uuid {
                    if let Some(d) = self.bug_drafts.iter_mut().find(|d| d.bug_uuid == *u) {
                        d.resolved = true;
                    }
                }
                let target = self
                    .steps
                    .iter_mut()
                    .chain(self.deleted_steps.iter_mut().map(|d| &mut d.step))
                    .find(|s| s.step_id == *step_id);
                if let Some(step) = target {
                    if !step.bugs.iter().any(|b| b.key == *key) {
                        step.bugs.push(BugRef {
                            key: key.clone(),
                            summary: summary.clone(),
                            status: status.clone(),
                            created: *created,
                            at: ev.at,
                            bug_uuid: *bug_uuid,
                        });
                    }
                }
                // BugLinked marks the report stale (K-R2 item 14).
                self.changed_since_export = self.report_version > 0;
            }
            EventKind::BugUnlinked { step_id, key } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].bugs.retain(|b| b.key != *key);
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::DraftSaved {
                step_id,
                status,
                text,
                category,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    self.steps[i].draft = (!text.trim().is_empty() || category.is_some()).then(|| Draft {
                        status: *status,
                        text: text.clone(),
                        category: *category,
                    });
                }
            }
            EventKind::StepTextSet { step_id, text } => {
                let active = self.state == RunState::Active;
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    // Naming a step that is still being tested is authoring
                    // (Quick-run bar); renaming a done step is a correction.
                    if step.text != *text && (!active || step.status() != StepStatus::NotRun) {
                        if !step.name_edited && !step.text.trim().is_empty() {
                            step.original_text = Some(step.text.clone());
                        }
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
                review_reason,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    let was = step.attempts.last().and_then(was_text);
                    if step.attempts.is_empty() {
                        step.attempts.push(Attempt {
                            number: 1,
                            status: StepStatus::NotRun,
                            actual: None,
                            blocked_category: None,
                            reason: None,
                            severity: None,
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
                        if *to != StepStatus::Fail {
                            a.severity = None;
                        }
                        a.finished_at.get_or_insert(ev.at);
                    }
                    step.changes.push(StatusChange {
                        at: ev.at,
                        from: *from,
                        to: *to,
                        source: ChangeSource::Review,
                        was,
                        reason: review_reason.clone(),
                    });
                    step.draft = None;
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::Navigated { index } => {
                if *index <= self.max_cursor() {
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
                            severity: None,
                            started_at: ev.at,
                            finished_at: Some(ev.at),
                            evidence_ids: Vec::new(),
                        });
                    }
                }
                self.state = RunState::Stopped;
                self.ended_at = Some(ev.at);
                self.overall_at_end = Some(self.rule_overall());
            }
            EventKind::RunFinished => {
                self.state = RunState::Finished;
                self.ended_at = Some(ev.at);
                self.overall_at_end = Some(self.rule_overall());
            }
            EventKind::OverallOverridden { result, reason } => {
                self.overall_override = result.map(|r| OverallOverride {
                    result: r,
                    reason: reason.clone(),
                    at: ev.at,
                });
                self.changed_since_export = self.report_version > 0;
            }
            EventKind::StepDeleted { step_id } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = self.steps.remove(i);
                    let mut images = 0;
                    let mut evidence_ids = Vec::new();
                    for e in self.evidence.iter_mut().filter(|e| e.step_id == *step_id) {
                        if !e.removed {
                            images += usize::from(e.is_image());
                            evidence_ids.push(e.id);
                        }
                        e.removed = true;
                    }
                    self.deleted_steps.push(DeletedStep {
                        text: step.text.clone(),
                        at: ev.at,
                        images,
                        step,
                        index: i,
                        evidence_ids,
                    });
                    // The current step deleted: the next one, else the previous one.
                    if i < self.cursor || (i == self.cursor && i == self.steps.len()) {
                        self.cursor = self.cursor.saturating_sub(1);
                    }
                    self.changed_since_export = self.report_version > 0;
                }
            }
            EventKind::RunReopened => {
                // Results will change again: the override no longer holds.
                self.overall_override = None;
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
                let shown = self
                    .evidence
                    .iter()
                    .filter(|e| !e.removed && e.is_image())
                    .map(|e| e.id);
                self.export_images.push((*version, shown.collect()));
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
            EventKind::ResultConfirmed { step_id, seq } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let open = self.steps[i]
                        .agent_result
                        .as_mut()
                        .filter(|a| a.seq == *seq && a.unconfirmed());
                    if let Some(a) = open {
                        a.confirmed_by = Some(ev.at);
                        self.changed_since_export = self.report_version > 0;
                    }
                }
            }
            EventKind::ResultRejected {
                step_id,
                reject_of,
                status,
                actual,
                blocked_category,
                reason,
                note,
                severity,
            } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    let open = step
                        .agent_result
                        .as_mut()
                        .filter(|a| a.seq == *reject_of && a.unconfirmed());
                    if let Some(a) = open {
                        a.rejected_at = Some(ev.at);
                        let note_by = a.prior_note_by.clone();
                        let back = ResultFields {
                            status: *status,
                            actual: actual.clone(),
                            blocked_category: *blocked_category,
                            reason: reason.clone(),
                            severity: *severity,
                        };
                        back.put(step, ev.at);
                        if let Some(n) = note {
                            step.note = n.clone();
                            step.note_by = note_by;
                        }
                        self.changed_since_export = self.report_version > 0;
                    }
                }
            }
            EventKind::ResultUnrejected { step_id, reject_of } => {
                if let Ok(i) = self.step_index(*step_id) {
                    let step = &mut self.steps[i];
                    let rejected = step
                        .agent_result
                        .as_mut()
                        .filter(|a| a.seq == *reject_of && a.rejected_at.is_some());
                    if let Some(a) = rejected {
                        a.rejected_at = None;
                        a.confirmed_by = None;
                        let set = a.set.clone();
                        set.put(step, ev.at);
                        self.changed_since_export = self.report_version > 0;
                    }
                }
            }
            EventKind::ClockChanged { .. }
            | EventKind::DisplayChanged
            | EventKind::CaptureFailed { .. }
            | EventKind::AgentActivity { .. }
            | EventKind::Unknown => {}
        }
        self.note_activity(ev);
        if let Some((step_id, prior)) = result_of {
            match ev.kind {
                EventKind::StatusSet { .. } | EventKind::StatusChanged { .. } => self.mark_result(ev, step_id, prior),
                // A Review correction or a retry is the tester's: the AI
                // result no longer stands.
                _ => {
                    if let Ok(i) = self.step_index(step_id) {
                        self.steps[i].agent_result = None;
                    }
                }
            }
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
                actor: crate::eventlog::Actor::Human,
                kind: Run::start(h),
            };
            let run = Run::replay(std::slice::from_ref(&first)).unwrap();
            Driver { run, log: vec![first] }
        }
        fn exec(&mut self, kind: EventKind) {
            let ev = Event {
                seq: self.log.len() as u64,
                at: at(self.log.len() as i64),
                actor: crate::eventlog::Actor::Human,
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
            d.run
                .correct_status(a, StepStatus::NotRun, ResultInput::default(), None),
            Err(RunError::NotRunByHand),
            "a step nobody tested cannot be un-tested"
        );
        assert_eq!(
            d.run.correct_status(a, StepStatus::Blocked, fail("down"), None),
            Err(RunError::CategoryRequired),
            "same rules as set_status"
        );
        assert_eq!(
            d.run.correct_status(a, StepStatus::Pass, ResultInput::default(), None),
            Err(RunError::ReviewReasonRequired),
            "F13-2: Fail -> Pass in Review needs a reason"
        );
        let e = d
            .run
            .correct_status(
                a,
                StepStatus::Pass,
                ResultInput::default(),
                Some("Retested by hand".into()),
            )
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
                to: StepStatus::Pass,
                source: ChangeSource::Review,
                was: Some("500 error".into()),
                reason: Some("Retested by hand".into()),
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
        // F04-1: a Quick-run step may be unnamed ("Step N" is display only).
        assert!(d.run.set_step_text(id, "  ".into()).is_ok());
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
            None,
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
            actor: crate::eventlog::Actor::Human,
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
            actor: crate::eventlog::Actor::Human,
            kind: EventKind::StatusSet {
                step_id: id,
                status: StepStatus::Pass,
                actual: None,
                blocked_category: None,
                reason: None,
                severity: None,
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
            actor: crate::eventlog::Actor::Human,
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

    /// F16-1: a retest clears the build and commit; it keeps the case, the
    /// Jira key, base URL, browser, test account and the step names.
    #[test]
    fn retest_header_clears_the_build_and_keeps_the_rest() {
        let mut h0 = header(true, &["Open the cart", ""]);
        h0.environment.build = Some("2.14.0".into());
        h0.environment.commit_sha = Some("abc123".into());
        h0.environment.base_url = Some("https://demo.store.test".into());
        h0.environment.browser = Some("Chrome 131".into());
        h0.environment.test_account = Some("guest".into());
        h0.case.jira_key = Some("QA-1423".into());
        let mut d = Driver::new(h0);
        let e = d.run.set_status(d.id(0), StepStatus::Fail, fail("x")).unwrap();
        d.exec(e);
        let h = d.run.retest_header(Uuid::new_v4()).unwrap();
        assert_eq!((h.environment.build, h.environment.commit_sha), (None, None));
        assert_eq!(h.environment.base_url.as_deref(), Some("https://demo.store.test"));
        assert_eq!(h.environment.browser.as_deref(), Some("Chrome 131"));
        assert_eq!(h.environment.test_account.as_deref(), Some("guest"));
        assert_eq!(h.case.jira_key.as_deref(), Some("QA-1423"));
        assert!(h.quick);
        let names: Vec<&str> = h.case.steps.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(names, ["Open the cart", ""]);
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

    fn evidence(step_id: Uuid, n: u32) -> Evidence {
        Evidence {
            id: Uuid::new_v4(),
            step_id,
            attempt: 1,
            file: format!("images/step-{step_id}_{n}.png"),
            kind: EvidenceKind::Screenshot,
            captured_at: at(n as i64),
            mode: None,
            display_id: None,
            rect: None,
            scale: None,
            sha256: "00".repeat(32),
            imported: false,
            import_source: None,
            removed: false,
            excluded_from_upload: false,
            api: None,
            console_entries: None,
            by_agent: None,
        }
    }

    fn reload(d: &Driver) -> Run {
        let lines: String = d.log.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
        Run::replay(&crate::eventlog::read_log(&lines).events).unwrap()
    }

    /// K4-2 ★ (core): a step keeps a list of bugs; the same bug twice on one
    /// step is refused (b.dup) but may be on another step. Keys follow U8.
    #[test]
    fn bugs_are_a_list_per_step_and_a_duplicate_is_refused_k4_2() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .link_bug(d.id(0), " qa-1 ", "Cart empty", "To Do", true, None)
            .unwrap();
        d.exec(e);
        let e = d
            .run
            .link_bug(d.id(0), "QA-2", "Total wrong", "Open", false, None)
            .unwrap();
        d.exec(e);
        let keys: Vec<&str> = d.run.steps[0].bugs.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["QA-1", "QA-2"]);
        assert_eq!(
            d.run
                .link_bug(d.id(0), "qa-1", "", "", false, None)
                .unwrap_err()
                .to_string(),
            "QA-1 is already linked to this step"
        );
        assert!(
            d.run.link_bug(d.id(1), "QA-1", "", "", false, None).is_ok(),
            "one bug, several steps"
        );
        assert_eq!(
            d.run.link_bug(d.id(1), "QA-0", "", "", false, None),
            Err(RunError::BadJiraKey)
        );
        let e = d.run.unlink_bug(d.id(0), "QA-1").unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].bugs.len(), 1);
        assert_eq!(reload(&d), d.run, "bugs survive replay");
    }

    /// K4-1 ★ (core): the draft uuid is reused until a bug is linked with it,
    /// and `post_sent` stays true once set (only a search may follow).
    #[test]
    fn an_unresolved_bug_draft_is_reused_k4_1() {
        let mut d = Driver::new(header(false, &["a"]));
        let u = Uuid::new_v4();
        assert!(d.run.unresolved_bug_draft(d.id(0)).is_none());
        let e = d
            .run
            .bug_draft(d.id(0), u, serde_json::json!({"summary": "x"}), false)
            .unwrap();
        d.exec(e);
        let e = d
            .run
            .bug_draft(d.id(0), u, serde_json::json!({"summary": "x"}), true)
            .unwrap();
        d.exec(e);
        let e = d
            .run
            .bug_draft(d.id(0), u, serde_json::json!({"summary": "y"}), false)
            .unwrap();
        d.exec(e);
        let again = reload(&d);
        let draft = again.unresolved_bug_draft(d.id(0)).unwrap();
        assert_eq!((draft.bug_uuid, draft.post_sent), (u, true));
        assert_eq!(draft.fields["summary"], "y");
        let e = d.run.link_bug(d.id(0), "QA-7", "x", "To Do", true, Some(u)).unwrap();
        d.exec(e);
        assert!(d.run.unresolved_bug_draft(d.id(0)).is_none());
        assert!(d.run.bug_draft_by_uuid(u).unwrap().resolved);
    }

    /// U3 (core): a draft is kept per step and cleared by saving a status.
    #[test]
    fn drafts_are_kept_until_a_status_is_saved_u3() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let e = d
            .run
            .save_draft(
                d.id(0),
                StepStatus::Blocked,
                "503 on pay",
                Some(BlockedCategory::ThirdParty),
            )
            .unwrap();
        d.exec(e);
        let draft = reload(&d).steps[0].draft.clone().unwrap();
        assert_eq!(draft.text, "503 on pay");
        assert_eq!(draft.category, Some(BlockedCategory::ThirdParty));
        assert_eq!(d.run.steps[0].status(), StepStatus::NotRun, "the status is not changed");
        assert_eq!(
            d.run.save_draft(d.id(0), StepStatus::Pass, "x", None),
            Err(RunError::DraftStatus)
        );
        assert!(d
            .run
            .save_draft(d.id(0), StepStatus::Fail, &"a".repeat(5001), None)
            .is_err());
        let e = d.run.set_status(d.id(0), StepStatus::Fail, fail("503")).unwrap();
        d.exec(e);
        assert!(d.run.steps[0].draft.is_none());
    }

    /// E6 / X-2 (core): a removed image and a deleted step come back with
    /// Restore; the step brings its images, bugs and draft, and the run is
    /// marked changed since export.
    #[test]
    fn restore_brings_back_images_and_steps_e6() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        let (s0, s1) = (d.id(0), d.id(1));
        let (e0, e1, e2) = (evidence(s0, 1), evidence(s1, 1), evidence(s1, 2));
        for e in [e0.clone(), e1.clone(), e2.clone()] {
            let k = d.run.add_evidence(e).unwrap();
            d.exec(k);
        }
        d.exec(EventKind::ExportDone {
            result: OverallResult::Incomplete,
            version: 1,
            folder: None,
            stem: None,
        });
        let k = d.run.remove_evidence(e2.id).unwrap();
        d.exec(k);
        let k = d.run.save_draft(s1, StepStatus::Fail, "typed", None).unwrap();
        d.exec(k);
        let k = d.run.link_bug(s1, "QA-3", "", "", true, None).unwrap();
        d.exec(k);
        let k = d.run.delete_step(s1).unwrap();
        d.exec(k);
        assert_eq!(
            d.run.removed().len(),
            1,
            "the image of a deleted step goes with its step"
        );
        assert_eq!(d.run.restore_evidence(e2.id), Err(RunError::StepIsDeleted));
        assert_eq!(d.run.versions_with_removed_images(), vec![1]);
        let k = d.run.restore_step(s1).unwrap();
        d.exec(k);
        assert_eq!(d.run.steps[1].step_id, s1, "back in its place");
        assert_eq!(d.run.steps[1].bugs.len(), 1);
        assert_eq!(d.run.steps[1].draft.as_ref().map(|x| x.text.as_str()), Some("typed"));
        assert!(!d.run.evidence.iter().find(|e| e.id == e1.id).unwrap().removed);
        assert!(
            d.run.evidence.iter().find(|e| e.id == e2.id).unwrap().removed,
            "removed before the delete"
        );
        let k = d.run.restore_evidence(e2.id).unwrap();
        d.exec(k);
        assert!(d.run.removed().is_empty());
        assert!(d.run.changed_since_export);
        assert_eq!(d.run.restore_evidence(e2.id), Err(RunError::NotRemoved));
        assert_eq!(reload(&d), d.run);
    }

    /// E8-2 ★ (core): step text over 2,000 characters is refused with the
    /// field name; nothing is cut.
    #[test]
    fn over_long_text_is_refused_e8_2() {
        let d = Driver::new(header(false, &["a"]));
        let e = d.run.set_step_text(d.id(0), "x".repeat(2001)).unwrap_err();
        assert_eq!(e.to_string(), "Step is too long (2001 / 2000).");
        assert!(d.run.set_step_text(d.id(0), "x".repeat(2000)).is_ok());
        let e = d
            .run
            .set_status(d.id(0), StepStatus::Fail, fail(&"y".repeat(5001)))
            .unwrap_err();
        assert_eq!(e.to_string(), "Actual result is too long (5001 / 5000).");
        assert!(d.run.add_step(None, "z".repeat(2001)).is_err());
    }

    fn pass() -> ResultInput {
        ResultInput::default()
    }

    fn mark(d: &mut Driver, i: usize, status: StepStatus, input: ResultInput) {
        let e = d.run.set_status(d.id(i), status, input).unwrap();
        d.exec(e);
    }

    /// F10-16 ★: an optional severity is kept on a Fail only, survives
    /// replay, a severity-only change is a change, Undo brings the old one
    /// back, and a Review correction away from Fail drops it.
    #[test]
    fn fail_severity_is_kept_on_fail_only_f10_16() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        let (a, b) = (d.id(0), d.id(1));
        let e = d
            .run
            .set_status_with(a, StepStatus::Fail, fail("500"), Some(Severity::Major))
            .unwrap();
        assert!(serde_json::to_string(&e).unwrap().contains(r#""severity":"major""#));
        d.exec(e);
        assert_eq!(d.run.steps[0].attempts[0].severity, Some(Severity::Major));
        // A severity on Pass is dropped; none by default.
        let e = d
            .run
            .set_status_with(b, StepStatus::Pass, pass(), Some(Severity::Critical))
            .unwrap();
        assert!(!serde_json::to_string(&e).unwrap().contains("severity"));
        d.exec(e);
        assert_eq!(d.run.steps[1].attempts[0].severity, None);
        // Same text, other severity: not "unchanged"; same severity: unchanged.
        assert!(d
            .run
            .status_unchanged_with(a, StepStatus::Fail, &fail("500"), Some(Severity::Major)));
        assert!(!d
            .run
            .status_unchanged_with(a, StepStatus::Fail, &fail("500"), Some(Severity::Critical)));
        assert!(!d.run.status_unchanged_with(a, StepStatus::Fail, &fail("500"), None));
        let e = d
            .run
            .set_status_with(a, StepStatus::Fail, fail("500"), Some(Severity::Critical))
            .unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].attempts[0].severity, Some(Severity::Critical));
        let e = d.run.undo_mark(a).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].attempts[0].severity, Some(Severity::Major));
        let replayed = Run::replay(&d.log).unwrap();
        assert_eq!(replayed.steps[0].attempts[0].severity, Some(Severity::Major));
        let e = d
            .run
            .correct_status(
                a,
                StepStatus::Blocked,
                ResultInput {
                    blocked_category: Some(BlockedCategory::Other),
                    ..fail("down")
                },
                None,
            )
            .unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].attempts[0].severity, None);
    }

    /// F09 P2-1 ★: a result changed on the bar is changed in place with a
    /// "Changed during run" line; only Retry adds an attempt. The old code
    /// logged every re-mark as a new attempt (attempts = 2).
    #[test]
    fn a_re_mark_changes_the_attempt_in_place_f09_p2_1() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        mark(&mut d, 0, StepStatus::Fail, fail("Cart stays 0"));
        mark(&mut d, 0, StepStatus::Pass, pass());
        let s = &d.run.steps[0];
        assert_eq!(s.attempts.len(), 1, "a change, not a retest");
        assert_eq!(s.status(), StepStatus::Pass);
        assert_eq!(s.attempts[0].actual, None);
        assert_eq!(s.changes.len(), 1);
        assert_eq!(s.changes[0].source, ChangeSource::Run);
        assert_eq!(
            (s.changes[0].from, s.changes[0].to),
            (StepStatus::Fail, StepStatus::Pass)
        );
        assert_eq!(s.changes[0].was.as_deref(), Some("Cart stays 0"));
        // A typo fix in the actual result: still one attempt.
        mark(&mut d, 1, StepStatus::Fail, fail("Totl wrong"));
        mark(&mut d, 1, StepStatus::Fail, fail("Total wrong"));
        assert_eq!(d.run.steps[1].attempts.len(), 1);
        assert_eq!(d.run.steps[1].attempts[0].actual.as_deref(), Some("Total wrong"));
        // Retry then Pass: a real second attempt.
        let e = d.run.retry_step(d.id(1)).unwrap();
        d.exec(e);
        mark(&mut d, 1, StepStatus::Pass, pass());
        assert_eq!(d.run.steps[1].attempts.len(), 2);
        assert_eq!(Run::replay(&d.log).unwrap(), d.run, "replay gives the same run");
    }

    /// F09-2 ★: the same result twice (double click, P P) is recognised so
    /// the app logs nothing; a different text is a change.
    #[test]
    fn the_same_result_twice_is_unchanged_f09_2() {
        let mut d = Driver::new(header(false, &["a"]));
        let id = d.id(0);
        assert!(!d.run.status_unchanged(id, StepStatus::Pass, &pass()), "not marked yet");
        mark(&mut d, 0, StepStatus::Pass, pass());
        assert!(d.run.status_unchanged(id, StepStatus::Pass, &pass()));
        assert!(!d.run.status_unchanged(id, StepStatus::Fail, &fail("x")));
        mark(&mut d, 0, StepStatus::Fail, fail("x"));
        assert!(d.run.status_unchanged(id, StepStatus::Fail, &fail(" x ")));
        assert!(!d.run.status_unchanged(id, StepStatus::Fail, &fail("y")));
    }

    /// Logs written before 0.9 keep their meaning: a second `statusSet` on
    /// a finished attempt is a new attempt.
    #[test]
    fn old_status_set_logs_replay_as_attempts() {
        let mut d = Driver::new(header(false, &["a"]));
        let id = d.id(0);
        for (status, actual) in [(StepStatus::Fail, Some("x")), (StepStatus::Pass, None)] {
            d.exec(EventKind::StatusSet {
                step_id: id,
                status,
                actual: actual.map(String::from),
                blocked_category: None,
                reason: None,
                severity: None,
            });
        }
        let run = Run::replay(&d.log).unwrap();
        assert_eq!(run.steps[0].attempts.len(), 2);
        assert!(run.steps[0].changes.is_empty());
    }

    /// F09-1 ★: Undo takes back the last mark (result, change line, draft
    /// and place), and survives replay. Nothing else can be undone.
    #[test]
    fn undo_takes_back_the_last_mark_f09_1() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        assert_eq!(d.run.undo_mark(d.id(0)), Err(RunError::NothingToUndo));
        mark(&mut d, 0, StepStatus::Pass, pass());
        d.exec(EventKind::Navigated { index: 1 });
        assert_eq!(d.run.last_mark.as_ref().map(|m| m.step_id), Some(d.id(0)));
        assert_eq!(d.run.undo_mark(d.id(1)), Err(RunError::NothingToUndo), "not that step");
        let e = d.run.undo_mark(d.id(0)).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[0].status(), StepStatus::NotRun);
        assert!(d.run.steps[0].attempts.is_empty());
        assert_eq!(d.run.cursor, 0, "back on the step");
        assert_eq!(d.run.undo_mark(d.id(0)), Err(RunError::NothingToUndo), "once");

        // A change during the run: undo gives back the Fail and its text.
        mark(&mut d, 1, StepStatus::Fail, fail("Cart stays 0"));
        let e = d
            .run
            .save_draft(d.id(1), StepStatus::Blocked, "half typed", None)
            .unwrap();
        d.exec(e);
        mark(&mut d, 1, StepStatus::Pass, pass());
        let e = d.run.undo_mark(d.id(1)).unwrap();
        d.exec(e);
        let s = &d.run.steps[1];
        assert_eq!(s.status(), StepStatus::Fail);
        assert_eq!(s.attempts[0].actual.as_deref(), Some("Cart stays 0"));
        assert!(s.changes.is_empty());
        assert_eq!(s.draft.as_ref().map(|x| x.text.as_str()), Some("half typed"));

        // Retry, stop and finish end the undo window.
        mark(&mut d, 2, StepStatus::Fail, fail("x"));
        let e = d.run.retry_step(d.id(2)).unwrap();
        d.exec(e);
        assert_eq!(d.run.undo_mark(d.id(2)), Err(RunError::NothingToUndo));
        mark(&mut d, 2, StepStatus::Pass, pass());
        let e = d.run.undo_mark(d.id(2)).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps[2].attempts.len(), 2, "the retry attempt stays");
        assert_eq!(d.run.steps[2].status(), StepStatus::NotRun);
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    /// F04 P2-2 ★: a Quick run's empty slot is a real cursor position. ‹
    /// shows the passed step (a capture there adds to it) and new steps are
    /// added at the end. The old code refused `navigate(len)`.
    #[test]
    fn quick_run_slot_is_an_explicit_position_f04_p2_2() {
        let mut d = Driver::new(header(true, &[]));
        let e = d.run.add_step(None, String::new()).unwrap();
        d.exec(e);
        mark(&mut d, 0, StepStatus::Pass, pass());
        assert_eq!(d.run.cursor, 1, "Pass on the last step goes to the slot");
        assert!(d.run.needs_step_for_capture());
        let e = d.run.navigate(0).unwrap();
        d.exec(e);
        assert!(!d.run.needs_step_for_capture(), "a capture adds to the step shown");
        let e = d.run.navigate(1).unwrap();
        d.exec(e);
        assert!(d.run.on_slot());
        let e = d
            .run
            .add_step(d.run.steps.last().map(|s| s.step_id), String::new())
            .unwrap();
        d.exec(e);
        let e = d.run.add_step(None, "Second".into()).unwrap();
        d.exec(e);
        assert_eq!(d.run.steps.len(), 3);
        assert_eq!(d.run.steps[2].text, "Second", "added at the end");
        assert_eq!(d.run.navigate(4), Err(RunError::NoSuchIndex(4)));
        let plain = Driver::new(header(false, &["a"]));
        assert_eq!(
            plain.run.navigate(1),
            Err(RunError::NoSuchIndex(1)),
            "no slot in a planned run"
        );
        assert_eq!(Run::replay(&d.log).unwrap(), d.run);
    }

    /// F09-9: advance goes to the next Not run step; none = stay, except the
    /// Quick-run slot after the last step.
    #[test]
    fn advance_skips_marked_steps_f09_9() {
        let mut d = Driver::new(header(false, &["a", "b", "c"]));
        mark(&mut d, 1, StepStatus::Pass, pass());
        assert_eq!(d.run.advance_target(0), Some(2));
        mark(&mut d, 2, StepStatus::Pass, pass());
        assert_eq!(d.run.advance_target(0), None);
        let mut q = Driver::new(header(true, &[]));
        let e = q.run.add_step(None, String::new()).unwrap();
        q.exec(e);
        assert_eq!(q.run.advance_target(0), Some(1), "the slot");
    }

    /// F04-8 / F04-1: captured-but-unmarked steps are listed; a Quick-run
    /// step may be unnamed, a planned step may not.
    #[test]
    fn captured_unmarked_and_unnamed_quick_steps_f04() {
        let mut d = Driver::new(header(true, &[]));
        for _ in 0..3 {
            let e = d.run.add_step(None, String::new()).unwrap();
            d.exec(e);
        }
        let (a, b) = (d.id(0), d.id(1));
        d.exec(EventKind::EvidenceAdded {
            evidence: evidence(a, 1),
        });
        d.exec(EventKind::EvidenceAdded {
            evidence: evidence(b, 2),
        });
        mark(&mut d, 1, StepStatus::Pass, pass());
        assert_eq!(d.run.captured_unmarked(), vec![a]);
        assert!(d.run.set_step_text(a, "  ".into()).is_ok());
        let plain = Driver::new(header(false, &["a"]));
        assert_eq!(
            plain.run.set_step_text(plain.id(0), " ".into()),
            Err(RunError::EmptyStepText)
        );
    }

    // ---- section L, P1: AI results on replay (spec-mcp.md E4, FD-21) ----

    use crate::eventlog::Actor;

    fn helper() -> Actor {
        Actor::agent("Helper", "0123456789abcdef0123456789abcdef", None)
    }

    impl Driver {
        fn exec_as(&mut self, actor: Actor, kind: EventKind) {
            let ev = Event {
                seq: self.log.len() as u64,
                at: at(self.log.len() as i64),
                actor,
                kind,
            };
            self.run.apply(&ev);
            self.log.push(ev);
        }
        /// The tester's mark, built like the app builds it.
        fn mark(&mut self, actor: Actor, i: usize, status: StepStatus, actual: Option<&str>) {
            let input = ResultInput {
                actual: actual.map(str::to_string),
                ..Default::default()
            };
            let kind = self.run.set_status(self.id(i), status, input).expect("mark");
            self.exec_as(actor, kind);
        }
        fn agent(&self, i: usize) -> Option<&AgentResult> {
            self.run.steps[i].agent_result.as_deref()
        }
        fn replayed(&self) -> Run {
            Run::replay(&self.log).expect("replay")
        }
    }

    /// E4: an agent's status sets an unconfirmed AI result with the raw name
    /// and the event's seq; a human mark clears it; both survive replay.
    #[test]
    fn agent_status_sets_unconfirmed_result() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        d.mark(helper(), 0, StepStatus::Fail, Some("Cart shows 1"));
        let a = d.agent(0).expect("AI result").clone();
        assert_eq!((a.client.as_str(), a.seq), ("Helper", 1));
        assert!(a.unconfirmed());
        assert_eq!(a.set.status, StepStatus::Fail);
        assert_eq!(a.prior.status, StepStatus::NotRun);
        assert_eq!(d.run.unconfirmed_agent_results(), 1);
        assert_eq!(d.replayed(), d.run);
        d.mark(Actor::Human, 0, StepStatus::Pass, None);
        assert_eq!(d.agent(0), None, "the tester's mark is the tester's");
        assert_eq!(d.run.unconfirmed_agent_results(), 0);
        assert_eq!(d.replayed(), d.run);
    }

    /// E4 / FD-21: a confirm logged with an agent actor changes nothing
    /// (`read_log` counts it as unknown); a human confirm sets confirmedBy.
    #[test]
    fn confirm_with_agent_actor_ignored() {
        let mut d = Driver::new(header(false, &["a"]));
        d.mark(helper(), 0, StepStatus::Pass, None);
        let confirm = d.run.confirm_result(d.id(0)).expect("confirm");
        let before = d.run.clone();
        d.exec_as(helper(), confirm.clone());
        assert_eq!(d.agent(0), before.steps[0].agent_result.as_deref());
        assert_eq!(d.run.rev, before.rev, "an ignored event doesn't move rev");
        d.exec_as(Actor::Other, confirm.clone());
        assert!(
            d.agent(0).expect("AI result").unconfirmed(),
            "an unknown actor is not a person"
        );
        d.exec_as(Actor::Human, confirm);
        assert_eq!(d.agent(0).expect("AI result").confirmed_by, Some(at(4)));
        assert_eq!(
            d.run.confirm_result(d.id(0)),
            Err(RunError::NoAgentResult),
            "decided once"
        );
        assert_eq!(d.replayed(), d.run);
    }

    /// ★ FD-21: a later agent write clears an earlier confirmation, so the
    /// tester's confirm never covers a result they didn't see. (Guard: the
    /// AI result `mark_result` sets on every agent write in `Run::apply`.)
    #[test]
    fn later_agent_write_clears_confirmation() {
        let mut d = Driver::new(header(false, &["a"]));
        d.mark(helper(), 0, StepStatus::Pass, None);
        let confirm = d.run.confirm_result(d.id(0)).expect("confirm");
        d.exec_as(Actor::Human, confirm.clone());
        assert!(d.agent(0).expect("AI result").confirmed_by.is_some());
        // The same app changes its mind: Fail, with a new seq.
        d.mark(helper(), 0, StepStatus::Fail, Some("Total is 0"));
        let a = d.agent(0).expect("AI result");
        assert_eq!(a.confirmed_by, None, "confirmation cleared");
        assert_eq!(a.seq, 3);
        assert_eq!(a.set.status, StepStatus::Fail);
        assert_eq!(d.run.unconfirmed_agent_results(), 1);
        // The old confirm (seq 1) replayed late doesn't cover the new result.
        d.exec_as(Actor::Human, confirm);
        assert!(d.agent(0).expect("AI result").unconfirmed());
        // Reject now goes back to the confirmed Pass, which was the tester's.
        let reject = d.run.reject_result(d.id(0)).expect("reject");
        assert!(matches!(
            reject,
            EventKind::ResultRejected {
                status: StepStatus::Pass,
                ..
            }
        ));
        assert_eq!(d.replayed(), d.run);
    }

    /// ★ FD-21: Reject puts the step back as it was before the AI app;
    /// Undo reject puts the AI result back, not confirmed. (Guard: the
    /// `ResultUnrejected` arm in `Run::apply`.)
    #[test]
    fn undo_reject_restores_unconfirmed() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        d.exec_as(
            Actor::Human,
            EventKind::StatusSet {
                step_id: d.id(0),
                status: StepStatus::Blocked,
                actual: Some("Server down".into()),
                blocked_category: Some(BlockedCategory::EnvironmentDown),
                reason: None,
                severity: None,
            },
        );
        d.mark(helper(), 0, StepStatus::Fail, Some("Cart shows 1"));
        let reject = d.run.reject_result(d.id(0)).expect("reject");
        d.exec_as(Actor::Human, reject);
        let s = &d.run.steps[0];
        assert_eq!(s.status(), StepStatus::Blocked, "back to the tester's result");
        let last = s.attempts.last().expect("attempt");
        assert_eq!(last.actual.as_deref(), Some("Server down"));
        assert_eq!(last.blocked_category, Some(BlockedCategory::EnvironmentDown));
        assert!(d.agent(0).expect("kept for Undo").rejected_at.is_some());
        assert_eq!(d.run.unconfirmed_agent_results(), 0, "a rejected result is decided");
        assert_eq!(d.run.confirm_result(d.id(0)), Err(RunError::NoAgentResult));
        let undo = d.run.unreject_result(d.id(0)).expect("undo");
        d.exec_as(Actor::Human, undo);
        let s = &d.run.steps[0];
        assert_eq!(s.status(), StepStatus::Fail);
        assert_eq!(
            s.attempts.last().expect("attempt").actual.as_deref(),
            Some("Cart shows 1")
        );
        let a = d.agent(0).expect("AI result");
        assert!(a.unconfirmed(), "back as not confirmed");
        assert_eq!(d.run.unconfirmed_agent_results(), 1);
        assert_eq!(d.run.unreject_result(d.id(0)), Err(RunError::NotRejected));
        // A never-tried step rejected goes back to Not run, attempt open.
        d.mark(helper(), 1, StepStatus::Pass, None);
        let reject = d.run.reject_result(d.id(1)).expect("reject");
        d.exec_as(Actor::Human, reject);
        assert_eq!(d.run.steps[1].status(), StepStatus::NotRun);
        assert_eq!(d.replayed(), d.run);
    }

    /// ★ Final review 4+5: Reject puts back the tester's note and severity,
    /// not only the status. An AI app replaced "Login slow" (Fail, Major)
    /// with Pass and "Looks fine"; after Reject the step is Fail/Major with
    /// "Login slow" by the tester. A note the tester writes after the AI
    /// result stays. Replay gives the same run; a reject line without
    /// `severity` (older logs) still reads. (Guard: `prior_note` and the
    /// `severity` of `ResultRejected`.)
    #[test]
    fn reject_restores_the_testers_note_and_severity() {
        let mut d = Driver::new(header(false, &["a", "b"]));
        d.exec_as(
            Actor::Human,
            EventKind::StatusSet {
                step_id: d.id(0),
                status: StepStatus::Fail,
                actual: Some("Spinner for 9 s".into()),
                blocked_category: None,
                reason: None,
                severity: Some(Severity::Major),
            },
        );
        let note_on = |d: &Driver, i: usize, text: &str| EventKind::NoteSet {
            step_id: d.id(i),
            note: text.into(),
        };
        d.exec_as(Actor::Human, note_on(&d, 0, "Login slow"));
        d.mark(helper(), 0, StepStatus::Pass, None);
        d.exec_as(helper(), note_on(&d, 0, "Looks fine"));
        assert_eq!(d.run.steps[0].note, "Looks fine");
        let reject = d.run.reject_result(d.id(0)).expect("reject");
        d.exec_as(Actor::Human, reject);
        let s = &d.run.steps[0];
        assert_eq!(s.status(), StepStatus::Fail);
        assert_eq!(s.attempts.last().expect("attempt").severity, Some(Severity::Major));
        assert_eq!(s.note, "Login slow", "the tester's note is back");
        assert_eq!(s.note_by, None, "written by the tester");
        assert_eq!(d.replayed(), d.run);
        // A note the tester wrote after the AI result is theirs: it stays.
        d.mark(helper(), 1, StepStatus::Fail, Some("x"));
        d.exec_as(helper(), note_on(&d, 1, "AI note"));
        d.exec_as(Actor::Human, note_on(&d, 1, "Tester's later note"));
        let reject = d.run.reject_result(d.id(1)).expect("reject");
        d.exec_as(Actor::Human, reject);
        assert_eq!(d.run.steps[1].note, "Tester's later note");
        assert_eq!(d.replayed(), d.run);
        // An older reject line, without `severity`, still reads.
        let old = r#"{"seq":9,"at":{"utcMs":0,"utcOffsetMin":0,"monotonicMs":0},"type":"resultRejected","payload":{"step_id":"00000000-0000-0000-0000-000000000000","reject_of":1,"status":"Pass"}}"#;
        let ev = crate::eventlog::parse_event(old).expect("old line reads");
        assert!(matches!(
            ev.kind,
            EventKind::ResultRejected {
                severity: None,
                note: None,
                ..
            }
        ));
    }

    /// FD-21: an agent can't reject or undo-reject either.
    #[test]
    fn reject_and_unreject_by_an_agent_are_ignored() {
        let mut d = Driver::new(header(false, &["a"]));
        d.mark(helper(), 0, StepStatus::Fail, Some("x"));
        let reject = d.run.reject_result(d.id(0)).expect("reject");
        d.exec_as(helper(), reject.clone());
        assert_eq!(d.run.steps[0].status(), StepStatus::Fail);
        d.exec_as(Actor::Human, reject);
        let undo = d.run.unreject_result(d.id(0)).expect("undo");
        d.exec_as(helper(), undo);
        assert_eq!(d.run.steps[0].status(), StepStatus::NotRun);
    }

    /// F09-1 Undo of an agent's mark puts back the AI result the step had.
    #[test]
    fn undo_of_a_mark_restores_the_ai_result_before_it() {
        let mut d = Driver::new(header(false, &["a"]));
        d.mark(helper(), 0, StepStatus::Fail, Some("x"));
        let before = d.agent(0).cloned();
        d.mark(Actor::Human, 0, StepStatus::Pass, None);
        assert_eq!(d.agent(0), None);
        let undo = d.run.undo_mark(d.id(0)).expect("undo");
        d.exec_as(Actor::Human, undo);
        assert_eq!(d.agent(0).cloned(), before);
        assert_eq!(d.replayed(), d.run);
    }

    /// E4: what an agent adds, notes or captures is marked with its raw name;
    /// a later human note clears the note mark; a retry clears the result.
    #[test]
    fn agent_steps_notes_and_images_are_marked() {
        let mut d = Driver::new(header(false, &["a"]));
        let add = d.run.add_step(Some(d.id(0)), "Check the total".into()).expect("add");
        d.exec_as(helper(), add);
        assert_eq!(d.run.steps[1].added_by.as_deref(), Some("Helper"));
        assert_eq!(d.run.steps[0].added_by, None);
        d.exec_as(
            helper(),
            EventKind::NoteSet {
                step_id: d.id(0),
                note: "seen".into(),
            },
        );
        assert_eq!(d.run.steps[0].note_by.as_deref(), Some("Helper"));
        d.exec_as(helper(), d.run.add_evidence(evidence(d.id(0), 1)).expect("add"));
        assert_eq!(d.run.evidence[0].by_agent.as_deref(), Some("Helper"));
        assert_eq!(d.replayed(), d.run);
        d.exec_as(
            Actor::Human,
            EventKind::NoteSet {
                step_id: d.id(0),
                note: "mine".into(),
            },
        );
        assert_eq!(d.run.steps[0].note_by, None);
        d.mark(helper(), 0, StepStatus::Fail, Some("x"));
        let retry = d.run.retry_step(d.id(0)).expect("retry");
        d.exec_as(Actor::Human, retry);
        assert_eq!(d.agent(0), None, "a retry is the tester's new attempt");
    }

    /// L-E3 E3: `rev` is the seq of the last state change; agent activity
    /// doesn't move it. Request IDs map to the rev after their write and
    /// survive replay (§8 item 18).
    #[test]
    fn rev_skips_agent_activity_and_request_ids_replay() {
        let mut d = Driver::new(header(false, &["a"]));
        assert_eq!(d.run.rev, 0);
        let with_req = Actor::agent("Helper", "0123456789abcdef0123456789abcdef", Some("req-7"));
        let kind = d
            .run
            .set_status(d.id(0), StepStatus::Pass, ResultInput::default())
            .expect("mark");
        d.exec_as(with_req.clone(), kind);
        assert_eq!(d.run.rev, 1);
        d.exec_as(
            with_req,
            EventKind::AgentActivity {
                action: "step_set_status".into(),
                step_id: Some(d.id(0)),
                code: Some("limit".into()),
                count: 3,
            },
        );
        assert_eq!((d.run.rev, d.run.last_seq), (1, 2), "activity is no state change");
        assert_eq!(d.run.agent_requests.get("req-7"), Some(&1));
        d.exec(EventKind::Navigated { index: 0 });
        assert_eq!(d.run.rev, 3);
        assert_eq!(d.replayed(), d.run);
    }
}
