//! Append-only event log (`session.jsonl`), PRD M7.
//!
//! One JSON object per line. A run is rebuilt by replaying the lines, so a
//! report can always be regenerated and nothing is locked in a database.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::host::Storage;
use crate::model::{BlockedCategory, Evidence, OverallResult, RunHeader, Severity, Stamp, Step, StepStatus};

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
        /// Fail only (F10-16). Logs before 0.9 have none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        severity: Option<Severity>,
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
        /// Why it changed (F13-2: required when a Fail, Blocked or Not run
        /// step becomes Pass or Skipped). Logs before 0.9 have none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        review_reason: Option<String>,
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
    /// A bug about to be created in Jira (K-R1 item 1, K-R3 rule 12): saved
    /// before the create POST so the uuid (the idempotency label) survives a
    /// crash. Logged again with `post_sent: true` just before the POST.
    BugDraft {
        step_id: Uuid,
        bug_uuid: Uuid,
        #[serde(default)]
        fields: serde_json::Value,
        #[serde(default)]
        post_sent: bool,
    },
    /// A Jira bug was logged (`created`) or an existing one linked to a step.
    /// The event time is the link time.
    BugLinked {
        step_id: Uuid,
        key: String,
        #[serde(default)]
        summary: String,
        #[serde(default)]
        status: String,
        #[serde(default)]
        created: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bug_uuid: Option<Uuid>,
    },
    /// "Remove from this step": local only, the Jira link stays (K-R3 UX 8).
    BugUnlinked {
        step_id: Uuid,
        key: String,
    },
    /// Unsaved Fail/Blocked/Skip panel text (U3, K-R2 item 6). Empty text clears.
    DraftSaved {
        step_id: Uuid,
        status: StepStatus,
        #[serde(default)]
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        category: Option<BlockedCategory>,
    },
    /// A step's result changed on the bar during the run (F09 P2-1): the
    /// latest attempt is changed in place and a "Changed during run" line
    /// is kept. Logs before 0.9 have only `statusSet`, which keeps its old
    /// meaning (a new attempt when the last one was finished).
    StatusChanged {
        step_id: Uuid,
        from: StepStatus,
        to: StepStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actual: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocked_category: Option<BlockedCategory>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Fail only (F10-16).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        severity: Option<Severity>,
    },
    /// Undo of the last mark (`statusSet` or `statusChanged`) of this step
    /// (F09-1): the step gets back the result, draft and place it had.
    StatusReverted {
        step_id: Uuid,
    },
    /// The overall result set by hand in Review with a reason (EC-7.03);
    /// `result: null` clears it. A later reopen clears it too.
    OverallOverridden {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<OverallResult>,
        #[serde(default)]
        reason: String,
    },
    /// A removed image was put back (E6).
    EvidenceRestored {
        id: Uuid,
    },
    /// A deleted step was put back with its images, bugs and draft (E6).
    StepRestored {
        step_id: Uuid,
    },
    /// A capture failed (EC-4.21): the reason the tester was shown, so the
    /// log says why a step has no image. Replay ignores it.
    CaptureFailed {
        #[serde(default)]
        reason: String,
        #[serde(default)]
        region: bool,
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
    /// Damaged lines that still held a whole event at their end (a torn
    /// write with the next event glued on): 1-based line number and the
    /// byte offset where that event starts. [`repaired`] keeps them.
    pub glued: Vec<(usize, usize)>,
}

/// The text of a log file, read the same lenient way by every reader
/// (F12 P2-1): a power cut inside a multi-byte character (Tamil, Arabic,
/// emoji) leaves bytes that are not UTF-8; they become U+FFFD inside the
/// torn last line, which is then dropped like any torn line. A strict
/// read would fail the whole file and hide the run.
pub fn log_text(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// [`read_log`] over the raw bytes of a log file (see [`log_text`]).
pub fn read_log_bytes(bytes: &[u8]) -> Recovered {
    read_log(&log_text(bytes))
}

/// The log as it should be on disk after reading it: every good line, the
/// whole event at the end of a glued line in place of that line (F12 P2-2:
/// the repair used to drop it, so it was lost on the next restart), and
/// a newline at the end.
pub fn repaired(text: &str, rec: &Recovered) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let keep = if rec.dropped_lines.contains(&(i + 1)) {
            match rec.glued.iter().find(|(n, _)| *n == i + 1) {
                Some((_, at)) => &line[*at..],
                None => continue,
            }
        } else {
            line
        };
        out.push_str(keep);
        out.push('\n');
    }
    out
}

/// Whether [`repaired`] would change the file: a dropped line, or no
/// newline at the end.
pub fn needs_repair(text: &str, rec: &Recovered) -> bool {
    !rec.dropped_lines.is_empty() || !text.ends_with('\n')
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
/// The last whole event in a damaged line: the text from a `{"seq":` after
/// the start that parses as an event.
fn glued_tail(line: &str) -> Option<(usize, Event)> {
    line.match_indices("{\"seq\":")
        .filter(|(at, _)| *at > 0)
        .find_map(|(at, _)| serde_json::from_str::<Event>(&line[at..]).ok().map(|ev| (at, ev)))
}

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
                None => {
                    out.dropped_lines.push(i + 1);
                    // A torn write with the next event glued on (F10-20, logs
                    // written before the fix): keep the whole event at the end.
                    if let Some((at, ev)) = glued_tail(line) {
                        out.glued.push((i + 1, at));
                        out.events.push(ev);
                    }
                }
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(seq: u64, text: &str) -> String {
        let ev = Event {
            seq,
            at: Stamp {
                utc_ms: 1_766_000_000_000 + seq as i64,
                utc_offset_min: 330,
                monotonic_ms: seq,
            },
            kind: EventKind::NoteSet {
                step_id: Uuid::nil(),
                note: text.into(),
            },
        };
        serde_json::to_string(&ev).unwrap()
    }

    /// ★ F12 P2-1 (property, every cut offset): a power cut anywhere in the
    /// last lines, also inside a Tamil, Arabic or emoji character, gives
    /// every whole line back, drops only the torn one, and the repaired
    /// text reads clean. The bytes are not valid UTF-8 at most cuts.
    #[test]
    fn a_cut_at_any_byte_keeps_every_whole_line_f12_p2_1() {
        let texts = ["Pass", "சோதனை முடிந்தது ✓", "تم الاختبار بنجاح", "ok 👍🏽 done 🇮🇳", "x"];
        let lines: Vec<String> = texts.iter().enumerate().map(|(i, t)| note(i as u64, t)).collect();
        let full: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let bytes = full.as_bytes();
        // Byte offset where each line ends (its newline).
        let mut ends = Vec::new();
        let mut at = 0;
        for l in &lines {
            at += l.len();
            ends.push(at);
            at += 1;
        }
        let from = ends[1] + 1;
        let mut not_utf8 = 0;
        for cut in from..=bytes.len() {
            let part = &bytes[..cut];
            not_utf8 += usize::from(std::str::from_utf8(part).is_err());
            let rec = read_log_bytes(part);
            let whole = ends.iter().filter(|e| **e <= cut).count();
            assert_eq!(rec.events.len(), whole, "cut {cut}");
            let torn = !ends.contains(&cut) && cut != bytes.len() && !ends.iter().any(|e| e + 1 == cut);
            assert_eq!(rec.dropped_lines.len(), usize::from(torn), "cut {cut}");
            let text = log_text(part);
            let fixed = repaired(&text, &rec);
            let again = read_log(&fixed);
            let clean = again.dropped_lines.is_empty() && !needs_repair(&fixed, &again);
            assert!(clean, "cut {cut}");
            assert_eq!(again.events, rec.events, "cut {cut}");
        }
        assert!(not_utf8 > 20, "the cuts must hit multi-byte characters ({not_utf8})");
    }

    /// ★ F12 P2-2: the repair keeps the whole event glued to a torn
    /// fragment, so it survives the next restart.
    #[test]
    fn repair_keeps_an_event_glued_to_a_fragment_f12_p2_2() {
        let a = note(0, "a");
        let b = note(1, "b");
        let c = note(2, "சோதனை");
        let torn = &b[..b.len() / 2];
        let text = format!("{a}\n{torn}{c}\n");
        let rec = read_log(&text);
        assert_eq!(rec.dropped_lines, vec![2]);
        assert_eq!(rec.events.len(), 2);
        let fixed = repaired(&text, &rec);
        assert_eq!(fixed, format!("{a}\n{c}\n"));
        let again = read_log(&fixed);
        assert_eq!(again.events, rec.events);
        assert!(again.dropped_lines.is_empty());
    }

    /// EC-4.21: a failed capture is a known event that round-trips.
    #[test]
    fn capture_failed_round_trips() {
        let kind = EventKind::CaptureFailed {
            reason: "Screen Recording is off".into(),
            region: true,
        };
        let line = serde_json::to_string(&Event {
            seq: 3,
            at: Stamp {
                utc_ms: 0,
                utc_offset_min: 0,
                monotonic_ms: 0,
            },
            kind: kind.clone(),
        })
        .unwrap();
        assert!(line.contains("\"captureFailed\""), "{line}");
        let rec = read_log(&line);
        assert_eq!(rec.unknown_events, 0);
        assert_eq!(rec.events[0].kind, kind);
    }
}
