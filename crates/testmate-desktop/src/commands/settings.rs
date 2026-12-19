//! Settings commands that need the OS (the rest are in `prefs.rs`).

use super::*;

// ---------------------------------------------------------------- settings (see prefs.rs)

/// `pick_folder`: the OS folder picker, run in Rust. `None` = cancelled.
#[tauri::command]
pub(crate) async fn pick_folder(app: AppHandle) -> AppResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let picked = app.dialog().file().set_title("Save reports to").blocking_pick_folder();
        match picked {
            None => Ok(None),
            Some(fp) => fp
                .into_path()
                .map(|p| Some(p.display().to_string()))
                .map_err(|e| AppError::Other(e.to_string())),
        }
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}
