//! API evidence (spec I): browser connection, calls, the bundled extension.

use super::*;

// ------------------------------------------------- API evidence (spec I)

type HubState<'a> = tauri::State<'a, std::sync::Arc<crate::nm::Hub>>;

fn home_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path().home_dir().map_err(|e| AppError::Other(e.to_string()))
}

/// The bundled extension folder (a Tauri resource; the repo copy in dev builds).
pub(crate) fn bundled_extension(app: &AppHandle) -> PathBuf {
    let res = app
        .path()
        .resource_dir()
        .map(|d| d.join("extension"))
        .unwrap_or_default();
    if res.join("manifest.json").exists() {
        return res;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extension")
}

/// The tester's extension folder.
pub(crate) fn extension_dir(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(crate::ext::install_dir(&home_dir(app)?))
}

/// `api_status`: connection and recording state for the Fail panel.
#[tauri::command]
pub(crate) fn api_status(state: tauri::State<'_, AppState>, hub: HubState<'_>) -> crate::nm::ApiStatus {
    let (style, now) = {
        let e = lock(&state);
        (e.style(), e.now())
    };
    hub.status(&style, now.utc_offset_min)
}

/// `api_calls {query}`: recent failures then the latest calls, or the matches.
#[tauri::command]
pub(crate) fn api_calls(
    state: tauri::State<'_, AppState>,
    hub: HubState<'_>,
    query: Option<String>,
) -> Vec<crate::nm::CallView> {
    let (style, now) = {
        let e = lock(&state);
        (e.style(), e.now())
    };
    hub.calls(query.as_deref().unwrap_or(""), &style, now.utc_offset_min)
}

/// `api_call {id}`: one call, masked, for the preview.
#[tauri::command]
pub(crate) fn api_call(hub: HubState<'_>, id: String) -> AppResult<serde_json::Value> {
    hub.call(&id)
        .ok_or_else(|| AppError::Other("That call is no longer in the buffer.".into()))
}

/// `api_console`: the run's console entries for the include choice (F11-7).
#[tauri::command]
pub(crate) fn api_console(state: tauri::State<'_, AppState>, hub: HubState<'_>) -> Vec<crate::nm::ConsoleView> {
    let (style, now) = {
        let e = lock(&state);
        (e.style(), e.now())
    };
    hub.console_list(&style, now.utc_offset_min)
}

/// `api_attach {stepId, callIds, console, consoleIds}`: save the calls (and
/// the console excerpt) as evidence of the step. `consoleIds` = the entries
/// the tester ticked (F11-7); an empty list attaches no console file.
#[tauri::command]
pub(crate) fn api_attach(
    state: tauri::State<'_, AppState>,
    hub: HubState<'_>,
    step_id: String,
    call_ids: Vec<String>,
    console: Option<bool>,
    console_ids: Option<Vec<String>>,
) -> AppResult<RunView> {
    let (calls, ring) = hub.take_for_attach(&call_ids);
    if calls.len() < call_ids.len() {
        return Err(AppError::Other(
            "Some calls are no longer in the buffer (it keeps the last 500). Pick them again.".into(),
        ));
    }
    let with_console = match &console_ids {
        Some(ids) => !ids.is_empty(),
        None => console.unwrap_or(false),
    };
    lock(&state).attach_api_picked(&step_id, &calls, with_console.then_some(&ring), console_ids.as_deref())
}

/// `browsers_list`: Settings → API evidence.
#[tauri::command]
pub(crate) fn browsers_list(app: AppHandle, hub: HubState<'_>) -> AppResult<Vec<crate::nm::BrowserView>> {
    let installed = crate::ext::version_of(&extension_dir(&app)?).is_some();
    Ok(hub.browsers(installed))
}

/// `browser_test {id}`: a ping to the extension; the answer text.
#[tauri::command]
pub(crate) async fn browser_test(hub: HubState<'_>, id: String) -> AppResult<String> {
    let hub = std::sync::Arc::clone(&hub);
    hub.test(&id).await.map_err(AppError::Other)
}

/// `browser_disconnect {id}`: stop and refuse that browser until restart.
#[tauri::command]
pub(crate) fn browser_disconnect(
    app: AppHandle,
    hub: HubState<'_>,
    id: String,
) -> AppResult<Vec<crate::nm::BrowserView>> {
    hub.disconnect(&id);
    browsers_list(app, hub)
}

/// `extension_install`: copy the bundled extension to the fixed folder.
#[tauri::command]
pub(crate) fn extension_install(app: AppHandle) -> AppResult<crate::ext::InstallResult> {
    crate::ext::install(&bundled_extension(&app), &extension_dir(&app)?, false).map_err(AppError::Other)
}

/// `extension_status`: installed version and whether start-up refreshed it.
#[tauri::command]
pub(crate) fn extension_status(app: AppHandle) -> AppResult<crate::ext::ExtensionStatus> {
    Ok(crate::ext::status(&bundled_extension(&app), &extension_dir(&app)?))
}
