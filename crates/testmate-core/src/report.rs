//! Report model (PRD Report layout). One model feeds both writers (DOCX and
//! PDF), so they always have the same content and order (Appendix E).
//! Everything here is text; writers escape it for their format.

use uuid::Uuid;

use crate::model::{BlockedCategory, OverallResult, Stamp, Step, StepStatus};
use crate::naming::{self, Pattern, PatternError, Values};
use crate::run::Run;
use crate::timefmt;

/// What an empty cover field prints (EC-3.05).
pub const NOT_RECORDED: &str = "Not recorded";

/// The whole report.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub run_id: Uuid,
    pub case_id: String,
    pub title: String,
    pub overall: OverallResult,
    pub tester: String,
    pub started: String,
    pub finished: String,
    pub duration: String,
    pub jira_key: Option<String>,
    pub retest_of: Option<Uuid>,
    pub quick: bool,
    /// Label and value; empty values read "Not recorded".
    pub environment: Vec<(String, String)>,
    /// Count per step status, in Glossary order; zero counts included.
    pub counts: Vec<(StepStatus, usize)>,
    pub steps: Vec<ReportStep>,
    /// Images removed after capture (audit, EC-7.01).
    pub removed_images: Vec<RemovedImage>,
    /// "Run reopened at 14:32 +05:30." once per reopen, for the run summary.
    pub reopened: Vec<String>,
    pub generated: String,
    pub version: u32,
}

/// One step section.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportStep {
    pub number: usize,
    pub text: String,
    pub expected: String,
    pub test_data: Option<String>,
    pub status: StepStatus,
    /// Actual result or reason, ready to print.
    pub actual: String,
    pub step_data: Vec<(String, String)>,
    pub added: bool,
    pub images: Vec<ReportImage>,
    /// Every attempt, listed only when there was more than one (AC-M06.3).
    pub attempts: Vec<ReportAttempt>,
    /// Audit lines for corrections made in Review, printed under the step.
    pub review_notes: Vec<String>,
}

/// Audit lines for a step: "Name edited in review." and one
/// "Changed in review: Fail → Pass, 14:32 +05:30." per status correction.
pub fn review_notes(step: &Step) -> Vec<String> {
    let mut out = Vec::new();
    if step.name_edited {
        out.push("Name edited in review.".to_string());
    }
    for c in &step.changes {
        out.push(format!(
            "Changed in review: {} → {}, {}.",
            c.from.as_str(),
            c.to.as_str(),
            timefmt::hm_with_offset(&c.at)
        ));
    }
    out
}

/// One image with its caption.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportImage {
    pub evidence_id: Uuid,
    /// Path relative to the run folder, `images/step-<id>_k.png`.
    pub file: String,
    /// `Fig 3.2 · 14:41:08 +05:30`.
    pub caption: String,
    pub sha256: String,
}

/// One attempt line.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportAttempt {
    pub number: u32,
    pub status: StepStatus,
    pub detail: String,
    pub started: String,
    pub finished: String,
}

/// An image the tester removed; kept in the audit list with its checksum.
#[derive(Debug, Clone, PartialEq)]
pub struct RemovedImage {
    pub file: String,
    pub sha256: String,
}

fn or_not_recorded(v: &Option<String>) -> String {
    match v.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => NOT_RECORDED.to_string(),
    }
}

/// What a step's actual-result line says.
fn actual_text(status: StepStatus, actual: Option<&str>, cat: Option<BlockedCategory>, reason: Option<&str>) -> String {
    let actual = actual.map(str::trim).filter(|s| !s.is_empty());
    let reason = reason.map(str::trim).filter(|s| !s.is_empty());
    match status {
        StepStatus::Pass => actual.unwrap_or("As expected.").to_string(),
        StepStatus::Fail => actual.unwrap_or(NOT_RECORDED).to_string(),
        StepStatus::Blocked => {
            let what = actual.or(reason).unwrap_or(NOT_RECORDED);
            match cat {
                Some(BlockedCategory::BlockedByFailure) | None => what.to_string(),
                Some(c) => format!("{}: {what}", c.as_str()),
            }
        }
        StepStatus::Skipped => reason.or(actual).unwrap_or(NOT_RECORDED).to_string(),
        StepStatus::NotRun => "Not run.".to_string(),
    }
}

/// The actual-result line of a step's last attempt.
pub fn step_actual(step: &Step) -> String {
    match step.current_attempt() {
        Some(a) => actual_text(a.status, a.actual.as_deref(), a.blocked_category, a.reason.as_deref()),
        None => actual_text(StepStatus::NotRun, None, None, None),
    }
}

impl Report {
    /// Build the report for a run. `generated` is the export time;
    /// `version` the report version being written.
    pub fn from_run(run: &Run, generated: Stamp, version: u32) -> Report {
        let h = &run.header;
        let env = &h.environment;
        let environment = vec![
            ("OS".to_string(), or_not_recorded(&env.os)),
            ("App base URL".to_string(), or_not_recorded(&env.base_url)),
            ("Build".to_string(), or_not_recorded(&env.build)),
            ("Browser".to_string(), or_not_recorded(&env.browser)),
            ("Test account".to_string(), or_not_recorded(&env.test_account)),
        ];
        let steps = run
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let images = run
                    .images_of(s.step_id)
                    .enumerate()
                    .map(|(k, e)| ReportImage {
                        evidence_id: e.id,
                        file: e.file.clone(),
                        caption: format!(
                            "Fig {}.{} · {}",
                            i + 1,
                            k + 1,
                            timefmt::time_with_offset(&e.captured_at)
                        ),
                        sha256: e.sha256.clone(),
                    })
                    .collect();
                let attempts = if s.attempts.len() > 1 {
                    s.attempts
                        .iter()
                        .map(|a| ReportAttempt {
                            number: a.number,
                            status: a.status,
                            detail: actual_text(a.status, a.actual.as_deref(), a.blocked_category, a.reason.as_deref()),
                            started: timefmt::full(&a.started_at),
                            finished: a.finished_at.as_ref().map_or(String::from("—"), timefmt::full),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                ReportStep {
                    number: i + 1,
                    text: if s.text.trim().is_empty() {
                        format!("Step {}", i + 1)
                    } else {
                        s.text.clone()
                    },
                    expected: or_not_recorded(&s.expected),
                    test_data: s.test_data.clone().filter(|t| !t.trim().is_empty()),
                    status: s.status(),
                    actual: step_actual(s),
                    step_data: s.step_data.clone(),
                    added: s.added,
                    images,
                    attempts,
                    review_notes: review_notes(s),
                }
            })
            .collect();
        let removed_images = run
            .evidence
            .iter()
            .filter(|e| e.removed)
            .map(|e| RemovedImage {
                file: e.file.clone(),
                sha256: e.sha256.clone(),
            })
            .collect();
        Report {
            run_id: h.id,
            case_id: h.case.case_id.clone(),
            title: h.case.title.clone(),
            overall: run.overall(),
            tester: if h.tester.trim().is_empty() {
                NOT_RECORDED.into()
            } else {
                h.tester.clone()
            },
            started: timefmt::full(&run.started_at),
            finished: run.ended_at.as_ref().map_or(NOT_RECORDED.into(), timefmt::full),
            duration: run.ended_at.as_ref().map_or(NOT_RECORDED.into(), |e| {
                timefmt::duration(e.utc_ms - run.started_at.utc_ms)
            }),
            jira_key: h.case.jira_key.clone().filter(|k| !k.trim().is_empty()),
            retest_of: h.retest_of,
            quick: h.quick,
            environment,
            counts: StepStatus::ALL.iter().map(|s| (*s, run.count(*s))).collect(),
            steps,
            removed_images,
            reopened: run
                .reopened_at
                .iter()
                .map(|t| format!("Run reopened at {}.", timefmt::hm_with_offset(t)))
                .collect(),
            generated: timefmt::full(&generated),
            version,
        }
    }

    /// Total kept images.
    pub fn image_count(&self) -> usize {
        self.steps.iter().map(|s| s.images.len()).sum()
    }

    /// `2 pass · 1 fail · 1 not run`, zero counts left out.
    pub fn counts_line(&self) -> String {
        let parts: Vec<String> = self
            .counts
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| format!("{n} {}", s.as_str().to_lowercase()))
            .collect();
        if parts.is_empty() {
            "No steps".into()
        } else {
            parts.join(" · ")
        }
    }
}

/// Token values for the run's folder and file names (M13). `{date}` and
/// `{time}` are the run's start; `{result}` is passed in because it is fixed
/// at the first export (AC-M13.R5).
pub fn naming_values(run: &Run, result: OverallResult) -> Values {
    let h = &run.header;
    Values {
        case: Some(h.case.case_id.clone()),
        title: Some(h.case.title.clone()),
        result: Some(result.as_str().to_string()),
        date: Some(timefmt::date(&run.started_at)),
        time: Some(timefmt::hhmm(&run.started_at)),
        tester: Some(h.tester.clone()),
        env: h.environment.base_url.clone(),
    }
}

/// The default run folder (relative to the results folder, `/`-separated)
/// and file stem for a first export.
pub fn default_names(run: &Run, result: OverallResult) -> Result<(String, String), PatternError> {
    let v = naming_values(run, result);
    let folder = Pattern::parse(naming::DEFAULT_FOLDER_PATTERN, true)?.render(&v);
    let stem = Pattern::parse(naming::DEFAULT_FILE_PATTERN, false)?.render(&v);
    Ok((folder, stem))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eventlog::{Event, EventKind};
    use crate::model::*;
    use crate::run::ResultInput;

    fn at(n: i64) -> Stamp {
        // 2026-12-18 14:41:00 +05:30 plus n seconds.
        Stamp {
            utc_ms: 1_797_585_060_000 + n * 1000,
            utc_offset_min: 330,
            monotonic_ms: n as u64 * 1000,
        }
    }

    struct D {
        run: Run,
        seq: u64,
    }

    impl D {
        fn new(steps: &[&str]) -> D {
            let header = RunHeader {
                id: Uuid::new_v4(),
                schema_version: SCHEMA_VERSION,
                app_version: "0.1.0".into(),
                retest_of: None,
                quick: false,
                case: TestCase {
                    case_id: "TC-014".into(),
                    title: "Place an order as a guest".into(),
                    jira_key: Some("QA-1423".into()),
                    steps: steps
                        .iter()
                        .map(|t| StepSpec {
                            text: (*t).into(),
                            expected: Some(format!("{t} works")),
                            test_data: None,
                        })
                        .collect(),
                    ..Default::default()
                },
                tester: "Jordan".into(),
                environment: Environment {
                    base_url: Some("https://demo-store.example".into()),
                    ..Default::default()
                },
                source_file: None,
            };
            let first = Event {
                seq: 0,
                at: at(0),
                kind: Run::start(header),
            };
            D {
                run: Run::replay(&[first]).unwrap(),
                seq: 1,
            }
        }
        fn exec(&mut self, kind: EventKind) {
            let ev = Event {
                seq: self.seq,
                at: at(self.seq as i64 * 10),
                kind,
            };
            self.seq += 1;
            self.run.apply(&ev);
        }
        fn image(&mut self, i: usize) -> Uuid {
            let step_id = self.run.steps[i].step_id;
            let (attempt, k) = self.run.next_image(step_id).unwrap();
            let id = Uuid::new_v4();
            let e = self
                .run
                .add_evidence(Evidence {
                    id,
                    step_id,
                    attempt,
                    file: crate::naming::image_name(&step_id, k),
                    kind: EvidenceKind::Screenshot,
                    captured_at: at(self.seq as i64 * 10),
                    mode: Some(CaptureMode::FullScreen),
                    display_id: None,
                    rect: None,
                    scale: None,
                    sha256: "ab".repeat(32),
                    imported: false,
                    import_source: None,
                    removed: false,
                    excluded_from_upload: false,
                })
                .unwrap();
            self.exec(e);
            id
        }
    }

    #[test]
    fn report_follows_the_run_ac_m08_1() {
        let mut d = D::new(&["Search", "Add to cart", "Pay"]);
        d.image(0);
        let e = d
            .run
            .set_status(d.run.steps[0].step_id, StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec(e);
        let removed = d.image(1);
        d.image(1);
        d.image(1);
        let e = d.run.remove_evidence(removed).unwrap();
        d.exec(e);
        let e = d
            .run
            .set_status(
                d.run.steps[1].step_id,
                StepStatus::Fail,
                ResultInput {
                    actual: Some("Cart count stays 0".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        d.exec(e);
        let e = d.run.retry_step(d.run.steps[1].step_id).unwrap();
        d.exec(e);
        let e = d
            .run
            .set_status(
                d.run.steps[1].step_id,
                StepStatus::Blocked,
                ResultInput {
                    actual: Some("Server down".into()),
                    blocked_category: Some(BlockedCategory::EnvironmentDown),
                    ..Default::default()
                },
            )
            .unwrap();
        d.exec(e);
        let e = d.run.stop(None).unwrap();
        d.exec(e);

        let r = Report::from_run(&d.run, at(999), 1);
        assert_eq!(r.overall, OverallResult::Blocked);
        assert_eq!(r.case_id, "TC-014");
        assert_eq!(r.jira_key.as_deref(), Some("QA-1423"));
        assert_eq!(r.started, "2026-12-18 14:41:00 +05:30");
        assert_ne!(r.finished, NOT_RECORDED);
        assert_eq!(r.steps[0].actual, "As expected.");
        assert_eq!(r.steps[0].images[0].caption, "Fig 1.1 · 14:41:10 +05:30");
        // The removed image is left out and the rest renumbered (Fig 2.1, 2.2).
        assert_eq!(r.steps[1].images.len(), 2);
        assert!(r.steps[1].images[1].caption.starts_with("Fig 2.2 · "));
        assert_eq!(r.removed_images.len(), 1);
        assert_eq!(r.steps[1].actual, "Environment down: Server down");
        assert_eq!(r.steps[1].attempts.len(), 2, "AC-M06.3 lists every attempt");
        assert_eq!(r.steps[1].attempts[0].detail, "Cart count stays 0");
        assert!(r.steps[0].attempts.is_empty(), "one attempt is not listed");
        assert_eq!(r.steps[2].status, StepStatus::NotRun);
        assert_eq!(r.image_count(), 3);
        assert_eq!(r.counts_line(), "1 pass · 1 blocked · 1 not run");
        let env: Vec<&str> = r.environment.iter().map(|(_, v)| v.as_str()).collect();
        assert!(env.contains(&"https://demo-store.example"));
        assert!(env.contains(&NOT_RECORDED), "EC-3.05 empty fields print Not recorded");
    }

    #[test]
    fn names_follow_the_default_patterns_ac_m13_r1() {
        let d = D::new(&["a"]);
        let (folder, stem) = default_names(&d.run, OverallResult::Failed).unwrap();
        assert_eq!(folder, "2026-12-18/TC-014");
        assert_eq!(stem, "TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441");
    }

    #[test]
    fn figure_numbers_skip_removed_images() {
        let mut d = D::new(&["a", "b"]);
        let first = d.image(1);
        let second = d.image(1);
        assert_eq!(d.run.figure_of(second), Some((2, 2)));
        let e = d.run.remove_evidence(first).unwrap();
        d.exec(e);
        assert_eq!(d.run.figure_of(second), Some((2, 1)));
        assert_eq!(d.run.figure_of(first), None);
        // A new image never reuses a file name (k counts removed ones).
        let step = d.run.steps[1].step_id;
        assert_eq!(d.run.next_image(step).unwrap(), (1, 3));
    }

    #[test]
    fn navigate_checks_bounds_and_end() {
        let mut d = D::new(&["a", "b"]);
        assert_eq!(d.run.navigate(1).unwrap(), EventKind::Navigated { index: 1 });
        assert_eq!(d.run.navigate(2), Err(crate::run::RunError::NoSuchIndex(2)));
        let e = d.run.stop(None).unwrap();
        d.exec(e);
        assert_eq!(d.run.navigate(0), Err(crate::run::RunError::Ended));
        assert!(d.run.next_image(d.run.steps[0].step_id).is_err());
    }

    #[test]
    fn export_done_fixes_folder_and_stem_once_ac_m13_r5() {
        let mut d = D::new(&["a"]);
        d.exec(EventKind::ExportDone {
            result: OverallResult::Incomplete,
            version: 1,
            folder: Some("/r/2026-12-18/TC-014".into()),
            stem: Some("first".into()),
        });
        d.exec(EventKind::ExportDone {
            result: OverallResult::Passed,
            version: 2,
            folder: Some("/elsewhere".into()),
            stem: Some("second".into()),
        });
        assert_eq!(d.run.first_export_result, Some(OverallResult::Incomplete));
        assert_eq!(d.run.report_version, 2);
        let info = d.run.last_export.clone().unwrap();
        assert_eq!(info.stem, "first");
        assert_eq!(info.folder, "/r/2026-12-18/TC-014");
    }

    #[test]
    fn removing_an_image_works_after_the_run_ended_ec_7_01() {
        let mut d = D::new(&["a"]);
        let id = d.image(0);
        let e = d.run.finish().unwrap();
        d.exec(e);
        assert!(d.run.remove_evidence(id).is_ok());
    }
}
