//! Settings commands with config levels (spec J5), hotkeys (J4) and the
//! first-launch key check (J-R1 item 1, J-R2 items 6, 7, 10).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{lock, os_user, AppState};
use crate::config::{self, Level, LevelFile, Merged, ProjectConfigView, TrustStore};
use crate::hotkeys;
use crate::jira::token::account;
use crate::session::{AppError, AppResult};
use crate::settings::{self, token_warning, Settings, UserConfigError, SETTINGS_FILE};
use crate::storage::write_file_atomic;

/// Flag file: the first-launch Capture key check was answered.
pub(crate) const KEY_CHECK_FLAG: &str = "key-check-done";
/// Event: the Capture key arrived during the first-launch check.
pub(crate) const HOTKEY_CHECK_EVENT: &str = "hotkey-check";
/// Event: a hotkey for the UI (`{action}`).
pub(crate) const HOTKEY_EVENT: &str = "hotkey";
/// How long `hotkey_suspend` lasts at most.
const SUSPEND_MAX: std::time::Duration = std::time::Duration::from_secs(10);
/// Most bytes of a project file shown in the trust dialog.
const CONTENTS_MAX: usize = 8 * 1024;

/// Every config level and what merging them gave.
#[derive(Debug, Default)]
pub(crate) struct Prefs {
    /// The user file's settings (what Settings writes).
    pub user: Settings,
    /// The user file did not parse: it is not overwritten (J-R2 item 7).
    pub parse_error: Option<UserConfigError>,
    /// Start-up notice about the user file.
    pub load_notice: Option<String>,
    pub cli: Option<LevelFile>,
    pub project: Option<LevelFile>,
    pub trust: TrustStore,
    pub trust_path: PathBuf,
    pub merged: Merged,
}

/// Hotkey registration state.
#[derive(Debug, Default)]
pub(crate) struct Keys {
    /// Actions whose key could not be registered ("Used by another app").
    pub conflicts: BTreeSet<String>,
    pub suspended: bool,
    /// Bumped by each suspend, so an old 10 s timer does nothing.
    pub generation: u64,
    /// Windows: the foreground window before the result menu opened.
    pub previous: Option<isize>,
}

pub(crate) fn prefs(state: &AppState) -> MutexGuard<'_, Prefs> {
    state.prefs.lock().unwrap_or_else(|p| p.into_inner())
}

pub(crate) fn keys(state: &AppState) -> MutexGuard<'_, Keys> {
    state.keys.lock().unwrap_or_else(|p| p.into_inner())
}

impl Prefs {
    /// Read the user file and `--config` at start-up.
    pub(crate) fn load(config_dir: &Path, data_dir: &Path, cli: Option<&Path>) -> Prefs {
        let user = settings::load_user(&config_dir.join(SETTINGS_FILE));
        let trust_path = data_dir.join(config::TRUST_FILE);
        let mut p = Prefs {
            user: user.settings,
            parse_error: user.parse_error,
            load_notice: user.notice,
            cli: cli.and_then(|c| config::read_level(Level::Cli, c)),
            trust: TrustStore::load(&trust_path),
            trust_path,
            ..Prefs::default()
        };
        if let (Some(path), None) = (cli, &p.cli) {
            p.load_notice = Some(format!("{} (--config) could not be read.", path.display()));
        }
        p.merge();
        p
    }

    /// The project file's trust answer now (`None` = not asked yet).
    pub(crate) fn project_trusted(&self) -> Option<bool> {
        let f = self.project.as_ref()?;
        self.trust.answer(&f.path, &f.sha256)
    }

    /// Merge the levels: project (when trusted), then `--config`.
    pub(crate) fn merge(&mut self) {
        let mut levels: Vec<&LevelFile> = Vec::new();
        if let (Some(f), Some(true)) = (&self.project, self.project_trusted()) {
            levels.push(f);
        }
        if let Some(f) = &self.cli {
            levels.push(f);
        }
        self.merged = config::merge(&self.user, &levels);
    }

    /// `configError`: the user file notice and the level notices.
    pub(crate) fn config_error(&self) -> Option<String> {
        let all: Vec<String> = self
            .load_notice
            .iter()
            .cloned()
            .chain(self.merged.notices.iter().cloned())
            .collect();
        (!all.is_empty()).then(|| all.join(" "))
    }
}

/// Apply the merged settings to the engine.
pub(crate) fn apply(state: &AppState) {
    let effective = prefs(state).merged.settings.clone();
    lock(state).set_settings(effective);
}

// ---------------------------------------------------------------- view

/// The Settings screen's data: the merged settings plus view-only fields.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    /// The path the next report would get (AC-M13.R2).
    file_name_preview: String,
    default_output_dir: String,
    default_tester: String,
    version: &'static str,
    config_error: Option<String>,
    user_config_error: Option<UserConfigError>,
    jira_has_token: bool,
    jira_token_warning: Option<String>,
    hotkey_states: BTreeMap<&'static str, String>,
    hotkey_failures: usize,
    first_key_check_done: bool,
    /// Key → path, only for values from a level above the user file.
    sources: BTreeMap<String, String>,
    project_config: Option<ProjectConfigView>,
}

fn contents(text: &str) -> String {
    if text.len() <= CONTENTS_MAX {
        return text.to_string();
    }
    let mut end = CONTENTS_MAX;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Build the settings view.
pub(crate) fn view(state: &AppState) -> AppResult<SettingsView> {
    let (merged, config_error, user_error, project) = {
        let p = prefs(state);
        let project = p.project.as_ref().map(|f| ProjectConfigView {
            path: f.path.display().to_string(),
            trusted: p.project_trusted(),
            ignored_keys: p
                .merged
                .ignored
                .get(&f.path)
                .cloned()
                .unwrap_or_else(|| f.values.keys().filter(|k| !Level::Project.allows(k)).cloned().collect()),
            contents: contents(&f.text),
        });
        (p.merged.clone(), p.config_error(), p.parse_error.clone(), project)
    };
    let (conflicts, failures) = {
        let k = keys(state);
        (k.conflicts.clone(), k.conflicts.len())
    };
    let eng = lock(state);
    let mut settings = eng.settings().clone();
    settings.output_dir = eng.output_root().display().to_string();
    Ok(SettingsView {
        file_name_preview: eng.preview_path()?,
        default_output_dir: eng.results_dir().display().to_string(),
        default_tester: os_user(),
        version: env!("CARGO_PKG_VERSION"),
        config_error,
        user_config_error: user_error,
        jira_has_token: state.jira.has_token(&merged.settings),
        jira_token_warning: token_warning(&settings.jira_token_expiry, crate::jira::flow::today()),
        hotkey_states: hotkeys::states(&settings.hotkeys, &conflicts),
        hotkey_failures: failures,
        first_key_check_done: state.config_dir.join(KEY_CHECK_FLAG).exists(),
        sources: merged.sources,
        project_config: project,
        settings,
    })
}

// ---------------------------------------------------------------- saving

/// Save new user settings, merge, apply. Refused while the user file is
/// broken (J-R2 item 7). Changing the Jira site or email deletes the old
/// keychain entry (J-R2 item 12).
pub(crate) fn save_user(state: &AppState, next: Settings) -> AppResult<SettingsView> {
    let before = {
        let p = prefs(state);
        if let Some(e) = &p.parse_error {
            return Err(AppError::Other(e.refusal()));
        }
        p.merged.settings.clone()
    };
    settings::save(&state.config_dir.join(SETTINGS_FILE), &next)?;
    let after = {
        let mut p = prefs(state);
        p.user = next;
        p.load_notice = None;
        p.merge();
        p.merged.settings.clone()
    };
    forget_old_token(state, &before, &after);
    apply(state);
    view(state)
}

fn forget_old_token(state: &AppState, before: &Settings, after: &Settings) {
    let changed = before.jira_site != after.jira_site || before.jira_email != after.jira_email;
    if changed && !before.jira_site.is_empty() && !before.jira_email.is_empty() {
        if let Err(e) = state
            .jira
            .tokens
            .delete(&account(&before.jira_site, &before.jira_email))
        {
            eprintln!("warning: {e}");
        }
    }
}

/// Change the user settings with `f` and save.
pub(crate) fn update_user(state: &AppState, f: impl FnOnce(&mut Settings)) -> AppResult<SettingsView> {
    let mut next = prefs(state).user.clone();
    f(&mut next);
    save_user(state, next)
}

/// `settings_get`.
#[tauri::command]
pub(crate) fn settings_get(state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    view(&state)
}

/// `settings_set {patch}`: change some settings in the user file. A bad
/// value is refused with `"<field>: <reason>"` and nothing is saved.
#[tauri::command]
pub(crate) fn settings_set(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    patch: serde_json::Value,
) -> AppResult<SettingsView> {
    let (current, old_keys) = {
        let p = prefs(&state);
        if let Some(e) = &p.parse_error {
            return Err(AppError::Other(e.refusal()));
        }
        (p.user.clone(), p.user.hotkeys.clone())
    };
    let mut next = settings::apply_patch(&current, &patch).map_err(|e| AppError::Other(e.to_string()))?;
    if next.jira_site != current.jira_site {
        next.jira_cloud_id.clear();
    }
    let new_keys = next.hotkeys.clone();
    let v = save_user(&state, next)?;
    if new_keys != old_keys {
        hotkeys::unregister_all(&app, &old_keys);
        let failed = hotkeys::register_all(&app, &new_keys);
        keys(&state).conflicts = failed;
        return view(&state);
    }
    Ok(v)
}

/// `settings_reset`: back to the defaults (the UI confirms first). The old
/// file is kept as `testmate.yml.bak`; Jira sign-in details are kept.
#[tauri::command]
pub(crate) fn settings_reset(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    settings::backup(&state.config_dir.join(SETTINGS_FILE))?;
    let (old, keep) = {
        let mut p = prefs(&state);
        p.parse_error = None;
        (p.user.hotkeys.clone(), p.user.clone())
    };
    let next = Settings {
        use_jira: keep.use_jira,
        jira_site: keep.jira_site,
        jira_email: keep.jira_email,
        jira_token_expiry: keep.jira_token_expiry,
        jira_token_kind: keep.jira_token_kind,
        jira_cloud_id: keep.jira_cloud_id,
        ..Settings::default()
    };
    save_user(&state, next)?;
    hotkeys::unregister_all(&app, &old);
    keys(&state).conflicts = hotkeys::register_all(&app, &settings::Hotkeys::default());
    view(&state)
}

// ---------------------------------------------------------------- project file

/// Use `testmate.yml` next to a loaded test-case file, or none.
pub(crate) fn load_project_for(state: &AppState, case_file: &Path) {
    let file = config::project_file_for(case_file).and_then(|p| config::read_level(Level::Project, &p));
    prefs(state).project = file;
    prefs(state).merge();
    apply(state);
}

/// `project_config_trust {path, trust}`: remember the answer for this file
/// and content; trusted values apply at once.
#[tauri::command]
pub(crate) fn project_config_trust(
    state: tauri::State<'_, AppState>,
    path: String,
    trust: bool,
) -> AppResult<SettingsView> {
    {
        let mut p = prefs(&state);
        let (fpath, sha) = match &p.project {
            Some(f) if f.path.display().to_string() == path => (f.path.clone(), f.sha256.clone()),
            _ => return Err(AppError::Other("That settings file is no longer loaded.".into())),
        };
        p.trust.remember(&fpath, &sha, trust);
        p.trust.save(&p.trust_path)?;
        p.merge();
    }
    apply(&state);
    view(&state)
}

// ---------------------------------------------------------------- hotkeys

/// Register the hotkeys at start-up; failures are counted for the Home banner.
pub(crate) fn start_hotkeys(app: &AppHandle) {
    let state = app.state::<AppState>();
    let hk = prefs(&state).merged.settings.hotkeys.clone();
    let failed = hotkeys::register_all(app, &hk);
    keys(&state).conflicts = failed;
}

/// Set one action's key. On a registration failure the old key stays,
/// the row shows `conflict`, and nothing is saved (J-R1 item 8).
fn set_hotkey(app: &AppHandle, state: &AppState, action: &str, accel: &str) -> AppResult<()> {
    let accel = accel.trim();
    let old_set = prefs(state).user.hotkeys.clone();
    let Some(old) = old_set.get(action).map(str::to_string) else {
        return Err(AppError::Other(format!("Unknown hotkey action {action:?}.")));
    };
    if accel == old {
        keys(state).conflicts.remove(action);
        return Ok(());
    }
    if !accel.is_empty() {
        hotkeys::check_new(accel).map_err(AppError::Other)?;
        if !hotkeys::register(app, accel) {
            keys(state).conflicts.insert(action.to_string());
            return Ok(());
        }
    }
    keys(state).conflicts.remove(action);
    let mut next_keys = old_set.clone();
    next_keys.set(action, accel);
    update_user(state, |s| s.hotkeys = next_keys.clone())?;
    if !old.is_empty() {
        hotkeys::release(app, &next_keys, &old);
    }
    Ok(())
}

/// `hotkey_set {action, accelerator}` ("" clears).
#[tauri::command]
pub(crate) fn hotkey_set(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    action: String,
    accelerator: String,
) -> AppResult<SettingsView> {
    set_hotkey(&app, &state, &action, &accelerator)?;
    view(&state)
}

/// `hotkey_alternatives_apply`: ⌘/Ctrl+Alt+Shift+F7–F10 (J-R2 item 10).
#[tauri::command]
pub(crate) fn hotkey_alternatives_apply(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    for (action, key) in hotkeys::ALTERNATIVES {
        set_hotkey(&app, &state, action, key)?;
    }
    view(&state)
}

/// Register the keys again after a suspend.
pub(crate) fn resume_hotkeys(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !std::mem::take(&mut keys(&state).suspended) {
        return;
    }
    let hk = prefs(&state).merged.settings.hotkeys.clone();
    let failed = hotkeys::register_all(app, &hk);
    keys(&state).conflicts = failed;
}

/// `hotkey_suspend {on}`: release the keys while Record listens; ends by
/// itself after 10 s or when the window loses focus (J-R1 item 9).
#[tauri::command]
pub(crate) fn hotkey_suspend(app: AppHandle, state: tauri::State<'_, AppState>, on: bool) {
    if !on {
        resume_hotkeys(&app);
        return;
    }
    let generation = {
        let mut k = keys(&state);
        k.suspended = true;
        k.generation += 1;
        k.generation
    };
    hotkeys::unregister_all(&app, &prefs(&state).merged.settings.hotkeys);
    std::thread::spawn(move || {
        std::thread::sleep(SUSPEND_MAX);
        let state = app.state::<AppState>();
        if keys(&state).generation == generation {
            resume_hotkeys(&app);
        }
    });
}

/// `first_key_check_done`: the first-launch key check was answered.
#[tauri::command]
pub(crate) fn first_key_check_done(state: tauri::State<'_, AppState>) -> AppResult<()> {
    write_file_atomic(&state.config_dir.join(KEY_CHECK_FLAG), b"1\n", true)?;
    Ok(())
}

/// True while the first-launch key check waits for the Capture key: the
/// key then only emits `hotkey-check` (J-R2 item 10). A run in progress
/// always captures, so a missing answer never blocks capture.
pub(crate) fn key_check_pending(state: &AppState) -> bool {
    !state.config_dir.join(KEY_CHECK_FLAG).exists() && lock(state).recording_run().is_none()
}

/// Send a hotkey action to the UI.
pub(crate) fn emit_action(app: &AppHandle, action: &str) {
    let _ = app.emit(HOTKEY_EVENT, serde_json::json!({ "action": action }));
}

/// Emit the first-launch check answer.
pub(crate) fn emit_key_check(app: &AppHandle) {
    let _ = app.emit(HOTKEY_CHECK_EVENT, serde_json::json!({ "ok": true }));
}

/// `bar_release_focus`: Esc in result-menu mode hands focus back to the app
/// under test. Best effort; never an error.
#[tauri::command]
pub(crate) fn bar_release_focus(app: AppHandle, state: tauri::State<'_, AppState>) {
    let previous = keys(&state).previous.take();
    std::thread::spawn(move || hotkeys::focus::release(&app, previous));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_are_capped_at_8_kb() {
        assert_eq!(contents("a: 1\n"), "a: 1\n");
        let long = "é".repeat(5000);
        let c = contents(&long);
        assert!(c.ends_with('…'));
        assert!(c.len() <= CONTENTS_MAX + '…'.len_utf8());
    }

    #[test]
    fn prefs_keep_a_broken_user_file_and_merge_cli() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(SETTINGS_FILE), "theme: dark\nstamp: [x\n").unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(&cli, "stamp: true\nhotkeys: {capture: F1}\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        let e = p.parse_error.as_ref().unwrap();
        assert_eq!(e.line, Some(2));
        assert!(e.refusal().starts_with("settings: Fix line 2 in "), "{}", e.refusal());
        assert!(p.merged.settings.stamp, "--config still applies");
        assert_eq!(p.merged.sources["stamp"], cli.display().to_string());
        assert!(p.config_error().is_some());
    }

    #[test]
    fn untrusted_project_values_do_not_apply() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join(SETTINGS_FILE);
        std::fs::write(&proj, "stamp: true\nuseJira: true\n").unwrap();
        let mut p = Prefs::load(&dir.path().join("cfg"), dir.path(), None);
        p.project = config::read_level(Level::Project, &proj);
        p.merge();
        assert_eq!(p.project_trusted(), None);
        assert!(!p.merged.settings.stamp, "not before the tester trusts it");
        let (path, sha) = {
            let f = p.project.as_ref().unwrap();
            (f.path.clone(), f.sha256.clone())
        };
        p.trust.remember(&path, &sha, true);
        p.merge();
        assert!(p.merged.settings.stamp);
        assert!(!p.merged.settings.use_jira, "jira never from a project file");
    }
}
