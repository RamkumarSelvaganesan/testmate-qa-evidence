//! Review, export and Done: thumbnails, removal, export, output folders.

use super::*;

// ---------------------------------------------------------------- review, export, done

/// `evidence_thumb`: PNG data URL, at most 320 px wide.
#[tauri::command]
pub(crate) async fn evidence_thumb(app: AppHandle, evidence_id: String) -> AppResult<String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = lock(&a.state::<AppState>()).image_path(&evidence_id)?;
        crate::session::thumbnail_of(path)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `evidence_preview {evidenceId, maxPx?}`: the image for the full-size
/// viewer as raw bytes (an ArrayBuffer in JS; PNG when it fits, else JPEG),
/// at most `maxPx` (default 2560, 320–4096) on the long side (F13 P2-8).
#[tauri::command]
pub(crate) async fn evidence_preview(
    app: AppHandle,
    evidence_id: String,
    max_px: Option<u32>,
) -> AppResult<tauri::ipc::Response> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = lock(&a.state::<AppState>()).image_path(&evidence_id)?;
        let bytes = crate::session::preview_of(path, max_px.unwrap_or(2560).clamp(320, 4096))?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `evidence_remove`: remove an image (Review); the file stays.
#[tauri::command]
pub(crate) fn evidence_remove(state: tauri::State<'_, AppState>, evidence_id: String) -> AppResult<RunView> {
    lock(&state).remove_image(&evidence_id)
}

/// `evidence_restore {evidenceId}`: put a removed image back (E6).
#[tauri::command]
pub(crate) fn evidence_restore(state: tauri::State<'_, AppState>, evidence_id: String) -> AppResult<RunView> {
    lock(&state).restore_image(&evidence_id)
}

/// `step_restore {stepId}`: put a deleted step back (E6).
#[tauri::command]
pub(crate) fn step_restore(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    lock(&state).restore_step(&step_id)
}

/// `export_run` (M8): first with `false`; after the Not run prompt with
/// `true`. `confirmAgents` is the tester's Export anyway for results from
/// AI apps that are not confirmed (FD-24); only this window sends it.
#[tauri::command]
pub(crate) async fn export_run(
    app: AppHandle,
    confirm_not_run: bool,
    confirm_agents: Option<bool>,
) -> AppResult<crate::session::UiExport> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut eng = lock(&state);
        eng.export_ui(confirm_not_run, confirm_agents.unwrap_or(false))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `export_trash_answer {exportId, choice}`: the answer to an export's
/// trash prompt (E3); returns the final export result.
#[tauri::command]
pub(crate) async fn export_trash_answer(app: AppHandle, export_id: String, choice: String) -> AppResult<ExportResult> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut eng = lock(&state);
        eng.export_trash_answer(&export_id, &choice)
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `open_output {what}`: `report` / `folder` of the last export, or `results`
/// (the output folder from Settings), in the OS.
#[tauri::command]
pub(crate) fn open_output(app: AppHandle, state: tauri::State<'_, AppState>, what: String) -> AppResult<()> {
    let target = if what == "results" {
        // Settings → "Open folder": the output folder, created if needed.
        let root = lock(&state).output_root();
        std::fs::create_dir_all(&root).map_err(|e| AppError::Other(format!("{}: {e}", root.display())))?;
        root
    } else if what == "docx" || what == "pdf" {
        // F14-7: Done's Open Word / Open PDF.
        lock(&state).output_file_of_current(&what)?
    } else {
        let (folder, report) = lock(&state).output_of_current()?;
        if what == "report" {
            report
        } else {
            folder
        }
    };
    app.opener()
        .open_path(target.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(format!("{}: {e}", target.display())))
}

/// `retest_start {build?}`: a new run linked to this one, straight into the
/// bar. The UI asks for the build first (F16-7, P2-4), so Cancel creates nothing.
#[tauri::command]
pub(crate) fn retest_start(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    build: Option<String>,
) -> AppResult<RunView> {
    let run = lock(&state).retest(build)?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `retest_info`: what the open run retests, or null (F16-3, P2-1).
#[tauri::command]
pub(crate) fn retest_info(state: tauri::State<'_, AppState>) -> AppResult<Option<crate::session::RetestInfo>> {
    lock(&state).retest_info()
}

/// `go_home`: drop the open run from memory (files stay), full window.
#[tauri::command]
pub(crate) fn go_home(app: AppHandle, state: tauri::State<'_, AppState>) {
    lock(&state).close();
    leave_run_mode(&app);
}

// ---------------------------------------------------------------- AI app results (FD-21, FD-22)

/// The proof that a call came from the tester's own window. Only this
/// module can make one (the field is private), and only the Tauri commands
/// below do; no MCP tool, and nothing in `mcp/`, can reach
/// [`crate::session::Engine::decide_result`] without it (FD-21).
pub(crate) struct HumanOnly(());

impl HumanOnly {
    fn from_ui() -> HumanOnly {
        HumanOnly(())
    }

    /// Tests stand in for the tester's window.
    #[cfg(test)]
    pub(crate) fn for_tests() -> HumanOnly {
        HumanOnly(())
    }

    /// The debug-only headless app of `tests/mcp_harness_writes.rs` stands
    /// in for the tester's window on its stdin (release builds don't have
    /// it, S2).
    #[cfg(debug_assertions)]
    pub(crate) fn for_test_app() -> HumanOnly {
        HumanOnly(())
    }
}

fn decide(state: &AppState, step_id: &str, d: crate::session::Decision) -> AppResult<RunView> {
    lock(state).decide_result(step_id, d, &HumanOnly::from_ui())
}

/// `review_confirm {stepId}`: the tester confirms an AI app's result.
#[tauri::command]
pub(crate) fn review_confirm(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    decide(&state, &step_id, crate::session::Decision::Confirm)
}

/// `review_reject {stepId}`: the step gets back the result it had before
/// AI apps set it.
#[tauri::command]
pub(crate) fn review_reject(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    decide(&state, &step_id, crate::session::Decision::Reject)
}

/// `review_unreject {stepId}`: Undo in the 8 s toast; the AI result is
/// back, not confirmed.
#[tauri::command]
pub(crate) fn review_unreject(state: tauri::State<'_, AppState>, step_id: String) -> AppResult<RunView> {
    decide(&state, &step_id, crate::session::Decision::Unreject)
}

/// `review_confirm_all {stepIds}`: "Confirm all…" after the list was shown.
#[tauri::command]
pub(crate) fn review_confirm_all(state: tauri::State<'_, AppState>, step_ids: Vec<String>) -> AppResult<RunView> {
    lock(&state).confirm_all(&step_ids, &HumanOnly::from_ui())
}
