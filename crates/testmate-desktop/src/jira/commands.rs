//! Jira commands (contract "Section J" and its review rounds).

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use super::bug::{self, BugCreateResult, BugHit, BugPrepareView, BugRetry, CreateReq};
use super::flow::{self, Ctx, Job, PrepareView, UploadResult};
use super::token::account;
use crate::commands::{lock, AppState};
use crate::prefs::{self, SettingsView};
use crate::session::{AppError, AppResult};
use testmate_core::jira::bug as b;

/// Event with upload progress: `{file, done, total}` (bytes of the current file).
pub(crate) const PROGRESS_EVENT: &str = "jira-progress";
/// F18-2: the queue changed outside a dialog (background pass, reconnect):
/// `{sent: [{kind, runId, title, issueKey}]}`. Home reads the queue again
/// and shows a toast for each sent item (F18-20).
pub(crate) const QUEUE_EVENT: &str = "jira-queue-changed";
/// How often the background retry looks at the queue.
const RETRY_EVERY: Duration = Duration::from_secs(60);

fn other(e: impl Into<String>) -> AppError {
    AppError::Other(e.into())
}

fn effective(state: &AppState) -> crate::settings::Settings {
    lock(state).settings().clone()
}

/// `jira_set_token {token}`: store it in the keychain for the site and email.
#[tauri::command]
pub(crate) fn jira_set_token(state: tauri::State<'_, AppState>, token: String) -> AppResult<()> {
    state.jira.save_token(&effective(&state), &token).map_err(other)
}

/// `jira_token_save {token}` (U6 "Save anyway"): save without testing.
#[tauri::command]
pub(crate) fn jira_token_save(app: AppHandle, token: String) -> AppResult<SettingsView> {
    let state = app.state::<AppState>();
    let s = effective(&state);
    state.jira.save_token(&s, &token).map_err(other)?;
    requeued(&app, &state, &s);
    prefs::view(&state)
}

/// F18-1: items waiting for a reconnect go back to the queue; Home hears it.
fn requeued(app: &AppHandle, state: &AppState, s: &crate::settings::Settings) {
    if state.jira.requeue_reconnect(s) {
        let _ = app.emit(QUEUE_EVENT, serde_json::json!({ "sent": [] }));
    }
}

/// `jira_connect {token}` (U6, K-R3 UX 5): test the pasted token and save it
/// only when the test passes. "Can't reach" errors start with `unreachable:`.
#[tauri::command]
pub(crate) async fn jira_connect(app: AppHandle, token: String) -> AppResult<SettingsView> {
    let state = app.state::<AppState>();
    let s = effective(&state);
    if token.trim().is_empty() {
        return Err(other("Paste the API token first."));
    }
    let t = flow::test_with(&state.jira, &s, None, Some(&token)).await;
    if !t.ok {
        return Err(other(match t.failure {
            Some(testmate_core::jira::Failure::Network) => format!("{}{}", b::UNREACHABLE_PREFIX, b::U6_UNREACH),
            _ => t.message,
        }));
    }
    state.jira.save_token(&s, &token).map_err(other)?;
    if let Some(id) = t.cloud.filter(|id| *id != s.jira_cloud_id) {
        prefs::update_user(&state, |u| u.jira_cloud_id = id)?;
    }
    requeued(&app, &state, &s);
    prefs::view(&state)
}

/// `jira_token_forget {email}` (E4): remove the saved tokens of an email
/// the settings no longer use. The token in use is never removed here.
#[tauri::command]
pub(crate) fn jira_token_forget(state: tauri::State<'_, AppState>, email: String) -> AppResult<SettingsView> {
    let s = effective(&state);
    state
        .jira
        .accounts
        .forget_email(state.jira.tokens.as_ref(), &email, &s)
        .map_err(other)?;
    prefs::view(&state)
}

/// `link_types` → the site's issue link type names (b.nolink on 404).
#[tauri::command]
pub(crate) async fn link_types(app: AppHandle) -> AppResult<Vec<String>> {
    let state = app.state::<AppState>();
    let s = effective(&state);
    let creds = state.jira.creds(&s, flow::today()).map_err(|e| other(e.message))?;
    let c = state.jira.client(&creds).await.map_err(|e| other(e.message))?;
    c.link_types().await.map_err(|e| other(e.message))
}

/// `issue_types {project}` → the issue type names one can create there.
#[tauri::command]
pub(crate) async fn issue_types(app: AppHandle, project: String) -> AppResult<Vec<String>> {
    let project = project.trim().to_ascii_uppercase();
    if !b::is_project_key(&project) {
        return Err(other("Use a project key such as QA."));
    }
    let state = app.state::<AppState>();
    let s = effective(&state);
    let creds = state.jira.creds(&s, flow::today()).map_err(|e| other(e.message))?;
    let c = state.jira.client(&creds).await.map_err(|e| other(e.message))?;
    let types = c.issue_types(&project).await.map_err(|e| other(e.message))?;
    Ok(types.into_iter().map(|(_, n)| n).collect())
}

/// `jira_remove`: delete the token, clear the email, turn Jira off.
#[tauri::command]
pub(crate) fn jira_remove(state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    let s = effective(&state);
    if !s.jira_site.is_empty() && !s.jira_email.is_empty() {
        state
            .jira
            .tokens
            .delete(&account(&s.jira_site, &s.jira_email))
            .map_err(other)?;
        state.jira.accounts.forget(&s.jira_site, &s.jira_email);
    }
    prefs::update_user(&state, |u| {
        u.jira_email.clear();
        u.use_jira = false;
    })
}

/// `jira_test {issueKey?}` answer.
#[derive(Debug, Serialize)]
pub(crate) struct TestResult {
    ok: bool,
    message: String,
}

/// `jira_test {issueKey?}`: `Connected as …`, or the reason.
#[tauri::command]
pub(crate) async fn jira_test(app: AppHandle, issue_key: Option<String>) -> AppResult<TestResult> {
    let state = app.state::<AppState>();
    let s = effective(&state);
    let (ok, message, cloud) = flow::test_connection(&state.jira, &s, issue_key.as_deref()).await;
    if let Some(id) = cloud.filter(|id| *id != s.jira_cloud_id) {
        prefs::update_user(&state, |u| u.jira_cloud_id = id)?;
    }
    Ok(TestResult { ok, message })
}

fn emit_progress(app: &AppHandle) -> impl Fn(&str, usize, usize) + Sync + '_ {
    move |file: &str, done: usize, total: usize| {
        // F18-12: total 0 with done > 0 is a 429 wait of `done` seconds.
        let body = if total == 0 && done > 0 {
            serde_json::json!({"file": file, "waiting": done})
        } else {
            serde_json::json!({"file": file, "done": done, "total": total})
        };
        let _ = app.emit(PROGRESS_EVENT, body);
    }
}

/// `jira_prepare {runId, issueKey?, export?}`.
#[tauri::command]
pub(crate) async fn jira_prepare(
    app: AppHandle,
    run_id: String,
    issue_key: Option<String>,
    export: Option<bool>,
) -> AppResult<PrepareView> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    let ctx = ctx_of(&state, &progress);
    flow::prepare(&ctx, &run_id, issue_key.as_deref(), export.unwrap_or(false))
        .await
        .map_err(other)
}

/// `jira_upload {prepareId, runId, issueKey, include, confirmed}` (U10:
/// `include` lists the ticked file and image IDs).
#[tauri::command]
pub(crate) async fn jira_upload(
    app: AppHandle,
    prepare_id: String,
    run_id: String,
    issue_key: String,
    include: Vec<String>,
    confirmed: bool,
) -> AppResult<UploadResult> {
    if !confirmed {
        return Err(other("Tick \"I checked for personal data\" first."));
    }
    let key = b::clean_key(&issue_key).ok_or(AppError::BadJiraKey)?;
    let state = app.state::<AppState>();
    let prepared = flow::take_prepared(&state.jira, &prepare_id, &run_id).map_err(other)?;
    let (files, leave_out) = flow::split_include(&prepared, &include).map_err(other)?;
    let progress = emit_progress(&app);
    let ctx = ctx_of(&state, &progress);
    let job = Job {
        run_id,
        issue_key: key,
        files,
        leave_out,
    };
    flow::upload(&ctx, &job).await.map_err(other)
}

/// `jira_cancel`: stop the interactive upload now (F18-12/13: the request
/// in flight ends; a background pass is not touched).
#[tauri::command]
pub(crate) fn jira_cancel(state: tauri::State<'_, AppState>) {
    state.jira.cancel.cancel();
}

/// `jira_check_close {prepareId?, bugUuid?}` (F18 P2-2): the privacy check
/// or bug form closed without sending, so the background retry may send
/// that run or bug again.
#[tauri::command]
pub(crate) fn jira_check_close(state: tauri::State<'_, AppState>, prepare_id: Option<String>, bug_uuid: Option<Uuid>) {
    if let Some(p) = prepare_id {
        state.jira.close_check(&p);
    }
    if let Some(u) = bug_uuid {
        bug::close_form(&state.jira, u);
    }
}

/// One row of `jira_queue`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueView {
    kind: super::queue::ItemKind,
    run_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    step_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bug_uuid: Option<Uuid>,
    title: String,
    issue_key: String,
    reason: String,
    since: String,
    state: testmate_core::jira::QueueState,
    /// F17 P2-1: the site host the item was checked for, and the one in
    /// Settings now (they differ when `state` is `otherSite`).
    site: String,
    now_site: String,
    /// F19-4: the failed step's number of a Bug item.
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<usize>,
    /// F19 P2-1: the bug's key when it exists (files or link still to send).
    #[serde(skip_serializing_if = "Option::is_none")]
    bug_key: Option<String>,
}

fn queue_view(state: &AppState) -> Vec<QueueView> {
    let s = effective(state);
    // An item being sent right now is shown as "Uploading…", not as waiting.
    let items: Vec<_> = state
        .jira
        .queue()
        .items
        .iter()
        .filter(|i| !i.in_flight)
        .cloned()
        .collect();
    let eng = lock(state);
    let style = eng.style();
    let offset = eng.now().utc_offset_min;
    items
        .into_iter()
        .map(|i| {
            let run = eng.load_run(&i.run_id).ok();
            let at = testmate_core::model::Stamp {
                utc_ms: i.since_ms,
                utc_offset_min: offset,
                monotonic_ms: 0,
            };
            let st = flow::current_state(&i, run.as_ref(), &s);
            let reason = if st == testmate_core::jira::QueueState::OtherSite {
                flow::other_site_text(&i, &s)
            } else {
                i.reason.clone()
            };
            QueueView {
                state: st,
                site: flow::host_of(if i.site.is_empty() { &s.jira_site } else { &i.site }),
                now_site: flow::host_of(&s.jira_site),
                step: i
                    .step_id
                    .and_then(|id| run.as_ref()?.steps.iter().position(|x| x.step_id == id))
                    .map(|n| n + 1),
                bug_key: i.key.clone(),
                since: style.date_time(&at),
                kind: i.kind,
                step_id: i.step_id,
                bug_uuid: i.bug_uuid,
                run_id: i.run_id,
                title: i.title,
                issue_key: i.issue_key,
                reason,
            }
        })
        .collect()
}

/// `jira_queue`: runs waiting to be uploaded.
#[tauri::command]
pub(crate) fn jira_queue(state: tauri::State<'_, AppState>) -> Vec<QueueView> {
    queue_view(&state)
}

/// `jira_queue_remove {runId, bugUuid?}`: drop a run's item (or one bug
/// item) from the queue; the new list.
#[tauri::command]
pub(crate) fn jira_queue_remove(
    state: tauri::State<'_, AppState>,
    run_id: String,
    bug_uuid: Option<Uuid>,
) -> Vec<QueueView> {
    match bug_uuid {
        Some(u) => {
            state.jira.forget_item(&super::queue::bug_id(u));
            let uuids = state.jira.queued_bug_uuids();
            lock(&state).set_queued_bugs(uuids);
        }
        None => state.jira.forget_item(&run_id),
    }
    queue_view(&state)
}

/// `jira_retry` answer: the upload check, or the bug form for a Bug item.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum RetryView {
    Run(PrepareView),
    Bug(BugRetry),
}

/// `jira_retry {runId, issueKey?, bugUuid?, toNewSite?}`: Retry now always
/// runs the privacy check again, so it answers like `jira_prepare` (or, for
/// a Bug item, like `jira_bug_prepare`; for a bug that exists already, like
/// `jira_bug_create`, F19 P2-1). The key is checked first, and the queue
/// item changes only after prepare succeeds (E9). Refused while busy (E14).
/// F17 P2-1: an item checked for another Jira site needs `toNewSite: true`.
#[tauri::command]
pub(crate) async fn jira_retry(
    app: AppHandle,
    run_id: String,
    issue_key: Option<String>,
    bug_uuid: Option<Uuid>,
    to_new_site: Option<bool>,
) -> AppResult<RetryView> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    let ctx = ctx_of(&state, &progress);
    let to_new = to_new_site.unwrap_or(false);
    if let Some(u) = bug_uuid {
        return bug::retry_prepare(&ctx, &run_id, u, to_new)
            .await
            .map(RetryView::Bug)
            .map_err(other);
    }
    flow::retry_prepare(&ctx, &run_id, issue_key.as_deref(), to_new)
        .await
        .map(RetryView::Run)
        .map_err(other)
}

/// The Jira context of a command.
fn ctx_of<'a>(state: &'a AppState, progress: super::Progress<'a>) -> Ctx<'a> {
    Ctx {
        engine: &state.engine,
        settings: effective(state),
        svc: &state.jira,
        progress,
    }
}

/// `jira_bug_prepare {runId, stepId}` (K4).
#[tauri::command]
pub(crate) async fn jira_bug_prepare(app: AppHandle, run_id: String, step_id: String) -> AppResult<BugPrepareView> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    bug::prepare(&ctx_of(&state, &progress), &run_id, &step_id)
        .await
        .map_err(other)
}

/// `jira_bug_create {runId, stepId, bugUuid, summary, text, fieldValues,
/// include, confirmed, confirmCreate?, includeTestData?}` (K4, K-R2 item 5;
/// F17-12: `includeTestData: false` takes the test data out of the description).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn jira_bug_create(
    app: AppHandle,
    run_id: String,
    step_id: Uuid,
    bug_uuid: Uuid,
    summary: String,
    text: String,
    field_values: Option<serde_json::Map<String, serde_json::Value>>,
    include: Vec<String>,
    confirmed: bool,
    confirm_create: Option<bool>,
    include_test_data: Option<bool>,
) -> AppResult<BugCreateResult> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    let req = CreateReq {
        run_id,
        step_id,
        bug_uuid,
        summary,
        text,
        field_values: field_values.unwrap_or_default(),
        include,
        confirmed,
        confirm_create: confirm_create.unwrap_or(false),
        omit_test_data: include_test_data == Some(false),
    };
    bug::create(&ctx_of(&state, &progress), &req).await.map_err(other)
}

/// `jira_bug_search {runId, text}` → at most 20 `{key, summary, status}`.
#[tauri::command]
pub(crate) async fn jira_bug_search(app: AppHandle, run_id: String, text: String) -> AppResult<Vec<BugHit>> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    bug::search(&ctx_of(&state, &progress), &run_id, &text)
        .await
        .map_err(other)
}

/// `jira_bug_link {runId, stepId, key}` → RunView. Refused: b.dup or a bad key.
#[tauri::command]
pub(crate) async fn jira_bug_link(
    app: AppHandle,
    run_id: String,
    step_id: String,
    key: String,
) -> AppResult<crate::session::RunView> {
    let state = app.state::<AppState>();
    let progress = emit_progress(&app);
    bug::link(&ctx_of(&state, &progress), &run_id, &step_id, &key)
        .await
        .map_err(other)
}

/// `jira_bug_unlink {runId, stepId, key}` → RunView (local only, b.unlink).
#[tauri::command]
pub(crate) fn jira_bug_unlink(
    state: tauri::State<'_, AppState>,
    run_id: String,
    step_id: String,
    key: String,
) -> AppResult<crate::session::RunView> {
    let quiet = |_: &str, _: usize, _: usize| {};
    bug::unlink(&ctx_of(&state, &quiet), &run_id, &step_id, &key).map_err(other)
}

/// Background retry (spec J2): every minute, send the `queued` items. When
/// the network is back the next pass sends them; nothing opens a window.
pub(crate) fn start_retry_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        {
            let state = app.state::<AppState>();
            let uuids = state.jira.queued_bug_uuids();
            lock(&state).set_queued_bugs(uuids);
        }
        loop {
            tokio::time::sleep(RETRY_EVERY).await;
            let state = app.state::<AppState>();
            if state.jira.queue().due().is_empty() {
                continue;
            }
            let quiet = |_: &str, _: usize, _: usize| {};
            let sent = flow::retry_queue_items(&ctx_of(&state, &quiet)).await;
            if !sent.is_empty() {
                let uuids = state.jira.queued_bug_uuids();
                lock(&state).set_queued_bugs(uuids);
            }
            // F18-2: Home reads the queue again (reasons and states change
            // even when nothing was sent).
            let _ = app.emit(QUEUE_EVENT, serde_json::json!({ "sent": sent }));
        }
    });
}

/// `verify_against_jira {folder}` → `{result: "match"|"differs"|"notFound", key}`
/// (K3 "Check against Jira"): read-only, no privacy check.
#[tauri::command]
pub(crate) async fn verify_against_jira(app: AppHandle, folder: String) -> AppResult<flow::JiraCheck> {
    let state = app.state::<AppState>();
    let quiet = |_: &str, _: usize, _: usize| {};
    flow::verify_against_jira(&ctx_of(&state, &quiet), std::path::Path::new(&folder))
        .await
        .map_err(other)
}
