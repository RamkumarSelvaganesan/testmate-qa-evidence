//! Append-only event log (`session.jsonl`), PRD M7.
//!
//! One JSON object per line. A run is rebuilt by replaying the lines, so a
//! report can always be regenerated and nothing is locked in a database.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::host::Storage;
use crate::model::{BlockedCategory, Evidence, OverallResult, RunHeader, Stamp, Step, StepStatus};

pub const LOG_FILE: &str = "session.jsonl";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub seq: u64,
    pub at: Stamp,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum EventKind {
    RunStarted {
        header: Box<RunHeader>,
        steps: Vec<Step>,
    },
    AttemptStarted {
        step_id: Uuid,
        number: u32,
    },
    StatusSet {
        step_id: Uuid,
        status: StepStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actual: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocked_category: Option<BlockedCategory>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    StepAdded {
        after: Option<Uuid>,
        step: Step,
    },
    NoteSet {
        step_id: Uuid,
        note: String,
    },
    StepDataSet {
        step_id: Uuid,
        data: Vec<(String, String)>,
    },
    EvidenceAdded {
        evidence: Evidence,
    },
    EvidenceRemoved {
        id: Uuid,
    },
    Navigated {
        index: usize,
    },
    /// From the Fail panel the remaining steps become Blocked; from the bar, Not run.
    RunStopped {
        from_fail_at: Option<Uuid>,
    },
    RunFinished,
    /// An ended run was made active again from Review ("Continue testing").
    /// The event time is the reopen time; statuses are kept.
    RunReopened,
    /// A step was deleted in Review. Its images leave the run (files stay).
    StepDeleted {
        step_id: Uuid,
    },
    /// A report was exported. `folder` and `stem` are fixed at the first
    /// export so later report versions land next to it (AC-M13.R5).
    ExportDone {
        result: OverallResult,
        version: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stem: Option<String>,
    },
    ClockChanged {
        previous_offset_min: i16,
    },
    /// The step text was set: typed in the Quick-run bar or corrected in Review.
    StepTextSet {
        step_id: Uuid,
        text: String,
    },
    /// A status corrected in Review. Changes the latest attempt; no new attempt.
    StatusCorrected {
        step_id: Uuid,
        from: StepStatus,
        to: StepStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actual: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        category: Option<BlockedCategory>,
    },
    DisplayChanged,
    /// A report version was uploaded to a Jira issue (spec J2 step 5).
    JiraUploaded {
        issue_key: String,
        report_version: u32,
        attachment_ids: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comment_id: Option<String>,
    },
    /// An event type added by a later version. Replay skips it and counts
    /// it (`Recovered::unknown_events`), so older builds still open the run.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, thiserror::Error)]
pub enum LogError<E: std::error::Error + 'static> {
    #[error("storage: {0}")]
    Storage(#[source] E),
    #[error("encode: {0}")]
    Encode(#[from] serde_json::Error),
}

/// Writes events durably, one line each, before the caller applies them.
pub struct EventWriter<S: Storage> {
    storage: S,
    next_seq: u64,
}

impl<S: Storage> EventWriter<S> {
    pub fn new(storage: S, next_seq: u64) -> Self {
        Self { storage, next_seq }
    }

    pub fn append(&mut self, at: Stamp, kind: EventKind) -> Result<Event, LogError<S::Error>> {
        let event = Event {
            seq: self.next_seq,
            at,
            kind,
        };
        let line = serde_json::to_string(&event)?;
        self.storage.append_line(LOG_FILE, &line).map_err(LogError::Storage)?;
        self.next_seq += 1;
        Ok(event)
    }

    pub fn storage(&self) -> &S {
        &self.storage
    }

    pub fn storage_mut(&mut self) -> &mut S {
        &mut self.storage
    }
}

/// What reading a log gave back (AC-M07.N1).
#[derive(Debug, Default)]
pub struct Recovered {
    pub events: Vec<Event>,
    /// 1-based line numbers that could not be read and were dropped.
    pub dropped_lines: Vec<usize>,
    /// Events of a type this version does not know (from a later version);
    /// replay skips them.
    pub unknown_events: usize,
}

/// A line whose `type` this version does not know, with any payload: an
/// `Unknown` event. A known type with a broken payload stays damaged.
fn unknown_event(line: &str) -> Option<Event> {
    #[derive(Deserialize)]
    struct Probe {
        seq: u64,
        at: Stamp,
        #[serde(rename = "type")]
        kind: String,
    }
    let p: Probe = serde_json::from_str(line).ok()?;
    let bare = serde_json::json!({ "type": p.kind });
    match serde_json::from_value::<EventKind>(bare) {
        Ok(EventKind::Unknown) => Some(Event {
            seq: p.seq,
            at: p.at,
            kind: EventKind::Unknown,
        }),
        _ => None,
    }
}

/// Parse a log. A damaged last line (a torn write) is dropped and reported;
/// a damaged line in the middle is also dropped and reported, and replay
/// continues, so one bad line never loses the rest of the run.
pub fn read_log(text: &str) -> Recovered {
    let mut out = Recovered::default();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Event>(line) {
            Ok(ev) => {
                // Kept (apply ignores it) so the sequence numbers stay in step.
                out.unknown_events += usize::from(ev.kind == EventKind::Unknown);
                out.events.push(ev);
            }
            Err(_) => match unknown_event(line) {
                Some(ev) => {
                    out.unknown_events += 1;
                    out.events.push(ev);
                }
                None => out.dropped_lines.push(i + 1),
            },
        }
    }
    out
}
