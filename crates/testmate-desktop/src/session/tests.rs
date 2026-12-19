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
    eng.add_step_after("", None).unwrap();
    let v = eng.finish().unwrap();
    assert_eq!(v.state, "ended");
    assert_eq!(v.steps.len(), 2, "G4: the empty placeholder step is dropped");
    assert_eq!(v.notice.as_deref(), Some("Removed 1 empty step"));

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
        "stepsWithoutEvidence",
    ] {
        assert!(run.get(key).is_some(), "RunView lacks {key}");
    }
    assert_eq!(run.as_object().unwrap().len(), 19, "no extra RunView fields");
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
    assert!(recent[0]["startedAt"].as_str().unwrap().contains(" 2026, "));
    for key in ["steps", "screenshots", "reports"] {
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
        .correct_status(&ids[0], StepStatus::NotRun, ResultInput::default())
        .is_err());
    let v = eng
        .correct_status(&ids[0], StepStatus::Pass, ResultInput::default())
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
    let done = match eng.export(true).unwrap() {
        ExportResult::Done(d) => d,
        ExportResult::NeedsConfirm { .. } => panic!("confirmed"),
    };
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
    // JPEG images are named and typed as JPEG inside the Word file.
    let mut z = zip::ZipArchive::new(std::fs::File::open(&docx).unwrap()).unwrap();
    let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("word/media/") && n.ends_with(".jpeg")),
        "{names:?}"
    );
    assert!(!names
        .iter()
        .any(|n| n.starts_with("word/media/") && n.ends_with(".png")));
    let mut ct = String::new();
    std::io::Read::read_to_string(&mut z.by_name("[Content_Types].xml").unwrap(), &mut ct).unwrap();
    assert!(ct.contains("Extension=\"jpeg\""));
    let mut rels = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/_rels/document.xml.rels").unwrap(), &mut rels).unwrap();
    assert!(rels.contains(".jpeg\"") && !rels.contains(".png\""), "{rels}");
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
