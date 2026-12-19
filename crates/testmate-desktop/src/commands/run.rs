//! Run setup and step results: import, start, resume, status, navigation.

use super::*;

// ---------------------------------------------------------------- run setup

/// `import_open`: native file dialog (in Rust), then import (M1). `None` = cancelled.
#[tauri::command]
pub(crate) async fn import_open(app: AppHandle) -> AppResult<Option<ImportView>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let picked = a
            .dialog()
            .file()
            .set_title("Open test cases")
            .add_filter("Test cases", &["xlsx", "csv", "txt", "md"])
            .blocking_pick_file();
        let Some(fp) = picked else {
            return Ok(None);
        };
        let path = fp.into_path().map_err(|e| AppError::Other(e.to_string()))?;
        let state = a.state::<AppState>();
        let view = lock(&state).import_file(&path)?;
        // testmate.yml next to the case file is the project level (J5).
        crate::prefs::load_project_for(&state, &path);
        Ok(Some(view))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `samples_open`: copy the sample files to the results folder and open it.
#[tauri::command]
pub(crate) fn samples_open(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<String> {
    let dir = lock(&state).results_dir().join("Sample files");
    write_file_atomic(&dir.join("TC-014.csv"), SAMPLE_CSV.as_bytes(), true)?;
    write_file_atomic(&dir.join("TC-014.txt"), SAMPLE_TXT.as_bytes(), true)?;
    let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
    Ok(dir.display().to_string())
}

/// `run_start`: `caseId: null` is a Quick run. Switches to the bar.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_start(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    case_id: Option<String>,
    tester: Option<String>,
    env: Option<EnvView>,
    jira_key: Option<String>,
    title: Option<String>,
) -> AppResult<RunView> {
    let req = StartRequest {
        case_id,
        tester: tester.unwrap_or_default(),
        env: env.unwrap_or_default(),
        jira_key,
        title,
    };
    let run = lock(&state).start(req)?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `run_resume`: open a run from Recent runs; the bar if active, else full.
#[tauri::command]
pub(crate) fn run_resume(app: AppHandle, state: tauri::State<'_, AppState>, run_id: String) -> AppResult<RunView> {
    let run = lock(&state).open(&run_id)?;
    if run.state == "active" {
        let warn = enter_run_mode(&app);
        Ok(with_notice(run, warn))
    } else {
        let _ = set_window_mode(&app, WindowMode::Full);
        Ok(run)
    }
}

/// `run_view`: the open run, if any.
#[tauri::command]
pub(crate) fn run_view(state: tauri::State<'_, AppState>) -> Option<RunView> {
    lock(&state).current()
}

// ---------------------------------------------------------------- results

/// `run_set_status`: Pass / Fail / Blocked / Skip. Core validation errors
/// come back as the error string.
#[tauri::command]
pub(crate) fn run_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    lock(&state).set_status(&step_id, status, input)
}

/// `step_edit`: set a step name from the Quick-run bar or Review.
#[tauri::command]
pub(crate) fn step_edit(state: tauri::State<'_, AppState>, step_id: String, text: String) -> AppResult<RunView> {
    lock(&state).edit_step(&step_id, &text)
}

/// `review_set_status`: correct a status in Review; `notRun` is refused.
#[tauri::command]
pub(crate) fn review_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    lock(&state).correct_status(&step_id, status, input)
}

/// `run_go`: ‹ › navigation.
#[tauri::command]
pub(crate) fn run_go(state: tauri::State<'_, AppState>, index: usize) -> AppResult<RunView> {
    lock(&state).navigate(index)
}

/// `run_retry`: new attempt on the current step.
#[tauri::command]
pub(crate) fn run_retry(state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    lock(&state).retry_step()
}

/// `run_add_step`: add a step after `afterStepId` (or the current step).
/// An ended run is reopened first and the window goes back to the bar.
#[tauri::command]
pub(crate) fn run_add_step(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
    after_step_id: Option<String>,
) -> AppResult<RunView> {
    let (was_active, v) = {
        let mut eng = lock(&state);
        let was_active = eng.current().is_some_and(|r| r.state == "active");
        (was_active, eng.add_step_after(&text, after_step_id.as_deref())?)
    };
    if was_active {
        Ok(v)
    } else {
        let warn = enter_run_mode(&app);
        Ok(with_notice(v, warn))
    }
}

/// `step_delete`: delete a step in Review; the only step left is refused.
#[tauri::command]
pub(crate) fn step_delete(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    lock(&state).delete_step(&step_id)
}

/// `run_delete`: move a run to the OS Trash from Recent runs; returns the new list.
#[tauri::command]
pub(crate) async fn run_delete(app: AppHandle, run_id: String) -> AppResult<Vec<RecentRun>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut runs = lock(&state).delete_run(&run_id)?;
        state.jira.forget(&run_id);
        runs.truncate(10);
        Ok(with_jira_state(&state, runs))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `run_reopen`: continue testing an ended run (Review). Bar mode.
#[tauri::command]
pub(crate) fn run_reopen(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let v = lock(&state).reopen()?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(v, warn))
}

/// `run_stop`: from the bar (`null`) or the Fail panel (the step number).
#[tauri::command]
pub(crate) fn run_stop(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    from_fail_at: Option<usize>,
) -> AppResult<RunView> {
    let v = lock(&state).stop(from_fail_at)?;
    leave_run_mode(&app);
    Ok(v)
}

/// `run_finish`: window back to full mode.
#[tauri::command]
pub(crate) fn run_finish(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let v = lock(&state).finish()?;
    leave_run_mode(&app);
    Ok(v)
}
