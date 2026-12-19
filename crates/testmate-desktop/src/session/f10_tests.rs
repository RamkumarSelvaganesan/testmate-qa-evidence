//! ★ tests for the F10 Fail panel fixes and the Fail severity (F10-16).
//! Each ★ test fails on the code before the fix.

use super::*;
use crate::selftest::{read_docx, read_pdf, SAMPLE_CSV};

fn engine(dir: &Path) -> Engine {
    Engine::new(
        dir.join("runs"),
        dir.join("results"),
        Box::new(crate::clock::SystemClock::new()),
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

fn actual(s: &str) -> ResultInput {
    ResultInput {
        actual: Some(s.into()),
        ..Default::default()
    }
}

/// F10-16 ★: `run_set_status {severity}` words, the step view, an unknown
/// word refused, a severity on Pass dropped, and a severity-only change
/// recorded (the same one again is `markUnchanged`).
#[test]
fn severity_is_saved_on_a_fail_and_shown_f10_16() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    assert_eq!(parse_severity(Some("major")).unwrap(), Some(Severity::Major));
    assert_eq!(parse_severity(Some("")).unwrap(), None);
    assert_eq!(parse_severity(None).unwrap(), None);
    assert!(parse_severity(Some("blocker"))
        .unwrap_err()
        .to_string()
        .contains("unknown severity"));
    let o = MarkOptions::default();
    let v = eng
        .mark_with(&ids[0], StepStatus::Fail, actual("500"), Some(Severity::Major), &o)
        .unwrap();
    assert_eq!(v.steps[0].severity, Some("major"));
    let json = serde_json::to_value(&v.steps[0]).unwrap();
    assert_eq!(json["severity"], "major");
    let v = eng
        .mark_with(
            &ids[1],
            StepStatus::Pass,
            ResultInput::default(),
            Some(Severity::Critical),
            &o,
        )
        .unwrap();
    assert_eq!(v.steps[1].severity, None);
    assert_eq!(
        serde_json::to_value(&v.steps[1]).unwrap()["severity"],
        serde_json::Value::Null
    );
    let v = eng
        .mark_with(&ids[0], StepStatus::Fail, actual("500"), Some(Severity::Major), &o)
        .unwrap();
    assert!(v.mark_unchanged);
    let v = eng
        .mark_with(&ids[0], StepStatus::Fail, actual("500"), Some(Severity::Critical), &o)
        .unwrap();
    assert!(!v.mark_unchanged);
    assert_eq!(v.steps[0].severity, Some("critical"));
    // Old callers (no severity) still work and save none.
    let v = eng.set_status(&ids[2], StepStatus::Fail, actual("x")).unwrap();
    assert_eq!(v.steps[2].severity, None);
}

/// F10-16 ★: the Word and PDF reports print "Severity: Major" in the step
/// block and the "Fail severity" count in the summary.
#[test]
fn report_prints_severity_f10_16() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.steps[0].id.clone();
    eng.mark_with(
        &id,
        StepStatus::Fail,
        actual("Cart stays 0"),
        Some(Severity::Major),
        &MarkOptions::default(),
    )
    .unwrap();
    eng.stop(None).unwrap();
    let ex = match eng.export(true).unwrap() {
        ExportResult::Done(v) => *v,
        ExportResult::NeedsConfirm { .. } => panic!("confirm"),
    };
    let folder = Path::new(&ex.folder);
    let (xml, _) = read_docx(&folder.join(&ex.docx)).unwrap();
    assert!(xml.contains("Severity") && xml.contains("Major"), "docx step block");
    assert!(xml.contains("Fail severity: 1 major"), "docx summary");
    let (_, text, _) = read_pdf(&folder.join(&ex.pdf)).unwrap();
    assert!(text.contains("Severity") && text.contains("Major"), "{text}");
    assert!(text.contains("Fail severity: 1 major"), "{text}");
}

/// F10-16: a log written before severity existed replays with none.
#[test]
fn old_logs_without_severity_still_open_f10_16() {
    let line = r#"{"seq":3,"at":{"utcMs":0,"utcOffsetMin":0,"monotonicMs":0},"type":"statusSet","payload":{"step_id":"00000000-0000-0000-0000-000000000001","status":"Fail","actual":"x"}}"#;
    let ev: testmate_core::eventlog::Event = serde_json::from_str(line).unwrap();
    match ev.kind {
        testmate_core::eventlog::EventKind::StatusSet { severity, .. } => assert_eq!(severity, None),
        _ => panic!("statusSet"),
    }
}

/// F10-8 ★: an attached call carries its extension call ID, so the API
/// calls tab can mark it "Attached".
#[test]
fn attached_calls_carry_their_call_id_f10_8() {
    let dir = tempfile::tempdir().unwrap();
    let mut eng = engine(dir.path());
    let v = started(&mut eng);
    let id = v.steps[0].id.clone();
    crate::jira::flow::tests::attach_api_and_console(&mut eng, &id);
    let v = eng.open_view().unwrap();
    assert_eq!(v.steps[0].api_calls[0].call_id.as_deref(), Some("c1"));
    let json = serde_json::to_value(&v.steps[0].api_calls[0]).unwrap();
    assert_eq!(json["callId"], "c1");
}
