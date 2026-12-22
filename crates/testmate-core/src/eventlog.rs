//! Append-only event log (`session.jsonl`), PRD M7.
//!
//! One JSON object per line. A run is rebuilt by replaying the lines, so a
//! report can always be regenerated and nothing is locked in a database.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::host::Storage;
use crate::limits::{mcp_request_id_ok, MCP_CLIENT_NAME_MAX_BYTES};
use crate::model::{BlockedCategory, Evidence, OverallResult, RunHeader, Severity, Stamp, Step, StepStatus};
use crate::sanitize::{client_display, ClientDisplay};

pub const LOG_FILE: &str = "session.jsonl";

/// Characters of the `childId` kept in an agent event (L-E2 should-fix 9:
/// logs carry `childId[0..8]` only).
pub const CONN_CHARS: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub seq: u64,
    pub at: Stamp,
    /// Who made the event (spec-mcp.md L-E3 E4). Human lines don't write it,
    /// so they are byte-equal to the lines of builds without AI apps, and
    /// old lines (no field) read as human.
    #[serde(default, skip_serializing_if = "Actor::is_human")]
    pub actor: Actor,
    #[serde(flatten)]
    pub kind: EventKind,
}

impl Event {
    /// A human-only event (confirm, reject, undo reject) that names another
    /// actor: replay ignores it and [`read_log`] counts it in
    /// `unknown_events` (E4, FD-21).
    pub fn is_refused_human_only(&self) -> bool {
        self.kind.is_human_only() && !self.actor.is_human()
    }
}

/// Who made an event. The app sets it from the connection, never from tool
/// input (L-P3 B4); UI commands are always [`Actor::Human`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Actor {
    #[default]
    Human,
    /// An AI app through MCP.
    #[serde(rename_all = "camelCase")]
    Agent {
        /// `clientInfo.name` as the app sent it: raw, the allow-list key.
        /// Shown only through [`Actor::display`] (S-1..S-5).
        #[serde(default)]
        client: String,
        /// The first [`CONN_CHARS`] characters of the child's `childId`.
        #[serde(default)]
        conn: String,
        /// The call's `requestId`, so a repeated call writes nothing, even
        /// after a crash (L-E3 §8 item 18).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        req: Option<String>,
    },
    /// An actor kind from a later version. Never human: human-only events
    /// with it are ignored, and other events apply without an agent mark.
    #[serde(other)]
    Other,
}

impl Actor {
    pub fn is_human(&self) -> bool {
        matches!(self, Actor::Human)
    }

    /// An agent actor from the handshake: the raw name (cut to 256 bytes on a
    /// character boundary, as the wire allows), the first 8 characters of
    /// `childId`, and a `requestId` only when it is valid (≤ 64 printable
    /// ASCII; the dispatcher refuses others before this).
    pub fn agent(raw_name: &str, child_id: &str, request_id: Option<&str>) -> Actor {
        let mut end = raw_name.len().min(MCP_CLIENT_NAME_MAX_BYTES);
        while !raw_name.is_char_boundary(end) {
            end -= 1;
        }
        Actor::Agent {
            client: raw_name[..end].to_string(),
            conn: child_id.chars().take(CONN_CHARS).collect(),
            req: request_id.filter(|r| mcp_request_id_ok(r)).map(str::to_string),
        }
    }

    /// The raw app name of an agent actor.
    pub fn client(&self) -> Option<&str> {
        match self {
            Actor::Agent { client, .. } => Some(client),
            _ => None,
        }
    }

    /// The `requestId` of an agent actor.
    pub fn request_id(&self) -> Option<&str> {
        match self {
            Actor::Agent { req, .. } => req.as_deref(),
            _ => None,
        }
    }

    /// The name as the UI and reports show it, through
    /// [`client_display`]; `others` are the other raw names shown beside it
    /// (S-5). `None` for a human.
    pub fn display(&self, others: &[&str]) -> Option<ClientDisplay> {
        self.client().map(|c| client_display(c, others))
    }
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
    /// The tester confirmed an AI app's result in Review (FD-21). Human
    /// only: `seq` is the event that set the result, so a later agent write
    /// (a new `seq`) is never covered by an earlier confirm.
    ResultConfirmed {
        step_id: Uuid,
        seq: u64,
    },
    /// The tester rejected an AI app's result: the step gets back the
    /// result it had before (carried here, so replay stays O(1)). `note:
    /// None` leaves the note as it is. Human only.
    ResultRejected {
        step_id: Uuid,
        reject_of: u64,
        status: StepStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actual: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocked_category: Option<BlockedCategory>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// The tester's severity put back (final review 5); absent in older
        /// logs and when there was none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        severity: Option<Severity>,
    },
    /// Undo of a reject (the 8 s toast): the AI app's result is back, not
    /// confirmed. Human only.
    ResultUnrejected {
        step_id: Uuid,
        reject_of: u64,
    },
    /// What an AI app did or was refused, merged per app and code (FD-23).
    /// The actor names the app. Never a payload: the tool, the step and the
    /// result code only. Changes no state, so it doesn't move `rev`.
    AgentActivity {
        /// Tool name.
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step_id: Option<Uuid>,
        /// `None` = done; else a code from `mcp-codes.json`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        #[serde(default = "one")]
        count: u32,
    },
    /// An event type added by a later version. Replay skips it and counts
    /// it (`Recovered::unknown_events`), so older builds still open the run.
    #[serde(other)]
    Unknown,
}

fn one() -> u32 {
    1
}

impl EventKind {
    /// Events only a person may make in the UI (FD-21): no tool and no
    /// agent actor can carry them.
    pub fn is_human_only(&self) -> bool {
        matches!(
            self,
            EventKind::ResultConfirmed { .. } | EventKind::ResultRejected { .. } | EventKind::ResultUnrejected { .. }
        )
    }

    /// Whether the event moves the run's `rev` (L-E3 E3): every event but
    /// [`EventKind::AgentActivity`].
    pub fn moves_rev(&self) -> bool {
        !matches!(self, EventKind::AgentActivity { .. })
    }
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

    /// Write one event made by `actor` (L-E1 blocker 3: every caller says who).
    pub fn append(&mut self, at: Stamp, actor: &Actor, kind: EventKind) -> Result<Event, LogError<S::Error>> {
        let event = Event {
            seq: self.next_seq,
            at,
            actor: actor.clone(),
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
    // The bare type as a whole line through the one event decoder the log
    // reader already has (a `serde_json::Value` decoder would be another
    // ~70 KB copy of it).
    let bare = format!(
        r#"{{"seq":{},"at":{},"type":{}}}"#,
        p.seq,
        serde_json::to_string(&p.at).ok()?,
        serde_json::to_string(&p.kind).ok()?
    );
    match serde_json::from_str::<Event>(&bare).map(|ev| ev.kind) {
        Ok(EventKind::Unknown) => Some(Event {
            seq: p.seq,
            at: p.at,
            actor: Actor::Other,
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

/// One log line as an [`Event`]. Callers in other crates use this instead of
/// `serde_json::from_str::<Event>`, which would build a second copy of the
/// (large) event decoder in their crate.
pub fn parse_event(line: &str) -> serde_json::Result<Event> {
    serde_json::from_str::<Event>(line)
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
                // A confirm, reject or undo-reject by a non-human is ignored
                // the same way (E4).
                out.unknown_events += usize::from(ev.kind == EventKind::Unknown || ev.is_refused_human_only());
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
            actor: Actor::Human,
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
            actor: Actor::Human,
            kind: kind.clone(),
        })
        .unwrap();
        assert!(line.contains("\"captureFailed\""), "{line}");
        let rec = read_log(&line);
        assert_eq!(rec.unknown_events, 0);
        assert_eq!(rec.events[0].kind, kind);
    }

    // ---- section L, P1: actor on events (spec-mcp.md L-E3 E4) ----

    use crate::model::{
        CaptureMode, Environment, EvidenceKind, RunHeader, Severity, StepSpec, TestCase, SCHEMA_VERSION,
    };

    fn u(n: u128) -> Uuid {
        Uuid::from_u128(0x5ee1_0000_0000_4000_8000_0000_0000_0000 + n)
    }

    fn at(n: i64) -> Stamp {
        Stamp {
            utc_ms: 1_797_585_060_000 + n,
            utc_offset_min: 330,
            monotonic_ms: n as u64,
        }
    }

    /// The events behind `testdata/human-event-lines.jsonl`. That file was
    /// written by the code before P1 (base 6ac4d59) from these same kinds.
    fn golden_kinds() -> Vec<EventKind> {
        let mut s0 = Step::from_spec(&StepSpec {
            text: "Open the cart".into(),
            expected: Some("Cart is empty".into()),
            test_data: None,
        });
        s0.step_id = u(1);
        let mut s1 = Step::from_spec(&StepSpec {
            text: "சோதனை ✓".into(),
            expected: None,
            test_data: Some("user=a".into()),
        });
        s1.step_id = u(2);
        let header = RunHeader {
            id: u(0),
            schema_version: SCHEMA_VERSION,
            app_version: "0.9.0".into(),
            retest_of: None,
            quick: false,
            case: TestCase {
                case_id: "TC-014".into(),
                title: "Place an order".into(),
                steps: vec![StepSpec {
                    text: "Open the cart".into(),
                    expected: Some("Cart is empty".into()),
                    test_data: None,
                }],
                ..Default::default()
            },
            tester: "Asha".into(),
            environment: Environment::default(),
            source_file: None,
        };
        let evidence = Evidence {
            id: u(9),
            step_id: u(1),
            attempt: 1,
            file: "images/step-1_1.png".into(),
            kind: EvidenceKind::Screenshot,
            captured_at: at(5),
            mode: Some(CaptureMode::FullScreen),
            display_id: None,
            rect: None,
            scale: Some(2.0),
            sha256: "ab".repeat(32),
            imported: false,
            import_source: None,
            removed: false,
            excluded_from_upload: false,
            api: None,
            console_entries: None,
            // Rebuilt on replay, never written: set here to prove it.
            by_agent: Some("Helper".into()),
        };
        vec![
            EventKind::RunStarted {
                header: Box::new(header),
                steps: vec![s0, s1.clone()],
            },
            EventKind::AttemptStarted {
                step_id: u(1),
                number: 1,
            },
            EventKind::StatusSet {
                step_id: u(1),
                status: StepStatus::Fail,
                actual: Some("Cart shows 1".into()),
                blocked_category: None,
                reason: None,
                severity: Some(Severity::Major),
            },
            EventKind::StatusChanged {
                step_id: u(1),
                from: StepStatus::Fail,
                to: StepStatus::Blocked,
                actual: None,
                blocked_category: Some(BlockedCategory::TestData),
                reason: Some("no user".into()),
                severity: None,
            },
            EventKind::StatusReverted { step_id: u(1) },
            EventKind::NoteSet {
                step_id: u(1),
                note: "see \"log\"\n".into(),
            },
            EventKind::StepAdded {
                after: Some(u(1)),
                step: Step {
                    added_by: Some("Helper".into()),
                    note_by: Some("Helper".into()),
                    ..s1
                },
            },
            EventKind::EvidenceAdded { evidence },
            EventKind::EvidenceRemoved { id: u(9) },
            EventKind::Navigated { index: 1 },
            EventKind::StatusCorrected {
                step_id: u(1),
                from: StepStatus::Blocked,
                to: StepStatus::Pass,
                actual: None,
                reason: None,
                category: None,
                review_reason: Some("retested".into()),
            },
            EventKind::RunStopped { from_fail_at: None },
            EventKind::RunFinished,
            EventKind::RunReopened,
            EventKind::ExportDone {
                result: OverallResult::Passed,
                version: 1,
                folder: Some("/r".into()),
                stem: Some("TC-014".into()),
            },
            EventKind::CaptureFailed {
                reason: "off".into(),
                region: false,
            },
        ]
    }

    /// A log in memory, one string per file.
    #[derive(Default)]
    struct Mem(std::collections::BTreeMap<String, String>);

    impl Storage for Mem {
        type Error = std::io::Error;
        fn append_line(&mut self, rel_path: &str, line: &str) -> Result<(), Self::Error> {
            let f = self.0.entry(rel_path.to_string()).or_default();
            f.push_str(line);
            f.push('\n');
            Ok(())
        }
        fn read_to_string(&self, rel_path: &str) -> Result<Option<String>, Self::Error> {
            Ok(self.0.get(rel_path).cloned())
        }
        fn write_atomic(&mut self, rel_path: &str, bytes: &[u8]) -> Result<(), Self::Error> {
            self.0
                .insert(rel_path.into(), String::from_utf8_lossy(bytes).into_owned());
            Ok(())
        }
        fn create_dir_new(&mut self, _: &str) -> Result<bool, Self::Error> {
            Ok(true)
        }
    }

    const GOLDEN: &str = include_str!("../../../testdata/human-event-lines.jsonl");

    /// P1 done-when: a human line written now is byte-equal to the line the
    /// code before AI apps wrote (no `actor` key), through the writer too,
    /// and every old line reads back as human and writes back the same.
    #[test]
    fn human_event_lines_byte_equal() {
        let golden: Vec<&str> = GOLDEN.lines().collect();
        let kinds = golden_kinds();
        assert_eq!(golden.len(), kinds.len());
        let mut w = EventWriter::new(Mem::default(), 0);
        for (i, kind) in kinds.into_iter().enumerate() {
            let ev = w.append(at(i as i64), &Actor::Human, kind).expect("append");
            assert_eq!(serde_json::to_string(&ev).expect("ser"), golden[i], "line {i}");
            let back: Event = serde_json::from_str(golden[i]).expect("old line reads");
            assert_eq!(back.actor, Actor::Human, "line {i}");
            assert_eq!(serde_json::to_string(&back).expect("ser"), golden[i], "line {i}");
        }
        let text = w.storage().read_to_string(LOG_FILE).expect("read").expect("log");
        assert_eq!(text, GOLDEN, "the writer's file is the old file byte for byte");
    }

    fn agent() -> Actor {
        Actor::agent("Helper", "0123456789abcdef0123456789abcdef", Some("req-1"))
    }

    /// E4: an agent line carries the raw name, `childId[0..8]` and the
    /// `requestId`, and nothing else from the connection.
    #[test]
    fn agent_actor_keeps_raw_name_8_chars_of_child_id_and_request_id() {
        let ev = Event {
            seq: 3,
            at: at(3),
            actor: agent(),
            kind: EventKind::NoteSet {
                step_id: u(1),
                note: "n".into(),
            },
        };
        let line = serde_json::to_string(&ev).expect("ser");
        assert!(
            line.starts_with("{\"seq\":3,"),
            "glued-tail search needs seq first: {line}"
        );
        assert!(
            line.contains(r#""actor":{"kind":"agent","client":"Helper","conn":"01234567","req":"req-1"}"#),
            "{line}"
        );
        assert_eq!(serde_json::from_str::<Event>(&line).expect("de"), ev);
        // The raw name stays raw (S-1: display goes through the sanitiser).
        let rlo = Actor::agent("Help\u{202E}er", "ab", None);
        assert_eq!(rlo.client(), Some("Help\u{202E}er"));
        assert_eq!(rlo.display(&[]).expect("agent").full, "Helper");
        assert_eq!(Actor::Human.display(&[]), None);
        // Capped like the wire (256 B), on a character boundary.
        let long = Actor::agent(&"é".repeat(200), "ab", None);
        let c = long.client().expect("agent");
        assert!(c.len() <= 256 && c.chars().all(|ch| ch == 'é'), "{}", c.len());
        // A bad requestId is never stored (the dispatcher refuses it first).
        assert_eq!(Actor::agent("a", "b", Some("has space")).request_id(), None);
        assert_eq!(Actor::agent("a", "b", Some(&"x".repeat(65))).request_id(), None);
    }

    /// L-E1 should-fix 16 (downgrade): a build without `actor` still reads
    /// an agent line, as a plain event.
    #[test]
    fn agent_line_reads_in_a_build_without_actor() {
        #[derive(Deserialize)]
        struct OldEvent {
            seq: u64,
            #[allow(dead_code)]
            at: Stamp,
            #[serde(flatten)]
            kind: EventKind,
        }
        let line = serde_json::to_string(&Event {
            seq: 4,
            at: at(4),
            actor: agent(),
            kind: EventKind::Navigated { index: 2 },
        })
        .expect("ser");
        let old: OldEvent = serde_json::from_str(&line).expect("old build reads it");
        assert_eq!((old.seq, old.kind), (4, EventKind::Navigated { index: 2 }));
    }

    /// E4 / FD-21: a confirm, reject or undo-reject by an agent is kept (the
    /// seq stays in step), ignored by replay and counted as unknown; an actor
    /// kind from a later version reads as `Other`, never human.
    #[test]
    fn human_only_events_from_an_agent_are_counted_unknown() {
        let mk = |seq: u64, actor: Actor, kind: EventKind| {
            serde_json::to_string(&Event {
                seq,
                at: at(seq as i64),
                actor,
                kind,
            })
            .expect("ser")
        };
        let text = [
            mk(0, Actor::Human, EventKind::ResultConfirmed { step_id: u(1), seq: 7 }),
            mk(1, agent(), EventKind::ResultConfirmed { step_id: u(1), seq: 7 }),
            mk(2, agent(), EventKind::ResultUnrejected { step_id: u(1), reject_of: 7 }),
            mk(3, agent(), EventKind::Navigated { index: 0 }),
            r#"{"seq":4,"at":{"utcMs":0,"utcOffsetMin":0,"monotonicMs":0},"actor":{"kind":"robot","x":1},"type":"navigated","payload":{"index":0}}"#.to_string(),
        ]
        .join("\n");
        let rec = read_log(&text);
        assert!(rec.dropped_lines.is_empty());
        assert_eq!(rec.events.len(), 5);
        assert_eq!(rec.unknown_events, 2);
        assert_eq!(rec.events[4].actor, Actor::Other);
        assert!(!rec.events[4].actor.is_human());
        let activity = EventKind::AgentActivity {
            action: "step_set_status".into(),
            step_id: None,
            code: Some("limit".into()),
            count: 50,
        };
        assert!(!activity.moves_rev() && EventKind::RunFinished.moves_rev());
    }

    /// AC-M07.1 with AI apps: a cut at any byte of a log that mixes human
    /// and agent lines (raw names in Tamil, Arabic and emoji) loses no whole
    /// event, and every agent keeps its actor.
    #[test]
    fn a_cut_at_any_byte_keeps_every_whole_agent_line_ac_m07_1() {
        let names = ["Helper", "சோதனை", "مساعد", "bot 👍🏽"];
        let lines: Vec<String> = (0..8u64)
            .map(|i| {
                let actor = if i % 2 == 0 {
                    Actor::Human
                } else {
                    Actor::agent(
                        names[(i as usize / 2) % 4],
                        "0123456789abcdef0123456789abcdef",
                        Some("r"),
                    )
                };
                serde_json::to_string(&Event {
                    seq: i,
                    at: at(i as i64),
                    actor,
                    kind: EventKind::NoteSet {
                        step_id: u(1),
                        note: names[i as usize % 4].into(),
                    },
                })
                .expect("ser")
            })
            .collect();
        let full: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let bytes = full.as_bytes();
        let mut ends = Vec::new();
        let mut end = 0;
        for l in &lines {
            end += l.len();
            ends.push(end);
            end += 1;
        }
        let all = read_log(&full).events;
        for cut in 0..=bytes.len() {
            let rec = read_log_bytes(&bytes[..cut]);
            let whole = ends.iter().filter(|e| **e <= cut).count();
            assert_eq!(rec.events.len(), whole, "cut {cut}");
            assert_eq!(rec.events[..], all[..whole], "cut {cut}: actors kept");
            let fixed = repaired(&log_text(&bytes[..cut]), &rec);
            assert_eq!(read_log(&fixed).events, rec.events, "cut {cut}");
        }
        assert_eq!(all.iter().filter(|e| !e.actor.is_human()).count(), 4);
    }
}
