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

/// `evidence_remove`: remove an image (Review); the file stays.
#[tauri::command]
pub(crate) fn evidence_remove(state: tauri::State<'_, AppState>, evidence_id: String) -> AppResult<RunView> {
    lock(&state).remove_image(&evidence_id)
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

/// `open_output {what}`: `report` / `folder` of the last export, or `results`
/// (the output folder from Settings), in the OS.
#[tauri::command]
pub(crate) fn open_output(app: AppHandle, state: tauri::State<'_, AppState>, what: String) -> AppResult<()> {
    let target = if what == "results" {
        // Settings → "Open folder": the output folder, created if needed.
        let root = lock(&state).output_root();
        std::fs::create_dir_all(&root).map_err(|e| AppError::Other(format!("{}: {e}", root.display())))?;
        root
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

/// `retest_start`: a new run linked to this one, straight into the bar.
#[tauri::command]
pub(crate) fn retest_start(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<RunView> {
    let run = lock(&state).retest()?;
    let warn = enter_run_mode(&app);
    Ok(with_notice(run, warn))
}

/// `go_home`: drop the open run from memory (files stay), full window.
#[tauri::command]
pub(crate) fn go_home(app: AppHandle, state: tauri::State<'_, AppState>) {
    lock(&state).close();
    leave_run_mode(&app);
}
