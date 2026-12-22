//! Section L (MCP), P1: who made each event (spec-mcp.md L-E3 E3/E4).
//! ★ tests fail with their guard removed (L-E1 should-fix 14); the proof
//! is recorded in `docs/dev/test-plan.md` "Section L".

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use super::*;
use crate::selftest::SAMPLE_CSV;

struct TickClock(AtomicI64);

impl Clock for TickClock {
    fn now(&self) -> Stamp {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        Stamp {
            utc_ms: 1_797_585_060_000 + n * 1000,
            utc_offset_min: 330,
            monotonic_ms: n as u64 * 1000,
        }
    }
}

fn engine(dir: &Path) -> Engine {
    Engine::new(
        dir.join("runs"),
        dir.join("results"),
        Box::new(TickClock(AtomicI64::new(0))),
        "macOS 15".into(),
    )
}

fn started(eng: &mut Engine) -> RunView {
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    eng.start(StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Jordan".into(),
        ..Default::default()
    })
    .unwrap()
}

fn log_text(dir: &Path, run_id: &str) -> String {
    std::fs::read_to_string(dir.join("runs").join(run_id).join(LOG_FILE)).unwrap()
}

fn helper(req: Option<&str>) -> Actor {
    Actor::agent("Help\u{202E}er", "0123456789abcdef0123456789abcdef", req)
}

/// Lines written by Testmate before AI apps (base 6ac4d59), no `actor`.
const OLD_LOG: &str = include_str!("../../../../testdata/human-event-lines.jsonl");

/// ★ B4: a `session.jsonl` written before AI apps opens, every event reads
/// as the tester's, nothing is marked as an AI app's, and a new human line
/// appends without `actor`, leaving the old bytes as they were. (Guard:
/// `#[serde(default)]` on `Event::actor`; without it no old line parses and
/// the run is damaged.)
#[test]
fn old_session_log_reads_as_human() {
    let dir = tempfile::tempdir().unwrap();
    let run_id = "5ee10000-0000-4000-8000-000000000000";
    let run_dir = dir.path().join("runs").join(run_id);
    std::fs::create_dir_all(run_dir.join("images")).unwrap();
    std::fs::write(run_dir.join(LOG_FILE), OLD_LOG).unwrap();
    let rec = read_log(OLD_LOG);
    assert!(rec.dropped_lines.is_empty() && rec.unknown_events == 0);
    assert!(rec.events.iter().all(|e| e.actor == Actor::Human));

    let mut eng = engine(dir.path());
    let v = eng.open(run_id).expect("an old log opens");
    assert_eq!(v.notice, None, "nothing to recover");
    let run = eng.run().unwrap();
    assert!(run
        .steps
        .iter()
        .all(|s| s.agent_result.is_none() && s.added_by.is_none() && s.note_by.is_none()));
    assert!(run.evidence.iter().all(|e| e.by_agent.is_none()));
    assert_eq!(run.rev, run.last_seq);

    // Step 1 is Pass in the old log: a Fail is a change.
    eng.set_status(
        &v.steps[0].id,
        StepStatus::Fail,
        ResultInput {
            actual: Some("Total is 0".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let text = log_text(dir.path(), run_id);
    assert!(text.starts_with(OLD_LOG), "old lines untouched");
    let added = &text[OLD_LOG.len()..];
    assert!(!added.is_empty() && !added.contains("\"actor\""), "{added}");
}

/// E3: `acting` stamps every event `f` commits with the agent, and the next
/// UI command is human again, also after an error or a panic inside `f`.
#[test]
fn acting_marks_agent_events_and_puts_human_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let s0 = v.steps[0].id.clone();
    let s1 = v.steps[1].id.clone();
    eng.acting(helper(Some("req-1")), |e| {
        e.set_status(
            &s0,
            StepStatus::Fail,
            ResultInput {
                actual: Some("Cart shows 1".into()),
                ..Default::default()
            },
        )
    })
    .unwrap();
    assert!(eng.actor().is_human());
    let bad = eng.acting(helper(None), |e| {
        e.set_status("not-a-step", StepStatus::Pass, ResultInput::default())
    });
    assert!(bad.is_err());
    assert!(eng.actor().is_human(), "human again after an error");
    let boom = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = eng.acting(helper(None), |_| -> AppResult<()> { panic!("boom") });
    }));
    assert!(boom.is_err());
    assert!(eng.actor().is_human(), "human again after a panic");
    eng.set_status(&s1, StepStatus::Pass, ResultInput::default()).unwrap();

    let run_id = v.run_id.to_string();
    let events = read_log(&log_text(dir.path(), &run_id)).events;
    let by_agent: Vec<&testmate_core::eventlog::Event> = events.iter().filter(|e| !e.actor.is_human()).collect();
    assert!(!by_agent.is_empty());
    for e in &by_agent {
        assert_eq!(e.actor, helper(Some("req-1")), "{e:?}");
    }
    assert!(matches!(events.last().unwrap().actor, Actor::Human));
    // The run keeps the raw name; the step shows it through the sanitiser.
    let run = eng.run().unwrap();
    let a = run.steps[0].agent_result.clone().expect("AI result");
    assert_eq!(a.client, "Help\u{202E}er");
    assert!(run.agent_requests.contains_key("req-1"));
    // Reopened from disk, the same.
    eng.close();
    eng.open(&run_id).unwrap();
    assert_eq!(
        eng.run().unwrap().steps[0].agent_result.as_ref().map(|a| a.seq),
        Some(a.seq)
    );
}

/// E3: `run-changed` goes out after every committed event with the run,
/// its rev and who made it; the name is sanitised, never raw (S-1..S-5).
#[test]
fn run_changed_after_each_commit_with_rev_and_actor() {
    let dir = tempfile::tempdir().unwrap();
    let sent: Arc<Mutex<Vec<RunChanged>>> = Arc::default();
    let sink = sent.clone();
    let mut eng = engine(dir.path()).with_notify(Box::new(move |c| sink.lock().unwrap().push(c.clone())));
    let v = started(&mut eng);
    let run_id = v.run_id.to_string();
    let s0 = v.steps[0].id.clone();
    eng.acting(helper(None), |e| {
        e.set_status(&s0, StepStatus::Pass, ResultInput::default())
    })
    .unwrap();
    let sent = sent.lock().unwrap().clone();
    let events = read_log(&log_text(dir.path(), &run_id)).events;
    assert_eq!(sent.len(), events.len(), "one per event, the start included");
    for (c, e) in sent.iter().zip(&events) {
        assert_eq!((c.run_id.as_str(), c.rev, &c.actor), (run_id.as_str(), e.seq, &e.actor));
    }
    let human = sent[0].payload(&[]);
    assert_eq!(human, serde_json::json!({"runId": run_id, "rev": 0, "actor": "human"}));
    let agent = sent.last().unwrap().payload(&[]);
    assert_eq!(agent["actor"]["client"]["full"], "Helper");
    assert_eq!(agent["actor"]["client"]["short"], "Helper");
    assert!(!agent.to_string().contains('\u{202E}'), "raw name never reaches the UI");
}

/// L-E3 E3: an agent's activity row doesn't move `rev`, so it never makes
/// another agent's `expectedRev` stale.
#[test]
fn agent_activity_does_not_move_rev() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    started(&mut eng);
    let rev = eng.run().unwrap().rev;
    eng.acting(helper(None), |e| {
        e.commit(EventKind::AgentActivity {
            action: "run_capture".into(),
            step_id: None,
            code: Some("busy".into()),
            count: 1,
        })
    })
    .unwrap();
    let run = eng.run().unwrap();
    assert_eq!(run.rev, rev);
    assert_eq!(run.last_seq, rev + 1);
}

// ---- ★ tests of P2 and P3 that can be written before their code ----
// The rest of the P2/P3 ★ list needs modules that don't exist yet
// (`mcp::{server, limits, dispatch}`, the stdio harness); see test-plan.md.
