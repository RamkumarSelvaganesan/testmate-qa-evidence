//! Run setup and step results: import, start, resume, status, navigation.

use super::*;

// ---------------------------------------------------------------- run setup

/// The file the tester last picked in `import_open`, so the column-mapping
/// dialog can read it again without a second file dialog (EC-2.04).
static LAST_PICKED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// The path to import: the last picked file when a mapping is given, else
/// the native file dialog's choice (`None` = cancelled).
fn import_path(a: &AppHandle, mapping: Option<&testmate_core::import::ColumnMapping>) -> AppResult<Option<PathBuf>> {
    let mut last = LAST_PICKED.lock().unwrap_or_else(|e| e.into_inner());
    if mapping.is_some() {
        return match last.clone() {
            Some(p) => Ok(Some(p)),
            None => Err(AppError::Other("Open the test case file again.".into())),
        };
    }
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
    *last = Some(path.clone());
    Ok(Some(path))
}

/// `import_open {mapping?}`: native file dialog (in Rust), then import (M1).
/// `None` = cancelled. With `mapping` (`{title, step, sheet?}` from the
/// column-mapping dialog, EC-2.04) the last picked file is read again with
/// those headers as Title and Step, and no dialog opens.
#[tauri::command]
pub(crate) async fn import_open(
    app: AppHandle,
    mapping: Option<testmate_core::import::ColumnMapping>,
) -> AppResult<Option<ImportView>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = import_path(&a, mapping.as_ref())? else {
            return Ok(None);
        };
        // Read and parse before taking the lock: a slow drive must not
        // hold up every other command (F03-9).
        let (name, report) = Engine::parse_file_mapped(&path, mapping.as_ref())?;
        let state = a.state::<AppState>();
        let view = lock(&state).set_import(name, report);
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
    write_samples(&dir)?;
    let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
    Ok(dir.display().to_string())
}

/// Write the sample files that are missing; a sample the tester edited is
/// never overwritten (E13).
pub(crate) fn write_samples(dir: &std::path::Path) -> AppResult<()> {
    for (name, text) in [("TC-014.csv", SAMPLE_CSV), ("TC-014.txt", SAMPLE_TXT)] {
        let path = dir.join(name);
        if !path.exists() {
            write_file_atomic(&path, text.as_bytes(), true)?;
        }
    }
    Ok(())
}

/// `run_setup_defaults {caseId?, quick?, requestId?}`: Run setup starts clean
/// for each run (U1): the case's own title and Jira key; tester from
/// Settings, else the last run; base URL and browser from the last run of
/// the same file, else a trusted testmate.yml (F05-2, F05-14); the OS,
/// screen and locale the report will carry (F05-13). `caseId` and
/// `requestId` come back so the UI can drop a stale answer (F05-6).
#[tauri::command]
pub(crate) fn run_setup_defaults(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    case_id: Option<String>,
    quick: Option<bool>,
    request_id: Option<u64>,
) -> AppResult<crate::session::SetupDefaults> {
    let req = crate::session::DefaultsRequest {
        case_id,
        quick,
        request_id,
        screen: window_screen(&app),
    };
    lock(&state).setup_defaults_for(&req)
}

/// The main window's monitor (else the primary one) as `1512×982 @2x` (F05-13).
fn window_screen(app: &AppHandle) -> Option<String> {
    let m = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let size = m.size();
    Some(crate::session::screen_text(size.width, size.height, m.scale_factor()))
}

/// `limits`: the E8 table, for the UI's counters.
#[tauri::command]
pub(crate) fn limits() -> std::collections::BTreeMap<&'static str, usize> {
    testmate_core::limits::table()
}

/// `draft_save {stepId, status, text, category?}`: keep panel text (U3).
#[tauri::command]
pub(crate) fn draft_save(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    text: String,
    category: Option<String>,
) -> AppResult<()> {
    let status = parse_status(&status)?;
    lock(&state).save_draft(&step_id, status, &text, category.as_deref().and_then(parse_category))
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
    let mut env = env.unwrap_or_default();
    if env.screen.trim().is_empty() {
        env.screen = window_screen(&app).unwrap_or_default();
    }
    let req = StartRequest {
        case_id,
        tester: tester.unwrap_or_default(),
        env,
        jira_key,
        title,
    };
    let run = lock(&state).start(req)?;
    // F20-5: the project file for this run (none for a Quick run).
    crate::prefs::bind_run(&state, &run.run_id.to_string(), run.quick);
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `run_resume`: open a run from Recent runs; the bar if active, else full.
#[tauri::command]
pub(crate) fn run_resume(app: AppHandle, state: tauri::State<'_, AppState>, run_id: String) -> AppResult<RunView> {
    let run = lock(&state).open(&run_id)?;
    // F20-5: the project file this run used, not the one loaded now.
    crate::prefs::use_run_project(&state, &run_id);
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

/// `run_notice_dismiss {runId}`: the tester pressed OK on the restore
/// notice; later views of the run carry none (F12-3, P2-3).
#[tauri::command]
pub(crate) fn run_notice_dismiss(state: tauri::State<'_, AppState>, run_id: String) {
    lock(&state).dismiss_notice(&run_id);
}

/// `run_show_folder {runId}`: open a run's live folder (its screenshots and
/// save file), for a run that can't be opened (F12-1).
#[tauri::command]
pub(crate) fn run_show_folder(app: AppHandle, state: tauri::State<'_, AppState>, run_id: String) -> AppResult<()> {
    let dir = lock(&state).run_folder(&run_id)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| {
            eprintln!("{}: {e}", dir.display());
            AppError::Other("Couldn't open the run's folder.".into())
        })
}

// ---------------------------------------------------------------- results

/// `run_set_status`: Pass / Fail / Blocked / Skip. Core validation errors
/// come back as the error string. F09-2: `expectStatus` is the status the
/// bar showed (a different one now refuses: "The step changed; nothing was
/// marked."); the same result again records nothing (`markUnchanged`).
/// `advance: true` moves to the next Not run step when the mark was
/// recorded (no separate `run_go`). A re-mark changes the result in place
/// ("Changed during run"); only `run_retry` adds an attempt.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
    expect_status: Option<String>,
    advance: Option<bool>,
    severity: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    // F10-16: optional, Fail only (dropped for other statuses).
    let severity = crate::session::parse_severity(severity.as_deref())?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    let opts = crate::session::MarkOptions {
        expect_status: expect_status.as_deref().map(parse_status).transpose()?,
        advance: advance.unwrap_or(false),
    };
    lock(&state).mark_with(&step_id, status, input, severity, &opts)
}

/// `run_undo_mark {stepId}`: take back the last mark of this step (F09-1):
/// result, actual text, change line and draft come back, and the cursor
/// returns to the step. Refused with "Nothing to undo" once anything else
/// changed results (retry, Review, stop, finish).
#[tauri::command]
pub(crate) fn run_undo_mark(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    lock(&state).undo_mark(&step_id)
}

/// `step_edit`: set a step name from the Quick-run bar or Review.
#[tauri::command]
pub(crate) fn step_edit(state: tauri::State<'_, AppState>, step_id: String, text: String) -> AppResult<RunView> {
    lock(&state).edit_step(&step_id, &text)
}

/// `review_set_status`: correct a status in Review; `notRun` is refused.
/// `reviewReason` is required when a Fail, Blocked or Not run step becomes
/// Pass or Skipped (a Skipped `reason` also counts) (F13-2, P2-5). The same
/// status and text again records nothing (`markUnchanged`, P2-1).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn review_set_status(
    state: tauri::State<'_, AppState>,
    step_id: String,
    status: String,
    actual: Option<String>,
    reason: Option<String>,
    category: Option<String>,
    review_reason: Option<String>,
) -> AppResult<RunView> {
    let status = parse_status(&status)?;
    let input = ResultInput {
        actual,
        blocked_category: category.as_deref().and_then(parse_category),
        reason,
    };
    lock(&state).correct_status(&step_id, status, input, review_reason)
}

/// `run_override {result, reason}`: set the overall result by hand in
/// Review with a reason (EC-7.03): `passed`, `failed`, `blocked`,
/// `incomplete`; `null` clears it. Only after the run ended; Passed is
/// refused while a step is Fail. Reopening the run clears it.
#[tauri::command]
pub(crate) fn run_override(
    state: tauri::State<'_, AppState>,
    result: Option<String>,
    reason: Option<String>,
) -> AppResult<RunView> {
    let result = match result.as_deref() {
        None => None,
        Some(w) => Some(
            [
                testmate_core::model::OverallResult::Passed,
                testmate_core::model::OverallResult::Failed,
                testmate_core::model::OverallResult::Blocked,
                testmate_core::model::OverallResult::Incomplete,
            ]
            .into_iter()
            .find(|r| crate::session::overall_word(*r) == w)
            .ok_or_else(|| AppError::Other(format!("unknown result {w}")))?,
        ),
    };
    lock(&state).override_overall(result, reason.as_deref().unwrap_or(""))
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
/// Errors are `<code>: <text>` (`open`, `busy`, `queued`, `trash`, `partial`;
/// see `DeleteError`). The checks run under the engine lock and take the
/// run's busy guard; the Trash moves run without the lock (F02-13).
#[tauri::command]
pub(crate) async fn run_delete(app: AppHandle, run_id: String) -> AppResult<Vec<RecentRun>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let plan = lock(&state).prepare_delete(&run_id)?;
        let run_id = plan.run_id.clone();
        // P2-7: checked with the guard held, so no upload of the run can
        // start (and queue it) in between.
        if state.jira.queue().items.iter().any(|i| i.run_id == run_id) {
            return Err(AppError::Delete(DeleteError::Queued));
        }
        let moved = plan.run();
        if !matches!(moved, Err(DeleteError::Trash { .. })) {
            state.jira.forget(&run_id);
        }
        moved.map_err(AppError::Delete)?;
        let mut runs = lock(&state).list_runs();
        runs.truncate(10);
        Ok(with_jira_state(&state, runs))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `runs_all`: every run on disk, newest first, for Home's "Show all runs"
/// (F02-4). Same rows as `app_state.recentRuns`, without the cap of 10.
#[tauri::command]
pub(crate) async fn runs_all(app: AppHandle) -> AppResult<Vec<RecentRun>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let runs = lock(&state).list_runs();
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

/// `run_finish {capturedUnmarked?}`: window back to full mode.
/// `capturedUnmarked: "pass"` marks steps with a screenshot and no result
/// Passed first; `"leave"` (the default) keeps them Not run (F04-8).
#[tauri::command]
pub(crate) fn run_finish(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    captured_unmarked: Option<String>,
) -> AppResult<RunView> {
    let choice = match captured_unmarked.as_deref() {
        None | Some("leave") => crate::session::CapturedUnmarked::Leave,
        Some("pass") => crate::session::CapturedUnmarked::Pass,
        Some(other) => return Err(AppError::Other(format!("unknown capturedUnmarked: {other}"))),
    };
    let v = lock(&state).finish_with(choice)?;
    leave_run_mode(&app);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E13-1 ★: Open samples writes only missing files; an edited sample is
    /// never overwritten.
    #[test]
    fn samples_are_written_only_when_missing_e13_1() {
        let dir = tempfile::tempdir().unwrap();
        write_samples(dir.path()).unwrap();
        let csv = dir.path().join("TC-014.csv");
        assert_eq!(std::fs::read_to_string(&csv).unwrap(), SAMPLE_CSV);
        std::fs::write(&csv, "edited").unwrap();
        std::fs::remove_file(dir.path().join("TC-014.txt")).unwrap();
        write_samples(dir.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&csv).unwrap(), "edited");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("TC-014.txt")).unwrap(),
            SAMPLE_TXT
        );
    }
}
