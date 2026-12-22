//! ★ tests for the F04 Quick run, F05 Run setup, F09 Mark steps and F13
//! Review fixes. Each ★ test fails on the code before the fix.

use std::sync::atomic::{AtomicI64, Ordering};

use super::*;
use crate::capture::FakeCapturer;
use crate::clock::SystemClock;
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
    .with_trasher(|p| std::fs::remove_dir_all(p).map_err(|e| e.to_string()))
}

fn req(jira: Option<&str>) -> StartRequest {
    StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Jordan".into(),
        jira_key: jira.map(String::from),
        ..Default::default()
    }
}

fn started(eng: &mut Engine) -> RunView {
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    eng.start(req(Some("QA-1423"))).unwrap()
}

fn actual(s: &str) -> ResultInput {
    ResultInput {
        actual: Some(s.into()),
        ..Default::default()
    }
}

fn quick(eng: &mut Engine) -> RunView {
    eng.start(StartRequest {
        tester: "Jordan".into(),
        ..Default::default()
    })
    .unwrap()
}

fn export_done(eng: &mut Engine) -> ExportView {
    match eng.export(true).unwrap() {
        ExportResult::Done(v) => match v.export_id {
            Some(id) => match eng.export_trash_answer(&id.to_string(), "keep").unwrap() {
                ExportResult::Done(v) => *v,
                ExportResult::NeedsConfirm { .. } => panic!("confirm"),
            },
            None => *v,
        },
        ExportResult::NeedsConfirm { .. } => panic!("confirm"),
    }
}

// ---------------------------------------------------------------- F05

/// F05 P2-1 ★: clearing the file's Jira key means no key (the old `start`
/// kept QA-1423 when the UI sent "").
#[test]
fn a_cleared_jira_key_means_no_key_f05_p2_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    assert_eq!(eng.start(req(Some(""))).unwrap().jira_key, "");
    eng.close();
    assert_eq!(
        eng.start(req(None)).unwrap().jira_key,
        "QA-1423",
        "not sent: the file key"
    );
    eng.close();
    assert_eq!(eng.start(req(Some("qa-7"))).unwrap().jira_key, "QA-7");
}

/// F05 P2-3 + F05-5 ★: the import cleans Jira cells (browse link → key),
/// drops a bad one with a note, and gives each case its key.
#[test]
fn import_cleans_jira_keys_and_lists_them_f05_p2_3() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let csv = "Case ID,Title,Step,Jira\n\
               TC-1,One,Do a,https://acme.atlassian.net/browse/qa-1423\n\
               TC-2,Two,Do b,see ticket\n";
    let v = eng.import_bytes("x.csv", csv.as_bytes()).unwrap();
    assert_eq!(v.cases[0].jira_key, "QA-1423");
    assert_eq!(v.cases[1].jira_key, "");
    assert!(v
        .notes
        .iter()
        .any(|n| n.text.contains("TC-2") && n.text.contains("see ticket")));
    let d = eng.setup_defaults(Some("TC-1")).unwrap();
    assert_eq!(d.jira_key, "QA-1423");
}

/// F05-2 / F05-14 ★: tester = Settings, else the last run; base URL and
/// browser = the last run of the same file, else the trusted testmate.yml
/// `run:` block. The old code always took the newest run's tester and
/// environment of any file.
#[test]
fn setup_defaults_follow_the_precedence_f05_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.set_run_defaults(
        Some(ProjectRun {
            base_url: Some("https://team.example".into()),
            browser: Some("Firefox".into()),
            environment: None,
            file: Some("testmate.yml".into()),
        }),
        Some(ProjectRun {
            base_url: Some("https://cli.example".into()),
            environment: Some("staging".into()),
            file: Some("team.yml".into()),
            ..Default::default()
        }),
    );
    // F20-5 ★: a Quick run takes no project `run:` defaults (no file is
    // loaded, or another project's is): only `--config`.
    let q = eng
        .setup_defaults_for(&DefaultsRequest {
            quick: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        q.env.base_url, "https://cli.example",
        "Quick run: --config, not the project"
    );
    assert_eq!(q.env.browser, "");
    assert_eq!(q.sources.get("baseUrl"), Some(&"config"));
    assert_eq!(
        q.source_labels.get("baseUrl").map(String::as_str),
        Some("From team.yml")
    );
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    let d = eng.setup_defaults(None).unwrap();
    assert_eq!(d.env.base_url, "https://team.example", "no run yet: testmate.yml");
    assert_eq!(d.sources.get("baseUrl"), Some(&"project"), "project beats --config");
    assert_eq!(
        d.env.environment, "staging",
        "--config fills what the project leaves empty"
    );
    assert_eq!(d.sources.get("environment"), Some(&"config"));
    // F20 ★: fields filled from a file carry the label Run setup shows.
    assert_eq!(
        d.source_labels.get("baseUrl").map(String::as_str),
        Some("From testmate.yml")
    );
    assert_eq!(
        d.source_labels.get("environment").map(String::as_str),
        Some("From team.yml")
    );
    assert!(!d.source_labels.contains_key("tester"));
    let mut r = req(None);
    r.tester = "Old Name".into();
    r.env.base_url = "https://staging.example".into();
    eng.start(r).unwrap();
    eng.close();
    // A run of another file does not count for this file.
    eng.import_bytes("other.csv", b"Case ID,Title,Step\nTC-9,Nine,Do\n")
        .unwrap();
    let d = eng.setup_defaults(None).unwrap();
    assert_eq!(d.env.base_url, "https://team.example");
    assert_eq!(d.tester, "Old Name");
    assert_eq!(d.sources.get("tester"), Some(&"lastRun"));
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    let d = eng.setup_defaults(None).unwrap();
    assert_eq!(
        d.env.base_url, "https://staging.example",
        "the last run of the same file"
    );
    assert_eq!(d.env.browser, "Firefox", "an empty field falls through to testmate.yml");
    eng.set_settings(Settings {
        tester: "New Name".into(),
        ..Settings::default()
    });
    let d = eng.setup_defaults(None).unwrap();
    assert_eq!(d.tester, "New Name", "Settings wins over the last run");
    assert_eq!(d.sources.get("tester"), Some(&"settings"));
}

/// F05-6 / F05-13: the answer echoes the request; the run records screen
/// and locale.
#[test]
fn defaults_echo_the_request_and_the_run_records_screen_and_locale_f05_13() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    let d = eng
        .setup_defaults_for(&DefaultsRequest {
            case_id: Some("TC-014".into()),
            request_id: Some(7),
            screen: Some(screen_text(3024, 1964, 2.0)),
            ..Default::default()
        })
        .unwrap();
    assert_eq!((d.case_id.as_deref(), d.request_id), (Some("TC-014"), Some(7)));
    assert_eq!(d.env.screen, "1512×982 @2x");
    assert_eq!(d.os, "macOS 15");
    let mut r = req(None);
    r.env.screen = "1512×982 @2x".into();
    r.env.locale = "en-IN".into();
    let v = eng.start(r).unwrap();
    assert_eq!(
        (v.env.screen.as_str(), v.env.locale.as_str()),
        ("1512×982 @2x", "en-IN")
    );
    assert_eq!(screen_text(1920, 1080, 1.0), "1920×1080 @1x");
    assert_eq!(screen_text(2880, 1800, 1.5), "1920×1200 @1.5x");
}

// ---------------------------------------------------------------- F09

/// F09 P2-1, F09-2 ★: a re-mark is a change in place; the same result
/// again records nothing; a stale view marks nothing; `advance` moves on.
#[test]
fn marks_change_in_place_and_are_guarded_f09() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    let opts = MarkOptions {
        expect_status: Some(StepStatus::NotRun),
        advance: true,
    };
    let v = eng
        .mark(&ids[0], StepStatus::Pass, ResultInput::default(), &opts)
        .unwrap();
    assert_eq!(v.cursor, 1, "advance in the same call");
    let seq = eng.run().unwrap().last_seq;
    // The double click: same request again.
    let v = eng
        .mark(&ids[0], StepStatus::Pass, ResultInput::default(), &opts)
        .unwrap();
    assert!(v.mark_unchanged);
    assert_eq!(v.cursor, 1, "no second advance");
    assert_eq!(eng.run().unwrap().last_seq, seq, "nothing logged");
    // A stale view: the UI still thinks step 1 is Not run.
    let err = eng.mark(&ids[0], StepStatus::Fail, actual("x"), &opts).unwrap_err();
    assert_eq!(err.to_string(), STALE_MARK);
    // Fail → Pass on the bar: one attempt and a "run" change.
    eng.set_status(&ids[1], StepStatus::Fail, actual("Cart stays 0"))
        .unwrap();
    let v = eng
        .set_status(&ids[1], StepStatus::Pass, ResultInput::default())
        .unwrap();
    assert_eq!(v.steps[1].attempts, 1);
    assert_eq!(v.steps[1].changes[0].source, "run");
    assert_eq!(v.steps[1].changes[0].was, "Cart stays 0");
    assert!(!v.steps[1].edited_in_review);
}

/// F09-1 ★: Undo of the last mark, exposed in the view.
#[test]
fn undo_of_the_last_mark_f09_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.steps[0].id.clone();
    let opts = MarkOptions {
        advance: true,
        ..Default::default()
    };
    let v = eng.mark(&id, StepStatus::Pass, ResultInput::default(), &opts).unwrap();
    let m = v.last_mark.unwrap();
    assert_eq!((m.step_id.as_str(), m.number, m.status), (id.as_str(), 1, "pass"));
    let v = eng.undo_mark(&id).unwrap();
    assert_eq!(v.steps[0].status, "notRun");
    assert_eq!(v.cursor, 0);
    assert!(v.last_mark.is_none());
    assert!(eng.undo_mark(&id).is_err(), "Nothing to undo");
}

// ---------------------------------------------------------------- F04

/// F04-1, P2-2 ★: a capture on the slot adds an unnamed step at the end;
/// Pass on the last step goes to the slot; ‹ shows step 1 and a capture
/// there adds to it (the old code made a new "Step 2" in the middle).
#[test]
fn quick_run_capture_steps_and_slot_f04_p2_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    quick(&mut eng);
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.run.steps[0].text, "", "no stored \"Step 1\"");
    let id = c.run.steps[0].id.clone();
    let v = eng.set_status(&id, StepStatus::Pass, ResultInput::default()).unwrap();
    assert_eq!(v.cursor, 1, "the slot");
    let v = eng.navigate(0).unwrap();
    assert_eq!(v.cursor, 0, "‹ shows the passed step");
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.run.steps.len(), 1, "added to step 1");
    assert_eq!(c.fig, "1.2");
    eng.navigate(1).unwrap();
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.run.steps.len(), 2);
    assert_eq!(c.fig, "2.1", "new steps go at the end");
}

/// F04-7, F04-8 ★: Finish can mark captured-but-unmarked steps Passed; a
/// named step with no capture is kept as Not run; empty ones are dropped
/// with a notice that mentions Restore.
#[test]
fn quick_finish_options_f04_7_8() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    quick(&mut eng);
    eng.capture(&mut cap).unwrap();
    let v = eng.add_step_after("", None).unwrap();
    let named = v.steps[1].id.clone();
    eng.edit_step(&named, "Check the receipt").unwrap();
    let v = eng.add_step_after("", None).unwrap();
    assert_eq!(v.steps.len(), 3);
    assert_eq!(v.captured_unmarked, 1);
    let v = eng.finish_with(CapturedUnmarked::Pass).unwrap();
    assert_eq!(v.steps.len(), 2, "only the empty unnamed step is dropped");
    assert_eq!(v.steps[0].status, "pass");
    assert_eq!(v.steps[1].text, "Check the receipt");
    assert_eq!(v.steps[1].status, "notRun");
    assert_eq!(
        v.notice.as_deref(),
        Some("Removed 1 empty step. Restore it under Removed below.")
    );
}

// ---------------------------------------------------------------- F13

/// F13 P2-1, F13-2, P2-2, P2-5 ★: the same status again logs nothing;
/// Fail → Pass and Not run → Pass need a reason; the history keeps the
/// earlier text and the reason.
#[test]
fn review_corrections_need_a_reason_and_keep_history_f13_2() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.set_status(&ids[0], StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.set_status(&ids[1], StepStatus::Fail, actual("Coupon refused"))
        .unwrap();
    eng.stop(None).unwrap();
    let v = eng
        .correct_status(&ids[0], StepStatus::Pass, ResultInput::default(), None)
        .unwrap();
    assert!(v.mark_unchanged && v.steps[0].changes.is_empty(), "no Pass → Pass line");
    let err = eng
        .correct_status(&ids[1], StepStatus::Pass, ResultInput::default(), None)
        .unwrap_err();
    assert!(err.to_string().contains("reason"), "{}", err.to_string());
    assert!(
        eng.correct_status(&ids[2], StepStatus::Pass, ResultInput::default(), Some(" ".into()))
            .is_err(),
        "Not run → Pass too"
    );
    let v = eng
        .correct_status(
            &ids[1],
            StepStatus::Pass,
            ResultInput::default(),
            Some("Retested by hand".into()),
        )
        .unwrap();
    let c = &v.steps[1].changes[0];
    assert_eq!(
        (c.source, c.was.as_str(), c.reason.as_str()),
        ("review", "Coupon refused", "Retested by hand")
    );
    let notes = report::review_notes(&eng.run().unwrap().steps[1], &TimeStyle::default());
    assert!(
        notes[0].ends_with("(was: Coupon refused; reason: Retested by hand)."),
        "{}",
        notes[0]
    );
}

/// F13 P2-3 ★: a rename keeps the original wording.
#[test]
fn rename_keeps_the_original_wording_f13_p2_3() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.steps[0].id.clone();
    eng.set_status(&id, StepStatus::Pass, ResultInput::default()).unwrap();
    eng.stop(None).unwrap();
    eng.edit_step(&id, "Search for headphones").unwrap();
    let v = eng.edit_step(&id, "Search again").unwrap();
    assert_eq!(v.steps[0].original_text, "Search for wireless headphones");
    let notes = report::review_notes(&eng.run().unwrap().steps[0], &TimeStyle::default());
    assert_eq!(notes[0], "Name edited in review (was: Search for wireless headphones).");
}

/// F13 P2-9 ★: a deleted failed step is listed with its result, what
/// failed and its screenshots (the old line was `Step "…" deleted at …`).
#[test]
fn deleted_step_line_has_the_result_f13_p2_9() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.navigate(1).unwrap();
    eng.capture(&mut cap).unwrap();
    eng.set_status(&ids[1], StepStatus::Fail, actual("Coupon refused"))
        .unwrap();
    eng.stop(None).unwrap();
    eng.delete_step(&ids[1]).unwrap();
    let r = Report::from_run(eng.run().unwrap(), eng.now(), 1, &TimeStyle::default());
    let line = &r.deleted_steps[0];
    assert!(
        line.starts_with(
            "Step 2 \"Open a product and add it to the cart\" (Fail: Coupon refused, 1 screenshot) deleted at "
        ),
        "{line}"
    );
}

/// F13 P2-6, EC-7.03 ★: the cover says when Review changed the overall
/// result; an override needs a reason, refuses Passed with a Fail, and
/// stops applying when a Fail comes back.
#[test]
fn overall_change_and_override_f13_p2_6() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    eng.set_status(&ids[0], StepStatus::Fail, actual("No results")).unwrap();
    eng.stop(None).unwrap();
    assert!(
        eng.override_overall(Some(OverallResult::Passed), "ok").is_err(),
        "a Fail exists"
    );
    assert!(
        eng.override_overall(Some(OverallResult::Blocked), " ").is_err(),
        "needs a reason"
    );
    eng.correct_status(
        &ids[0],
        StepStatus::Pass,
        ResultInput::default(),
        Some("Data fixed".into()),
    )
    .unwrap();
    let v = eng
        .override_overall(Some(OverallResult::Passed), "Remaining steps out of scope")
        .unwrap();
    assert_eq!(
        (v.overall, v.overall_rule, v.overall_at_end),
        ("passed", "incomplete", Some("failed"))
    );
    let r = Report::from_run(eng.run().unwrap(), eng.now(), 1, &TimeStyle::default());
    assert_eq!(r.overall, OverallResult::Passed);
    assert_eq!(r.overall_notes[0], "Overall result changed in Review: Failed → Passed.");
    assert!(r.overall_notes[1].ends_with("Reason: Remaining steps out of scope"));
    let v = eng
        .correct_status(&ids[0], StepStatus::Fail, actual("No results"), None)
        .unwrap();
    assert_eq!(v.overall, "failed");
    assert!(v.override_notice.unwrap().contains("step 1 is Fail"));
}

/// F13-1 ★: the empty step Continue testing adds to a case run is dropped
/// at Finish when still empty (the old code dropped it only in Quick runs).
#[test]
fn empty_continue_step_is_dropped_in_a_case_run_f13_1() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    for id in v.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>() {
        eng.set_status(&id, StepStatus::Pass, ResultInput::default()).unwrap();
    }
    eng.finish().unwrap();
    let v = eng.reopen().unwrap();
    assert_eq!(v.steps.len(), 6);
    let v = eng.finish().unwrap();
    assert_eq!(v.steps.len(), 5);
    assert_eq!(v.overall, "passed");
}

/// F13 P2-4 ★: a later export's file name carries the result at that
/// export (the old stem kept "Failed" forever).
#[test]
fn reexport_name_uses_the_result_now_f13_p2_4() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        let (st, input) = if i == 0 {
            (StepStatus::Fail, actual("No results"))
        } else {
            (StepStatus::Pass, ResultInput::default())
        };
        eng.set_status(id, st, input).unwrap();
    }
    eng.finish().unwrap();
    let first = export_done(&mut eng);
    assert!(first.docx.contains("_Failed_"), "{}", first.docx);
    eng.correct_status(
        &ids[0],
        StepStatus::Pass,
        ResultInput::default(),
        Some("Data fixed".into()),
    )
    .unwrap();
    let second = export_done(&mut eng);
    assert_eq!(second.folder, first.folder);
    assert_eq!(
        second.docx,
        first.docx.replace("_Failed_", "_Passed_").replace(".docx", "_v2.docx")
    );
    assert!(
        PathBuf::from(&first.folder).join(&first.docx).exists(),
        "version 1 is kept"
    );
}

/// F13 P2-8 ★: the viewer gets raw bytes, at most `max_px` long: a small
/// PNG as is, a large one as a scaled JPEG.
#[test]
fn preview_is_capped_raw_bytes_f13_p2_8() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, w: u32, h: u32| {
        let p = dir.path().join(name);
        image::RgbImage::new(w, h).save(&p).unwrap();
        p
    };
    let small = write("s.png", 800, 600);
    assert_eq!(preview_of(small.clone(), 2560).unwrap(), std::fs::read(&small).unwrap());
    let big = write("b.png", 5120, 2880);
    let out = preview_of(big, 2560).unwrap();
    assert_eq!(&out[..2], &[0xFF, 0xD8], "JPEG");
    let img = image::load_from_memory(&out).unwrap();
    assert_eq!((img.width(), img.height()), (2560, 1440));
}

/// ★ QA P7 Q2-3: a file that is there but not a PNG (a JPEG dropped into the
/// run's images folder) is `not_png` for the viewer, never "missing"; a
/// file that is gone stays a plain file error. (Guard: `AppError::NotPng`
/// in `preview_of` and its `code` in `Serialize`.)
#[test]
fn preview_of_a_non_png_says_not_png_not_missing() {
    let dir = tempfile::tempdir().unwrap();
    let jpeg = dir.path().join("j.jpg");
    image::RgbImage::new(40, 30).save(&jpeg).unwrap();
    let err = preview_of(jpeg, 2560).unwrap_err();
    assert!(matches!(err, AppError::NotPng), "{err:?}");
    let sent = serde_json::to_value(&err).unwrap();
    assert_eq!(sent, serde_json::json!({"code": "not_png", "message": NOT_PNG}));
    let gone = preview_of(dir.path().join("gone.png"), 2560).unwrap_err();
    assert!(!matches!(gone, AppError::NotPng));
    assert!(serde_json::to_value(&gone).unwrap().is_string());
}

/// F05-14 / F20 ★: a `run:` block is read from a level file and is not a
/// Settings key (no "unknown key" notice); over-long values are ignored.
#[test]
fn run_block_is_read_and_not_an_unknown_setting_f05_14() {
    use crate::config::{merge, read_level, run_defaults, Level};
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("testmate.yml");
    let long = "x".repeat(5000);
    std::fs::write(
        &p,
        format!("stamp: true\nrun:\n  baseUrl: https://staging.example\n  browser: Chrome 131\n  environment: staging\n  build: {long}\n"),
    )
    .unwrap();
    let f = read_level(Level::Project, &p).unwrap();
    let r = run_defaults(&f).unwrap();
    assert_eq!(r.base_url.as_deref(), Some("https://staging.example"));
    assert_eq!(r.browser.as_deref(), Some("Chrome 131"));
    assert_eq!(r.environment.as_deref(), Some("staging"));
    let m = merge(&Settings::default(), &[&f]);
    assert!(m.unknown.values().flatten().all(|k| k != "run"), "{:?}", m.unknown);
    assert!(m.settings.stamp);
}
