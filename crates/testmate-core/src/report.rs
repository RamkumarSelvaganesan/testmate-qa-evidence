//! Report model (PRD Report layout). One model feeds both writers (DOCX and
//! PDF), so they always have the same content and order (Appendix E).
//! Everything here is text; writers escape it for their format.

use uuid::Uuid;

use crate::model::{BlockedCategory, ChangeSource, EvidenceKind, OverallResult, Severity, Stamp, Step, StepStatus};
use crate::naming::{self, Pattern, PatternError, Values};
use crate::run::Run;
use crate::timefmt::{self, TimeStyle};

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
    /// The readable "Retest of" line (F16-4), filled in by the app, which
    /// can read the earlier run: "the run of 18 Dec 2026, 14:05 (Failed) ·
    /// run ID …". `None` prints the bare run ID.
    pub retest_label: Option<String>,
    pub quick: bool,
    /// Label and value; empty values read "Not recorded".
    /// Recorded environment fields only.
    pub environment: Vec<(String, String)>,
    /// Labels of empty fields, printed on one line (G6).
    pub not_recorded: Vec<String>,
    /// Count per step status, in Glossary order; zero counts included.
    pub counts: Vec<(StepStatus, usize)>,
    /// Failed steps per severity, most severe first; zero counts included
    /// (F10-16).
    pub severity_counts: Vec<(Severity, usize)>,
    pub steps: Vec<ReportStep>,
    /// Images removed after capture (audit, EC-7.01).
    pub removed_images: Vec<RemovedImage>,
    /// "Run reopened at 2:32 PM IST." once per reopen, for the run summary.
    pub reopened: Vec<String>,
    /// "Step 2 "Add to cart" (Fail: Coupon refused, 2 screenshots) deleted
    /// at 2:40 PM IST." once per deleted step (F13-2, P2-9).
    pub deleted_steps: Vec<String>,
    /// "Overall result changed in Review: Failed → Passed." and the
    /// override line with its reason (F13 P2-6, EC-7.03), for the cover.
    pub overall_notes: Vec<String>,
    /// `Time zone: IST (UTC+05:30)`.
    pub zone_line: String,
    pub generated: String,
    pub version: u32,
    /// What AI apps did in this run (spec-mcp.md D5, FD-24), built once for
    /// both writers. `None` when no AI app acted.
    pub agents: Option<AgentReport>,
}

/// The report's AI app lines (D5, L-D3 copy `ag.rp.*`). Results are
/// "confirmed in Testmate", never "by the tester": Testmate can't know who
/// sat at the keyboard (FD-24).
#[derive(Debug, Clone, PartialEq)]
pub struct AgentReport {
    /// `ag.rp.cover`: "AI app actions: 3 results (1 confirmed in Testmate,
    /// 2 not confirmed), 2 screenshots." (1 result, 1 screenshot)
    pub cover: String,
    /// `ag.rp.names`: "AI apps: “Helper”. Names are as each app reported them."
    pub names: String,
    /// `ag.rp.app.h` table rows: done writes only, oldest first.
    pub appendix: Vec<AgentAction>,
}

/// "1 result", "2 results".
fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The heading of the appendix (`ag.rp.app.h`).
pub const AGENT_APPENDIX_HEADING: &str = "AI app actions";

/// One row of the "AI app actions" table: Time · App · Action · Step.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentAction {
    pub time: String,
    pub app: String,
    pub action: String,
    /// `Step 3`, or "—" for a run-level action.
    pub step: String,
}

/// A step's AI result line (`ag.rp.step.ok` / `.no`), in runs: the writers
/// set [`AgentLine::segments`] in order, bold where the flag says.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentLine {
    /// The app's name, quoted as the report shows it.
    pub client: String,
    pub confirmed: bool,
}

impl AgentLine {
    /// "Result set by AI app “X”; confirmed in Testmate." or "…; **NOT**
    /// confirmed in Testmate." The word NOT is bold, never colour only.
    pub fn segments(&self) -> Vec<(String, bool)> {
        let lead = format!("Result set by AI app {}; ", self.client);
        if self.confirmed {
            vec![(format!("{lead}confirmed in Testmate."), false)]
        } else {
            vec![
                (lead, false),
                ("NOT".to_string(), true),
                (" confirmed in Testmate.".to_string(), false),
            ]
        }
    }

    /// The line as plain text.
    pub fn text(&self) -> String {
        self.segments().into_iter().map(|(t, _)| t).collect()
    }
}

/// Report words for the agent actions the appendix lists (the UI's
/// `AG_ACTION` words). Anything else (control or start answers, refusals)
/// stays in Review.
fn agent_action_word(action: &str) -> Option<&'static str> {
    Some(match action {
        "step_set_status" => "Marked a step",
        "step_add" => "Added a step",
        "run_capture" => "Took a screenshot",
        "run_start" => "Started a run",
        "run_finish" => "Finished the run",
        "run_export" => "Exported reports",
        _ => return None,
    })
}

/// A name as the report prints it: the whole sanitised name, quoted, with
/// "(unverified)" and the look-alike hash when they apply (S-5, S-6).
fn report_name(raw: &str, others: &[&str]) -> String {
    let d = crate::sanitize::client_display(raw, others);
    let mut s = format!("“{}”", d.full);
    if d.unverified {
        s.push_str(" (unverified)");
    }
    if let Some(h) = &d.hash4 {
        s.push_str(" #");
        s.push_str(h);
    }
    s
}

impl AgentReport {
    /// Build the AI app lines once from the run (L-E3 E8), or `None` when
    /// no AI app set a result, took a kept screenshot or did a logged write.
    pub fn from_run(run: &Run, style: &TimeStyle) -> Option<AgentReport> {
        let results: Vec<&crate::model::AgentResult> = run
            .steps
            .iter()
            .filter_map(|s| s.agent_result.as_deref())
            .filter(|a| a.rejected_at.is_none())
            .collect();
        let shots = run
            .evidence
            .iter()
            .filter(|e| !e.removed && e.is_image() && e.by_agent.is_some())
            .count();
        let done: Vec<&crate::run::ActivityRec> = run
            .activity
            .iter()
            .filter(|a| a.code.is_none() && agent_action_word(&a.action).is_some())
            .collect();
        if results.is_empty() && shots == 0 && done.is_empty() {
            return None;
        }
        let names = agent_names(run);
        let others: Vec<&str> = names.iter().map(String::as_str).collect();
        let confirmed = results.iter().filter(|a| a.confirmed_by.is_some()).count();
        let appendix = done
            .iter()
            .map(|a| AgentAction {
                time: style.time_s(&a.at),
                app: report_name(&a.client, &others),
                action: agent_action_word(&a.action).unwrap_or_default().to_string(),
                step: a
                    .step_id
                    .and_then(|id| run.steps.iter().position(|s| s.step_id == id))
                    .map_or_else(|| "—".to_string(), |i| format!("Step {}", i + 1)),
            })
            .collect();
        Some(AgentReport {
            cover: format!(
                "AI app actions: {} ({confirmed} confirmed in Testmate, {} not confirmed), {}.",
                counted(results.len(), "result", "results"),
                results.len() - confirmed,
                counted(shots, "screenshot", "screenshots"),
            ),
            names: format!(
                "AI apps: {}. Names are as each app reported them.",
                names
                    .iter()
                    .map(|n| report_name(n, &others))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            appendix,
        })
    }
}

/// Every AI app that acted in the run, in order of first appearance.
fn agent_names(run: &Run) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let all = run
        .steps
        .iter()
        .filter_map(|s| s.agent_result.as_deref().map(|a| a.client.as_str()))
        .chain(run.evidence.iter().filter_map(|e| e.by_agent.as_deref()))
        .chain(
            run.activity
                .iter()
                .filter(|a| a.code.is_none())
                .map(|a| a.client.as_str()),
        );
    for n in all {
        if !out.iter().any(|o| o == n) {
            out.push(n.to_string());
        }
    }
    out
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
    /// The Fail severity, when the tester chose one (F10-16).
    pub severity: Option<Severity>,
    pub step_data: Vec<(String, String)>,
    pub added: bool,
    pub images: Vec<ReportImage>,
    /// Every attempt, listed only when there was more than one (AC-M06.3).
    pub attempts: Vec<ReportAttempt>,
    /// Audit lines for corrections made in Review, printed under the step.
    pub review_notes: Vec<String>,
    /// Attached API calls (spec I4).
    pub api_calls: Vec<ReportApiCall>,
    /// Attached console excerpt; the writers print the file's text.
    pub console: Option<ReportConsole>,
    /// An AI app set this result (`ag.rp.step.ok` / `.no`), unless the
    /// tester rejected it.
    pub agent: Option<AgentLine>,
}

/// One row of a step's "API calls" table.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportApiCall {
    pub method: String,
    pub url: String,
    /// `500`, or the network error when there was no response.
    pub status: String,
    /// Time relative to the nearest figure (`+2.4 s from Fig 3.1`), else the clock time.
    pub when: String,
    pub file: String,
    /// Left out at the privacy check (F17-4): the row reads [`LEFT_OUT`].
    pub withheld: bool,
}

/// A step's console excerpt.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportConsole {
    pub evidence_id: Uuid,
    pub file: String,
    pub entries: u32,
    /// Left out at the privacy check (F17-4): one [`LEFT_OUT`] line instead of the excerpt.
    pub withheld: bool,
}

/// `+2.4 s from Fig 3.1` for a call at `at_ms` near the step's figures.
fn when_text(at_ms: i64, figs: &[(String, &Stamp)], zone: &Stamp, style: &TimeStyle) -> String {
    match figs.iter().min_by_key(|(_, t)| (t.utc_ms - at_ms).abs()) {
        Some((fig, t)) => {
            let d = (at_ms - t.utc_ms) as f64 / 1000.0;
            let sign = if d < 0.0 { "−" } else { "+" };
            format!("{sign}{:.1} s from Fig {fig}", d.abs())
        }
        None => style.time_s(&Stamp {
            utc_ms: at_ms,
            utc_offset_min: zone.utc_offset_min,
            monotonic_ms: 0,
        }),
    }
}

/// Audit lines for a step: "Name edited in review.", one
/// "Changed in review: Fail → Pass, 14:32 +05:30." per status correction,
/// and one "Changed during run: Fail → Pass, 14:32 +05:30 (was: …)." per
/// result changed on the bar (F09 P2-1), oldest first.
pub fn review_notes(step: &Step, style: &TimeStyle) -> Vec<String> {
    let mut out = Vec::new();
    if step.name_edited {
        out.push(match step.original_text.as_deref() {
            Some(o) => format!("Name edited in review (was: {o})."),
            None => "Name edited in review.".to_string(),
        });
    }
    for c in &step.changes {
        // F13 P2-2: the earlier text and the reason stay in the history.
        let extra: Vec<String> = [
            c.was.as_deref().map(|w| format!("was: {w}")),
            c.reason.as_deref().map(|r| format!("reason: {r}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let extra = if extra.is_empty() {
            String::new()
        } else {
            format!(" ({})", extra.join("; "))
        };
        let time = style.time(&c.at);
        out.push(match c.source {
            ChangeSource::Review if c.from == c.to => {
                format!("{} actual result edited in review, {time}{extra}.", c.to.as_str())
            }
            ChangeSource::Review => format!(
                "Changed in review: {} → {}, {time}{extra}.",
                c.from.as_str(),
                c.to.as_str()
            ),
            ChangeSource::Run => format!(
                "Changed during run: {} → {}, {time}{extra}.",
                c.from.as_str(),
                c.to.as_str()
            ),
        });
    }
    out
}

/// The cover line of a deleted step (F13-2, P2-9): its number, name (or
/// none), result, what failed and the screenshots that left with it.
fn deleted_line(d: &crate::run::DeletedStep, style: &TimeStyle) -> String {
    let n = d.index + 1;
    let name = d.text.trim();
    let name = if name.is_empty() {
        String::new()
    } else {
        format!(" \"{name}\"")
    };
    let status = d.step.status();
    let mut detail = status.as_str().to_string();
    if matches!(status, StepStatus::Fail | StepStatus::Blocked | StepStatus::Skipped) {
        detail = format!("{detail}: {}", step_actual(&d.step));
    }
    match d.images {
        0 => {}
        1 => detail.push_str(", 1 screenshot"),
        k => detail.push_str(&format!(", {k} screenshots")),
    }
    format!("Step {n}{name} ({detail}) deleted at {}.", style.time(&d.at))
}

/// Cover lines about the overall result (F13 P2-6, EC-7.03).
fn overall_notes(run: &Run, style: &TimeStyle) -> Vec<String> {
    let mut out = Vec::new();
    let now = run.overall();
    if let Some(end) = run.overall_at_end.filter(|e| *e != now) {
        out.push(format!(
            "Overall result changed in Review: {} → {}.",
            end.as_str(),
            now.as_str()
        ));
    }
    if let Some(o) = run.override_in_force() {
        out.push(format!(
            "Overall result set to {} in review, {} (by the step results: {}). Reason: {}",
            o.result.as_str(),
            style.time(&o.at),
            run.rule_overall().as_str(),
            o.reason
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
    /// Left out at the privacy check: the report shows a placeholder.
    pub withheld: bool,
}

/// The placeholder text of an image left out before upload (spec J3).
pub const WITHHELD: &str = "Removed before upload";

/// The placeholder of an API call or console excerpt the tester left out
/// of the copy of the report that is uploaded (F17-4).
pub const LEFT_OUT: &str = "Left out by the tester";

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
    pub fn from_run(run: &Run, generated: Stamp, version: u32, style: &TimeStyle) -> Report {
        let h = &run.header;
        let env = &h.environment;
        let all = [
            ("OS", or_not_recorded(&env.os)),
            ("App base URL", or_not_recorded(&env.base_url)),
            ("Build", or_not_recorded(&env.build)),
            ("Browser", or_not_recorded(&env.browser)),
            ("Test account", or_not_recorded(&env.test_account)),
        ];
        let (recorded, empty): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, v)| v != NOT_RECORDED);
        let mut environment: Vec<(String, String)> = recorded.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        // Filled in by the app (F05-13), so listed only when known: runs
        // from before 0.9 have neither and print as they did.
        let auto = [("Screen", &env.screen), ("Locale", &env.locale)];
        let at = environment.iter().position(|(k, _)| k == "OS").map_or(0, |i| i + 1);
        for (n, (k, v)) in auto
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_deref()?.trim())))
            .filter(|(_, v)| !v.is_empty())
            .enumerate()
        {
            environment.insert(at + n, (k.to_string(), v.to_string()));
        }
        // F05-14: the environment's name, listed only when recorded.
        if let Some(v) = env.name.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            let at = environment
                .iter()
                .position(|(k, _)| k == "App base URL")
                .unwrap_or(environment.len());
            environment.insert(at, ("Environment".to_string(), v.to_string()));
        }
        let not_recorded = empty.into_iter().map(|(k, _)| k.to_string()).collect();
        let names = agent_names(run);
        let others: Vec<&str> = names.iter().map(String::as_str).collect();
        let steps: Vec<ReportStep> = run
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
                        // `ag.rp.fig`: the alt text is the caption, so it says so too.
                        caption: match e.by_agent.as_deref() {
                            Some(a) => format!(
                                "Fig {}.{} · {} · captured by AI app {}",
                                i + 1,
                                k + 1,
                                style.time_s(&e.captured_at),
                                report_name(a, &others)
                            ),
                            None => format!("Fig {}.{} · {}", i + 1, k + 1, style.time_s(&e.captured_at)),
                        },
                        sha256: e.sha256.clone(),
                        withheld: false,
                    })
                    .collect();
                let attempts = if s.attempts.len() > 1 {
                    s.attempts
                        .iter()
                        .map(|a| ReportAttempt {
                            number: a.number,
                            status: a.status,
                            detail: actual_text(a.status, a.actual.as_deref(), a.blocked_category, a.reason.as_deref()),
                            started: style.time_s(&a.started_at),
                            finished: a.finished_at.as_ref().map_or(String::from("—"), |t| style.time_s(t)),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let figs: Vec<(String, &Stamp)> = run
                    .images_of(s.step_id)
                    .enumerate()
                    .map(|(k, e)| (format!("{}.{}", i + 1, k + 1), &e.captured_at))
                    .collect();
                let mut attached = run.evidence.iter().filter(|e| e.step_id == s.step_id && !e.removed);
                let api_calls = attached
                    .clone()
                    .filter_map(|e| Some((e, e.api.as_ref()?)))
                    .filter(|(e, _)| e.kind == EvidenceKind::Api)
                    .map(|(e, a)| ReportApiCall {
                        method: a.method.clone(),
                        url: a.url.clone(),
                        status: match (&a.error, a.status) {
                            (Some(err), 0) => err.clone(),
                            (_, 0) => "no response".into(),
                            (_, st) => st.to_string(),
                        },
                        when: when_text(a.at_ms, &figs, &e.captured_at, style),
                        file: e.file.clone(),
                        withheld: false,
                    })
                    .collect();
                let console = attached
                    .rfind(|e| e.kind == EvidenceKind::Console)
                    .map(|e| ReportConsole {
                        evidence_id: e.id,
                        file: e.file.clone(),
                        entries: e.console_entries.unwrap_or(0),
                        withheld: false,
                    });
                let agent = s
                    .agent_result
                    .as_deref()
                    .filter(|a| a.rejected_at.is_none())
                    .map(|a| AgentLine {
                        client: report_name(&a.client, &others),
                        confirmed: a.confirmed_by.is_some(),
                    });
                ReportStep {
                    api_calls,
                    console,
                    agent,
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
                    severity: s
                        .current_attempt()
                        .filter(|a| a.status == StepStatus::Fail)
                        .and_then(|a| a.severity),
                    step_data: s.step_data.clone(),
                    added: s.added,
                    images,
                    attempts,
                    review_notes: review_notes(s, style),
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
            started: style.date_time(&run.started_at),
            finished: run
                .ended_at
                .as_ref()
                .map_or(NOT_RECORDED.into(), |t| style.date_time(t)),
            duration: run.ended_at.as_ref().map_or(NOT_RECORDED.into(), |e| {
                timefmt::duration(e.utc_ms - run.started_at.utc_ms)
            }),
            jira_key: h.case.jira_key.clone().filter(|k| !k.trim().is_empty()),
            retest_of: h.retest_of,
            retest_label: None,
            quick: h.quick,
            environment,
            not_recorded,
            counts: StepStatus::ALL.iter().map(|s| (*s, run.count(*s))).collect(),
            severity_counts: Severity::ALL
                .iter()
                .map(|v| (*v, steps.iter().filter(|s| s.severity == Some(*v)).count()))
                .collect(),
            steps,
            removed_images,
            reopened: run
                .reopened_at
                .iter()
                .map(|t| format!("Run reopened at {}.", style.time(t)))
                .collect(),
            deleted_steps: run.deleted_steps.iter().map(|d| deleted_line(d, style)).collect(),
            overall_notes: overall_notes(run, style),
            zone_line: style.zone_line(&run.started_at),
            generated: style.date_time(&generated),
            version,
            agents: AgentReport::from_run(run, style),
        }
    }

    /// Page title: `Quick run · <title>` or `<case> · <title>` (G5).
    /// Leave images (by evidence ID) and API or console files (by path) out
    /// of this report version (spec J3, J-R1 item 5). Images keep their
    /// figure number with a "Removed before upload" placeholder; an API
    /// call or console excerpt keeps its place with a "Left out by the
    /// tester" line, and its URL and text are not printed (F17-4).
    pub fn withhold(&mut self, images: &std::collections::HashSet<Uuid>, files: &std::collections::HashSet<String>) {
        for s in &mut self.steps {
            for img in &mut s.images {
                img.withheld |= images.contains(&img.evidence_id);
            }
            for c in &mut s.api_calls {
                if files.contains(&c.file) {
                    c.withheld = true;
                    c.method.clear();
                    c.url = LEFT_OUT.into();
                    c.status.clear();
                    c.when.clear();
                }
            }
            if let Some(c) = s.console.as_mut().filter(|c| files.contains(&c.file)) {
                c.withheld = true;
            }
        }
    }

    pub fn heading(&self) -> String {
        if self.quick {
            format!("Quick run · {}", self.title)
        } else {
            format!("{} · {}", self.case_id, self.title)
        }
    }

    /// `Not recorded: Build, Browser` (G6), or `None` when every field is filled.
    pub fn not_recorded_line(&self) -> Option<String> {
        (!self.not_recorded.is_empty()).then(|| format!("Not recorded: {}", self.not_recorded.join(", ")))
    }

    /// `Fail severity: 1 critical · 2 major` (F10-16), or `None` when no
    /// failed step has a severity.
    pub fn severity_line(&self) -> Option<String> {
        let parts: Vec<String> = self
            .severity_counts
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| format!("{n} {}", s.as_str().to_lowercase()))
            .collect();
        (!parts.is_empty()).then(|| format!("Fail severity: {}", parts.join(" · ")))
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
        title: Some(if h.quick {
            quick_title_slug(&h.case.title)
        } else {
            h.case.title.clone()
        }),
        result: Some(result.as_str().to_string()),
        date: Some(timefmt::date(&run.started_at)),
        time: Some(timefmt::hhmm(&run.started_at)),
        tester: Some(h.tester.clone()),
        env: h.environment.base_url.clone(),
    }
}

/// The title token of a Quick-run file name (G5): a lowercase slug without
/// the dates and times the title may already hold, since the name has its
/// own `{date}_{time}`. `Quick run 2:32 PM` → `quick-run`,
/// `Checkout flow` → `checkout-flow`.
pub fn quick_title_slug(title: &str) -> String {
    let c: Vec<char> = title.chars().collect();
    let digits = |from: usize, n: usize| (from..from + n).all(|j| c.get(j).is_some_and(char::is_ascii_digit));
    let mut kept = String::new();
    let mut i = 0;
    while i < c.len() {
        // 2026-12-19
        if digits(i, 4)
            && c.get(i + 4) == Some(&'-')
            && digits(i + 5, 2)
            && c.get(i + 7) == Some(&'-')
            && digits(i + 8, 2)
        {
            i += 10;
            continue;
        }
        // 2:32, 14:32, 2.32 with an optional AM/PM
        let h = if digits(i, 2) {
            2
        } else if digits(i, 1) {
            1
        } else {
            0
        };
        if h > 0 && matches!(c.get(i + h), Some(':' | '.')) && digits(i + h + 1, 2) {
            i += h + 3;
            let mut j = i;
            while c.get(j) == Some(&' ') {
                j += 1;
            }
            let ampm: String = c.iter().skip(j).take(2).collect::<String>().to_lowercase();
            if ampm == "am" || ampm == "pm" {
                i = j + 2;
            }
            continue;
        }
        // _0000 (hhmm after an underscore)
        if c[i] == '_' && digits(i + 1, 4) && !c.get(i + 5).is_some_and(|x| x.is_ascii_digit() || *x == '-') {
            i += 5;
            continue;
        }
        kept.push(c[i]);
        i += 1;
    }
    let mut slug = String::new();
    for ch in kept.to_lowercase().chars() {
        if ch.is_alphanumeric() {
            slug.push(ch);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "quick-run".into()
    } else {
        slug
    }
}

/// The default run folder (relative to the results folder, `/`-separated)
/// and file stem for a first export.
pub fn default_names(run: &Run, result: OverallResult) -> Result<(String, String), PatternError> {
    names(
        run,
        result,
        naming::DEFAULT_FOLDER_PATTERN,
        naming::DEFAULT_FILE_PATTERN,
    )
}

/// The run folder (relative, `/`-separated) and file stem for the given
/// patterns (Settings → Output and reports, AC-M13.R2).
pub fn names(
    run: &Run,
    result: OverallResult,
    folder_pattern: &str,
    file_pattern: &str,
) -> Result<(String, String), PatternError> {
    let v = naming_values(run, result);
    let folder = Pattern::parse(folder_pattern, true)?.render(&v);
    let stem = Pattern::parse(file_pattern, false)?.render(&v);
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
                actor: crate::eventlog::Actor::Human,
                kind: Run::start(header),
            };
            D {
                run: Run::replay(&[first]).unwrap(),
                seq: 1,
            }
        }
        fn exec(&mut self, kind: EventKind) {
            self.exec_as(crate::eventlog::Actor::Human, kind);
        }
        fn exec_as(&mut self, actor: crate::eventlog::Actor, kind: EventKind) {
            let ev = Event {
                seq: self.seq,
                at: at(self.seq as i64 * 10),
                actor,
                kind,
            };
            self.seq += 1;
            self.run.apply(&ev);
        }
        fn image(&mut self, i: usize) -> Uuid {
            self.image_as(crate::eventlog::Actor::Human, i)
        }
        fn image_as(&mut self, actor: crate::eventlog::Actor, i: usize) -> Uuid {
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
                    api: None,
                    console_entries: None,
                    by_agent: None,
                })
                .unwrap();
            self.exec_as(actor, e);
            id
        }
    }

    /// F10-16 ★: a failed step's severity reaches the step block and the
    /// summary counts; none chosen prints nothing.
    #[test]
    fn report_shows_fail_severity_f10_16() {
        let mut d = D::new(&["Search", "Add to cart", "Pay"]);
        for (i, sev) in [(0, Some(Severity::Major)), (1, None), (2, Some(Severity::Major))] {
            let e = d
                .run
                .set_status_with(
                    d.run.steps[i].step_id,
                    StepStatus::Fail,
                    ResultInput {
                        actual: Some("Cart count stays 0".into()),
                        ..Default::default()
                    },
                    sev,
                )
                .unwrap();
            d.exec(e);
        }
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert_eq!(r.steps[0].severity, Some(Severity::Major));
        assert_eq!(r.steps[1].severity, None);
        assert_eq!(r.severity_line().as_deref(), Some("Fail severity: 2 major"));
        let mut d = D::new(&["Search"]);
        let e = d
            .run
            .set_status_with(
                d.run.steps[0].step_id,
                StepStatus::Pass,
                ResultInput::default(),
                Some(Severity::Minor),
            )
            .unwrap();
        d.exec(e);
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert_eq!(r.severity_line(), None);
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

        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert_eq!(r.overall, OverallResult::Blocked);
        assert_eq!(r.case_id, "TC-014");
        assert_eq!(r.jira_key.as_deref(), Some("QA-1423"));
        assert_eq!(r.started, "18 Dec 2026, 14:41 UTC+05:30");
        assert_eq!(r.zone_line, "Time zone: UTC+05:30");
        assert_ne!(r.finished, NOT_RECORDED);
        assert_eq!(r.steps[0].actual, "As expected.");
        assert_eq!(r.steps[0].images[0].caption, "Fig 1.1 · 14:41:10 UTC+05:30");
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
        assert!(
            !env.contains(&NOT_RECORDED),
            "G6: empty fields are not listed one by one"
        );
        let line = r.not_recorded_line().unwrap();
        assert!(
            line.starts_with("Not recorded: ") && line.contains("Build"),
            "EC-3.05: {line}"
        );
        assert_eq!(r.heading(), "TC-014 · Place an order as a guest");
    }

    #[test]
    fn quick_title_slug_drops_dates_and_times_g5() {
        assert_eq!(quick_title_slug("Checkout flow"), "checkout-flow");
        assert_eq!(quick_title_slug("Quick run 2:32 PM"), "quick-run");
        assert_eq!(quick_title_slug("Quick run 14:32"), "quick-run");
        assert_eq!(quick_title_slug("untitled_2026-12-19_0000"), "untitled");
        assert_eq!(quick_title_slug("aaa"), "aaa");
        assert_eq!(quick_title_slug("Login v2 — OTP"), "login-v2-otp");
        assert_eq!(quick_title_slug("2026-12-19"), "quick-run");
        let mut d = D::new(&["a"]);
        d.run.header.quick = true;
        d.run.header.case.case_id = "QUICK".into();
        d.run.header.case.title = "Checkout flow".into();
        let (_, stem) = default_names(&d.run, OverallResult::Passed).unwrap();
        assert_eq!(stem, "QUICK_checkout-flow_Passed_2026-12-18_1441");
        d.run.header.case.title = "Quick run 2:41 PM".into();
        let (_, stem) = default_names(&d.run, OverallResult::Passed).unwrap();
        assert_eq!(stem, "QUICK_quick-run_Passed_2026-12-18_1441", "no repeated time");
        let r = Report::from_run(&d.run, at(9), 1, &TimeStyle::default());
        assert_eq!(r.heading(), "Quick run · Quick run 2:41 PM");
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

    #[test]
    fn events_and_evidence_from_a_later_version_replay() {
        let mut d = D::new(&["Open the cart"]);
        d.image(0);
        let known = d.run.clone();
        let mut lines: Vec<String> = Vec::new();
        // Rebuild the log as JSON lines from the run's own events.
        let header = Event {
            seq: 0,
            at: at(0),
            actor: crate::eventlog::Actor::Human,
            kind: Run::start(known.header.clone()),
        };
        let start = serde_json::to_value(&header).unwrap();
        lines.push(start.to_string());
        let mut ev = serde_json::to_value(Event {
            seq: 1,
            at: at(10),
            actor: crate::eventlog::Actor::Human,
            kind: EventKind::EvidenceAdded {
                evidence: known.evidence[0].clone(),
            },
        })
        .unwrap();
        lines.push(ev.to_string());
        lines.push(r#"{"seq":2,"at":{"utcMs":20,"utcOffsetMin":330,"monotonicMs":20},"type":"futureThing"}"#.into());
        lines.push(r#"{"seq":3,"at":{"utcMs":30,"utcOffsetMin":330,"monotonicMs":30},"type":"futureOther","payload":{"x":[1,2]}}"#.into());
        // Evidence of a kind this version does not know.
        ev["seq"] = 4.into();
        ev["payload"]["evidence"]["kind"] = "video".into();
        ev["payload"]["evidence"]["id"] = Uuid::new_v4().to_string().into();
        lines.push(ev.to_string());
        let rec = crate::eventlog::read_log(&(lines.join("\n") + "\n"));
        assert!(rec.dropped_lines.is_empty(), "{:?}", rec.dropped_lines);
        assert_eq!(rec.unknown_events, 2);
        let run = Run::replay(&rec.events).unwrap();
        assert_eq!(run.last_seq, 4, "new events continue after the unknown ones");
        assert_eq!(run.evidence.len(), 2);
        assert_eq!(run.evidence[1].kind, EvidenceKind::Unknown);
        let step = run.evidence[0].step_id;
        assert_eq!(run.images_of(step).count(), 1, "unknown evidence is not a figure");
        assert_eq!(run.image_count(), 1);
    }

    /// F09 P2-1 ★: a result changed on the bar prints "Changed during run"
    /// with the earlier text, and no "Attempts" list (the old code printed
    /// Attempt 1 Fail / Attempt 2 Pass).
    #[test]
    fn a_change_during_the_run_is_a_history_line_not_an_attempt_f09_p2_1() {
        let mut d = D::new(&["Search"]);
        let id = d.run.steps[0].step_id;
        let fail = ResultInput {
            actual: Some("Cart stays 0".into()),
            ..Default::default()
        };
        let e = d.run.set_status(id, StepStatus::Fail, fail).unwrap();
        d.exec(e);
        let e = d.run.set_status(id, StepStatus::Pass, ResultInput::default()).unwrap();
        d.exec(e);
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert!(r.steps[0].attempts.is_empty());
        assert_eq!(r.steps[0].review_notes.len(), 1);
        let note = &r.steps[0].review_notes[0];
        assert!(note.starts_with("Changed during run: Fail → Pass, "), "{note}");
        assert!(note.ends_with(" (was: Cart stays 0)."), "{note}");
    }

    /// F05-13: screen and locale print after the OS when recorded, and are
    /// not listed as "Not recorded" for older runs.
    #[test]
    fn screen_and_locale_print_when_recorded_f05_13() {
        let mut d = D::new(&["Search"]);
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert!(!r.environment.iter().any(|(k, _)| k == "Screen" || k == "Locale"));
        assert!(!r.not_recorded.iter().any(|k| k == "Screen" || k == "Locale"));
        d.run.header.environment.os = Some("macOS 15.2".into());
        d.run.header.environment.screen = Some("1512×982 @2x".into());
        d.run.header.environment.locale = Some("en-IN".into());
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        let keys: Vec<&str> = r.environment.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["OS", "Screen", "Locale", "App base URL"]);
    }

    fn helper() -> crate::eventlog::Actor {
        crate::eventlog::Actor::agent("Helper", "0123456789abcdef0123456789abcdef", None)
    }

    fn pass(d: &mut D, i: usize, actor: crate::eventlog::Actor) {
        let e = d
            .run
            .set_status(d.run.steps[i].step_id, StepStatus::Pass, ResultInput::default())
            .unwrap();
        d.exec_as(actor, e);
    }

    /// L-E3 E8 `report_agent_block_built_once`, D5, FD-24: one model holds
    /// every AI line for both writers. A confirmed result says "confirmed in
    /// Testmate", an open one "NOT confirmed in Testmate" (NOT bold), a
    /// rejected one nothing; the AI app's figure caption names it; the
    /// appendix lists done writes only, never a refusal or a control answer.
    #[test]
    fn report_agent_block_built_once() {
        let mut d = D::new(&["Search", "Add to cart", "Pay", "Receipt"]);
        pass(&mut d, 0, helper());
        pass(&mut d, 1, helper());
        pass(&mut d, 2, helper());
        pass(&mut d, 3, crate::eventlog::Actor::Human);
        d.image_as(helper(), 1);
        d.image(3);
        let s0 = d.run.steps[0].step_id;
        let s2 = d.run.steps[2].step_id;
        let e = d.run.confirm_result(s0).unwrap();
        d.exec(e);
        let e = d.run.reject_result(s2).unwrap();
        d.exec(e);
        // A refusal and a control answer: Review only, never the report.
        d.exec_as(
            helper(),
            EventKind::AgentActivity {
                action: "step_set_status".into(),
                step_id: Some(s2),
                code: Some("stale".into()),
                count: 1,
            },
        );
        d.exec_as(
            helper(),
            EventKind::AgentActivity {
                action: "control".into(),
                step_id: None,
                code: None,
                count: 1,
            },
        );
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        let a = r.agents.as_ref().expect("agents acted");
        assert_eq!(
            a.cover,
            "AI app actions: 2 results (1 confirmed in Testmate, 1 not confirmed), 1 screenshot."
        );
        assert_eq!(a.names, "AI apps: “Helper”. Names are as each app reported them.");
        let ok = r.steps[0].agent.as_ref().unwrap();
        assert_eq!(ok.text(), "Result set by AI app “Helper”; confirmed in Testmate.");
        let no = r.steps[1].agent.as_ref().unwrap();
        assert_eq!(no.text(), "Result set by AI app “Helper”; NOT confirmed in Testmate.");
        assert!(no.segments().contains(&("NOT".to_string(), true)), "NOT is bold");
        assert!(r.steps[2].agent.is_none(), "rejected: the tester's result now");
        assert!(r.steps[3].agent.is_none(), "the tester's own mark");
        for s in &r.steps {
            for l in s.agent.iter().map(AgentLine::text) {
                assert!(!l.contains("by the tester"), "{l}");
            }
        }
        assert!(a.cover.contains("confirmed in Testmate") && !a.cover.contains("by the tester"));
        assert!(r.steps[1].images[0].caption.ends_with(" · captured by AI app “Helper”"));
        assert!(!r.steps[3].images[0].caption.contains("AI app"));
        let actions: Vec<(&str, &str)> = a
            .appendix
            .iter()
            .map(|x| (x.action.as_str(), x.step.as_str()))
            .collect();
        assert_eq!(
            actions,
            vec![
                ("Marked a step", "Step 1"),
                ("Marked a step", "Step 2"),
                ("Marked a step", "Step 3"),
                ("Took a screenshot", "Step 2"),
            ]
        );
        assert!(a.appendix.iter().all(|x| x.app == "“Helper”" && !x.time.is_empty()));
    }

    /// L-E3 E8 `report_omits_agent_block_when_no_agent_events`: a run no AI
    /// app touched prints exactly what it printed before section L.
    #[test]
    fn report_omits_agent_block_when_no_agent_events() {
        let mut d = D::new(&["Search", "Pay"]);
        pass(&mut d, 0, crate::eventlog::Actor::Human);
        d.image(0);
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        assert!(r.agents.is_none());
        assert!(r.steps.iter().all(|s| s.agent.is_none()));
        assert!(!r.steps[0].images[0].caption.contains("AI app"));
    }

    /// S-5, S-6: names are sanitised and look-alikes get their hash.
    #[test]
    fn report_agent_names_are_sanitised_and_told_apart() {
        let mut d = D::new(&["Search", "Pay"]);
        let a = crate::eventlog::Actor::agent("Helper\u{202e}", "0123456789abcdef0123456789abcdef", None);
        pass(&mut d, 0, a);
        pass(&mut d, 1, helper());
        let r = Report::from_run(&d.run, at(999), 1, &TimeStyle::default());
        let names = &r.agents.as_ref().unwrap().names;
        assert!(!names.contains('\u{202e}'), "{names}");
        assert_eq!(names.matches('#').count(), 2, "both look-alikes carry a hash: {names}");
    }
}
