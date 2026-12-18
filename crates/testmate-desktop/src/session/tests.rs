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
    let second = done(eng.export(false).unwrap());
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
    assert!(v.title.starts_with("untitled_2026-12-18_"), "{}", v.title);
    assert_eq!(v.steps.len(), 0);
    assert!(!v.can_finish, "AC-M02.N1");
    assert_eq!(
        eng.finish().unwrap_err().to_string(),
        "Finish needs at least one capture in a quick run."
    );
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!((c.fig.as_str(), c.run.steps.len()), ("1.1", 1));
    assert_eq!(c.run.steps[0].text, "Step 1");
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
    let v = eng.finish().unwrap();
    assert_eq!(v.state, "ended");

    // A custom title is kept.
    let v = eng
        .start(StartRequest {
            title: Some("Smoke on build 42".into()),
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
    let r = eng.retest().unwrap();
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
    assert!(matches!(eng.retest(), Err(AppError::NothingToRetest)));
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
    assert!(msg.contains(&format!("line {}", lines_before + 1)), "{msg}");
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
    assert!(matches!(eng.export(false), Err(AppError::DiskFull)));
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
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            jira_key: Some("SHOP-7".into()),
            ..Default::default()
        })
        .unwrap();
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
    let txt = "# TC-1 Login\n1. Open\nstray text\n";
    let imp = eng.import_bytes("cases.txt", txt.as_bytes()).unwrap();
    assert_eq!(imp.bad_rows.len(), 1);
    assert_eq!(imp.bad_rows[0].row, 3);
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
    ] {
        assert!(run.get(key).is_some(), "RunView lacks {key}");
    }
    assert_eq!(run.as_object().unwrap().len(), 18, "no extra RunView fields");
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
    ] {
        assert!(step.get(key).is_some(), "StepView lacks {key}");
    }
    assert_eq!(step["status"], "notRun");
    assert_eq!(step["images"][0]["fig"], "Fig 1.1");
    eng.stop(None).unwrap();
    let confirm = serde_json::to_value(eng.export(false).unwrap()).unwrap();
    assert_eq!(confirm, serde_json::json!({ "needsConfirm": { "notRun": 5 } }));
    let done = serde_json::to_value(eng.export(true).unwrap()).unwrap();
    for key in ["folder", "reportName", "overall", "version", "files"] {
        assert!(done.get(key).is_some(), "ExportResult lacks {key}");
    }
    let recent = serde_json::to_value(eng.list_runs()).unwrap();
    assert_eq!(recent[0]["state"], "exported");
    assert!(recent[0]["startedAt"].as_str().unwrap().contains(" 2026 "));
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
        .correct_status(&ids[0], StepStatus::NotRun, ResultInput::default())
        .is_err());
    let v = eng
        .correct_status(&ids[0], StepStatus::Pass, ResultInput::default())
        .unwrap();
    assert_eq!((v.steps[0].status, v.steps[0].attempts), ("pass", 1));
    assert_eq!((v.steps[0].changes[0].from, v.steps[0].changes[0].to), ("fail", "pass"));
    let j = serde_json::to_value(&v.steps[0].changes[0]).unwrap();
    assert!(
        j["at"].as_str().unwrap().contains(" +") || j["at"].as_str().unwrap().contains(" -"),
        "{j}"
    );
    let done = match eng.export(true).unwrap() {
        ExportResult::Done(d) => d,
        ExportResult::NeedsConfirm { .. } => panic!("confirm was given"),
    };
    assert_eq!(done.version, 2);
    assert!(!done.run.changed_since_export);
    let (xml, _) = crate::selftest::read_docx(&std::path::Path::new(&done.folder).join(&done.docx)).unwrap();
    assert!(xml.contains("Name edited in review."));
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
    assert_eq!(v.steps[0].text, "Step 1", "empty falls back in a Quick run");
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
