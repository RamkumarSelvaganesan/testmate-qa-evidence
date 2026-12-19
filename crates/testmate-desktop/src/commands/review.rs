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

/// `export_run` (M8): first with `false`; after the Not run prompt with `true`.
#[tauri::command]
pub(crate) async fn export_run(app: AppHandle, confirm_not_run: bool) -> AppResult<ExportResult> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = a.state::<AppState>();
        let mut eng = lock(&state);
        eng.export(confirm_not_run)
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
