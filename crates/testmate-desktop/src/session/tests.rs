//! Session flow tests: the whole run with a fake capturer, in a temp dir.

use std::io::Write;
use std::sync::atomic::{AtomicI64, Ordering};

use super::*;
use crate::capture::FakeCapturer;
use crate::clock::SystemClock;
use crate::selftest::{read_docx, read_pdf, verify_export, SAMPLE_CSV};

const MB: u64 = 1024 * 1024;

/// A clock that moves one second per reading, at +05:30.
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
    // Never the real Trash in tests: everything lives in a temp folder.
    .with_trasher(|p| std::fs::remove_dir_all(p).map_err(|e| e.to_string()))
}

fn started(eng: &mut Engine) -> RunView {
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    eng.start(StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Jordan".into(),
        env: EnvView {
            base_url: "https://demo-store.example".into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap()
}

fn actual(s: &str) -> ResultInput {
    ResultInput {
        actual: Some(s.into()),
        ..Default::default()
    }
}

/// Export like the Done screen, answering an E3 trash prompt with `choice`.
fn exported(eng: &mut Engine, confirm: bool, choice: &str) -> ExportView {
    let v = done(eng.export(confirm).unwrap());
    match v.export_id {
        Some(id) => done(eng.export_trash_answer(&id.to_string(), choice).unwrap()),
        None => v,
    }
}

fn done(r: ExportResult) -> ExportView {
    match r {
        ExportResult::Done(v) => *v,
        ExportResult::NeedsConfirm { needs_confirm } => panic!("asked to confirm {}", needs_confirm.not_run),
    }
}

#[test]
fn full_flow_start_capture_status_finish_export_ac_m08_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    assert_eq!(v.steps.len(), 5);
    assert_eq!(v.case_id, "TC-014");
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();

    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.fig, "1.1");
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.fig, "1.2");
    eng.set_status(&ids[0], StepStatus::Pass, ResultInput::default())
        .unwrap();
    // AC-M06.1: the core's validation message reaches the UI as text.
    let err = eng
        .set_status(&ids[1], StepStatus::Fail, ResultInput::default())
        .unwrap_err();
    assert_eq!(err.to_string(), "Fail needs an actual result.");
    eng.capture(&mut cap).unwrap();
    eng.set_status(&ids[1], StepStatus::Fail, actual("Cart count stays 0"))
        .unwrap();
    eng.navigate(1).unwrap();
    let v = eng.retry_step().unwrap();
    assert_eq!(v.steps[1].attempts, 2);
    eng.set_status(&ids[1], StepStatus::Pass, ResultInput::default())
        .unwrap();
    let blocked_err = eng.set_status(&ids[2], StepStatus::Blocked, actual("503")).unwrap_err();
    assert_eq!(blocked_err.to_string(), "Blocked needs a reason category.");
    eng.set_status(
        &ids[2],
        StepStatus::Blocked,
        ResultInput {
            actual: Some("503 on checkout".into()),
            blocked_category: parse_category("environment"),
            ..Default::default()
        },
    )
    .unwrap();
    eng.set_status(
        &ids[3],
        StepStatus::Skipped,
        ResultInput {
            reason: Some("Not in this build".into()),
            ..Default::default()
        },
    )
    .unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&ids[4], StepStatus::Pass, ResultInput::default())
        .unwrap();
    let v = eng.finish().unwrap();
    assert!(v.finished);
    assert_eq!(v.state, "ended");
    assert_eq!(v.overall, "blocked");
    assert!(matches!(v.overall, "failed" | "blocked"));

    let ex = done(eng.export(false).unwrap());
    assert_eq!(ex.version, 1);
    assert_eq!(ex.docx, "TC-014_Place-an-order-as-a-guest_Blocked_2026-12-18_1441.docx");
    assert!(ex.folder.ends_with("2026-12-18/TC-014") || ex.folder.ends_with("2026-12-18\\TC-014"));
    let texts: Vec<String> = v.steps.iter().map(|s| s.text.clone()).collect();
    let checked = verify_export(&ex, "Place an order as a guest", &texts).unwrap();
    assert_eq!(checked.docx_images, 4);
    assert_eq!(checked.images, 4);

    // DOCX content (AC-M08.1): statuses, actual results, captions, environment, offset times.
    let folder = PathBuf::from(&ex.folder);
    let (xml, media) = read_docx(&folder.join(&ex.docx)).unwrap();
    assert_eq!(media, 4);
    for needle in [
        "BLOCKED",
        "Pass",
        "Blocked",
        "Skipped",
        "Environment down: 503 on checkout",
        "Not in this build",
        "As expected.",
        "Attempt 1 · Fail · Cart count stays 0",
        "Fig 1.2 · ",
        "+05:30",
        "https://demo-store.example",
        "QA-1423",
        "Jordan",
        "Not recorded",
    ] {
        assert!(xml.contains(needle), "document.xml lacks {needle:?}");
    }

    // PDF: header, pages (cover + 5 steps + audit), title text where extractable.
    let (pages, text, bytes) = read_pdf(&folder.join(&ex.pdf)).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(pages >= 7, "{pages} pages");
    assert!(bytes.len() > 10_000);
    if !text.trim().is_empty() {
        assert!(text.contains("Place an order"), "{text}");
    }

    // Originals are byte-for-byte copies.
    let live = dir.path().join("runs").join(v.run_id.to_string());
    for entry in std::fs::read_dir(live.join("images")).unwrap() {
        let p = entry.unwrap().path();
        let name = p.file_name().unwrap();
        assert_eq!(
            std::fs::read(&p).unwrap(),
            std::fs::read(folder.join("images").join(name)).unwrap()
        );
    }
    // The exported log ends with exportDone.
    let log = std::fs::read_to_string(folder.join("session.jsonl")).unwrap();
    assert!(log.lines().last().unwrap().contains("\"exportDone\""));
}

#[test]
fn reexport_is_v2_in_the_same_folder_with_the_same_stem_ac_m13_r5() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let id0 = v.steps[0].id.clone();
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&id0, StepStatus::Fail, actual("No results")).unwrap();
    eng.stop(Some(1)).unwrap();
    let first = done(eng.export(false).unwrap());
    assert!(first.docx.contains("_Failed_"));

    let img = first.run.steps[0].images[0].evidence_id.to_string();
    let v = eng.remove_image(&img).unwrap();
    assert_eq!(v.steps[0].images.len(), 1);
    assert_eq!(v.steps[0].images[0].fig, "Fig 1.1");
    let second = exported(&mut eng, false, "keep");
    assert_eq!(second.version, 2);
    assert_eq!(second.folder, first.folder);
    assert_eq!(second.docx, first.docx.replace(".docx", "_v2.docx"));
    assert_eq!(second.pdf, first.pdf.replace(".pdf", "_v2.pdf"));
    let folder = PathBuf::from(&first.folder);
    assert!(folder.join(&first.docx).exists(), "version 1 is kept");
    let m: testmate_core::manifest::Manifest =
        serde_json::from_str(&std::fs::read_to_string(folder.join("manifest.json")).unwrap()).unwrap();
    assert!(m.files.contains_key(&first.pdf) && m.files.contains_key(&second.pdf));
    assert_eq!(m.removed.len(), 1);
    verify_export(&second, "Place an order as a guest", &[]).unwrap();
    // A third export is _v3.
    assert_eq!(done(eng.export(false).unwrap()).version, 3);
}

#[test]
fn export_with_not_run_steps_asks_first_ac_m08_n1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    eng.set_status(&v.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
        .unwrap();
    let v = eng.stop(None).unwrap();
    assert_eq!(v.steps.iter().filter(|s| s.status == "notRun").count(), 4);
    assert_eq!(v.overall, "incomplete");
    match eng.export(false).unwrap() {
        ExportResult::NeedsConfirm { needs_confirm } => assert_eq!(needs_confirm.not_run, 4),
        ExportResult::Done(_) => panic!("exported without confirm"),
    }
    assert!(!dir.path().join("results").exists(), "nothing written before confirm");
    let ex = done(eng.export(true).unwrap());
    assert!(ex.docx.contains("_Incomplete_"));
}

#[test]
fn stop_from_fail_panel_blocks_the_rest_glossary_stop_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id1 = v.steps[1].id.clone();
    assert!(eng.stop(Some(2)).is_err(), "needs Fail with an actual result first");
    eng.set_status(&id1, StepStatus::Fail, actual("Cart empty")).unwrap();
    let v = eng.stop(Some(2)).unwrap();
    assert_eq!(v.state, "ended");
    assert_eq!(v.steps[2].status, "blocked");
    assert_eq!(v.steps[4].reason, "Blocked by failure at step 2");
    assert_eq!(v.steps[4].blocked_category, None);
    assert_eq!(v.steps[0].status, "notRun");
    assert_eq!(v.overall, "failed");
    assert!(eng.set_status(&id1, StepStatus::Pass, ResultInput::default()).is_err());
    // G2: the failed step without a screenshot is listed; the steps blocked
    // by the stop are not.
    let listed: Vec<usize> = v.steps_without_evidence.iter().map(|n| n.number).collect();
    assert_eq!(listed, vec![2]);
}

#[test]
fn quick_run_capture_creates_steps_and_finish_needs_a_capture_ac_m02() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = eng
        .start(StartRequest {
            tester: "Jordan".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(v.title, "Quick run 14:41", "G5 default title in the system time format");
    assert_eq!(v.steps.len(), 0);
    assert!(!v.can_finish, "AC-M02.N1");
    assert_eq!(
        eng.finish().unwrap_err().to_string(),
        "Finish needs at least one capture in a quick run."
    );
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!((c.fig.as_str(), c.run.steps.len()), ("1.1", 1));
    assert_eq!(c.run.steps[0].text, "", "F04-1: unnamed, \"Step 1\" is display only");
    assert!(c.run.can_finish);
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(
        (c.fig.as_str(), c.run.steps.len()),
        ("1.2", 1),
        "same step while Not run"
    );
    eng.set_status(&c.run.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
        .unwrap();
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!((c.fig.as_str(), c.run.steps.len()), ("2.1", 2), "AC-M02.2 a new step");
    eng.add_step_after("", None).unwrap();
    let v = eng.finish().unwrap();
    assert_eq!(v.state, "ended");
    assert_eq!(v.steps.len(), 2, "G4: the empty placeholder step is dropped");
    assert_eq!(
        v.notice.as_deref(),
        Some("Removed 1 empty step. Restore it under Removed below.")
    );

    // A custom title is kept.
    let v = eng
        .start(StartRequest {
            title: Some("Smoke on build 42".into()),
            tester: "Jordan".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(v.title, "Smoke on build 42");
}

#[test]
fn retest_is_a_new_linked_run_and_refused_when_passed() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id0 = v.steps[0].id.clone();
    eng.set_status(&id0, StepStatus::Fail, actual("x")).unwrap();
    eng.stop(Some(1)).unwrap();
    let r = eng.retest(None).unwrap();
    assert_eq!(r.retest_of, Some(v.run_id));
    assert_ne!(r.run_id, v.run_id);
    assert_eq!(r.state, "active");
    assert!(r.steps.iter().all(|s| s.status == "notRun"));
    // The earlier run is unchanged on disk.
    let runs = eng.list_runs();
    assert_eq!(runs.len(), 2);
    let old = runs.iter().find(|s| s.run_id == v.run_id).unwrap();
    assert_eq!((old.state, old.overall), ("ended", Some("failed")));

    // All passed: nothing to retest (EC-7.07).
    for s in &r.steps {
        eng.set_status(&s.id.clone(), StepStatus::Pass, ResultInput::default())
            .unwrap();
    }
    let v = eng.finish().unwrap();
    assert_eq!(v.overall, "passed");
    assert!(matches!(eng.retest(None), Err(AppError::NothingToRetest)));
}

/// F16-1, F16-2, P2-3, P2-4: a retest header is fresh. The build typed in
/// the Build sheet (the old one is never kept), the tester from Settings,
/// the OS of now; the case, Jira key, base URL and browser carry over.
/// Only an ended run can be retested.
#[test]
fn retest_takes_the_sheet_build_and_settings_tester_and_needs_an_ended_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            tester: "Jordan".into(),
            jira_key: Some("QA-1423".into()),
            env: EnvView {
                base_url: "https://demo-store.example".into(),
                build: "2.14.0".into(),
                browser: "Chrome 131".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .unwrap();
    let id0 = v.steps[0].id.clone();
    eng.set_status(&id0, StepStatus::Fail, actual("x")).unwrap();
    // P2-3: still active, so no retest (and nothing is created).
    assert_eq!(
        eng.retest(None).unwrap_err().to_string(),
        "Finish this run before you retest it."
    );
    assert_eq!(eng.list_runs().len(), 1);
    eng.stop(None).unwrap();

    let s = Settings {
        tester: "Priya".into(),
        ..Settings::default()
    };
    eng.set_settings(s);
    eng.os = "macOS 16".into();
    let r = eng.retest(Some("  2.14.1 ".into())).unwrap();
    assert_eq!(r.tester, "Priya");
    assert_eq!(r.env.build, "2.14.1");
    assert_eq!(r.env.base_url, "https://demo-store.example");
    assert_eq!(r.env.browser, "Chrome 131");
    assert_eq!(r.jira_key, "QA-1423");
    let h = eng.run().unwrap().header.clone();
    assert_eq!(h.environment.os.as_deref(), Some("macOS 16"));
    assert_eq!(h.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(h.environment.commit_sha, None);

    // retest_info names the earlier run (F16-3).
    let info = eng.retest_info().unwrap().unwrap();
    assert!(info.found);
    assert_eq!((info.run_id, info.overall), (v.run_id, Some("failed")));
    assert_eq!(info.steps.len(), 5);

    // An empty sheet clears the build; an over-long one is refused.
    eng.stop(None).unwrap();
    eng.open(&v.run_id.to_string()).unwrap();
    let r2 = eng.retest(Some("   ".into())).unwrap();
    assert_eq!(r2.env.build, "");
    eng.stop(None).unwrap();
    eng.open(&v.run_id.to_string()).unwrap();
    assert!(eng.retest(Some("b".repeat(5000))).is_err());
    assert_eq!(eng.list_runs().len(), 3);
    // F16-3: Home rows name the earlier run.
    let rows = eng.list_runs();
    assert_eq!(rows.iter().filter(|x| x.retest_of == Some(v.run_id)).count(), 2);
    let none = rows.iter().find(|x| x.run_id == v.run_id).unwrap();
    assert_eq!(none.retest_of, None);
}

/// F16 P2-1: a Quick-run retest keeps the step names; the earlier images are
/// references only: readable through `image_path`, never copied into the
/// new run's evidence. The report gets a readable "Retest of" line (F16-4).
#[test]
fn quick_run_retest_keeps_names_and_shows_earlier_images_as_references() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = eng
        .start(StartRequest {
            tester: "Jordan".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(v.quick);
    eng.capture(&mut cap).unwrap();
    let v = eng.current().unwrap();
    let id0 = v.steps[0].id.clone();
    eng.edit_step(&id0, "Open the cart").unwrap();
    eng.set_status(&id0, StepStatus::Fail, actual("Cart is empty")).unwrap();
    eng.finish().unwrap();
    let earlier_img = eng.current().unwrap().steps[0].images[0].evidence_id;

    let r = eng.retest(None).unwrap();
    assert!(r.quick);
    assert_eq!(r.steps[0].text, "Open the cart");
    assert_eq!(r.image_count, 0, "no image is copied into the retest");
    let info = eng.retest_info().unwrap().unwrap();
    assert_eq!(info.steps[0].images[0].evidence_id, earlier_img);
    assert!(eng.image_path(&earlier_img.to_string()).unwrap().exists());

    // The report line reads like a sentence, not a bare UUID.
    eng.capture(&mut cap).unwrap();
    let id = eng.current().unwrap().steps[0].id.clone();
    eng.set_status(&id, StepStatus::Pass, ResultInput::default()).unwrap();
    eng.finish().unwrap();
    let label = eng.retest_label(v.run_id);
    assert!(label.starts_with("the run of "), "{label}");
    let ex = exported(&mut eng, true, "keep");
    let (xml, media) = read_docx(&PathBuf::from(&ex.folder).join(&ex.docx)).unwrap();
    assert!(xml.contains("Retest of"), "no retest line");
    assert!(xml.contains("(Failed) · run ID "), "the line is not readable");
    assert_eq!(media, 1, "only the retest's own capture is in the report");
    assert!(label.contains("(Failed) · run ID "), "{label}");
    let gone = eng.retest_label(Uuid::new_v4());
    assert!(gone.ends_with("(earlier run not on this computer)"), "{gone}");
}

#[test]
fn resume_restores_everything_and_reports_a_torn_line_ac_m07() {
    let dir = tempfile::tempdir().unwrap();
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let (run_id, ids) = {
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        eng.capture(&mut cap).unwrap();
        eng.set_status(&v.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
            .unwrap();
        (v.run_id, v.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>())
    };
    // Crash mid-write: half a line at the end of the log.
    let log = dir.path().join("runs").join(run_id.to_string()).join(LOG_FILE);
    let lines_before = std::fs::read_to_string(&log).unwrap().lines().count();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&log)
        .unwrap()
        .write_all(b"{\"seq\":99,\"at\":")
        .unwrap();

    let mut eng = engine(dir.path());
    let listed = eng.list_runs();
    assert_eq!(listed[0].state, "active");
    let v = eng.open(&run_id.to_string()).unwrap();
    let msg = v.notice.clone().unwrap();
    // F12-3: tester words, no line numbers.
    assert!(lines_before > 0);
    assert!(msg.contains("1 change could not be read and was skipped"), "{msg}");
    assert_eq!(v.steps[0].status, "pass");
    assert_eq!(v.image_count, 1);
    assert_eq!(v.cursor, 0, "a status does not move the cursor");
    // The log was repaired, so new events append cleanly and replay.
    eng.capture(&mut cap).unwrap();
    eng.set_status(&ids[1], StepStatus::Pass, ResultInput::default())
        .unwrap();
    let text = std::fs::read_to_string(&log).unwrap();
    let rec = read_log(&text);
    assert!(rec.dropped_lines.is_empty());
    assert_eq!(Run::replay(&rec.events).unwrap().steps[1].status(), StepStatus::Pass);
    // Bad IDs never reach the file system.
    assert!(matches!(eng.open("../../etc"), Err(AppError::UnknownRun)));
}

#[test]
fn disk_guard_refuses_under_20_mb_and_warns_under_100_mb_ec_1_08() {
    let dir = tempfile::tempdir().unwrap();
    let free = std::sync::Arc::new(AtomicI64::new(10));
    let f = free.clone();
    let mut eng = engine(dir.path()).with_free_space(move |_| Some(f.load(Ordering::SeqCst) as u64 * MB));
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);

    let err = eng.capture(&mut cap).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Disk almost full: free space to keep capturing; nothing was lost."
    );
    assert_eq!(cap.count(), 0, "nothing captured");
    assert_eq!(eng.current().unwrap().image_count, 0);

    free.store(50, Ordering::SeqCst);
    let c = eng.capture(&mut cap).unwrap();
    assert!(c.warning.unwrap().contains("50 MB free"));
    assert_eq!(c.run.image_count, 1);

    free.store(500, Ordering::SeqCst);
    assert!(eng.capture(&mut cap).unwrap().warning.is_none());

    for s in &v.steps {
        eng.set_status(&s.id.clone(), StepStatus::Pass, ResultInput::default())
            .unwrap();
    }
    eng.finish().unwrap();
    free.store(5, Ordering::SeqCst);
    assert!(matches!(
        eng.export(false),
        Err(AppError::Export(ExportError::NoSpace { .. }))
    ));
    free.store(60, Ordering::SeqCst);
    assert!(done(eng.export(false).unwrap()).warning.is_some());
}

#[test]
fn imported_html_stays_text_in_the_reports() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let imp = eng
        .import_bytes(
            "evil.txt",
            b"# TC-9 <img src=x onerror=alert(1)> & <b>bold</b>\n1. Click <script>x</script> => ok\n",
        )
        .unwrap();
    assert_eq!(imp.cases[0].title, "<img src=x onerror=alert(1)> & <b>bold</b>");
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-9".into()),
            tester: "Jordan".into(),
            ..Default::default()
        })
        .unwrap();
    eng.set_status(&v.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.finish().unwrap();
    let ex = done(eng.export(false).unwrap());
    let (xml, _) = read_docx(&PathBuf::from(&ex.folder).join(&ex.docx)).unwrap();
    assert!(xml.contains("&lt;img src=x onerror=alert(1)&gt; &amp; &lt;b&gt;bold&lt;/b&gt;"));
    assert!(!xml.contains("<script>"));
    assert!(
        ex.docx.starts_with("TC-9_img-src=x-onerror=alert(1)-&-b-bold-b"),
        "{}",
        ex.docx
    );
}

#[test]
fn bad_input_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    assert!(matches!(
        eng.start(StartRequest {
            case_id: Some("TC-014".into()),
            ..Default::default()
        }),
        Err(AppError::NoImport)
    ));
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    assert!(matches!(
        eng.start(StartRequest {
            case_id: Some("TC-999".into()),
            ..Default::default()
        }),
        Err(AppError::NoCase(_))
    ));
    assert!(matches!(
        eng.start(StartRequest {
            case_id: Some("TC-014".into()),
            jira_key: Some("qa 1".into()),
            ..Default::default()
        }),
        Err(AppError::BadJiraKey)
    ));
    assert!(eng.import_bytes("old.xls", b"x").is_err());
    // U11 / E8: the tester is trimmed; blank and over-long are refused.
    let tc = |tester: &str| StartRequest {
        case_id: Some("TC-014".into()),
        tester: tester.into(),
        ..Default::default()
    };
    assert_eq!(eng.start(tc("   ")).unwrap_err().to_string(), TESTER_EMPTY);
    assert_eq!(
        eng.start(tc(&"a".repeat(81))).unwrap_err().to_string(),
        "Tester is too long (81 / 80)."
    );
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            jira_key: Some(" shop-7 ".into()),
            tester: "  Jordan ".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!((v.tester.as_str(), v.jira_key.as_str()), ("Jordan", "SHOP-7"), "U8-1");
    assert!(eng
        .set_status("not-a-uuid", StepStatus::Pass, ResultInput::default())
        .is_err());
    assert!(eng.navigate(9).is_err());
    assert_eq!(eng.navigate(2).unwrap().cursor, 2);
    assert!(eng.add_step_after("  ", None).is_err());
    let v2 = eng.add_step_after("Check the order email", None).unwrap();
    assert_eq!(v2.steps.len(), v.steps.len() + 1);
    assert_eq!(v2.steps[3].text, "Check the order email");
    assert!(eng.remove_image(&Uuid::new_v4().to_string()).is_err());
    assert!(eng.output_of(&v.run_id.to_string()).is_err(), "not exported yet");
}

#[test]
fn bad_rows_are_listed_with_row_and_reason_ac_m01_n1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let csv = "Case ID,Title,Step,Expected\nTC-1,Login,Open the app,Shown\nTC-1,,,\nTC-2,Logout,Click logout,Gone\n";
    let imp = eng.import_bytes("cases.csv", csv.as_bytes()).unwrap();
    assert_eq!(imp.cases.len(), 2);
    // Prose lines are skipped and counted (F03-18); a misplaced step is a bad row.
    let txt = "1. Orphan step\n# TC-1 Login\n1. Open\nstray text\n";
    let imp = eng.import_bytes("cases.txt", txt.as_bytes()).unwrap();
    assert_eq!(imp.bad_rows.len(), 1);
    assert_eq!(imp.bad_rows[0].row, 1);
    assert_eq!(imp.ignored_lines, 1);
}

/// EC-2.05 through the IPC view: duplicate IDs are loaded with a suffix and a note.
#[test]
fn import_view_carries_notes_and_ignored_lines() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let csv = "Case ID;Title;Step\nTC-1;Login;Open\nTC-2;Logout;Open\nTC-1;Again;Open\n";
    let imp = eng.import_bytes("cases.csv", csv.as_bytes()).unwrap();
    let ids: Vec<&str> = imp.cases.iter().map(|c| c.case_id.as_str()).collect();
    assert_eq!(ids, ["TC-1", "TC-2", "TC-1 (2)"]);
    let json = serde_json::to_value(&imp).unwrap();
    assert_eq!(json["notes"][0]["row"], 4);
    assert_eq!(json["ignoredLines"], 0);
    // The second case can be started by its suffixed ID.
    assert!(eng.setup_defaults(Some("TC-1 (2)")).is_ok());
}

/// The import error reaches the UI as `{code, message, details}`; other errors stay strings.
#[test]
fn import_errors_are_structured_over_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let e = eng.import_bytes("TC.csv", b"ID,Name,Step\nTC-1,x,y\n").unwrap_err();
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["code"], "missingColumn");
    assert_eq!(v["message"], e.to_string());
    assert!(v["message"].as_str().unwrap().starts_with("TC.csv: no Title column."));
    assert_eq!(v["details"]["found"], serde_json::json!(["ID", "Name", "Step"]));
    assert_eq!(v["details"]["required"], serde_json::json!(["Title", "Step"]));
    let v = serde_json::to_value(eng.import_bytes("old.xls", b"").unwrap_err()).unwrap();
    assert_eq!((v["code"].as_str(), v["details"].is_null()), (Some("legacyXls"), true));
    assert!(serde_json::to_value(AppError::NoRun).unwrap().is_string());
}

/// F03-9: a file is read and parsed without the engine (outside the lock).
#[test]
fn parse_file_needs_no_engine() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TC.csv");
    std::fs::write(&path, "ID,Name,Step\nTC-1,x,y\n").unwrap();
    let e = Engine::parse_file(&path).unwrap_err().to_string();
    assert!(e.starts_with("TC.csv: no Title column. Found: ID, Name, Step."), "{e}");
    std::fs::write(&path, "Title,Step\nLogin,Open\n").unwrap();
    let (name, report) = Engine::parse_file(&path).unwrap();
    let mut eng = engine(dir.path());
    let v = eng.set_import(name, report);
    assert_eq!((v.file_name.as_str(), v.cases.len()), ("TC.csv", 1));
}

/// EC-2.04: the column-mapping dialog's choice reads the same file again.
#[test]
fn parse_file_mapped_uses_the_picked_headers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("TC.csv");
    std::fs::write(&path, "ID,Name,Do\nTC-1,Login,Open\n").unwrap();
    assert!(Engine::parse_file(&path).is_err());
    let m: testmate_core::import::ColumnMapping = serde_json::from_str(r#"{"title":"Name","step":"Do"}"#).unwrap();
    let (_, report) = Engine::parse_file_mapped(&path, Some(&m)).unwrap();
    assert_eq!(report.cases[0].title, "Login");
    assert_eq!(report.cases[0].steps[0].text, "Open");
}

#[test]
fn thumbnail_is_a_small_png_data_url_and_outputs_resolve() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let c = eng.capture(&mut cap).unwrap();
    let url = eng
        .thumbnail(&c.run.steps[0].images[0].evidence_id.to_string())
        .unwrap();
    assert!(url.starts_with("data:image/png;base64,"));
    assert!(url.len() < 400_000);
    eng.stop(None).unwrap();
    let ex = done(eng.export(true).unwrap());
    let (folder, pdf) = eng.output_of(&v.run_id.to_string()).unwrap();
    assert_eq!(folder, PathBuf::from(&ex.folder));
    assert!(pdf.exists());
    // Another engine reading from disk finds the same output.
    let other = engine(dir.path());
    assert_eq!(other.output_of(&v.run_id.to_string()).unwrap().1, pdf);
}

#[test]
fn same_case_twice_the_same_day_gets_a_new_folder_ec_3_06() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let mut folders = Vec::new();
    for _ in 0..2 {
        let v = started(&mut eng);
        eng.set_status(&v.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
            .unwrap();
        eng.stop(None).unwrap();
        folders.push(done(eng.export(true).unwrap()).folder);
    }
    assert_ne!(folders[0], folders[1]);
    assert!(folders[1].ends_with("TC-014_2"));
}

#[test]
fn status_and_category_words_parse() {
    assert_eq!(parse_status("skipped").unwrap(), StepStatus::Skipped);
    assert_eq!(parse_status("fail").unwrap(), StepStatus::Fail);
    assert!(
        parse_status("notRun").is_ok(),
        "parsed; the core then refuses it by hand"
    );
    assert!(parse_status("Maybe").is_err());
    assert_eq!(parse_category("otpCaptcha"), Some(BlockedCategory::OtpCaptcha));
    assert_eq!(parse_category("Blocked by failure"), None, "set by the core only");
    assert_eq!(category_word(BlockedCategory::BlockedByFailure), None);
}

#[test]
fn views_serialize_as_the_ipc_contract() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    started(&mut eng);
    let c = eng.capture(&mut cap).unwrap();
    let j = serde_json::to_value(&c).unwrap();
    assert_eq!(j["toast"], "Saved Fig 1.1");
    let run = &j["run"];
    for key in [
        "runId",
        "quick",
        "caseId",
        "title",
        "tester",
        "env",
        "jiraKey",
        "retestOf",
        "cursor",
        "steps",
        "state",
        "overall",
        "canFinish",
        "imageCount",
        "notice",
        "exportedVersion",
        "changedSinceExport",
        "reopenedAt",
        "stepsWithoutEvidence",
    ] {
        assert!(run.get(key).is_some(), "RunView lacks {key}");
    }
    for key in ["removed", "editedSinceExport", "busy"] {
        assert!(run.get(key).is_some(), "RunView lacks {key} (contract K)");
    }
    for key in [
        "lastMark",
        "capturedUnmarked",
        "overallRule",
        "overallAtEnd",
        "overrideResult",
        "overrideReason",
        "overrideNotice",
    ] {
        assert!(run.get(key).is_some(), "RunView lacks {key} (F09/F04/F13)");
    }
    assert!(run.get("markUnchanged").is_none(), "only sent when true");
    // Section L (P4): Agent activity rows, newest first.
    assert_eq!(run["activity"], serde_json::json!([]));
    assert_eq!(run.as_object().unwrap().len(), 30, "no extra RunView fields");
    let s0 = &run["steps"][0];
    for key in ["agent", "addedBy", "note", "noteBy"] {
        assert!(s0.get(key).is_some(), "StepView lacks {key} (section L)");
    }
    assert!(s0["images"][0].get("byAgent").is_some());
    assert_eq!(run["env"]["baseUrl"], "https://demo-store.example");
    assert_eq!(run["overall"], "incomplete");
    let step = &run["steps"][0];
    for key in [
        "id",
        "number",
        "text",
        "expected",
        "data",
        "status",
        "actual",
        "reason",
        "blockedCategory",
        "attempts",
        "images",
        "editedInReview",
        "nameEdited",
        "changes",
        "bugs",
        "draft",
    ] {
        assert!(step.get(key).is_some(), "StepView lacks {key}");
    }
    assert_eq!(step["status"], "notRun");
    assert_eq!(step["images"][0]["fig"], "Fig 1.1");
    eng.stop(None).unwrap();
    let confirm = serde_json::to_value(eng.export(false).unwrap()).unwrap();
    assert_eq!(confirm, serde_json::json!({ "needsConfirm": { "notRun": 5 } }));
    let done = serde_json::to_value(eng.export(true).unwrap()).unwrap();
    for key in [
        "folder",
        "reportName",
        "overall",
        "version",
        "files",
        "trashPrompt",
        "glyphNotice",
        "labels",
    ] {
        assert!(done.get(key).is_some(), "ExportResult lacks {key}");
    }
    assert_eq!(done["labels"]["report"], "Word and PDF");
    let recent = serde_json::to_value(eng.list_runs()).unwrap();
    assert_eq!(recent[0]["state"], "exported");
    assert!(recent[0]["startedAt"].as_str().unwrap().contains(" 2026, "));
    for key in ["steps", "screenshots", "reports", "busy"] {
        assert!(recent[0].get(key).is_some(), "RecentRun lacks {key}");
    }
}

#[test]
fn review_edits_name_and_status_after_export() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.set_status(
        &ids[0],
        StepStatus::Fail,
        ResultInput {
            actual: Some("Error 500".into()),
            ..Default::default()
        },
    )
    .unwrap();
    eng.stop(None).unwrap();
    eng.export(true).unwrap();
    assert!(matches!(
        eng.edit_step(&ids[0], "   "),
        Err(AppError::Run(RunError::EmptyStepText))
    ));
    let v = eng.edit_step(&ids[0], "Open the shop").unwrap();
    assert!(v.steps[0].name_edited && v.steps[0].edited_in_review);
    assert!(v.changed_since_export);
    assert_eq!(v.exported_version, Some(1));
    assert!(eng
        .correct_status(
            &ids[0],
            StepStatus::NotRun,
            ResultInput::default(),
            Some("Checked again".into())
        )
        .is_err());
    let v = eng
        .correct_status(
            &ids[0],
            StepStatus::Pass,
            ResultInput::default(),
            Some("Checked again".into()),
        )
        .unwrap();
    assert_eq!((v.steps[0].status, v.steps[0].attempts), ("pass", 1));
    assert_eq!((v.steps[0].changes[0].from, v.steps[0].changes[0].to), ("fail", "pass"));
    let j = serde_json::to_value(&v.steps[0].changes[0]).unwrap();
    assert!(j["at"].as_str().unwrap().contains(" UTC"), "{j}");
    let done = match eng.export(true).unwrap() {
        ExportResult::Done(d) => d,
        ExportResult::NeedsConfirm { .. } => panic!("confirm was given"),
    };
    assert_eq!(done.version, 2);
    assert!(!done.run.changed_since_export);
    let (xml, _) = crate::selftest::read_docx(&std::path::Path::new(&done.folder).join(&done.docx)).unwrap();
    assert!(xml.contains("Name edited in review (was: "));
    assert!(xml.contains("Changed in review: Fail → Pass, "));
}

#[test]
fn quick_run_adds_an_empty_step_and_names_it_later() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.start(StartRequest {
        tester: "Tester".into(),
        ..Default::default()
    })
    .unwrap();
    let v = eng.add_step_after("", None).unwrap();
    assert_eq!((v.steps.len(), v.steps[0].text.as_str(), v.cursor), (1, "", 0));
    let id = v.steps[0].id.clone();
    let v = eng.edit_step(&id, "").unwrap();
    assert_eq!(v.steps[0].text, "", "F04-1: stays unnamed in a Quick run");
    let v = eng.edit_step(&id, "Check the banner").unwrap();
    assert_eq!(v.steps[0].text, "Check the banner");
    assert!(
        !v.steps[0].name_edited,
        "naming the current step in the bar is not a review edit"
    );
}

#[test]
fn reopen_goes_to_the_first_not_run_step_and_add_after_reopens() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.set_status(&ids[0], StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.stop(None).unwrap();
    let v = eng.reopen().unwrap();
    assert_eq!(
        (v.state, v.cursor, v.steps.len()),
        ("active", 1, 5),
        "first Not run step, no new step"
    );
    assert_eq!(v.steps[0].status, "pass", "statuses are kept");
    assert_eq!(v.reopened_at.len(), 1);
    assert!(eng.reopen().is_err(), "already active");
    eng.stop(None).unwrap();
    assert!(eng.add_step_after("", Some(&ids[0])).is_err(), "planned run needs text");
    assert!(eng.add_step_after("x", Some("not-a-step")).is_err());
    let v = eng.add_step_after("Check the cart badge", Some(&ids[0])).unwrap();
    assert_eq!(v.state, "active", "an ended run is reopened first");
    assert_eq!((v.cursor, v.steps[1].text.as_str()), (1, "Check the cart badge"));
    assert_eq!(v.reopened_at.len(), 2);
}

#[test]
fn delete_step_leaves_report_and_marks_images_removed_ec_f2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.navigate(1).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.stop(None).unwrap();
    eng.export(true).unwrap();
    let v = eng.delete_step(&ids[1]).unwrap();
    assert_eq!((v.steps.len(), v.cursor, v.image_count), (4, 1, 0));
    assert_eq!(v.steps[1].number, 2, "renumbered");
    assert!(v.changed_since_export);
    let done = exported(&mut eng, true, "keep");
    assert_eq!(done.version, 2);
    let man: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(Path::new(&done.folder).join("manifest.json")).unwrap()).unwrap();
    assert_eq!(
        man["removed"].as_array().unwrap().len(),
        2,
        "both images listed as removed"
    );
    let (xml, media) = crate::selftest::read_docx(&Path::new(&done.folder).join(&done.docx)).unwrap();
    assert_eq!(media, 0);
    assert!(xml.contains("deleted at "), "audit line");
    for _ in 0..3 {
        let id = eng.current().unwrap().steps[0].id.clone();
        eng.delete_step(&id).unwrap();
    }
    let last = eng.current().unwrap().steps[0].id.clone();
    assert!(matches!(eng.delete_step(&last), Err(AppError::Run(RunError::LastStep))));
}

#[test]
fn delete_run_moves_folders_to_trash_but_not_the_open_run_ec_f3() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.run_id.to_string();
    eng.stop(None).unwrap();
    let done = match eng.export(true).unwrap() {
        ExportResult::Done(d) => d,
        ExportResult::NeedsConfirm { .. } => panic!("confirmed"),
    };
    assert!(eng.delete_run(&id).is_err(), "open run is refused");
    eng.close();
    let recent = eng.list_runs();
    assert_eq!((recent[0].steps, recent[0].screenshots, recent[0].reports), (5, 0, 1));
    let left = eng.delete_run(&id).unwrap();
    assert!(left.is_empty());
    assert!(!Path::new(&done.folder).exists() && !dir.path().join("runs").join(&id).exists());
    assert!(eng.delete_run(&id).is_err(), "already gone");
}

#[test]
fn delete_run_failure_keeps_the_run_listed() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path()).with_trasher(|_| Err("permission denied".into()));
    let v = started(&mut eng);
    eng.stop(None).unwrap();
    eng.close();
    let err = eng.delete_run(&v.run_id.to_string()).unwrap_err().to_string();
    assert!(
        err.contains("Could not move") && err.contains("permission denied"),
        "{err}"
    );
    assert_eq!(eng.list_runs().len(), 1);
}

#[test]
fn star_disk_full_on_save_gives_the_friendly_message_and_loses_nothing_f10_21() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    crate::storage::short_write_next_append(7);
    let err = eng.stop(None).unwrap_err();
    assert!(matches!(err, AppError::SaveDiskFull), "{err}");
    assert!(!err.to_string().contains("os error"), "{err}");
    eng.stop(None).unwrap(); // space freed: the same action works
    eng.close();
    let reopened = eng.open(&v.run_id.to_string()).unwrap();
    assert!(reopened.notice.is_none(), "no damaged line: {:?}", reopened.notice);
}

// ---- F02 review: safe delete (F02-1, F02-2, F02-3, P2-2) ----

/// An ended, exported and closed run; returns the engine, the run ID and
/// the export folder. `trasher` replaces the Trash.
fn exported_closed(
    dir: &Path,
    trasher: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static,
) -> (Engine, String, PathBuf) {
    let mut eng = engine(dir).with_trasher(trasher);
    let v = started(&mut eng);
    eng.stop(None).unwrap();
    let folder = PathBuf::from(exported(&mut eng, true, "keep").folder);
    eng.close();
    (eng, v.run_id.to_string(), folder)
}

fn remove_any(p: &Path) -> Result<(), String> {
    std::fs::remove_dir_all(p).map_err(|e| e.to_string())
}

#[test]
fn star_delete_is_refused_while_the_run_uploads_or_exports_f02_1() {
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, id, folder) = exported_closed(dir.path(), remove_any);
    let guard = eng.busy_guard(&id).unwrap(); // an upload or export in flight
    let err = eng.delete_run(&id).unwrap_err();
    assert!(matches!(err, AppError::Delete(DeleteError::Busy)), "{err}");
    assert!(err.to_string().starts_with("busy: This run is uploading"), "{err}");
    assert!(
        folder.is_dir() && dir.path().join("runs").join(&id).is_dir(),
        "nothing moved"
    );
    assert_eq!(eng.list_runs().len(), 1);
    drop(guard);
    assert!(eng.delete_run(&id).unwrap().is_empty(), "allowed once the upload ends");
}

#[test]
fn star_delete_is_refused_while_a_bug_of_the_run_is_created_f02_1() {
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, id, _) = exported_closed(dir.path(), remove_any);
    let step: Uuid = eng.load_run(&id).unwrap().steps[0].step_id;
    let bug = Uuid::new_v4();
    eng.bug_draft(&id, step, bug, serde_json::json!({"summary": "Login fails"}), true)
        .unwrap();
    let guard = eng.bug_busy_guard(bug).unwrap();
    let err = eng.delete_run(&id).unwrap_err();
    assert!(matches!(err, AppError::Delete(DeleteError::Busy)), "{err}");
    assert!(dir.path().join("runs").join(&id).is_dir());
    drop(guard);
    eng.delete_run(&id).unwrap();
}

#[test]
fn star_failed_first_move_keeps_the_reports_and_the_run_f02_3() {
    // The run's own folder can't move. Before the fix the report folder had
    // already gone to the Trash, leaving a listed run with no reports.
    let dir = tempfile::tempdir().unwrap();
    let runs = dir.path().join("runs");
    let (mut eng, id, folder) = exported_closed(dir.path(), move |p| {
        if p.starts_with(&runs) {
            Err("permission denied".into())
        } else {
            remove_any(p)
        }
    });
    let err = eng.delete_run(&id).unwrap_err();
    let text = err.to_string();
    assert!(matches!(err, AppError::Delete(DeleteError::Trash { .. })), "{text}");
    assert!(
        text.starts_with(&format!(
            "trash: Could not move the run to the {}: permission denied. Nothing was deleted.",
            trash_word()
        )),
        "{text}"
    );
    assert!(folder.is_dir(), "report folder untouched");
    assert_eq!(eng.list_runs()[0].report_files, 2, "reports still there");
}

#[test]
fn star_failed_report_folder_move_names_where_the_reports_are_f02_3() {
    let dir = tempfile::tempdir().unwrap();
    let results = dir.path().join("results");
    let (mut eng, id, folder) = exported_closed(dir.path(), move |p| {
        if p.starts_with(&results) {
            Err("in use".into())
        } else {
            remove_any(p)
        }
    });
    let err = eng.delete_run(&id).unwrap_err();
    let text = err.to_string();
    assert!(matches!(err, AppError::Delete(DeleteError::Partial { .. })), "{text}");
    assert!(
        text.starts_with(&format!(
            "partial: The run was moved to the {}, but its report folder could not be: in use.",
            trash_word()
        )),
        "{text}"
    );
    assert!(
        text.contains(&folder.display().to_string()),
        "names the folder left: {text}"
    );
    assert!(folder.is_dir(), "the reports are whole where it says");
    assert!(eng.list_runs().is_empty(), "the run itself is gone");
}

#[test]
fn star_trash_moves_run_after_the_check_with_the_run_busy_f02_13() {
    // `run_delete` drops the engine lock between the check and the moves;
    // meanwhile the run is busy, so no upload or export of it can start.
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, id, folder) = exported_closed(dir.path(), remove_any);
    let plan = eng.prepare_delete(&id.to_uppercase()).unwrap();
    assert_eq!(plan.run_id, id, "canonical ID for the queue");
    assert!(matches!(eng.busy_guard(&id), Err(AppError::Busy)));
    assert!(eng.list_runs()[0].busy);
    assert!(
        matches!(eng.prepare_delete(&id), Err(AppError::Delete(DeleteError::Busy))),
        "one delete at a time"
    );
    drop(eng); // the moves need no engine
    plan.run().unwrap();
    assert!(!folder.exists() && !dir.path().join("runs").join(&id).exists());
}

#[test]
fn star_recent_run_carries_the_report_folder_and_real_count_f02_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    started(&mut eng);
    eng.stop(None).unwrap();
    eng.close();
    let r = &eng.list_runs()[0];
    assert_eq!((r.export_folder.as_deref(), r.report_files), (None, 0), "not exported");
    let dir2 = tempfile::tempdir().unwrap();
    let (eng, _, folder) = exported_closed(dir2.path(), remove_any);
    let r = &eng.list_runs()[0];
    assert_eq!(r.export_folder.as_deref(), Some(folder.display().to_string().as_str()));
    assert_eq!(r.report_files, 2, "a Word and a PDF file");
    let json = serde_json::to_value(r).unwrap();
    assert!(json["exportFolder"].is_string() && json["reportFiles"] == 2, "{json}");
}

#[test]
fn delete_errors_have_a_code_and_the_platform_trash_word_p2_5() {
    let t = trash_word();
    assert_eq!(t, if cfg!(windows) { "Recycle Bin" } else { "Trash" });
    assert_eq!(DeleteError::Open.to_string(), "open: Finish or close this run first.");
    assert!(DeleteError::Queued
        .to_string()
        .starts_with("queued: Cancel the upload first"));
    let e = DeleteError::Trash {
        folder: PathBuf::from("/x"),
        reason: "r".into(),
    };
    assert!(e.text().contains(&format!("to the {t}")), "{e}");
}

#[test]
fn views_follow_the_computer_time_style_ec_f1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path()).with_time_style(|| TimeStyle {
        hour12: true,
        zone_label: Some("IST".into()),
        // The fake capturer stamps with this computer's offset.
        offset_min: i16::try_from(chrono::Local::now().offset().local_minus_utc() / 60).unwrap(),
    });
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    started(&mut eng);
    let c = eng.capture(&mut cap).unwrap();
    let cap_text = &c.run.steps[0].images[0].caption;
    assert!(
        cap_text.ends_with(" AM IST") || cap_text.ends_with(" PM IST"),
        "{cap_text}"
    );
}

use testmate_core::host::CapturedImage;

/// Always the same picture, to test duplicate detection.
struct SameCapturer<'a>(FakeCapturer<'a>);

impl Capturer for SameCapturer<'_> {
    type Error = CaptureError;
    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        let mut shots = self.0.capture(req)?;
        let same = crate::capture::encode_png(&crate::capture::fake_image(64, 40, 0))?;
        for s in &mut shots {
            s.png = same.clone();
            s.mostly_black = false;
        }
        Ok(shots)
    }
}

#[test]
fn duplicates_are_flagged_and_results_without_images_listed_g2_g3() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = SameCapturer(FakeCapturer::new(&clock));
    let v = started(&mut eng);
    let first = eng.capture(&mut cap).unwrap();
    assert_eq!(first.duplicate_of, None);
    let second = eng.capture(&mut cap).unwrap();
    assert_eq!(second.duplicate_of, Some(first.run.steps[0].images[0].evidence_id));
    assert_eq!(second.toast, "Same as the previous screenshot");
    assert_eq!(second.run.image_count, 2, "kept");
    // Remove the duplicate; the next identical shot matches the remaining image.
    eng.remove_image(&second.run.steps[0].images[1].evidence_id.to_string())
        .unwrap();
    let third = eng.capture(&mut cap).unwrap();
    assert_eq!(third.duplicate_of, Some(first.run.steps[0].images[0].evidence_id));
    // G2: Pass on a step with no image is listed; Skipped is not.
    eng.set_status(&v.steps[1].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    let r = eng
        .set_status(
            &v.steps[2].id,
            StepStatus::Skipped,
            ResultInput {
                reason: Some("n/a".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let list: Vec<(usize, &str)> = r.steps_without_evidence.iter().map(|s| (s.number, s.status)).collect();
    assert_eq!(list, vec![(2, "pass")]);
}

#[test]
fn export_follows_settings_and_preview_equals_the_real_path_ac_m13_r2() {
    use crate::settings::{FolderLayout, ReportImages, Settings};
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let root = dir.path().join("Shared reports");
    eng.set_settings(Settings {
        output_dir: root.display().to_string(),
        folder_layout: FolderLayout::Flat,
        file_name_pattern: "{case}_{tester}_{result}".into(),
        format_pdf: false,
        report_image_format: ReportImages::Jpeg90,
        stamp: true,
        ..Settings::default()
    });
    let v = started(&mut eng);
    eng.capture(&mut cap).unwrap();
    eng.set_status(&v.steps[0].id.clone(), StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.stop(None).unwrap();
    let preview = eng.preview_path().unwrap();
    let ex = done(eng.export(true).unwrap());
    let docx = PathBuf::from(&ex.folder).join(&ex.report_name);
    assert_eq!(preview, docx.display().to_string(), "preview = real path");
    assert!(docx.starts_with(&root));
    assert_eq!(
        docx.parent().unwrap(),
        root.join("TC-014_Jordan_Incomplete"),
        "flat: one folder per run in the root"
    );
    assert_eq!(ex.report_name, "TC-014_Jordan_Incomplete.docx");
    assert!(ex.pdf.is_empty() && !PathBuf::from(&ex.folder).join("TC-014_Jordan_Incomplete.pdf").exists());
    // JPEG 90 is used only where it is smaller than the PNG (F14 P2-2); each
    // image is named and typed by what it really is inside the Word file.
    let mut z = zip::ZipArchive::new(std::fs::File::open(&docx).unwrap()).unwrap();
    let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
    let media: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("word/media/") && !n.ends_with('/'))
        .collect();
    assert_eq!(media.len(), 1, "{names:?}");
    let mut head = [0u8; 4];
    std::io::Read::read_exact(&mut z.by_name(media[0]).unwrap(), &mut head).unwrap();
    let is_jpeg = head.starts_with(&[0xFF, 0xD8, 0xFF]);
    assert_eq!(media[0].ends_with(".jpeg"), is_jpeg, "{}", media[0]);
    assert_eq!(media[0].ends_with(".png"), head == *b"\x89PNG");
    let mut ct = String::new();
    std::io::Read::read_to_string(&mut z.by_name("[Content_Types].xml").unwrap(), &mut ct).unwrap();
    assert!(!is_jpeg || ct.contains("Extension=\"jpeg\""));
    let mut rels = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/_rels/document.xml.rels").unwrap(), &mut rels).unwrap();
    assert_eq!(rels.contains(".jpeg\""), is_jpeg, "{rels}");
    // Originals stay PNG and unchanged; output_of finds the Word file.
    assert_eq!(eng.output_of(&v.run_id.to_string()).unwrap().1, docx);
    // The next preview is v2 in the same folder.
    assert!(eng
        .preview_path()
        .unwrap()
        .ends_with("TC-014_Jordan_Incomplete_v2.docx"));
}

#[test]
fn preview_without_a_run_uses_a_sample_and_the_next_free_folder() {
    let dir = tempfile::tempdir().unwrap();
    let eng = engine(dir.path());
    let p = eng.preview_path().unwrap();
    assert!(p.starts_with(&dir.path().join("results").display().to_string()), "{p}");
    let sep = std::path::MAIN_SEPARATOR;
    assert!(
        p.contains(&format!("{sep}TC-014{sep}TC-014_")) && p.ends_with(".pdf"),
        "{p}"
    );
}

#[test]
fn all_screens_and_region_captures_record_their_mode_h1_h2() {
    use crate::capture::{region_image, Display, Frozen, Prepared};
    use crate::settings::{ScreenChoice, Settings};
    use testmate_core::model::{CaptureMode, Rect};
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    eng.set_settings(Settings {
        capture_screen: ScreenChoice::All,
        ..Settings::default()
    });
    let v = started(&mut eng);
    let mut cap = FakeCapturer::new(&clock).with_screens(2);
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.run.steps[0].images.len(), 2, "one image per screen");
    assert!(c.toast.contains("2 screens"), "{}", c.toast);
    let run = eng.run().unwrap();
    let sid = Uuid::parse_str(&v.steps[0].id).unwrap();
    let ev: Vec<_> = run.images_of(sid).cloned().collect();
    assert!(ev.iter().all(|e| e.mode == Some(CaptureMode::AllScreens)));
    assert_eq!(ev[1].display_id.as_deref(), Some("fake-2"));

    // Region: a box cut from a frozen display, recorded with its rect.
    let f = Frozen {
        display: Display {
            id: "7".into(),
            x: 0,
            y: 0,
            w: 640,
            h: 400,
            primary: true,
        },
        image: crate::capture::fake_image(1280, 800, 9),
        scale: 2.0,
        shutter: clock.now(),
    };
    let rect = Rect {
        x: 100,
        y: 50,
        w: 300,
        h: 200,
    };
    let img = region_image(&f, rect).unwrap();
    let c = eng.capture_as(&mut Prepared(vec![img]), CaptureMode::Region).unwrap();
    let e = eng.run().unwrap().images_of(sid).last().cloned().unwrap();
    assert_eq!(e.mode, Some(CaptureMode::Region));
    assert_eq!(e.rect, Some(rect));
    assert_eq!(e.display_id.as_deref(), Some("7"));
    assert_eq!(c.evidence_id, e.id);
    let png = std::fs::read(eng.loaded().unwrap().dir().join(&e.file)).unwrap();
    let back = image::load_from_memory(&png).unwrap();
    assert_eq!((back.width(), back.height()), (300, 200));
}

// ------------------------------------------------------------ section K

fn api_call(id: &str) -> testmate_core::api::CallRecord {
    testmate_core::api::CallRecord::parse(
        &serde_json::json!({ "id": id, "tabId": 1, "resourceType": "Fetch", "method": "GET",
                 "url": "https://demo-store.example/api/cart", "status": 500, "error": null,
                 "startedAt": 1_797_585_060_000i64, "durationMs": 12, "response": { "body": "x" } }),
        0,
    )
    .unwrap()
}

/// E14-1 ★: while a run is uploading its guard is held; a second take is
/// refused, edits are refused with the busy text, and dropping the guard
/// (even on an early return) frees it.
#[test]
fn the_busy_guard_refuses_a_second_upload_and_edits_e14_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let run = v.run_id.to_string();
    {
        let _g = eng.busy_guard(&run).unwrap();
        assert!(matches!(eng.busy_guard(&run), Err(AppError::Busy)));
        let e = eng.edit_step(&v.steps[0].id, "renamed").unwrap_err();
        assert_eq!(e.to_string(), BUSY);
        assert!(eng.current().unwrap().busy, "RunView.busy");
    }
    assert!(eng.busy_guard(&run).is_ok(), "the guard is released on drop");
    assert!(!eng.current().unwrap().busy);
    eng.edit_step(&v.steps[0].id, "renamed").unwrap();
}

/// U3-1 ★ (engine): the draft is saved without changing the status, and
/// survives closing and reopening the run.
#[test]
fn a_draft_survives_reopening_the_run_u3_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.steps[1].id.clone();
    eng.save_draft(
        &id,
        StepStatus::Blocked,
        "503 on pay",
        Some(BlockedCategory::ThirdParty),
    )
    .unwrap();
    let mut again = engine(dir.path());
    let back = again.open(&v.run_id.to_string()).unwrap();
    let d = back.steps[1].draft.as_ref().unwrap();
    assert_eq!((d.status, d.text.as_str()), ("blocked", "503 on pay"));
    assert_eq!(back.steps[1].status, "notRun");
    // Saving the status clears the draft.
    again.set_status(&id, StepStatus::Fail, actual("503 on pay")).unwrap();
    assert!(again.current().unwrap().steps[1].draft.is_none());
}

/// U1: the tester and environment come from the newest run; build and
/// account are cleared; the case's own title and Jira key are used.
#[test]
fn setup_defaults_come_from_the_newest_run_u1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    eng.start(StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Jordan".into(),
        env: EnvView {
            base_url: "https://demo-store.example".into(),
            build: "1.4.2".into(),
            browser: "Chrome".into(),
            test_account: "qa@example.com".into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    eng.close();
    let d = eng.setup_defaults(Some("TC-014")).unwrap();
    assert_eq!(d.tester, "Jordan");
    assert_eq!(d.env.base_url, "https://demo-store.example");
    assert_eq!(d.env.browser, "Chrome");
    assert!(d.env.build.is_empty() && d.env.test_account.is_empty());
    assert_eq!(d.title, "Place an order as a guest");
}

/// E11-1 ★: the same call twice in one request counts once, and a call
/// already attached to the step is refused.
#[test]
fn the_same_api_call_is_attached_once_e11_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let step = v.steps[0].id.clone();
    let c = api_call("c1");
    let view = eng.attach_api(&step, &[c.clone(), c.clone()], None).unwrap();
    let apis = view.steps[0].api_calls.len();
    assert_eq!(apis, 1, "one evidence item for the call");
    let e = eng.attach_api(&step, &[c], None).unwrap_err();
    assert_eq!(e.to_string(), API_ALREADY_ATTACHED);
    assert!(eng.attach_api(&step, &[api_call("c2")], None).is_ok());
}

/// F11-7 ★: the console file holds exactly the entries the tester ticked,
/// even one outside the time window around the calls.
#[test]
fn ticked_console_entries_are_the_console_file_f11_7() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let step = v.steps[0].id.clone();
    let mut ring = testmate_core::api::Ring::new(10, 1 << 20);
    for (id, text, at) in [
        ("r/console/1", "OLD-WARNING", 1_000i64),
        ("r/console/2", "PICKED-ERROR", 2_000),
    ] {
        let e = testmate_core::api::ConsoleRecord::parse(
            &serde_json::json!({ "level": "error", "source": "console", "text": text, "at": at, "id": id }),
            0,
        )
        .unwrap();
        let size = e.size();
        ring.push(e, size);
    }
    let ids = vec!["r/console/1".to_string()];
    let view = eng
        .attach_api_picked(&step, &[api_call("c1")], Some(&ring), Some(&ids))
        .unwrap();
    let rel = view.steps[0].console_file.clone().expect("a console file");
    let text = walk_find(dir.path(), rel.rsplit('/').next().unwrap());
    assert!(text.contains("OLD-WARNING") && !text.contains("PICKED-ERROR"), "{text}");
}

/// The text of the first file under `root` with this name.
fn walk_find(root: &std::path::Path, name: &str) -> String {
    for e in std::fs::read_dir(root).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            let t = walk_find(&p, name);
            if !t.is_empty() {
                return t;
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return std::fs::read_to_string(p).unwrap();
        }
    }
    String::new()
}

/// E3-1 ★ and E6-1 ★: a removed image's original leaves the export
/// folder; older reports that still show it are offered for the Trash;
/// after "trash" Verify run is all unchanged. Restoring the image after
/// export marks the run edited since export.
#[test]
fn removed_images_leave_the_folder_and_restore_marks_the_run_e3_1_e6_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path()).with_trasher(|p| std::fs::remove_file(p).map_err(|e| e.to_string()));
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.stop(None).unwrap();
    let first = exported(&mut eng, true, "keep");
    let folder = PathBuf::from(&first.folder);
    let img = first.run.steps[0].images[0].clone();
    let file_of = |eng: &Engine| -> Vec<String> {
        let run = eng.current().unwrap();
        run.steps[0].images.iter().map(|i| i.evidence_id.to_string()).collect()
    };
    let before = std::fs::read_dir(folder.join("images")).unwrap().count();
    let view = eng.remove_image(&img.evidence_id.to_string()).unwrap();
    assert_eq!(view.removed.len(), 1, "listed under Removed");
    let asked = done(eng.export(true).unwrap());
    let prompt = asked.trash_prompt.clone().expect("v1 shows the removed image");
    assert_eq!(prompt.count, 2, "v1 Word and PDF");
    let id = asked.export_id.unwrap().to_string();
    let second = done(eng.export_trash_answer(&id, "trash").unwrap());
    assert!(!folder.join(&first.docx).exists() && !folder.join(&first.pdf).exists());
    assert_eq!(
        std::fs::read_dir(folder.join("images")).unwrap().count(),
        before - 1,
        "the removed original is gone"
    );
    let checked = crate::commands::verify::check(&folder, &mut |_, _| {}).unwrap();
    assert_eq!(checked.report.exit_code, 0, "{}", checked.report.summary);
    assert_eq!(second.version, 2);
    assert!(!file_of(&eng).contains(&img.evidence_id.to_string()));

    // E6-1: Restore after export.
    let back = eng.restore_image(&img.evidence_id.to_string()).unwrap();
    assert!(back.removed.is_empty());
    assert!(back.edited_since_export && back.changed_since_export);
    assert!(file_of(&eng).contains(&img.evidence_id.to_string()));
}

/// X-2: a step with a draft and a bug is deleted and restored with both.
#[test]
fn a_deleted_step_comes_back_with_its_bug_and_draft_x_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let run = v.run_id.to_string();
    let sid = Uuid::parse_str(&v.steps[2].id).unwrap();
    eng.save_draft(&v.steps[2].id, StepStatus::Fail, "typed", None).unwrap();
    let link = BugLink {
        key: "qa-12".into(),
        summary: "Pay fails".into(),
        status: "To Do".into(),
        created: true,
        bug_uuid: None,
    };
    let view = eng.bug_linked(&run, sid, &link).unwrap();
    assert_eq!(view.steps[2].bugs[0].key, "QA-12");
    assert!(eng.bug_linked(&run, sid, &link).is_err(), "b.dup");
    let after = eng.delete_step(&v.steps[2].id).unwrap();
    assert_eq!(after.removed.len(), 1);
    assert_eq!(after.removed[0].kind, "step");
    let back = eng.restore_step(&v.steps[2].id).unwrap();
    assert_eq!(back.steps[2].id, v.steps[2].id);
    assert_eq!(back.steps[2].bugs.len(), 1);
    assert_eq!(back.steps[2].draft.as_ref().unwrap().text, "typed");
}

/// K1-1b ★: a report with many large images makes the preflight stop at
/// its 128 MiB decode bound (`check-limit-reached`, information). That is
/// not a PDF/A failure: the export check (selftest `verify_export`) passes
/// and keeps the note. The old rule failed on any finding.
#[test]
fn many_large_images_hit_the_preflight_limit_and_still_pass_k1_1b() {
    use crate::settings::{ScreenChoice, Settings};
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    eng.set_settings(Settings {
        capture_screen: ScreenChoice::All,
        stamp: false,
        ..Settings::default()
    });
    started(&mut eng);
    // 6 × 4K RGB = 149 MB of image data once decoded, over the 128 MiB bound.
    let mut cap = FakeCapturer::new(&clock).with_screens(6).with_size(3840, 2160);
    eng.capture(&mut cap).unwrap();
    eng.finish().unwrap();
    let ex = exported(&mut eng, true, "keep");
    let (_, _, pdf) = read_pdf(&PathBuf::from(&ex.folder).join(&ex.pdf)).unwrap();
    let pre = crate::export::pdf::pdfa_check(&pdf);
    assert!(pre.failures.is_empty(), "{:?}", pre.failures);
    assert!(
        pre.notes.iter().any(|n| n.starts_with("check-limit-reached")),
        "{:?}",
        pre.notes
    );
    let v = verify_export(&ex, "Place an order as a guest", &[]).unwrap();
    assert!(v.pdfa_notes.iter().any(|n| n.starts_with("check-limit-reached")));
}

/// K1-1 ★: the PDF passes printpdf's PDF/A-2b preflight with images, emoji
/// and Arabic; characters Noto Sans lacks are named in `glyphNotice`.
#[test]
fn the_pdf_is_pdf_a_2b_with_emoji_and_arabic_k1_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    eng.import_bytes(
        "intl.txt",
        "# TC-77 Checkout مرحبا\n1. Tap the 🛒 cart => Cart opens\n2. Pay\n".as_bytes(),
    )
    .unwrap();
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-77".into()),
            tester: "Jordan\u{7}".into(),
            ..Default::default()
        })
        .unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&v.steps[0].id, StepStatus::Fail, actual("Shows 💥 and \u{1}"))
        .unwrap();
    eng.navigate(1).unwrap();
    eng.set_status(&v.steps[1].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.finish().unwrap();
    let ex = exported(&mut eng, false, "keep");
    let (_, _, pdf) = read_pdf(&PathBuf::from(&ex.folder).join(&ex.pdf)).unwrap();
    // A small report: no failures and no information either.
    let pre = crate::export::pdf::pdfa_check(&pdf);
    assert_eq!(pre, crate::export::pdf::PdfaCheck::default());
    let g = serde_json::to_value(&ex.glyph_notice).unwrap();
    let pairs: Vec<(u64, String)> = g
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["step"].as_u64().unwrap(), n["field"].as_str().unwrap().to_string()))
        .collect();
    assert!(pairs.contains(&(0, "title".into())), "{pairs:?}");
    assert!(pairs.contains(&(1, "step text".into())), "{pairs:?}");
    assert!(pairs.contains(&(1, "actual".into())), "{pairs:?}");
    assert!(!pairs.iter().any(|(s, _)| *s == 2), "step 2 draws fine");
}

// ---- Export recovery (final QA, 19 Dec 2026) ----

fn run_with_export(dir: &Path) -> (Engine, ExportView) {
    let mut eng = engine(dir);
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let id0 = v.steps[0].id.clone();
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&id0, StepStatus::Fail, actual("No results")).unwrap();
    eng.stop(Some(1)).unwrap();
    let first = done(eng.export(false).unwrap());
    (eng, first)
}

/// ★ (a) A failed export (checksum) leaves `.export-in-progress`; once the
/// original is good again the next export works (it used to fail for ever
/// with "… already exists and is never overwritten"). A stale marker from
/// a crash is replaced the same way.
#[test]
fn a_failed_export_does_not_block_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, first) = run_with_export(dir.path());
    let folder = PathBuf::from(&first.folder);
    let live = dir
        .path()
        .join("runs")
        .join(first.run.run_id.to_string())
        .join("images");
    let img = std::fs::read_dir(&live).unwrap().next().unwrap().unwrap().path();
    let good = std::fs::read(&img).unwrap();
    let mut bad = good.clone();
    let n = bad.len() / 2;
    bad[n] ^= 0xff;
    std::fs::write(&img, &bad).unwrap();
    let Err(e) = eng.export(false) else {
        panic!("checksum failure")
    };
    assert!(e.to_string().contains("was changed after capture"), "{e}");
    assert!(
        folder.join(export::IN_PROGRESS).exists(),
        "the failed export left its marker"
    );
    std::fs::write(&img, &good).unwrap();
    let v = done(eng.export(false).expect("export after the fix"));
    assert_eq!(v.version, 2);
    assert!(!folder.join(export::IN_PROGRESS).exists());
    // A marker from a crash: replaced too.
    std::fs::write(folder.join(export::IN_PROGRESS), b"export in progress\n").unwrap();
    assert_eq!(done(eng.export(false).unwrap()).version, 3);
    verify_export(&done(eng.export(false).unwrap()), "Place an order as a guest", &[]).unwrap();
}

/// ★ (c) Quitting with the "Move to the Trash?" prompt open, then exporting
/// after a restart, works; and an interrupted trash move is still finished
/// at start (E3 recovery unchanged).
#[test]
fn quitting_at_the_trash_prompt_does_not_block_the_next_export() {
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, first) = run_with_export(dir.path());
    let folder = PathBuf::from(&first.folder);
    let img = first.run.steps[0].images[0].evidence_id.to_string();
    eng.remove_image(&img).unwrap();
    let v = done(eng.export(false).unwrap());
    assert!(v.trash_prompt.is_some());
    assert!(folder.join(export::IN_PROGRESS).exists());
    let run_id = first.run.run_id.to_string();
    drop(eng); // the app quits with the prompt open
    let mut eng = engine(dir.path());
    eng.recover_exports();
    eng.open(&run_id).unwrap();
    let v = exported(&mut eng, false, "keep");
    assert_eq!(v.version, 3);
    assert!(!folder.join(export::IN_PROGRESS).exists());
    verify_export(&v, "Place an order as a guest", &[]).unwrap();

    // E3 recovery: a trash move cut short is finished at the next start.
    let older = folder.join(&v.docx);
    export::write_trash_marker(&folder, std::slice::from_ref(&older)).unwrap();
    drop(eng);
    let mut eng = engine(dir.path()).with_trasher(|p| std::fs::remove_file(p).map_err(|e| e.to_string()));
    eng.recover_exports();
    assert!(!older.exists(), "moved by the recovery");
    assert!(!folder.join(export::TRASH_PENDING).exists());
}

/// ★ An export is all or nothing for the reports (PO): when the PDF can't
/// be written, the Word file of the same attempt is removed and the next
/// export reuses the version number.
#[test]
fn a_failed_pdf_write_removes_the_word_report_and_keeps_the_version() {
    let dir = tempfile::tempdir().unwrap();
    let (mut eng, first) = run_with_export(dir.path());
    let folder = PathBuf::from(&first.folder);
    let v2_docx = folder.join(first.docx.replace(".docx", "_v2.docx"));
    fail_pdf_writes(true);
    let Err(e) = eng.export(false) else {
        panic!("the PDF write fails")
    };
    fail_pdf_writes(false);
    assert!(e.to_string().contains("injected"), "{e}");
    assert!(!v2_docx.exists(), "the Word report of the failed attempt is removed");
    let v = done(eng.export(false).unwrap());
    assert_eq!(v.version, 2, "the number was not used up");
    assert!(v2_docx.exists());
}

/// AC-M05.4, EC-4.05 (review F08-5): a region box that no longer fits logs
/// `displayChanged` in the run; the run replays unchanged.
#[test]
fn display_changed_is_logged_in_the_run_and_replays() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    assert!(matches!(eng.log_display_changed(), Err(AppError::NoRun)), "no run open");
    let v = started(&mut eng);
    eng.log_display_changed().unwrap();
    let log = dir.path().join("runs").join(v.run_id.to_string()).join(LOG_FILE);
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.lines().last().unwrap().contains("\"displayChanged\""), "{text}");
    let rec = read_log(&text);
    assert_eq!(Run::replay(&rec.events).unwrap().steps.len(), v.steps.len());
}

/// F14 export fixes (review F14 pass 1 and 2). ★ = fails on the old code.
mod f14 {
    use super::*;

    fn pass_all(eng: &mut Engine, v: &RunView) {
        for s in &v.steps {
            eng.set_status(&s.id.clone(), StepStatus::Pass, ResultInput::default())
                .unwrap();
        }
        eng.finish().unwrap();
    }

    fn zip_text(path: &Path, name: &str) -> String {
        let f = std::fs::File::open(path).unwrap();
        let mut z = zip::ZipArchive::new(f).unwrap();
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    }

    /// Page sizes (width, height in points) of a PDF, in order.
    fn pdf_pages(path: &Path) -> Vec<(f32, f32)> {
        let doc = lopdf::Document::load(path).unwrap();
        doc.get_pages()
            .values()
            .map(|&id| {
                let page = doc.get_dictionary(id).unwrap();
                let b = page.get(b"MediaBox").unwrap().as_array().unwrap();
                let n = |o: &lopdf::Object| o.as_float().or_else(|_| o.as_i64().map(|i| i as f32)).unwrap();
                (n(&b[2]) - n(&b[0]), n(&b[3]) - n(&b[1]))
            })
            .collect()
    }

    /// ★ F14-2, F14-1, P2-4, F14-13: Word properties name the tester and
    /// the export time; the page has the PDF's margins and no East Asian
    /// layout flags; every picture has its own id and alt text.
    #[test]
    fn word_file_properties_page_and_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock);
        let v = started(&mut eng);
        eng.capture(&mut cap).unwrap();
        eng.capture(&mut cap).unwrap();
        pass_all(&mut eng, &v);
        let ex = exported(&mut eng, false, "keep");
        let docx = PathBuf::from(&ex.folder).join(&ex.docx);
        let core = zip_text(&docx, "docProps/core.xml");
        assert!(core.contains("<dc:creator>Jordan</dc:creator>"), "{core}");
        assert!(core.contains("<dc:title>TC-014"), "{core}");
        assert!(!core.contains("unknown") && !core.contains("1970"), "{core}");
        let settings = zip_text(&docx, "word/settings.xml");
        assert!(!settings.contains("useFELayout") && !settings.contains("balanceSingleByteDoubleByteWidth"));
        let (xml, media) = read_docx(&docx).unwrap();
        assert_eq!(media, 2);
        assert!(
            xml.contains(r#"w:left="1120""#) && !xml.contains(r#"w:top="1985""#),
            "margins"
        );
        assert!(
            xml.contains(r#"<wp:docPr id="2" name="Figure 2" descr="Fig 1.2"#),
            "alt text"
        );
        // The first section (cover) has the header and the footer; later
        // sections inherit them.
        let first = &xml[xml.find("<w:sectPr>").unwrap()..xml.find("</w:sectPr>").unwrap()];
        assert!(
            first.contains("<w:headerReference") && first.contains("<w:footerReference"),
            "{first}"
        );
        let styles = zip_text(&docx, "word/styles.xml");
        assert!(styles.contains("Calibri"), "default font");
    }

    /// ★ F14-11: a step with a wide screenshot gets a landscape page; the
    /// paper setting picks Letter; the cover and checksums stay portrait.
    #[test]
    fn wide_steps_are_landscape_and_paper_is_a_setting() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        eng.set_settings(Settings {
            paper_size: crate::settings::PaperSize::Letter,
            ..Settings::default()
        });
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock); // 1280 × 800: wide
        let v = started(&mut eng);
        eng.capture(&mut cap).unwrap();
        pass_all(&mut eng, &v);
        let ex = exported(&mut eng, false, "keep");
        let pages: Vec<(f32, f32)> = pdf_pages(&PathBuf::from(&ex.folder).join(&ex.pdf))
            .into_iter()
            .map(|(w, h)| (w.round(), h.round()))
            .collect();
        assert_eq!(pages[0], (612.0, 792.0), "cover: Letter portrait");
        assert_eq!(pages[1], (792.0, 612.0), "step 1: landscape");
        assert_eq!(pages[2].0, 612.0, "step 2 has no image: portrait");
        assert_eq!(*pages.last().unwrap(), (612.0, 792.0), "checksums: portrait");
        let (xml, _) = read_docx(&PathBuf::from(&ex.folder).join(&ex.docx)).unwrap();
        assert!(xml.contains(r#"w:orient="landscape""#));
        assert!(xml.contains(r#"w:w="12240""#), "Letter in Word");
    }

    /// ★ P2-3: a tall image is shrunk to share the page with its step
    /// heading, so the heading is not left alone on a page.
    #[test]
    fn a_tall_first_image_stays_with_its_heading() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock).with_size(1440, 3000);
        let v = started(&mut eng);
        eng.capture(&mut cap).unwrap();
        pass_all(&mut eng, &v);
        let ex = exported(&mut eng, false, "keep");
        let (pages, _, _) = read_pdf(&PathBuf::from(&ex.folder).join(&ex.pdf)).unwrap();
        // Cover, one page per step, checksums: no extra page for the image.
        assert_eq!(pages, 1 + v.steps.len() + 1);
    }

    /// ★ F14-4: a changed original is named as people know it, with what to do.
    #[test]
    fn checksum_error_names_the_figure_and_the_next_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock);
        let v = started(&mut eng);
        eng.capture(&mut cap).unwrap();
        pass_all(&mut eng, &v);
        let run_dir = dir.path().join("runs").join(v.run_id.to_string());
        let file = run_dir.join(&eng.run().unwrap().evidence[0].file);
        let mut bytes = std::fs::read(&file).unwrap();
        let last = bytes.len() - 20;
        bytes[last] ^= 0xFF;
        std::fs::write(&file, bytes).unwrap();
        let err = eng.export(false).unwrap_err().to_string();
        assert_eq!(
            err,
            "Fig 1.1 (step 1) was changed after capture, so it can't go in the report. Remove it in Review to export the rest."
        );
    }

    /// ★ F14-4, F14-20: too little space for this export is refused with
    /// export words and how much to free, before anything is written.
    #[test]
    fn low_disk_refusal_says_how_much_to_free() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path()).with_free_space(|_| Some(21 * MB));
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock).with_size(3840, 2160);
        let v = started(&mut eng);
        for _ in 0..4 {
            eng.capture(&mut cap).unwrap();
        }
        pass_all(&mut eng, &v);
        let err = eng.export(false).unwrap_err().to_string();
        assert!(
            err.starts_with("Not enough disk space to export. Free about ")
                && err.ends_with(" MB, then click Export report again."),
            "{err}"
        );
        assert_eq!(
            dir.path().join("results").read_dir().unwrap().count(),
            0,
            "nothing written"
        );
    }

    /// ★ F14-4: an output folder that refuses writes points at Settings.
    #[cfg(unix)]
    #[test]
    fn unwritable_output_folder_points_at_settings() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        pass_all(&mut eng, &v);
        let results = dir.path().join("results");
        std::fs::create_dir_all(&results).unwrap();
        std::fs::set_permissions(&results, std::fs::Permissions::from_mode(0o500)).unwrap();
        let err = eng.export(false).unwrap_err().to_string();
        std::fs::set_permissions(&results, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            err,
            format!(
                "Testmate can't write to {}. Choose another folder in Settings → Output and reports.",
                results.display()
            )
        );
    }

    /// ★ P2-5: when the PDF can't show some characters, the export result
    /// says so in one plain line (it printed "?" with only field codes).
    #[test]
    fn pdf_glyph_gap_gives_one_plain_warning() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        eng.import_bytes(
            "TC-900.csv",
            "Case ID,Title,Step,Expected\nTC-900,விருந்தினர் ஆர்டர்,Open the shop,It opens\n".as_bytes(),
        )
        .unwrap();
        let v = eng
            .start(StartRequest {
                case_id: Some("TC-900".into()),
                tester: "Jordan".into(),
                ..Default::default()
            })
            .unwrap();
        pass_all(&mut eng, &v);
        let ex = exported(&mut eng, false, "keep");
        assert_eq!(ex.glyph_warning.as_deref(), Some(crate::export::pdf::GLYPH_WARNING));
        let json = serde_json::to_value(&ex).unwrap();
        assert_eq!(json["glyphWarning"], crate::export::pdf::GLYPH_WARNING);
        // A Latin-only run has no warning.
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        pass_all(&mut eng, &v);
        assert!(exported(&mut eng, false, "keep").glyph_warning.is_none());
    }

    /// ★ F14-16: image files carry the step and figure; the manifest and
    /// Verify use the same names.
    #[test]
    fn image_files_are_named_by_step_and_figure() {
        let dir = tempfile::tempdir().unwrap();
        let mut eng = engine(dir.path());
        let clock = SystemClock::new();
        let mut cap = FakeCapturer::new(&clock);
        let v = started(&mut eng);
        eng.navigate(1).unwrap();
        eng.capture(&mut cap).unwrap();
        eng.capture(&mut cap).unwrap();
        pass_all(&mut eng, &v);
        let ex = exported(&mut eng, false, "keep");
        let files = crate::export::manifest::list_files(Path::new(&ex.folder)).unwrap();
        let images: Vec<&String> = files.iter().filter(|f| f.starts_with("images/")).collect();
        assert_eq!(images.len(), 2);
        assert!(images[0].starts_with("images/step-02_fig-2.1_"), "{images:?}");
        assert!(images[1].starts_with("images/step-02_fig-2.2_"), "{images:?}");
        verify_export(&ex, "Place an order as a guest", &[]).unwrap();
    }

    /// P2-2: JPEG 90 is kept only where it is smaller than the PNG; a flat
    /// page stays PNG in both reports.
    #[test]
    fn jpeg_is_used_only_when_smaller() {
        let flat = crate::capture::encode_png(&image::RgbaImage::from_pixel(
            1200,
            800,
            image::Rgba([250, 250, 250, 255]),
        ))
        .unwrap();
        let opts = crate::export::RenditionOptions {
            stamp: None,
            jpeg: true,
        };
        let r = crate::export::rendition("a.png", Arc::new(flat.clone()), &opts).unwrap();
        assert!(r.jpeg.is_none(), "a flat page compresses better as PNG");
        assert_eq!(r.embedded(), &flat[..]);
        let busy = crate::capture::encode_png(&crate::capture::fake_image(1200, 800, 7)).unwrap();
        let r = crate::export::rendition("b.png", Arc::new(busy.clone()), &opts).unwrap();
        if let Some(j) = &r.jpeg {
            assert!(j.len() < busy.len());
        }
    }
}

/// F14-7: Done's Open Word / Open PDF name each file of the last export;
/// a format that was off is refused with what to do. The Done view sends
/// both names (`docxName`, `pdfName`).
#[test]
fn output_file_names_the_word_and_pdf_report_of_the_last_export() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    assert!(matches!(eng.output_file_of_current("pdf"), Err(AppError::NotExported)));
    eng.capture(&mut cap).unwrap();
    eng.set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.finish().unwrap();
    let out = exported(&mut eng, true, "keep");
    let json = serde_json::to_value(&out).unwrap();
    assert_eq!(json["docxName"], out.docx.as_str());
    assert_eq!(json["pdfName"], out.pdf.as_str());
    let docx = eng.output_file_of_current("docx").unwrap();
    let pdf = eng.output_file_of_current("pdf").unwrap();
    assert_eq!(docx.file_name().unwrap().to_string_lossy(), out.docx);
    assert_eq!(pdf.file_name().unwrap().to_string_lossy(), out.pdf);
    assert!(docx.exists() && pdf.exists());
    assert!(eng.output_file_of_current("zip").is_err());

    // Word off: the next version has a PDF only, and Open Word says why.
    let s = Settings {
        format_docx: false,
        ..Settings::default()
    };
    eng.set_settings(s);
    eng.edit_step(&v.steps[0].id, "Search for headphones").unwrap();
    let out2 = exported(&mut eng, true, "keep");
    assert_eq!(out2.docx, "");
    let e = eng.output_file_of_current("docx").unwrap_err().to_string();
    assert!(e.starts_with("This export has no Word report."), "{e}");
    assert!(eng.output_file_of_current("pdf").is_ok());
}

/// F13-13: a Removed row names a deleted step (a number from delete time
/// goes stale) and numbers an image by where its step is now, across later
/// deletes and restores.
#[test]
fn removed_labels_stay_true_across_deletes_and_restores() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    let names: Vec<String> = v.steps.iter().map(|s| s.text.clone()).collect();
    eng.navigate(3).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.stop(None).unwrap();
    let ev = eng.current().unwrap().steps[3].images[1].evidence_id.to_string();
    eng.remove_image(&ev).unwrap();
    eng.delete_step(&ids[1]).unwrap();
    let v = eng.delete_step(&ids[2]).unwrap();
    let label = |v: &RunView, id: &str| {
        v.removed
            .iter()
            .find(|r| r.id.to_string() == id)
            .map(|r| r.label.clone())
            .unwrap_or_default()
    };
    assert_eq!(label(&v, &ids[1]), format!("Step: {}", names[1]));
    assert_eq!(
        label(&v, &ids[2]),
        format!("Step: {}", names[2]),
        "not \"Step 2\" from delete time"
    );
    assert!(label(&v, &ev).starts_with("Step 2 image · "), "{}", label(&v, &ev));
    let v = eng.restore_step(&ids[1]).unwrap();
    assert_eq!(label(&v, &ids[2]), format!("Step: {}", names[2]));
    assert!(label(&v, &ev).starts_with("Step 3 image · "), "{}", label(&v, &ev));
    assert_eq!(crate::session::removed_step_label("  "), "Step with no name");
}
