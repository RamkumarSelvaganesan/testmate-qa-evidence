//! Log bug and Link bug from a failed step (spec K4, K-R1 items 1-3 and
//! 13-16, K-R2 items 4-5 and 13-14, K-R3 rules 10-14). No window code, so
//! the whole flow runs in tests against the mock Jira.
//!
//! Idempotency: the draft (with its uuid, the `testmate-<uuid>` label) is
//! logged before any request; `postSent` is logged just before the create
//! POST. A lost answer is followed only by searches; a second POST needs
//! the tester's `confirmCreate`.

use std::collections::HashMap;
use std::sync::MutexGuard;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use testmate_core::jira::bug::{self as b, BugDescription, BugStep, CreateField, FieldKind};
use testmate_core::jira::{self as rules, Failure, QueueState};
use testmate_core::model::{EvidenceKind, Severity, Stamp, StepStatus};
use testmate_core::Run;
use uuid::Uuid;

use super::client::{Client, Created, IssueBrief, JiraError};
use super::flow::{
    figures, host_of, lock, not_found, other_site_text, same_site, save_queue, today, Ctx, ImageRow, JiraService,
};
use super::queue::{bug_id, ItemKind, QueueItem};
use crate::session::{BugLink, RunView};

/// A bug form being shown (between `jira_bug_prepare` and `jira_bug_create`).
#[derive(Debug, Clone)]
pub(crate) struct PreparedBug {
    run_id: String,
    /// When the form opened (F18 P2-2: an open form holds off the retry).
    at: std::time::Instant,
    step_id: Uuid,
    project: String,
    issue_type_id: String,
    link_type: Option<String>,
    tested: Option<String>,
    fields: Vec<CreateField>,
    has_description: bool,
    has_environment: bool,
    /// Evidence IDs the check listed (images, then API/console files).
    ids: Vec<Uuid>,
}

/// The set the tester checked, saved in the `BugDraft` event. The
/// background retry sends exactly this (K-R3 rule 12).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct DraftSet {
    pub summary: String,
    pub text: String,
    pub field_values: Map<String, Value>,
    pub include: Vec<String>,
    pub project: String,
    pub issue_type_id: String,
    pub link_type: Option<String>,
    pub tested: Option<String>,
    /// The create POST body.
    pub body: Value,
    /// The POST may have reached Jira (outcome unknown).
    pub post_sent: bool,
    /// The search after an unknown outcome found nothing (needs confirm).
    pub searched: bool,
    /// F17-12: the tester took the test data out of the description.
    pub omit_test_data: bool,
}

impl DraftSet {
    fn of(v: &Value) -> DraftSet {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }
}

// ---------------------------------------------------------------- views

/// One create-screen field of the bug form.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FieldView {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: FieldKind,
    required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<Vec<OptionView>>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct OptionView {
    id: String,
    label: String,
}

/// A file row (an attached API call or console file).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BugFileRow {
    pub id: Uuid,
    pub name: String,
    pub bytes: u64,
    pub include: bool,
    /// F17-11 (L4): correlation IDs this API file adds to the description
    /// while it is ticked (empty for console files).
    pub correlation_ids: Vec<String>,
}

/// `jira_bug_prepare` answer (contract Section K).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BugPrepareView {
    pub bug_uuid: Uuid,
    pub project: String,
    pub issue_type: String,
    pub summary: String,
    /// The tester's own text from a reused draft ("" for a new bug).
    pub text: String,
    /// Plain preview of the generated description (with the default-ticked
    /// API files' correlation IDs and, unless `includeTestData` is false, the test data).
    pub description: String,
    /// F17-12: the same preview without the steps' test data and data values.
    pub description_no_test_data: String,
    /// F17-12: the description includes the steps' test data (default true;
    /// false when a reused draft had it taken out).
    pub include_test_data: bool,
    pub fields: Vec<FieldView>,
    /// Values from a reused draft, by field ID.
    pub field_values: Map<String, Value>,
    /// The failed step's images are ticked; other steps' are not (K-R2 item 13).
    pub images: Vec<ImageRow>,
    pub files: Vec<BugFileRow>,
    /// `none`, `checking` or `needsConfirm`.
    pub pending: &'static str,
    /// Bugs already on the step (b.again).
    pub existing: Vec<String>,
    /// The issue the bug will be linked to (none in a Quick run, K-R3 rule 14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tested_key: Option<String>,
    /// F17 P2-1: the Jira site host the bug goes to.
    pub site: String,
    /// F10-16: the step's Fail severity (`critical`, …), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<&'static str>,
    /// F10-16: how the severity set (or did not set) the Priority, for the
    /// form ("" when there is no severity or the draft is reused).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub priority_note: String,
}

/// `jira_bug_create` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BugCreateResult {
    /// `created`, `found`, `queued` or `needsConfirm`.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// F19-1: the bug is linked to the tested issue now.
    pub linked: bool,
    /// F19-1 / P2-1: the bug exists but its files or link are still to send.
    pub partial: bool,
}

/// `jira_retry {bugUuid}` answer (F19 P2-1): the form again, or, for a bug
/// that exists already, the outcome of sending its files and link.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum BugRetry {
    Form(Box<BugPrepareView>),
    Finished(BugCreateResult),
}

/// `jira_bug_search` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BugHit {
    pub key: String,
    pub summary: String,
    pub status: String,
}

/// `jira_bug_create` input.
#[derive(Debug, Clone, Default)]
pub(crate) struct CreateReq {
    pub run_id: String,
    pub step_id: Uuid,
    pub bug_uuid: Uuid,
    pub summary: String,
    pub text: String,
    pub field_values: Map<String, Value>,
    pub include: Vec<String>,
    pub confirmed: bool,
    pub confirm_create: bool,
    /// F17-12: take the steps' test data and data values out of the description.
    pub omit_test_data: bool,
}

// ---------------------------------------------------------------- helpers

fn err(e: JiraError) -> String {
    e.message
}

/// P2-5 (F19): the bug's own busy guard, with words about the bug.
fn bug_guard(ctx: &Ctx<'_>, uuid: Uuid) -> Result<crate::session::BusyGuard, String> {
    lock(ctx.engine).bug_busy_guard(uuid).map_err(|_| b::B_BUSY.to_string())
}

const STEP_NOT_FOUND: &str = "That step was not found.";

fn parse_step(step_id: &str) -> Result<Uuid, String> {
    Uuid::parse_str(step_id).map_err(|_| STEP_NOT_FOUND.to_string())
}

/// The bug forms being shown.
fn prepared(svc: &JiraService) -> MutexGuard<'_, HashMap<Uuid, PreparedBug>> {
    svc.prepared_bugs.lock().unwrap_or_else(|p| p.into_inner())
}

/// The link type to use on this site (b.nolink when there is none).
async fn link_type(c: &Client, ctx: &Ctx<'_>) -> Result<String, String> {
    let names = c.link_types().await.map_err(err)?;
    b::pick_link_type(&names, &ctx.settings.jira_bug_link_type)
        .map(str::to_string)
        .ok_or_else(|| b::B_NOLINK.to_string())
}

/// Sign-in for bugs: b.notoken when no token is stored.
fn bug_creds(svc: &JiraService, ctx: &Ctx<'_>) -> Result<super::client::Creds, String> {
    if !ctx.settings.use_jira {
        return Err(b::B_JIRAOFF.into());
    }
    if !svc.has_token(&ctx.settings) {
        return Err(b::B_NOTOKEN.into());
    }
    svc.creds(&ctx.settings, today()).map_err(err)
}

/// The run's tested issue: its case key, else the last upload's (U8 rule).
fn tested_key(run: &Run) -> Option<String> {
    run.header
        .case
        .jira_key
        .as_deref()
        .and_then(b::clean_key)
        .or_else(|| run.jira_uploads.last().and_then(|u| b::clean_key(&u.issue_key)))
}

/// The bug project: the setting, else the tested issue's (K-R3 UX 4).
fn bug_project(ctx: &Ctx<'_>, tested: Option<&str>) -> Result<String, String> {
    let p = ctx.settings.jira_bug_project.trim().to_ascii_uppercase();
    if !p.is_empty() {
        return if b::is_project_key(&p) {
            Ok(p)
        } else {
            Err(b::B_NO_PROJECT.into())
        };
    }
    tested
        .map(|k| b::project_of(k).to_string())
        .ok_or_else(|| b::B_NO_PROJECT.into())
}

/// The Bug type and its create screen (K-R1 item 2): refused with b.labels
/// or b.cantfill. Returns (type id, type name, plan).
pub(crate) async fn screen_for(
    c: &Client,
    project: &str,
    configured_type: &str,
) -> Result<(String, String, b::ScreenPlan), JiraError> {
    let types = c.issue_types(project).await?;
    let (id, name) = b::pick_issue_type(&types, configured_type).cloned().ok_or_else(|| {
        not_found(format!(
            "{project} has no Bug or Defect issue type: choose one in Settings → Jira."
        ))
    })?;
    let fields: Vec<CreateField> = c
        .create_fields(project, &id)
        .await?
        .iter()
        .map(b::parse_create_field)
        .collect();
    let plan = b::plan_screen(project, &fields).map_err(not_found)?;
    Ok((id, name, plan))
}

fn utc(at: &Stamp) -> String {
    chrono::DateTime::from_timestamp_millis(at.utc_ms)
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn step_number(run: &Run, step_id: Uuid) -> Option<usize> {
    run.steps.iter().position(|s| s.step_id == step_id).map(|i| i + 1)
}

/// The generated description for a step (K4 step 2). `api_text` holds
/// only the ticked API files (F17-11); without `test_data` the steps keep
/// their text but lose their test data and data values (F17-12).
pub(crate) fn describe(run: &Run, step_id: Uuid, api_text: &[String], test_data: bool) -> BugDescription {
    let Some(n) = step_number(run, step_id) else {
        return BugDescription::default();
    };
    let step = &run.steps[n - 1];
    let attempt = step.attempts.last();
    let failed: Vec<_> = step
        .attempts
        .iter()
        .filter(|a| matches!(a.status, StepStatus::Fail | StepStatus::Blocked))
        .collect();
    let env = &run.header.environment;
    let mut environment = Vec::new();
    if let Some(os) = env.os.as_deref().filter(|s| !s.is_empty()) {
        environment.push(format!("OS: {os}"));
    }
    environment.push(format!("App: Testmate QA Evidence {}", env!("CARGO_PKG_VERSION")));
    if let Some(br) = env.browser.as_deref().filter(|s| !s.is_empty()) {
        let v = env.browser_version.as_deref().unwrap_or_default();
        environment.push(format!("Browser: {br} {v}").trim().to_string());
    }
    for (label, v) in [("Build", &env.build), ("Base URL", &env.base_url)] {
        if let Some(v) = v.as_deref().filter(|s| !s.is_empty()) {
            environment.push(format!("{label}: {v}"));
        }
    }
    let mut correlation_ids = Vec::new();
    for t in api_text {
        if let Ok(v) = serde_json::from_str::<Value>(t) {
            for id in b::correlation_ids(&v) {
                if !correlation_ids.contains(&id) {
                    correlation_ids.push(id);
                }
            }
        }
    }
    BugDescription {
        steps: run.steps[..n]
            .iter()
            .map(|s| BugStep {
                text: s.text.clone(),
                test_data: s.test_data.clone().filter(|_| test_data),
                data: if test_data { s.step_data.clone() } else { Vec::new() },
            })
            .collect(),
        expected: step.expected.clone().unwrap_or_default(),
        actual: attempt
            .and_then(|a| a.actual.clone().or_else(|| a.reason.clone()))
            .unwrap_or_default(),
        severity: fail_severity(step),
        environment,
        first_seen: failed
            .first()
            .map(|a| utc(&a.finished_at.unwrap_or(a.started_at)))
            .unwrap_or_default(),
        reproduced: (!step.attempts.is_empty()).then_some((failed.len() as u32, step.attempts.len() as u32)),
        correlation_ids,
        marker: rules::marker(run.header.id, run.report_version),
    }
}

/// The step's Fail severity (F10-16): only a Fail has one.
fn fail_severity(step: &testmate_core::model::Step) -> Option<Severity> {
    step.attempts
        .last()
        .filter(|a| a.status == StepStatus::Fail)
        .and_then(|a| a.severity)
}

/// A new bug's Priority from the step's severity (F10-16, F19-14), by
/// name. Returns the value to prefill (`{id}`) and the preview note. A
/// reused draft keeps the tester's values, so it gets neither.
pub(crate) fn severity_priority(sev: Option<Severity>, fields: &[CreateField]) -> (Option<Value>, String) {
    let Some(sev) = sev else {
        return (None, String::new());
    };
    let word = sev.as_str();
    match fields.iter().find(|f| f.id == "priority") {
        None => (
            None,
            format!("Severity {word} is in the description; this Jira screen has no Priority field."),
        ),
        Some(f) => match b::priority_for(sev, &f.options) {
            Some(o) => (
                Some(serde_json::json!({ "id": o.id })),
                format!("Priority {} comes from severity {word}.", o.label.trim()),
            ),
            None => (
                None,
                format!("No Jira priority matches severity {word}, so Jira's default priority is used."),
            ),
        },
    }
}

/// The failed step's API and console evidence (attached files).
fn step_files(run: &Run, step_id: Uuid) -> Vec<&testmate_core::model::Evidence> {
    run.evidence
        .iter()
        .filter(|e| e.step_id == step_id && !e.removed && matches!(e.kind, EvidenceKind::Api | EvidenceKind::Console))
        .collect()
}

/// Read an evidence file of a run (images and API files).
fn read_evidence(ctx: &Ctx<'_>, run_id: &str, id: Uuid) -> Result<(String, Vec<u8>), JiraError> {
    let path = {
        let mut eng = lock(ctx.engine);
        eng.set_peek(Some(run_id.to_string()));
        eng.image_path(&id.to_string()).map_err(not_found)?
    };
    let bytes = std::fs::read(&path).map_err(|e| not_found(format!("{}: {e}", path.display())))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| id.to_string());
    Ok((name, bytes))
}

/// The text of the step's API files that are in `include` (F17-11: an
/// unticked file adds nothing to the description).
fn api_texts(ctx: &Ctx<'_>, run: &Run, step_id: Uuid, include: &[String]) -> Vec<String> {
    step_files(run, step_id)
        .iter()
        .filter(|e| e.kind == EvidenceKind::Api && include.contains(&e.id.to_string()))
        .filter_map(|e| read_evidence(ctx, &run.header.id.to_string(), e.id).ok())
        .map(|(_, b)| String::from_utf8_lossy(&b).into_owned())
        .collect()
}

/// The correlation IDs of one API file's text.
fn ids_of(text: &str) -> Vec<String> {
    serde_json::from_str::<Value>(text)
        .map(|v| b::correlation_ids(&v))
        .unwrap_or_default()
}

fn check_failed_step(run: &Run, step_id: Uuid) -> Result<usize, String> {
    let n = step_number(run, step_id).ok_or_else(|| STEP_NOT_FOUND.to_string())?;
    match run.steps[n - 1].status() {
        StepStatus::Fail | StepStatus::Blocked => Ok(n),
        _ => Err(b::B_ONLY_FAILED.into()),
    }
}

// ---------------------------------------------------------------- prepare

/// `jira_bug_prepare {runId, stepId}`: the form, the privacy rows and the
/// create screen. An unresolved draft of the step is reused with its uuid.
pub(crate) async fn prepare(ctx: &Ctx<'_>, run_id: &str, step_id: &str) -> Result<BugPrepareView, String> {
    let step_id = parse_step(step_id)?;
    let creds = bug_creds(ctx.svc, ctx)?;
    let run = lock(ctx.engine).load_run(run_id).map_err(|e| e.to_string())?;
    let n = check_failed_step(&run, step_id)?;
    let tested = tested_key(&run);
    let project = bug_project(ctx, tested.as_deref())?;
    let c = ctx.svc.client(&creds).await.map_err(err)?;
    // The create screen and the link types are read side by side (one
    // round trip less); errors keep their order: the screen's first.
    let (screen, link) = tokio::join!(screen_for(&c, &project, &ctx.settings.jira_bug_issue_type), async {
        match &tested {
            Some(_) => link_type(&c, ctx).await.map(Some),
            None => Ok(None),
        }
    });
    let (issue_type_id, issue_type, plan) = screen.map_err(err)?;
    let link_type = link?;
    let draft = run.unresolved_bug_draft(step_id).cloned();
    let set = draft.as_ref().map(|d| DraftSet::of(&d.fields)).unwrap_or_default();
    let bug_uuid = draft.as_ref().map_or_else(Uuid::new_v4, |d| d.bug_uuid);
    let pending = match &draft {
        Some(_) if set.post_sent && set.searched => "needsConfirm",
        Some(_) if set.post_sent => "checking",
        _ => "none",
    };
    let step = &run.steps[n - 1];
    let mut images = figures(&run);
    for row in &mut images {
        row.include = if draft.is_some() && !set.include.is_empty() {
            set.include.contains(&row.evidence_id.to_string())
        } else {
            row.step == n
        };
    }
    let files: Vec<BugFileRow> = step_files(&run, step_id)
        .iter()
        .map(|e| {
            let body = read_evidence(ctx, run_id, e.id).map(|(_, b)| b).unwrap_or_default();
            BugFileRow {
                id: e.id,
                name: e.file.rsplit('/').next().unwrap_or(&e.file).to_string(),
                bytes: body.len() as u64,
                include: draft.is_none() || set.include.is_empty() || set.include.contains(&e.id.to_string()),
                correlation_ids: if e.kind == EvidenceKind::Api {
                    ids_of(&String::from_utf8_lossy(&body))
                } else {
                    Vec::new()
                },
            }
        })
        .collect();
    let ticked: Vec<String> = files.iter().filter(|f| f.include).map(|f| f.id.to_string()).collect();
    let api = api_texts(ctx, &run, step_id, &ticked);
    // The preview is always the full description (test data in); the UI
    // switches to `descriptionNoTestData` when the tester takes it out.
    let desc = describe(&run, step_id, &api, true);
    let desc_no_data = describe(&run, step_id, &api, false);
    let summary = if set.summary.is_empty() {
        let actual = step
            .attempts
            .last()
            .and_then(|a| a.actual.as_deref().or(a.reason.as_deref()));
        b::summary_prefill(&run.header.case.case_id, n, &step.text, actual)
    } else {
        set.summary.clone()
    };
    let ids = images
        .iter()
        .map(|i| i.evidence_id)
        .chain(files.iter().map(|f| f.id))
        .collect();
    // F10-16: a new bug's Priority follows the Fail severity (by name);
    // a reused draft keeps what the tester chose.
    let severity = fail_severity(step);
    let mut field_values = set.field_values.clone();
    let mut priority_note = String::new();
    if draft.is_none() {
        let (value, note) = severity_priority(severity, &plan.fields);
        if let Some(v) = value {
            field_values.insert("priority".into(), v);
        }
        priority_note = note;
    }
    prepared(ctx.svc).insert(
        bug_uuid,
        PreparedBug {
            run_id: run_id.to_string(),
            at: std::time::Instant::now(),
            step_id,
            project: project.clone(),
            issue_type_id,
            link_type,
            tested: tested.clone(),
            fields: plan.fields.clone(),
            has_description: plan.has_description,
            has_environment: plan.has_environment,
            ids,
        },
    );
    lock(ctx.engine).set_peek(Some(run_id.to_string()));
    Ok(BugPrepareView {
        bug_uuid,
        project,
        issue_type,
        summary,
        // F19-3: without the tester's text; the UI puts the note in front
        // (a reused draft's note showed twice).
        description: desc.preview(""),
        description_no_test_data: desc_no_data.preview(""),
        include_test_data: !set.omit_test_data,
        text: set.text.clone(),
        fields: plan
            .fields
            .iter()
            .map(|f| FieldView {
                id: f.id.clone(),
                name: f.name.clone(),
                kind: f.kind,
                required: f.required,
                options: matches!(f.kind, FieldKind::Select | FieldKind::Multiselect).then(|| {
                    f.options
                        .iter()
                        .map(|o| OptionView {
                            id: o.id.clone(),
                            label: o.label.clone(),
                        })
                        .collect()
                }),
            })
            .collect(),
        field_values,
        images,
        files,
        pending,
        existing: step.bugs.iter().map(|x| x.key.clone()).collect(),
        tested_key: tested,
        site: host_of(&ctx.settings.jira_site),
        severity: severity.map(crate::session::severity_word),
        priority_note,
    })
}

/// `jira_retry {bugUuid}`: reopen the form of a queued bug (same uuid,
/// `existing` lists the step's bugs for b.again). F19 P2-1: a bug that
/// exists already (its draft is resolved) never gets a new form, so never a
/// second bug: its files and link are sent now and the outcome comes back.
/// F17 P2-1: an item checked for another Jira site needs `to_new_site`.
/// Refused while busy.
pub(crate) async fn retry_prepare(
    ctx: &Ctx<'_>,
    run_id: &str,
    bug_uuid: Uuid,
    to_new_site: bool,
) -> Result<BugRetry, String> {
    let item = ctx
        .svc
        .queue()
        .get(&bug_id(bug_uuid))
        .filter(|i| i.run_id == run_id)
        .cloned()
        .ok_or_else(|| "That bug is no longer in the queue.".to_string())?;
    let step = item.step_id.ok_or_else(|| STEP_NOT_FOUND.to_string())?;
    if !same_site(&item, &ctx.settings) {
        if !to_new_site {
            return Err(other_site_text(&item, &ctx.settings));
        }
        let mut q = ctx.svc.queue();
        if let Some(i) = q.get_mut(&bug_id(bug_uuid)) {
            i.site = ctx.settings.jira_site.clone();
            i.email = ctx.settings.jira_email.clone();
            i.state = QueueState::NeedsAction;
            i.reason = format!("Check it again before it goes to {}.", host_of(&ctx.settings.jira_site));
        }
        save_queue(&q);
    }
    if lock(ctx.engine).busy().is_busy(&crate::session::bug_busy_key(bug_uuid)) {
        return Err(b::B_BUSY.into());
    }
    let run = lock(ctx.engine).load_run(run_id).map_err(|e| e.to_string())?;
    if let Some(draft) = run.bug_draft_by_uuid(bug_uuid).filter(|d| d.resolved).cloned() {
        return finish_existing(ctx, &run, step, &draft).await.map(BugRetry::Finished);
    }
    prepare(ctx, run_id, &step.to_string())
        .await
        .map(|v| BugRetry::Form(Box::new(v)))
}

/// F19 P2-1: send the files and link of a bug that exists (Retry now).
async fn finish_existing(
    ctx: &Ctx<'_>,
    run: &Run,
    step_id: Uuid,
    draft: &testmate_core::run::BugDraftRec,
) -> Result<BugCreateResult, String> {
    let uuid = draft.bug_uuid;
    let set = DraftSet::of(&draft.fields);
    let key = run
        .step(step_id)
        .and_then(|s| s.bugs.iter().find(|x| x.bug_uuid == Some(uuid)))
        .map(|x| x.key.clone())
        .ok_or_else(|| "That bug is no longer on its step.".to_string())?;
    let creds = bug_creds(ctx.svc, ctx)?;
    let _guard = bug_guard(ctx, uuid)?;
    let c = ctx.svc.client(&creds).await.map_err(err)?;
    let run_id = run.header.id.to_string();
    match finish(ctx, &c, &run_id, step_id, uuid, &set, &key).await {
        Ok(()) => {
            unqueue(ctx, uuid);
            Ok(BugCreateResult {
                status: "created",
                url: Some(issue_url(ctx, &key)),
                reason: Some(b::bug_done(&key, set.tested.as_deref(), false)),
                linked: set.tested.is_some(),
                partial: false,
                key: Some(key),
            })
        }
        Err(e) => {
            queue_bug(ctx, run, step_id, uuid, &set, &e, e.failure.queue_state(), Some(&key));
            Ok(BugCreateResult {
                status: "created",
                url: Some(issue_url(ctx, &key)),
                reason: Some(b::bug_partial(&key, &e.message)),
                linked: false,
                partial: true,
                key: Some(key),
            })
        }
    }
}

// ---------------------------------------------------------------- create

/// What one delivery attempt ended with.
#[derive(Debug)]
enum Outcome {
    /// Created now (key).
    Created(String),
    /// An earlier try had created it; the search found it.
    Found(String),
    /// Not sent, or no answer and no search possible: retry later.
    Queued(JiraError),
    /// The POST's outcome is unknown and the search found nothing.
    NeedsConfirm,
    /// Jira said no, or the draft could not be saved.
    Refused(JiraError),
}

fn log_draft(ctx: &Ctx<'_>, run_id: &str, step_id: Uuid, uuid: Uuid, set: &DraftSet) -> Result<(), JiraError> {
    let fields = serde_json::to_value(set).unwrap_or(Value::Null);
    lock(ctx.engine)
        .bug_draft(run_id, step_id, uuid, fields, set.post_sent)
        .map_err(|e| not_found(format!("The bug could not be saved, so nothing was sent: {e}")))
}

/// Search the label up to `tries` times, `gap` apart (eventual consistency).
async fn find_by_label(
    c: &Client,
    project: &str,
    uuid: Uuid,
    tries: u32,
    gap_ms: u64,
) -> Result<Option<String>, JiraError> {
    let jql = b::label_jql(project, uuid);
    for i in 0..tries {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(gap_ms)).await;
        }
        let hits = c.search_jql(&jql, "summary,status", 1, &[]).await?;
        if let Some(k) = hits.first().and_then(|h| h["key"].as_str()).and_then(b::clean_key) {
            return Ok(Some(k));
        }
    }
    Ok(None)
}

/// Search, then (only when allowed) create. Never a second POST after an
/// unknown outcome without `confirm_create` (K-R2 item 5, K-R3 rule 12).
async fn deliver(
    ctx: &Ctx<'_>,
    c: &Client,
    run_id: &str,
    step_id: Uuid,
    uuid: Uuid,
    set: &mut DraftSet,
    confirm_create: bool,
) -> Outcome {
    let gap = ctx.svc.search_gap_ms;
    if set.post_sent {
        match find_by_label(c, &set.project, uuid, b::SEARCH_TRIES, gap).await {
            Ok(Some(k)) => return Outcome::Found(k),
            Ok(None) if !confirm_create => {
                set.searched = true;
                return match log_draft(ctx, run_id, step_id, uuid, set) {
                    Ok(()) => Outcome::NeedsConfirm,
                    Err(e) => Outcome::Refused(e),
                };
            }
            Ok(None) => {}
            Err(e) if e.failure.queue_state() == QueueState::Queued => return Outcome::Queued(e),
            Err(e) => return Outcome::Refused(e),
        }
    }
    set.post_sent = true;
    set.searched = false;
    if let Err(e) = log_draft(ctx, run_id, step_id, uuid, set) {
        return Outcome::Refused(e);
    }
    let created = c.create_issue(&set.body).await;
    match created {
        Created::Ok { key, .. } => Outcome::Created(key),
        Created::NotSent(e) | Created::Refused(e) => {
            // Jira has no bug from this try: the next one may create it.
            set.post_sent = false;
            let _ = log_draft(ctx, run_id, step_id, uuid, set);
            if e.failure.queue_state() == QueueState::Queued {
                Outcome::Queued(e)
            } else {
                Outcome::Refused(e)
            }
        }
        Created::Unknown(e) => match find_by_label(c, &set.project, uuid, b::SEARCH_TRIES, gap).await {
            Ok(Some(k)) => Outcome::Created(k),
            Ok(None) => {
                set.searched = true;
                let _ = log_draft(ctx, run_id, step_id, uuid, set);
                Outcome::NeedsConfirm
            }
            Err(_) => Outcome::Queued(e),
        },
    }
}

/// After the bug exists: record it on the step first (never lost), then
/// attach the chosen files (skip ones already there), then link it to the
/// tested issue (skip an existing link). Each sub-step is idempotent.
async fn finish(
    ctx: &Ctx<'_>,
    c: &Client,
    run_id: &str,
    step_id: Uuid,
    uuid: Uuid,
    set: &DraftSet,
    key: &str,
) -> Result<(), JiraError> {
    let brief = c.issue_brief(key).await;
    let (summary, status) = match &brief {
        Ok(b) => (b.summary.clone(), b.status.clone()),
        Err(_) => (set.summary.clone(), String::new()),
    };
    record(ctx, run_id, step_id, key, &summary, &status, Some(uuid))?;
    let brief: IssueBrief = brief?;
    for id in &set.include {
        let Ok(id) = Uuid::parse_str(id) else {
            continue;
        };
        let (name, bytes) = read_evidence(ctx, run_id, id)?;
        if rules::already_attached(&name, bytes.len() as u64, &brief.attachments).is_none() {
            c.attach(key, &name, &bytes).await?;
        }
    }
    if let (Some(tested), Some(lt)) = (&set.tested, &set.link_type) {
        if tested != key && !b::link_exists(&brief.issuelinks, lt, tested) {
            c.create_link(lt, key, tested).await.map_err(|e| match e.failure {
                Failure::NotFound => JiraError::new(Failure::NotFound, b::B_NOLINK),
                _ => e,
            })?;
        }
    }
    Ok(())
}

/// Log `BugLinked` for a created bug unless the step already has it.
fn record(
    ctx: &Ctx<'_>,
    run_id: &str,
    step_id: Uuid,
    key: &str,
    summary: &str,
    status: &str,
    uuid: Option<Uuid>,
) -> Result<(), JiraError> {
    let mut eng = lock(ctx.engine);
    let run = eng.load_run(run_id).map_err(not_found)?;
    let has = run.step(step_id).is_some_and(|s| s.bugs.iter().any(|x| x.key == key));
    if has {
        return Ok(());
    }
    eng.bug_linked(
        run_id,
        step_id,
        &BugLink {
            key: key.to_string(),
            summary: summary.to_string(),
            status: status.to_string(),
            created: true,
            bug_uuid: uuid,
        },
    )
    .map(|_| ())
    .map_err(|e| {
        eprintln!("error: bug {key} exists but the run log could not record it: {e}");
        not_found(format!("Bug {key} exists, but the run could not record it: {e}"))
    })
}

/// The tester closed a bug form without creating (F18 P2-2).
pub(crate) fn close_form(svc: &JiraService, uuid: Uuid) {
    prepared(svc).remove(&uuid);
}

/// Tell the engine which drafts are queued ("Bug queued (not created)").
pub(crate) fn sync_queued(ctx: &Ctx<'_>) {
    let uuids = ctx.svc.queued_bug_uuids();
    lock(ctx.engine).set_queued_bugs(uuids);
}

#[allow(clippy::too_many_arguments)]
fn queue_bug(
    ctx: &Ctx<'_>,
    run: &Run,
    step_id: Uuid,
    uuid: Uuid,
    set: &DraftSet,
    e: &JiraError,
    state: QueueState,
    key: Option<&str>,
) {
    write_bug_item(ctx, run, step_id, uuid, set, &e.message, e.failure, state, key, false);
    sync_queued(ctx);
}

/// Write (or replace) a Bug queue item. F19 P2-2: `in_flight` is written
/// before a create starts, so a quit mid-create is found at the next start.
#[allow(clippy::too_many_arguments)]
fn write_bug_item(
    ctx: &Ctx<'_>,
    run: &Run,
    step_id: Uuid,
    uuid: Uuid,
    set: &DraftSet,
    reason: &str,
    code: Failure,
    state: QueueState,
    key: Option<&str>,
    in_flight: bool,
) {
    let now = lock(ctx.engine).now().utc_ms;
    {
        let mut q = ctx.svc.queue();
        q.upsert(QueueItem {
            kind: ItemKind::Bug,
            run_id: run.header.id.to_string(),
            step_id: Some(step_id),
            bug_uuid: Some(uuid),
            title: set.summary.clone(),
            issue_key: set.tested.clone().unwrap_or_default(),
            reason: reason.to_string(),
            reason_code: code,
            state,
            since_ms: now,
            report_version: run.report_version,
            files: set.include.clone(),
            leave_out: Vec::new(),
            site: ctx.settings.jira_site.clone(),
            email: ctx.settings.jira_email.clone(),
            key: key.map(str::to_string),
            in_flight,
        });
        save_queue(&q);
    }
}

fn unqueue(ctx: &Ctx<'_>, uuid: Uuid) {
    ctx.svc.forget_item(&bug_id(uuid));
    sync_queued(ctx);
}

fn issue_url(ctx: &Ctx<'_>, key: &str) -> String {
    Client::issue_url(&ctx.settings.jira_site, key)
}

/// `jira_bug_create`: check the form, save the draft, then search/create,
/// attach and link. No network → queued with the same uuid.
pub(crate) async fn create(ctx: &Ctx<'_>, req: &CreateReq) -> Result<BugCreateResult, String> {
    if !req.confirmed {
        return Err(b::B_NEED_CONFIRM.into());
    }
    let p = prepared(ctx.svc)
        .get(&req.bug_uuid)
        .cloned()
        .filter(|p| p.run_id == req.run_id && p.step_id == req.step_id)
        .ok_or_else(|| "This bug form is out of date. Open it again.".to_string())?;
    let summary = b::check_summary(&req.summary)?;
    let text = b::check_bug_text(&req.text)?;
    if let Some(bad) = req
        .include
        .iter()
        .find(|id| !p.ids.iter().any(|x| x.to_string() == **id))
    {
        return Err(format!("{bad} is not one of this run's files."));
    }
    let mut extra = Map::new();
    for f in &p.fields {
        if let Some(v) = b::field_value(f, req.field_values.get(&f.id))? {
            extra.insert(f.id.clone(), v);
        }
    }
    let creds = bug_creds(ctx.svc, ctx)?;
    let _guard = bug_guard(ctx, req.bug_uuid)?;
    let run = lock(ctx.engine).load_run(&req.run_id).map_err(|e| e.to_string())?;
    check_failed_step(&run, req.step_id)?;
    let desc = describe(
        &run,
        req.step_id,
        &api_texts(ctx, &run, req.step_id, &req.include),
        !req.omit_test_data,
    );
    let env_text = desc.environment.join("\n");
    let body = b::create_body(&b::CreateInput {
        project: &p.project,
        issue_type_id: &p.issue_type_id,
        summary: &summary,
        uuid: req.bug_uuid,
        description: p.has_description.then(|| desc.adf(&text)),
        environment: p.has_environment.then_some(env_text),
        extra,
    });
    let prev = run.bug_draft_by_uuid(req.bug_uuid).map(|d| DraftSet::of(&d.fields));
    if run.bug_draft_by_uuid(req.bug_uuid).is_some_and(|d| d.resolved) {
        return Err("This bug was already created. Open the step to see it.".into());
    }
    let mut set = DraftSet {
        summary,
        text,
        field_values: req.field_values.clone(),
        include: req.include.clone(),
        project: p.project.clone(),
        issue_type_id: p.issue_type_id.clone(),
        link_type: p.link_type.clone(),
        tested: p.tested.clone(),
        body,
        post_sent: prev.as_ref().is_some_and(|d| d.post_sent),
        searched: prev.as_ref().is_some_and(|d| d.searched),
        omit_test_data: req.omit_test_data,
    };
    // The uuid and the checked set are saved before any request (K-R1 item 1).
    log_draft(ctx, &req.run_id, req.step_id, req.bug_uuid, &set).map_err(err)?;
    // F19 P2-2: the queue knows about the bug before any request, so a quit
    // after the POST is finished at the next start (search, never a new POST).
    write_bug_item(
        ctx,
        &run,
        req.step_id,
        req.bug_uuid,
        &set,
        b::B_SENDING,
        Failure::Network,
        QueueState::Queued,
        None,
        true,
    );
    let c = match ctx.svc.client(&creds).await {
        Ok(c) => c,
        Err(e) if e.failure == Failure::Network => {
            queue_bug(ctx, &run, req.step_id, req.bug_uuid, &set, &e, QueueState::Queued, None);
            return Ok(queued());
        }
        Err(e) => {
            unqueue(ctx, req.bug_uuid);
            return Err(e.message);
        }
    };
    let out = deliver(
        ctx,
        &c,
        &req.run_id,
        req.step_id,
        req.bug_uuid,
        &mut set,
        req.confirm_create,
    )
    .await;
    let (status, key) = match out {
        Outcome::Created(k) => ("created", k),
        Outcome::Found(k) => ("found", k),
        Outcome::Queued(e) => {
            queue_bug(ctx, &run, req.step_id, req.bug_uuid, &set, &e, QueueState::Queued, None);
            return Ok(queued());
        }
        Outcome::NeedsConfirm => {
            unqueue(ctx, req.bug_uuid);
            return Ok(BugCreateResult {
                status: "needsConfirm",
                key: None,
                url: None,
                reason: Some(b::B_CONFIRM.into()),
                linked: false,
                partial: false,
            });
        }
        Outcome::Refused(e) => {
            unqueue(ctx, req.bug_uuid);
            return Err(e.message);
        }
    };
    prepared(ctx.svc).remove(&req.bug_uuid);
    let found = status == "found";
    let (reason, linked, partial) = match finish(ctx, &c, &req.run_id, req.step_id, req.bug_uuid, &set, &key).await {
        Ok(()) => {
            unqueue(ctx, req.bug_uuid);
            (
                b::bug_done(&key, set.tested.as_deref(), found),
                set.tested.is_some(),
                false,
            )
        }
        Err(e) => {
            // The bug exists; the files or the link are sent later (F19 P2-1:
            // the item carries the key, so Retry now never makes a new bug).
            queue_bug(
                ctx,
                &run,
                req.step_id,
                req.bug_uuid,
                &set,
                &e,
                e.failure.queue_state(),
                Some(&key),
            );
            (b::bug_partial(&key, &e.message), false, true)
        }
    };
    Ok(BugCreateResult {
        status,
        url: Some(issue_url(ctx, &key)),
        reason: Some(reason),
        linked,
        partial,
        key: Some(key),
    })
}

fn queued() -> BugCreateResult {
    BugCreateResult {
        status: "queued",
        key: None,
        url: None,
        reason: Some(b::B_QUEUED.into()),
        linked: false,
        partial: false,
    }
}

/// One background pass for a Bug item: search only after an unknown
/// outcome, never a new POST without the tester (K-R3 rule 12). `true`
/// when the item is done.
pub(crate) async fn retry_item(ctx: &Ctx<'_>, item: &QueueItem) -> bool {
    let (Some(uuid), Some(step_id)) = (item.bug_uuid, item.step_id) else {
        return false;
    };
    // F17 P2-1: never to another site than the one the bug was checked for.
    if !same_site(item, &ctx.settings) {
        return false;
    }
    // A form of this bug is open: the tester is deciding (F18 P2-2).
    if prepared(ctx.svc)
        .get(&uuid)
        .is_some_and(|p| p.at.elapsed().as_millis() < super::flow::OPEN_CHECK_MS)
    {
        return false;
    }
    // E14: a manual create of the same bug is running: skip this pass.
    let Ok(_guard) = lock(ctx.engine).bug_busy_guard(uuid) else {
        return false;
    };
    let run = match lock(ctx.engine).load_run(&item.run_id) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let Some(draft) = run.bug_draft_by_uuid(uuid).cloned() else {
        return false;
    };
    let mut set = DraftSet::of(&draft.fields);
    // Read again under the guard: a Remove during the pass wins (F18 P2-2).
    if !ctx
        .svc
        .queue()
        .get(&bug_id(uuid))
        .is_some_and(|i| i.state.auto_retry() && !i.in_flight)
    {
        return false;
    }
    let update = |e: &JiraError, state: QueueState| {
        let mut q = ctx.svc.queue();
        if let Some(i) = q.get_mut(&bug_id(uuid)) {
            i.reason = e.message.clone();
            i.reason_code = e.failure;
            i.state = state;
        }
        save_queue(&q);
    };
    let creds = match ctx.svc.creds(&ctx.settings, today()) {
        Ok(c) => c,
        Err(e) => {
            update(&e, e.failure.queue_state());
            return false;
        }
    };
    let c = match ctx.svc.client(&creds).await {
        Ok(c) => c,
        Err(e) => {
            update(&e, e.failure.queue_state());
            return false;
        }
    };
    let key = if draft.resolved {
        let found = run
            .step(step_id)
            .and_then(|s| s.bugs.iter().find(|x| x.bug_uuid == Some(uuid)))
            .map(|x| x.key.clone());
        match found {
            Some(k) => k,
            None => return false,
        }
    } else {
        match deliver(ctx, &c, &item.run_id, step_id, uuid, &mut set, false).await {
            Outcome::Created(k) | Outcome::Found(k) => k,
            Outcome::Queued(e) => {
                update(&e, QueueState::Queued);
                return false;
            }
            Outcome::NeedsConfirm => {
                update(&not_found(b::B_CONFIRM), QueueState::NeedsAction);
                return false;
            }
            Outcome::Refused(e) => {
                update(&e, QueueState::NeedsAction);
                return false;
            }
        }
    };
    match finish(ctx, &c, &item.run_id, step_id, uuid, &set, &key).await {
        Ok(()) => {
            unqueue(ctx, uuid);
            true
        }
        Err(e) => {
            update(&e, e.failure.queue_state());
            false
        }
    }
}

// ---------------------------------------------------------------- link and search

/// `jira_bug_search {runId, text}`: a key goes straight to that issue;
/// other text is a JQL text search in the bug project (max 20).
pub(crate) async fn search(ctx: &Ctx<'_>, run_id: &str, text: &str) -> Result<Vec<BugHit>, String> {
    let creds = bug_creds(ctx.svc, ctx)?;
    let run = lock(ctx.engine).load_run(run_id).map_err(|e| e.to_string())?;
    let n = text.trim().chars().count();
    if n > b::SEARCH_MAX {
        return Err(b::too_long("Search", n, b::SEARCH_MAX));
    }
    let c = ctx.svc.client(&creds).await.map_err(|e| b::search_failed(&e.message))?;
    if let Some(key) = b::clean_key(text) {
        return match c.issue_brief(&key).await {
            Ok(i) => Ok(vec![BugHit {
                key: i.key,
                summary: i.summary,
                status: i.status,
            }]),
            Err(e) if e.failure == Failure::NotFound => Ok(Vec::new()),
            Err(e) => Err(b::search_failed(&e.message)),
        };
    }
    let project = bug_project(ctx, tested_key(&run).as_deref())?;
    let jql = b::text_search_jql(text, &project).ok_or_else(|| b::B_SEARCH_NOTHING.to_string())?;
    let hits = c
        .search_jql(&jql, "summary,status", b::SEARCH_RESULTS, &[])
        .await
        .map_err(|e| b::search_failed(&e.message))?;
    Ok(hits
        .iter()
        .map(|h| BugHit {
            key: h["key"].as_str().and_then(b::clean_key).unwrap_or_default(),
            summary: h["fields"]["summary"].as_str().unwrap_or_default().to_string(),
            status: h["fields"]["status"]["name"].as_str().unwrap_or_default().to_string(),
        })
        .filter(|h| !h.key.is_empty())
        .take(b::SEARCH_RESULTS)
        .collect())
}

/// `jira_bug_link {runId, stepId, key}`: the issue must exist and be
/// readable; it is linked to the tested issue (skipped if the link is
/// there or there is no tested issue), then recorded on the step.
pub(crate) async fn link(ctx: &Ctx<'_>, run_id: &str, step_id: &str, key: &str) -> Result<RunView, String> {
    let step_id = parse_step(step_id)?;
    let key = b::clean_key(key).ok_or_else(|| b::B_KEY.to_string())?;
    let run = lock(ctx.engine).load_run(run_id).map_err(|e| e.to_string())?;
    check_failed_step(&run, step_id)?;
    if run.step(step_id).is_some_and(|s| s.bugs.iter().any(|x| x.key == key)) {
        return Err(b::already_linked(&key));
    }
    let creds = bug_creds(ctx.svc, ctx)?;
    let c = ctx.svc.client(&creds).await.map_err(err)?;
    let brief = c.issue_brief(&key).await.map_err(err)?;
    if let Some(tested) = tested_key(&run).filter(|t| *t != key) {
        let lt = link_type(&c, ctx).await?;
        if !b::link_exists(&brief.issuelinks, &lt, &tested) {
            c.create_link(&lt, &key, &tested).await.map_err(err)?;
        }
    }
    lock(ctx.engine)
        .bug_linked(
            run_id,
            step_id,
            &BugLink {
                key: brief.key.clone(),
                summary: brief.summary,
                status: brief.status,
                created: false,
                bug_uuid: None,
            },
        )
        .map_err(|e| e.to_string())
}

/// `jira_bug_unlink {runId, stepId, key}`: local only.
pub(crate) fn unlink(ctx: &Ctx<'_>, run_id: &str, step_id: &str, key: &str) -> Result<RunView, String> {
    let step_id = parse_step(step_id)?;
    lock(ctx.engine)
        .bug_unlink(run_id, step_id, key)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "bug_tests.rs"]
mod tests;
