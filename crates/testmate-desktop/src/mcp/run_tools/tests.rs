//! P5 tests (spec-mcp.md L-E3 §3, §5; L-D3 FD-6, FD-21, FD-24; D5): the
//! start, finish, export and case tools through `agent_dispatch`, and the
//! tester's `export_run {confirmAgents}`. ★ tests check both halves and fail
//! with their named guard removed (proof in `docs/dev/test-plan.md`
//! "Section L").

use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testmate_core::mcp::McpCode;

use super::*;
use crate::commands::review::HumanOnly;
use crate::mcp::consent::{self, Answer};
use crate::mcp::dispatch::tests::TickClock;
use crate::mcp::dispatch::{agent_dispatch, Conn, Ctx, Refusal};
use crate::mcp::store::{AppChoice, AppEntry, Store};
use crate::session::{Decision, UiExport};

const CHILD: &str = "0123456789abcdef0123456789abcdef";

struct T {
    ctx: Arc<Ctx>,
    clock: Arc<Mutex<Instant>>,
    dir: tempfile::TempDir,
}

/// Allow on, "Helper" allowed, a movable clock, the sample file opened (no run).
fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = Engine::new(
        dir.path().join("data").join("runs"),
        dir.path().join("results"),
        Box::new(TickClock(AtomicI64::new(0))),
        "macOS 15".into(),
    )
    .with_free_space(|_| Some(100 << 30));
    eng.import_bytes("TC-014.csv", crate::selftest::SAMPLE_CSV.as_bytes())
        .unwrap();
    let mut store = Store::load(&dir.path().join("config"));
    store.data.allow = true;
    store.data.apps.push(AppEntry {
        name: "Helper".into(),
        state: AppChoice::Allowed,
        first_seen: 0,
        last_used: None,
    });
    let mut ctx = Ctx::new(Arc::new(Mutex::new(eng)), store);
    let clock = Arc::new(Mutex::new(Instant::now()));
    let c = clock.clone();
    ctx.now = Box::new(move || *c.lock().unwrap());
    T {
        ctx: Arc::new(ctx),
        clock,
        dir,
    }
}

fn conn(name: &str) -> Conn {
    Conn {
        raw: name.into(),
        child_id: CHILD.into(),
        gen: 0,
    }
}

fn code_of(r: Result<Value, Refusal>) -> McpCode {
    match r {
        Err(Refusal::Code(e)) => e.code,
        other => panic!("{other:?}"),
    }
}

fn text_of(r: Result<Value, Refusal>) -> String {
    match r {
        Err(Refusal::Code(e)) => e.text,
        other => panic!("{other:?}"),
    }
}

impl T {
    fn call(&self, tool: &str, args: Value) -> Result<Value, Refusal> {
        agent_dispatch(&self.ctx, &conn("Helper"), tool, args, None)
    }

    /// The sample file's and case's IDs, as `cases_list` gives them.
    fn ids(&self) -> (String, String) {
        let v = self.call("cases_list", json!({})).unwrap();
        let f = v["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"]["untrusted"] == "TC-014.csv")
            .unwrap();
        (
            f["fileId"].as_str().unwrap().to_string(),
            f["cases"][0]["caseId"].as_str().unwrap().to_string(),
        )
    }

    fn open_id(&self) -> Option<String> {
        self.ctx.gate.lock().unwrap().open_prompt_id()
    }

    /// Answer the next prompt from another thread, after the 1 s delay.
    fn answer_next(&self, a: Answer) -> std::thread::JoinHandle<()> {
        let ctx = self.ctx.clone();
        let clock = self.clock.clone();
        std::thread::spawn(move || {
            let mut id = None;
            for _ in 0..800 {
                id = ctx.gate.lock().unwrap().open_prompt_id();
                if id.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let id = id.expect("a prompt opened");
            *clock.lock().unwrap() += Duration::from_millis(1100);
            assert_eq!(consent::answer(&ctx, &id, a), Ok(consent::Answered::Ok));
        })
    }

    /// `run_start` for the sample case, allowed by the tester.
    fn start(&self) -> String {
        let (file, case) = self.ids();
        let h = self.answer_next(Answer::Allow);
        let v = self.call("run_start", json!({"fileId": file, "caseId": case})).unwrap();
        h.join().unwrap();
        v["runId"].as_str().unwrap().to_string()
    }

    fn rev(&self) -> u64 {
        engine(&self.ctx).open_run().unwrap().rev
    }

    fn steps(&self) -> Vec<String> {
        engine(&self.ctx)
            .open_run()
            .unwrap()
            .steps
            .iter()
            .map(|s| s.step_id.to_string())
            .collect()
    }

    fn mark_all(&self, run: &str) {
        for s in self.steps() {
            let rev = self.rev();
            self.call(
                "step_set_status",
                json!({"runId": run, "stepId": s, "expectedRev": rev, "status": "pass"}),
            )
            .unwrap();
        }
    }

    fn confirm_all(&self) {
        let ids = self.steps();
        engine(&self.ctx).confirm_all(&ids, &HumanOnly::for_tests()).unwrap();
    }

    fn log(&self, run: &str) -> String {
        std::fs::read_to_string(
            self.dir
                .path()
                .join("data")
                .join("runs")
                .join(run)
                .join(testmate_core::eventlog::LOG_FILE),
        )
        .unwrap()
    }

    fn report_files(&self) -> Vec<std::path::PathBuf> {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "docx" || x == "pdf") {
                    out.push(p);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.dir.path().join("results"), &mut out);
        out.sort();
        out
    }
}

// ------------------------------------------------------------ run_start

/// ★ FD-6, FD-3, B3: `run_start` asks the tester first. [Don't allow]
/// starts nothing (no run folder, `no_control`); [Allow] starts the named
/// case as the app (its name and `requestId` on the start event), and the
/// app then controls the run: its first mark opens no control prompt.
/// (Guard: `set_controller` in `run_start`.)
#[test]
fn run_start_asks_then_starts_the_case_and_the_app_controls_it() {
    let t = setup();
    let (file, case) = t.ids();
    // Negative half: Don't allow.
    let h = t.answer_next(Answer::Deny);
    let r = t.call("run_start", json!({"fileId": file, "caseId": case}));
    h.join().unwrap();
    assert_eq!(code_of(r), McpCode::NoControl);
    assert!(engine(&t.ctx).open_run().is_none(), "no run");
    let runs = t.dir.path().join("data").join("runs");
    assert_eq!(std::fs::read_dir(&runs).map_or(0, Iterator::count), 0, "no run folder");
    // Asked again within a minute: no second prompt.
    assert_eq!(
        code_of(t.call("run_start", json!({"fileId": file, "caseId": case}))),
        McpCode::NoControl
    );
    assert!(t.open_id().is_none());
    *t.clock.lock().unwrap() += START_DENIED_QUIET;
    // Positive half: Allow.
    let h = t.answer_next(Answer::Allow);
    let v = t
        .call(
            "run_start",
            json!({"fileId": file, "caseId": case, "requestId": "start-1"}),
        )
        .unwrap();
    h.join().unwrap();
    let run = v["runId"].as_str().unwrap().to_string();
    {
        let eng = engine(&t.ctx);
        let r = eng.open_run().unwrap();
        assert!(r.is_active());
        assert_eq!(r.header.case.case_id, "TC-014");
        assert_eq!(r.steps.len(), 5);
        assert_eq!(v["rev"], r.rev);
        let first = eng.event_at(0).unwrap();
        assert_eq!(first.actor.client(), Some("Helper"));
        assert_eq!(first.actor.request_id(), Some("start-1"));
    }
    assert_eq!(
        t.ctx.gate.lock().unwrap().controller(&run),
        Some("Helper"),
        "the app that started the run controls it"
    );
    // Its first write needs no control prompt (it would wait 45 s).
    let s = t.steps()[0].clone();
    let r = t.call(
        "step_set_status",
        json!({"runId": run, "stepId": s, "expectedRev": t.rev(), "status": "pass"}),
    );
    assert!(r.is_ok(), "{r:?}");
    assert!(t.open_id().is_none());
    // Activity: "Started a run" as done, from the app.
    let view = engine(&t.ctx).current().unwrap();
    assert!(view
        .activity
        .iter()
        .any(|a| a.action == "run_start" && a.code.is_none()));
}

/// B3: IDs only. A path, an unknown file or case ID is `unknown_id`, and a
/// recording run is `run_open`; none of them opens a prompt.
#[test]
fn run_start_takes_ids_never_paths() {
    let t = setup();
    let (file, case) = t.ids();
    for (f, c) in [
        ("/Users/x/TC-014.csv", Some(case.as_str())),
        ("TC-014.csv", None),
        (file.as_str(), Some("TC-014")),
        (file.as_str(), Some("00000000-0000-0000-0000-000000000000")),
    ] {
        let mut args = json!({ "fileId": f });
        if let Some(c) = c {
            args["caseId"] = json!(c);
        }
        assert_eq!(code_of(t.call("run_start", args)), McpCode::UnknownId, "{f} {c:?}");
        assert!(t.open_id().is_none());
    }
    t.start();
    assert_eq!(
        code_of(t.call("run_start", json!({"fileId": file, "caseId": case}))),
        McpCode::RunOpen
    );
    assert!(t.open_id().is_none());
}

/// L-E3 §8 item 18: the same `requestId` starts one run, also after the
/// in-memory list is gone (the start event names it); a Quick run without
/// `caseId`.
#[test]
fn run_start_repeat_starts_one_run_and_quick_run_has_no_case() {
    let t = setup();
    let (file, _) = t.ids();
    let h = t.answer_next(Answer::Allow);
    let a = t
        .call("run_start", json!({"fileId": file, "requestId": "q-1"}))
        .unwrap();
    h.join().unwrap();
    assert!(engine(&t.ctx).open_run().unwrap().header.quick);
    let b = t
        .call("run_start", json!({"fileId": file, "requestId": "q-1"}))
        .unwrap();
    assert_eq!(a, b);
    lock(&t.ctx.runs.recent).clear();
    let c = t
        .call("run_start", json!({"fileId": file, "requestId": "q-1"}))
        .unwrap();
    assert_eq!(a["runId"], c["runId"], "from the start event");
    assert!(t.open_id().is_none());
    let runs = t.dir.path().join("data").join("runs");
    assert_eq!(std::fs::read_dir(runs).unwrap().count(), 1);
}

// ------------------------------------------------------------ finish, export

/// ★ FD-24: `run_finish` refuses while results from AI apps are not
/// confirmed (`unconfirmed`, with the count) or steps are Not run
/// (`notrun`), writing nothing; once the tester confirms in Testmate it
/// finishes, and `run_export` writes the reports and returns names only.
/// (Guard: `tester_decides` in `run_finish`.)
#[test]
fn run_finish_waits_for_the_tester_then_finish_and_export_work() {
    let t = setup();
    let run = t.start();
    let s0 = t.steps()[0].clone();
    t.call(
        "step_set_status",
        json!({"runId": run, "stepId": s0, "expectedRev": t.rev(), "status": "pass"}),
    )
    .unwrap();
    let r = t.call("run_finish", json!({"runId": run, "expectedRev": t.rev()}));
    assert_eq!(
        text_of(r),
        "1 AI app result is not confirmed; the tester confirms in Testmate."
    );
    t.confirm_all();
    let r = t.call("run_finish", json!({"runId": run, "expectedRev": t.rev()}));
    assert_eq!(code_of(r), McpCode::Notrun, "4 steps not run");
    t.mark_all(&run);
    let r = t.call("run_finish", json!({"runId": run, "expectedRev": t.rev()}));
    assert_eq!(code_of(r), McpCode::Unconfirmed);
    assert!(engine(&t.ctx).open_run().unwrap().is_active(), "not finished");
    // Positive half.
    t.confirm_all();
    let stale = t.call("run_finish", json!({"runId": run, "expectedRev": 0}));
    assert_eq!(code_of(stale), McpCode::Stale);
    let rev = t.rev();
    let v = t
        .call(
            "run_finish",
            json!({"runId": run, "expectedRev": rev, "requestId": "fin-1"}),
        )
        .unwrap();
    assert_eq!(v["overall"], "passed");
    assert!(!engine(&t.ctx).open_run().unwrap().is_active());
    // A repeat writes nothing and answers the same.
    let lines = t.log(&run).lines().count();
    let again = t
        .call(
            "run_finish",
            json!({"runId": run, "expectedRev": rev, "requestId": "fin-1"}),
        )
        .unwrap();
    assert_eq!(again, v);
    assert_eq!(t.log(&run).lines().count(), lines);
    // Export: names only, both formats.
    let v = t
        .call("run_export", json!({"runId": run, "requestId": "exp-1"}))
        .unwrap();
    let names: Vec<&str> = v["reportNames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{v}");
    assert!(names.iter().all(|n| !n.contains('/') && !n.contains('\\')));
    assert!(names[0].ends_with(".docx") && names[1].ends_with(".pdf"));
    assert_eq!(t.report_files().len(), 2);
    // A repeat exports nothing new.
    let again = t
        .call("run_export", json!({"runId": run, "requestId": "exp-1"}))
        .unwrap();
    assert_eq!(again, v);
    assert_eq!(t.report_files().len(), 2);
}

/// ★ FD-24, FD-21: an AI app can't export unconfirmed AI results and can't
/// claim Export anyway: `run_export` answers `unconfirmed` and writes no
/// report; `confirmAgents`, `force` or `confirm` in its arguments are
/// refused as input. Positive half: after the tester confirms, it exports.
/// (Guard: `tester_decides` in `run_export`.)
#[test]
fn run_export_refuses_unconfirmed_and_an_app_cannot_export_anyway() {
    let t = setup();
    let run = t.start();
    t.mark_all(&run);
    // The tester finishes (Finish in the bar is theirs).
    engine(&t.ctx).finish().unwrap();
    let r = t.call("run_export", json!({"runId": run}));
    assert_eq!(code_of(r), McpCode::Unconfirmed);
    for extra in ["confirmAgents", "force", "confirm", "confirmNotRun"] {
        let r = t.call("run_export", json!({"runId": run, extra: true}));
        assert!(matches!(r, Err(Refusal::BadInput(_))), "{extra}");
    }
    assert!(t.report_files().is_empty(), "no report written");
    // Positive half.
    t.confirm_all();
    let v = t.call("run_export", json!({"runId": run})).unwrap();
    assert_eq!(v["reportNames"].as_array().unwrap().len(), 2);
    assert_eq!(t.report_files().len(), 2);
}

/// `run_export` on the run still recording is `run_open` (finish first);
/// another app's run is refused without a prompt.
#[test]
fn run_export_needs_a_finished_run_this_app_may_control() {
    let t = setup();
    let run = t.start();
    assert_eq!(code_of(t.call("run_export", json!({"runId": run}))), McpCode::RunOpen);
    t.mark_all(&run);
    t.confirm_all();
    engine(&t.ctx).finish().unwrap();
    t.ctx.gate.lock().unwrap().set_controller(&run, "Other");
    engine(&t.ctx).close();
    assert_eq!(code_of(t.call("run_export", json!({"runId": run}))), McpCode::NoControl);
    assert!(t.open_id().is_none());
    assert_eq!(
        code_of(t.call("run_export", json!({"runId": "not-a-uuid"}))),
        McpCode::UnknownId
    );
}

/// ★ FD-24 (the tester's half): `export_run` from the window asks about
/// results from AI apps that are not confirmed (`needsAgentConfirm`), after
/// the Not run question; Export anyway (`confirmAgents: true`) exports.
/// (Guard: the agents check in `Engine::export_ui`.)
#[test]
fn export_ui_asks_about_unconfirmed_ai_results_then_export_anyway() {
    let t = setup();
    let run = t.start();
    let s = t.steps();
    t.call(
        "step_set_status",
        json!({"runId": run, "stepId": s[0], "expectedRev": t.rev(), "status": "pass"}),
    )
    .unwrap();
    let mut eng = engine(&t.ctx);
    eng.finish().unwrap();
    let v = serde_json::to_value(eng.export_ui(false, false).unwrap()).unwrap();
    assert_eq!(v["needsConfirm"]["notRun"], 4, "Not run asks first");
    let v = serde_json::to_value(eng.export_ui(true, false).unwrap()).unwrap();
    assert_eq!(v, json!({"needsAgentConfirm": 1}));
    assert!(t.report_files().is_empty());
    // Positive half: Export anyway.
    match eng.export_ui(true, true).unwrap() {
        UiExport::Result(crate::session::ExportResult::Done(d)) => assert!(!d.pdf.is_empty()),
        other => panic!("{other:?}"),
    }
    // A confirmed result needs no question.
    let id = s[0].clone();
    eng.decide_result(&id, Decision::Confirm, &HumanOnly::for_tests())
        .unwrap();
    assert!(matches!(eng.export_ui(true, false).unwrap(), UiExport::Result(_)));
}

/// L-E3 §5 `report_agent_lines_docx_and_pdf` and
/// `pdfa_preflight_passes_with_agent_appendix` (D5, FD-24): both reports
/// carry the cover line, the names, "confirmed in Testmate" / bold
/// "NOT confirmed in Testmate", the figure suffix and the appendix; never
/// "by the tester"; the PDF still passes PDF/A-2b.
#[test]
fn report_agent_lines_docx_and_pdf_and_pdfa_passes() {
    let t = setup();
    let run = t.start();
    t.ctx.writes.set_shutter(Arc::new(|_| {
        let img = crate::capture::fake_image(64, 40, 3);
        Ok(Some((
            vec![testmate_core::host::CapturedImage {
                png: crate::capture::encode_png(&img).unwrap(),
                shutter: testmate_core::model::Stamp {
                    utc_ms: 1_797_585_060_000,
                    utc_offset_min: 330,
                    monotonic_ms: 0,
                },
                display_id: "1".into(),
                rect: testmate_core::model::Rect {
                    x: 0,
                    y: 0,
                    w: 64,
                    h: 40,
                },
                scale: 1.0,
                mostly_black: false,
            }],
            testmate_core::model::CaptureMode::FullScreen,
        )))
    }));
    let s = t.steps();
    t.call(
        "run_capture",
        json!({"runId": run, "stepId": s[1], "expectedRev": t.rev()}),
    )
    .unwrap();
    t.mark_all(&run);
    let mut eng = engine(&t.ctx);
    eng.decide_result(&s[0], Decision::Confirm, &HumanOnly::for_tests())
        .unwrap();
    eng.finish().unwrap();
    let d = match eng.export_ui(true, true).unwrap() {
        UiExport::Result(crate::session::ExportResult::Done(d)) => d,
        other => panic!("{other:?}"),
    };
    let folder = std::path::PathBuf::from(&d.folder);
    let (xml, _) = crate::selftest::read_docx(&folder.join(&d.docx)).unwrap();
    for needle in [
        "AI app actions: 5 results (1 confirmed in Testmate, 4 not confirmed), 1 screenshot.",
        "AI apps: “Helper”. Names are as each app reported them.",
        "Result set by AI app “Helper”; confirmed in Testmate.",
        "captured by AI app “Helper”",
        "AI app actions",
        "Marked a step",
        "Took a screenshot",
        "Started a run",
    ] {
        assert!(xml.contains(needle), "docx lacks {needle:?}");
    }
    // NOT in its own bold run.
    let not_run = xml
        .split("<w:r>")
        .find(|r| r.contains(">NOT<"))
        .expect("a run with NOT");
    assert!(not_run.contains("<w:b"), "NOT is bold: {not_run}");
    assert!(!xml.contains("by the tester"));
    let (_, text, bytes) = crate::selftest::read_pdf(&folder.join(&d.pdf)).unwrap();
    for needle in [
        "AI app actions: 5 results (1 confirmed in Testmate, 4 not confirmed), 1 screenshot.",
        "NOT confirmed in Testmate.",
        "AI app actions",
        "Marked a step",
    ] {
        assert!(text.contains(needle), "pdf lacks {needle:?}");
    }
    assert!(!text.contains("by the tester"));
    let check = crate::export::pdf::pdfa_check(&bytes);
    assert!(check.failures.is_empty(), "{:?}", check.failures);
}

// ------------------------------------------------------------ cases

/// `case_create_from_text`: the case goes to `<data>/Agent cases.md`
/// through the importer, marked as the app's; IDs only come back; the
/// tester's loaded file stays; `run_start` starts it by those IDs; a
/// repeated `requestId` adds nothing; a long step is `too_long`.
#[test]
fn case_create_from_text_writes_agent_cases_and_can_be_started() {
    let t = setup();
    let args = json!({
        "title": "Guest checkout @jira QA-1",
        "text": "1. Open the shop => Home page\n2. Add a mug\n# Pay",
        "requestId": "case-1",
    });
    let v = t.call("case_create_from_text", args.clone()).unwrap();
    assert_eq!(v["steps"], 3);
    assert_eq!(t.call("case_create_from_text", args).unwrap(), v, "repeat");
    let file = t.dir.path().join("data").join("Agent cases.md");
    let md = std::fs::read_to_string(&file).unwrap();
    assert_eq!(md.matches("# AG-").count(), 1, "{md}");
    assert!(md.contains("# AG-1 Guest checkout jira QA-1\n"));
    assert!(md.contains("Written by AI app “Helper”."));
    // The tester's loaded file is unchanged.
    assert!(engine(&t.ctx).setup_defaults(Some("TC-014")).is_ok());
    // A second case gets the next ID; cases_list lists the file.
    let w = t
        .call("case_create_from_text", json!({"title": "Two", "text": "- one"}))
        .unwrap();
    assert_eq!(w["fileId"], v["fileId"]);
    assert_ne!(w["caseId"], v["caseId"]);
    let list = t.call("cases_list", json!({"fileId": v["fileId"]})).unwrap();
    let cases = list["files"][0]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(list["files"][0]["name"]["untrusted"], "Agent cases.md");
    let s = list.to_string();
    assert!(!s.contains(&t.dir.path().to_string_lossy().to_string()), "no path");
    // Start it by ID.
    let h = t.answer_next(Answer::Allow);
    t.call("run_start", json!({"fileId": v["fileId"], "caseId": v["caseId"]}))
        .unwrap();
    h.join().unwrap();
    {
        let eng = engine(&t.ctx);
        let r = eng.open_run().unwrap();
        assert_eq!(r.header.case.case_id, "AG-1");
        assert_eq!(r.header.case.jira_key, None);
        assert_eq!(r.steps[0].expected.as_deref(), Some("Home page"));
    }
    // Limits.
    let long = "x".repeat(2001);
    assert_eq!(
        code_of(t.call("case_create_from_text", json!({"title": "T", "text": long}))),
        McpCode::TooLong
    );
    assert!(matches!(
        t.call("case_create_from_text", json!({"title": "T", "text": "\n#\n"})),
        Err(Refusal::BadInput(_))
    ));
    assert_eq!(std::fs::read_to_string(&file).unwrap().matches("# AG-").count(), 2);
}

/// ★ Final review 3: "Agent cases.md" stops growing at 500 cases or 1 MB.
/// The next case is refused with `cases_full` and the file is not touched.
/// (Guard: `Engine::agent_cases_room`.)
#[test]
fn agent_cases_file_is_capped_by_cases_and_by_size() {
    let t = setup();
    let file = t.dir.path().join("data").join("Agent cases.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let full_count: String = (1..=testmate_core::limits::MCP_AGENT_CASES_MAX)
        .map(|n| format!("# AG-{n} Case {n}\n\n1. Step\n\n"))
        .collect();
    std::fs::write(&file, &full_count).unwrap();
    let one = json!({"title": "One more", "text": "- a step"});
    assert_eq!(
        code_of(t.call("case_create_from_text", one.clone())),
        McpCode::CasesFull
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), full_count, "unchanged");
    // One case short of the count, but at the size cap.
    let big = format!(
        "# AG-1 Big\n\n1. {}\n\n",
        "x".repeat(testmate_core::limits::MCP_AGENT_CASES_MAX_BYTES - 20)
    );
    std::fs::write(&file, &big).unwrap();
    assert_eq!(
        code_of(t.call("case_create_from_text", one.clone())),
        McpCode::CasesFull
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), big, "unchanged");
    // Room again: the case is added.
    std::fs::write(&file, "").unwrap();
    assert!(t.call("case_create_from_text", one).is_ok());
}
