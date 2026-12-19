//! Jira commands (contract "Section J" and its review rounds).

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use super::flow::{self, Ctx, Job, PrepareView, UploadResult};
use super::token::account;
use crate::commands::{lock, AppState};
use crate::prefs::{self, SettingsView};
use crate::session::{AppError, AppResult};

/// Event with upload progress: `{file, done, total}` (bytes of the current file).
pub(crate) const PROGRESS_EVENT: &str = "jira-progress";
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
    let token = token.trim();
    if token.is_empty() {
        return Err(other("Paste the API token first."));
    }
    let s = effective(&state);
    if s.jira_site.is_empty() || s.jira_email.is_empty() {
        return Err(other("Enter the site and email first, then the token."));
    }
    state
        .jira
        .tokens
        .set(&account(&s.jira_site, &s.jira_email), token)
        .map_err(other)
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
        let _ = app.emit(
            PROGRESS_EVENT,
            serde_json::json!({"file": file, "done": done, "total": total}),
        );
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
    let ctx = Ctx {
        engine: &state.engine,
        settings: effective(&state),
        svc: &state.jira,
        progress: &progress,
    };
    flow::prepare(&ctx, &run_id, issue_key.as_deref(), export.unwrap_or(false))
        .await
        .map_err(other)
}

/// `jira_upload {prepareId, runId, issueKey, leaveOut, files, confirmed}`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn jira_upload(
    app: AppHandle,
    prepare_id: String,
    run_id: String,
    issue_key: String,
    leave_out: Vec<Uuid>,
    files: Vec<String>,
    confirmed: bool,
) -> AppResult<UploadResult> {
    if !confirmed {
        return Err(other("Tick \"I checked for personal data\" first."));
    }
    let key = issue_key.trim().to_string();
    if !testmate_core::model::is_jira_key(&key) {
        return Err(AppError::BadJiraKey);
    }
    let state = app.state::<AppState>();
    let rows = flow::take_prepared(&state.jira, &prepare_id, &run_id).map_err(other)?;
    flow::check_files(&rows, &files).map_err(other)?;
    let progress = emit_progress(&app);
    let ctx = Ctx {
        engine: &state.engine,
        settings: effective(&state),
        svc: &state.jira,
        progress: &progress,
    };
    let job = Job {
        run_id,
        issue_key: key,
        files,
        leave_out,
    };
    Ok(flow::upload(&ctx, &job).await)
}

/// `jira_cancel`: stop before the next request.
#[tauri::command]
pub(crate) fn jira_cancel(state: tauri::State<'_, AppState>) {
    state.jira.cancel.store(true, Ordering::SeqCst);
}

/// One row of `jira_queue`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueView {
    run_id: String,
    title: String,
    issue_key: String,
    reason: String,
    since: String,
    state: testmate_core::jira::QueueState,
}

fn queue_view(state: &AppState) -> Vec<QueueView> {
    let items = state.jira.queue().items.clone();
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
            QueueView {
                state: flow::current_state(&i, run.as_ref()),
                since: style.date_time(&at),
                run_id: i.run_id,
                title: i.title,
                issue_key: i.issue_key,
                reason: i.reason,
            }
        })
        .collect()
}

/// `jira_queue`: runs waiting to be uploaded.
#[tauri::command]
pub(crate) fn jira_queue(state: tauri::State<'_, AppState>) -> Vec<QueueView> {
    queue_view(&state)
}

/// `jira_queue_remove {runId}`: drop a run from the queue; the new list.
#[tauri::command]
pub(crate) fn jira_queue_remove(state: tauri::State<'_, AppState>, run_id: String) -> Vec<QueueView> {
    state.jira.forget(&run_id);
    queue_view(&state)
}

/// `jira_retry {runId, issueKey?}`: Retry now always runs the privacy check
/// again, so it answers like `jira_prepare`. A new key replaces the queued one.
#[tauri::command]
pub(crate) async fn jira_retry(app: AppHandle, run_id: String, issue_key: Option<String>) -> AppResult<PrepareView> {
    let state = app.state::<AppState>();
    let key = {
        let mut q = state.jira.queue();
        let new_key = issue_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        if let (Some(item), Some(k)) = (q.get_mut(&run_id), &new_key) {
            item.issue_key = k.clone();
        }
        new_key.or_else(|| q.get(&run_id).map(|i| i.issue_key.clone()))
    };
    jira_prepare(app.clone(), run_id, key, None).await
}

/// Background retry (spec J2): every minute, send the `queued` items. When
/// the network is back the next pass sends them; nothing opens a window.
pub(crate) fn start_retry_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(RETRY_EVERY).await;
            let state = app.state::<AppState>();
            if state.jira.queue().due().is_empty() {
                continue;
            }
            let quiet = |_: &str, _: usize, _: usize| {};
            let ctx = Ctx {
                engine: &state.engine,
                settings: effective(&state),
                svc: &state.jira,
                progress: &quiet,
            };
            flow::retry_queue(&ctx).await;
        }
    });
}
