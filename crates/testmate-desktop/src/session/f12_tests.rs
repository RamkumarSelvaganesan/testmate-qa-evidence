//! ★ tests for the F12 auto-save and Resume fixes. Each ★ test fails on
//! the code before the fix.

use std::io::Write;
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

fn started(eng: &mut Engine) -> RunView {
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).unwrap();
    eng.start(StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Jordan".into(),
        ..Default::default()
    })
    .unwrap()
}

fn log_of(dir: &Path, run_id: &str) -> PathBuf {
    dir.join("runs").join(run_id).join(LOG_FILE)
}

fn done(r: ExportResult) -> ExportView {
    match r {
        ExportResult::Done(v) => *v,
        ExportResult::NeedsConfirm { needs_confirm } => panic!("asked to confirm {}", needs_confirm.not_run),
    }
}

/// An active run with a capture, a Pass, a Tamil actual result and an
/// Arabic + emoji draft as its last lines. Closed; returns its ID.
fn non_latin_run(dir: &Path) -> String {
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let mut eng = engine(dir);
    let v = started(&mut eng);
    eng.capture(&mut cap).unwrap();
    eng.set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.set_status(
        &v.steps[1].id,
        StepStatus::Fail,
        ResultInput {
            actual: Some("பணம் செலுத்தும் பக்கம் திறக்கவில்லை".into()),
            ..Default::default()
        },
    )
    .unwrap();
    eng.save_draft(&v.steps[2].id, StepStatus::Fail, "الدفع فشل 😞👍🏽", None)
        .unwrap();
    eng.close();
    v.run_id.to_string()
}

/// ★ F12 P2-1 (every cut offset of the last line, Arabic + emoji): the run
/// is always listed and Resume restores it; a notice exactly when a torn
/// line was left. The old `list_runs` read strict UTF-8 and hid the run at
/// every cut inside a multi-byte character.
#[test]
fn a_cut_inside_a_multibyte_character_never_hides_the_run_f12_p2_1() {
    let dir = tempfile::tempdir().unwrap();
    let id = non_latin_run(dir.path());
    let log = log_of(dir.path(), &id);
    let full = std::fs::read(&log).unwrap();
    let last_start = full[..full.len() - 1].iter().rposition(|b| *b == b'\n').unwrap() + 1;
    let mut not_utf8 = 0;
    for cut in last_start..full.len() {
        std::fs::write(&log, &full[..cut]).unwrap();
        not_utf8 += usize::from(std::str::from_utf8(&full[..cut]).is_err());
        let mut eng = engine(dir.path());
        let rows = eng.list_runs();
        assert_eq!(rows.len(), 1, "cut {cut}: the run is hidden");
        assert_eq!(rows[0].state, "active", "cut {cut}");
        let v = eng.open(&id).unwrap_or_else(|e| panic!("cut {cut}: {e}"));
        // The whole line without its newline still reads.
        let torn = cut > last_start && cut < full.len() - 1;
        assert_eq!(
            v.notice.as_deref().is_some_and(|n| n.contains("could not be read")),
            torn,
            "cut {cut}: {:?}",
            v.notice
        );
        assert_eq!(v.steps[1].status, "fail", "cut {cut}");
    }
    assert!(not_utf8 > 10, "the cuts must split characters ({not_utf8})");
}

/// ★ F12-1: a damaged first line, an empty log or an unreadable log keeps
/// the run on Home as `damaged` with its screenshots counted; Resume says
/// so in tester words; Show folder and Delete still work.
#[test]
fn a_damaged_or_unreadable_log_still_shows_the_run_f12_1() {
    let dir = tempfile::tempdir().unwrap();
    let id = non_latin_run(dir.path());
    let log = log_of(dir.path(), &id);
    let text = std::fs::read(&log).unwrap();
    let mut broken = b"{\"seq\":0,\"at\"#".to_vec();
    broken.extend_from_slice(&text[40..]);
    std::fs::write(&log, &broken).unwrap();
    let mut eng = engine(dir.path());
    let rows = eng.list_runs();
    assert_eq!(rows.len(), 1, "the run must not vanish");
    assert_eq!(rows[0].state, "damaged");
    assert_eq!(rows[0].screenshots, 1);
    assert!(!rows[0].started_at.is_empty());
    let err = eng.open(&id).unwrap_err().to_string();
    assert_eq!(err, DAMAGED_RUN);
    assert!(!err.contains("runStarted"));
    assert!(eng.run_folder(&id).unwrap().join("images").is_dir());

    std::fs::write(&log, b"").unwrap();
    assert_eq!(engine(dir.path()).list_runs()[0].state, "damaged", "empty log");
    std::fs::remove_file(&log).unwrap();
    assert_eq!(engine(dir.path()).list_runs()[0].state, "damaged", "no log");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(&log, &text).unwrap();
        std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Root can read anything; the check only means something otherwise.
        if std::fs::read(&log).is_err() {
            let mut e = engine(dir.path());
            assert_eq!(e.list_runs()[0].state, "damaged", "unreadable log");
            assert_eq!(e.open(&id).unwrap_err().to_string(), DAMAGED_RUN);
        }
        std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::write(&log, b"").unwrap();
    }
    let mut eng = engine(dir.path());
    assert!(eng.delete_run(&id).unwrap().is_empty(), "a damaged run can be deleted");
}

/// ★ F12 P2-2: the repair keeps an event glued to a torn fragment, so the
/// change is still there after the next restart.
#[test]
fn a_recovered_glued_event_survives_the_next_restart_f12_p2_2() {
    let dir = tempfile::tempdir().unwrap();
    let id = {
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        eng.set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
            .unwrap();
        eng.close();
        v.run_id.to_string()
    };
    let log = log_of(dir.path(), &id);
    let text = std::fs::read_to_string(&log).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    let last = lines.pop().unwrap();
    let glued = format!("{{\"seq\":77,\"at\":{{\"utcMs\"{last}");
    lines.push(&glued);
    std::fs::write(&log, format!("{}\n", lines.join("\n"))).unwrap();

    let mut eng = engine(dir.path());
    assert_eq!(eng.open(&id).unwrap().steps[0].status, "pass", "first open");
    eng.close();
    let mut eng = engine(dir.path());
    let v = eng.open(&id).unwrap();
    assert_eq!(v.steps[0].status, "pass", "lost on the next restart");
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(
        read_log(&text).dropped_lines.is_empty(),
        "the repair left a damaged line"
    );
}

/// ★ F12-3 / P2-3: the restore notice is in tester words and stays on
/// every view of the run (a Pass, a capture, a Review edit) until it is
/// dismissed; it is per run.
#[test]
fn the_restore_notice_stays_until_dismissed_f12_p2_3() {
    let dir = tempfile::tempdir().unwrap();
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let id = {
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        eng.close();
        v.run_id.to_string()
    };
    std::fs::OpenOptions::new()
        .append(true)
        .open(log_of(dir.path(), &id))
        .unwrap()
        .write_all(b"{\"seq\":9,\"at\":")
        .unwrap();
    let mut eng = engine(dir.path());
    let v = eng.open(&id).unwrap();
    let notice = v.notice.clone().unwrap();
    assert_eq!(
        notice,
        "Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back."
    );
    let after_pass = eng
        .set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    assert_eq!(after_pass.notice.as_deref(), Some(notice.as_str()), "wiped by a Pass");
    let c = eng.capture(&mut cap).unwrap();
    assert_eq!(c.run.notice.as_deref(), Some(notice.as_str()), "wiped by a capture");
    eng.stop(None).unwrap();
    let edited = eng.edit_step(&v.steps[1].id, "Open the cart page").unwrap();
    assert_eq!(
        edited.notice.as_deref(),
        Some(notice.as_str()),
        "wiped by a Review edit"
    );
    // Another run has no notice.
    let other = started(&mut eng);
    assert!(other.notice.is_none(), "per run");
    eng.close();
    let back = eng.open(&id).unwrap();
    assert_eq!(back.notice.as_deref(), Some(notice.as_str()));
    eng.dismiss_notice(&id);
    assert!(eng.current().unwrap().notice.is_none(), "dismissed");
}

/// ★ F12-6: a draft kept after a crash is named in the notice.
#[test]
fn a_kept_draft_is_named_in_the_notice_f12_6() {
    let dir = tempfile::tempdir().unwrap();
    let id = {
        let mut eng = engine(dir.path());
        let v = started(&mut eng);
        eng.save_draft(&v.steps[1].id, StepStatus::Fail, "Total shows 0", None)
            .unwrap();
        eng.close();
        v.run_id.to_string()
    };
    let mut eng = engine(dir.path());
    let v = eng.open(&id).unwrap();
    assert_eq!(v.notice.as_deref(), Some("Your unsaved note on step 2 is kept."));
}

/// ★ F12-4: a save refused by the OS says what happened in tester words,
/// with no path and no "os error".
#[cfg(unix)]
#[test]
fn a_refused_save_has_plain_words_f12_4() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let log = log_of(dir.path(), &v.run_id.to_string());
    std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o444)).unwrap();
    if std::fs::OpenOptions::new().append(true).open(&log).is_ok() {
        return; // running as root: nothing is refused
    }
    let err = eng
        .set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap_err()
        .to_string();
    std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        err,
        "Couldn't save that change: no permission to write to Testmate's data folder. Nothing before it was lost. Try again."
    );
    assert!(!err.contains("os error") && !err.contains(LOG_FILE), "{err}");
}

/// ★ F12-5: disk full on a status save is not the capture text.
#[test]
fn disk_full_on_a_status_save_is_neutral_f12_5() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    crate::storage::short_write_next_append(5);
    let err = eng
        .set_status(&v.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap_err()
        .to_string();
    assert_eq!(err, SAVE_DISK_FULL);
    assert!(!err.contains("capturing"));
}

/// ★ F12-7: active rows come first and show the step and the last save.
#[test]
fn active_rows_come_first_with_progress_f12_7() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let a = started(&mut eng);
    eng.set_status(&a.steps[0].id, StepStatus::Pass, ResultInput::default())
        .unwrap();
    eng.navigate(1).unwrap();
    eng.close();
    let b = started(&mut eng);
    eng.stop(None).unwrap();
    eng.close();
    let rows = eng.list_runs();
    assert_eq!(rows[0].run_id, a.run_id, "the active run first, though older");
    assert_eq!(rows[1].run_id, b.run_id);
    assert_eq!(rows[0].cursor, 1);
    assert!(!rows[0].last_saved_at.is_empty());
    let json = serde_json::to_value(&rows[0]).unwrap();
    assert!(json.get("cursor").is_some() && json.get("lastSavedAt").is_some());
}

/// ★ EC-4.21: a failed capture is written to the run log; the run still
/// opens with no notice.
#[test]
fn a_failed_capture_is_written_to_the_run_log_ec_4_21() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    eng.log_capture_failed("Screen Recording is off for Testmate.", false)
        .unwrap();
    eng.close();
    let id = v.run_id.to_string();
    let text = std::fs::read_to_string(log_of(dir.path(), &id)).unwrap();
    assert!(
        text.contains("\"captureFailed\"") && text.contains("Screen Recording is off"),
        "{text}"
    );
    assert!(eng.open(&id).unwrap().notice.is_none());
    // Not logged without an active run.
    eng.stop(None).unwrap();
    eng.log_capture_failed("x", false).unwrap();
    let after = std::fs::read_to_string(log_of(dir.path(), &id)).unwrap();
    assert_eq!(after.matches("captureFailed").count(), 1);
}

/// An ended run ready to export, closed engine state kept.
fn ended(eng: &mut Engine) -> RunView {
    let v = started(eng);
    for s in &v.steps {
        eng.set_status(&s.id, StepStatus::Pass, ResultInput::default()).unwrap();
    }
    eng.stop(None).unwrap()
}

/// ★ F12 P2-4: a crash during the first export left a half folder (the
/// marker naming the run, a half PDF, a temp file, no manifest). The retry
/// reuses that folder: no `_2`, and the export finishes.
#[test]
fn a_retry_after_a_crashed_export_reuses_the_half_folder_f12_p2_4() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = ended(&mut eng);
    let id = v.run_id.to_string();
    let root = eng.output_root();
    let run = eng.run().unwrap().clone();
    let (rel, stem) = eng.run_names(&run, run.overall()).unwrap();
    let half = root.join(&rel);
    std::fs::create_dir_all(half.join("images")).unwrap();
    std::fs::write(half.join(export::IN_PROGRESS), export::in_progress_body(&id)).unwrap();
    std::fs::write(half.join(format!("{stem}.pdf")), b"half").unwrap();
    std::fs::write(half.join("images").join(".step-1.png.abc.tmp"), b"x").unwrap();

    let ex = done(eng.export(true).unwrap());
    assert_eq!(PathBuf::from(&ex.folder), half, "a second folder was made");
    assert_eq!(ex.version, 1);
    assert!(!root.join(format!("{rel}_2")).exists());
    assert!(half.join(testmate_core::manifest::MANIFEST_FILE).is_file());
    assert!(!half.join(export::IN_PROGRESS).exists());
    assert!(
        std::fs::metadata(half.join(&ex.pdf)).unwrap().len() > 100,
        "the half PDF was kept"
    );
    assert!(!half.join("images").join(".step-1.png.abc.tmp").exists());

    // A half folder of another run is never taken.
    let mut eng2 = engine(dir.path());
    ended(&mut eng2);
    let other = root.join(format!("{rel}_2"));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join(export::IN_PROGRESS), export::in_progress_body(&id)).unwrap();
    let ex2 = done(eng2.export(true).unwrap());
    assert_eq!(PathBuf::from(&ex2.folder), root.join(format!("{rel}_3")));
}

/// ★ F12 P2-4: a crash after `exportDone` but before the manifest is
/// finished at the next start: the manifest is written, the marker goes,
/// and a report the crashed attempt left unlogged is removed.
#[test]
fn a_crash_before_the_manifest_is_finished_at_start_f12_p2_4() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    ended(&mut eng);
    let ex = done(eng.export(true).unwrap());
    let folder = PathBuf::from(&ex.folder);
    let manifest = folder.join(testmate_core::manifest::MANIFEST_FILE);
    std::fs::remove_file(&manifest).unwrap();
    std::fs::write(folder.join(export::IN_PROGRESS), b"export in progress\n").unwrap();
    let stray = folder.join(naming::versioned(ex.pdf.trim_end_matches(".pdf"), 2, "pdf"));
    std::fs::write(&stray, b"half").unwrap();
    eng.close();

    let mut eng = engine(dir.path());
    eng.recover_exports();
    assert!(manifest.is_file(), "the manifest was not written");
    assert!(!folder.join(export::IN_PROGRESS).exists());
    assert!(!stray.exists(), "an unlogged report was kept");
    assert_eq!(eng.list_runs()[0].state, "exported");
}
