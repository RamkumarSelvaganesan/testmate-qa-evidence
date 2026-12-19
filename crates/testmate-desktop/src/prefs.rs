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
use crate::session::{AppError, AppResult};
use crate::settings::{self, token_warning, Dropped, Settings, UserConfigError, SETTINGS_FILE};
use crate::storage::write_file_atomic;

/// Flag file: the first-launch Capture key check was answered.
pub(crate) const KEY_CHECK_FLAG: &str = "key-check-done";
/// Event: the Capture key arrived during the first-launch check.
pub(crate) const HOTKEY_CHECK_EVENT: &str = "hotkey-check";
/// Event: a hotkey for the UI (`{action}`).
pub(crate) const HOTKEY_EVENT: &str = "hotkey";
/// How long `hotkey_suspend` lasts at most.
const SUSPEND_MAX: std::time::Duration = std::time::Duration::from_secs(10);
/// Flag file: the unknown keys already shown once (E12).
const UNKNOWN_SEEN: &str = "unknown-keys-seen";
/// `--config` notices the tester closed, per file SHA-256 (F20-13): a
/// notice about a file only IT can fix stays closed until the file changes.
const CLI_DISMISSED: &str = "config-notices-closed";
/// The project file each run used (F20-5): run id → path and SHA-256, in
/// the app data folder, so Resume and later exports use the same level.
const RUN_PROJECTS: &str = "run-projects.json";

/// Which project file the Settings in force come from (F20-5).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum RunLevel {
    /// The loaded test-case file's `testmate.yml` (Run setup, a new run).
    #[default]
    Import,
    /// A Quick run: no project file, whatever file is loaded.
    Quick,
    /// A resumed run: the file that run used (read again), or none.
    Resumed(Option<LevelFile>),
}

/// Every config level and what merging them gave.
#[derive(Debug, Default)]
pub(crate) struct Prefs {
    /// The user file's settings (what Settings writes).
    pub user: Settings,
    /// The user file did not parse: it is not overwritten (J-R2 item 7).
    pub parse_error: Option<UserConfigError>,
    /// Start-up notice about the user file.
    pub load_notice: Option<String>,
    /// The `--config` path as given (absolute), even when it can't be read.
    pub cli_path: Option<PathBuf>,
    pub cli: Option<LevelFile>,
    pub project: Option<LevelFile>,
    pub trust: TrustStore,
    pub trust_path: PathBuf,
    pub merged: Merged,
    /// The user file's path.
    pub user_path: PathBuf,
    /// Values dropped from the user file at load (E1).
    pub dropped: Vec<Dropped>,
    /// Stored hotkeys cleared at load (E2, K-R3 UX 2).
    pub hk: hotkeys::Sanitized,
    /// The timestamped copy of the user file made because of a drop.
    pub bak: Option<PathBuf>,
    /// Unknown keys to show once (E12).
    pub unknown_keys: Vec<String>,
    /// A damaged trust file was moved here (E5).
    pub trust_bak: Option<PathBuf>,
    /// Notices the tester closed this session.
    pub dismissed: BTreeSet<String>,
    /// The app's config folder (flag files).
    pub config_dir: PathBuf,
    /// The home folder, for `~/` in a shared file's output folder.
    pub home: Option<PathBuf>,
    /// The project file the Settings in force use (F20-5).
    pub run_level: RunLevel,
    /// Bumped by each `load_project_for` (F20-2: ask again on a new load).
    pub load_id: u64,
}

/// One Settings / Home notice (contract K: `notices`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Notice {
    pub id: String,
    /// `dropped`, `droppedShared`, `hkDup`, `hkMigrated`, `queueLost`,
    /// `tokenUnused`, `unknownKeys`, `cliConfigError`, `cliUserOnly`, `cliUnknown` or `projectUnknown`.
    pub kind: &'static str,
    pub text: String,
    pub actions: Vec<NoticeAction>,
}

/// A button on a notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NoticeAction {
    /// `remove`, `showFile`, `setKey`, `removeToken` or `dismiss`.
    pub id: &'static str,
    pub label: String,
    /// For `setKey`: the hotkey action to record (`capture`, `pass`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<&'static str>,
}

fn action(id: &'static str, label: impl Into<String>) -> NoticeAction {
    NoticeAction {
        id,
        label: label.into(),
        action: None,
    }
}

/// "Set key" for one hotkey action: the UI opens Record for `action`.
fn set_key(hotkey_action: &'static str, label: impl Into<String>) -> NoticeAction {
    NoticeAction {
        action: Some(hotkey_action),
        ..action("setKey", label)
    }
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
        let user_path = config_dir.join(SETTINGS_FILE);
        let user = settings::load_user(&user_path);
        let trust_path = data_dir.join(config::TRUST_FILE);
        let (trust, trust_bak) = TrustStore::load_checked(&trust_path);
        let unknown_keys: Vec<String> = user.settings.extra.keys().cloned().collect();
        let seen = std::fs::read_to_string(config_dir.join(UNKNOWN_SEEN)).unwrap_or_default();
        let mut p = Prefs {
            user: user.settings,
            parse_error: user.parse_error,
            load_notice: user.notice,
            cli_path: cli.map(Path::to_path_buf),
            cli: cli.and_then(|c| config::read_level(Level::Cli, c)),
            trust,
            trust_path,
            trust_bak,
            user_path,
            dropped: user.dropped,
            hk: user.hotkeys,
            config_dir: config_dir.to_path_buf(),
            home: config::home_dir(),
            ..Prefs::default()
        };
        p.dismissed.extend(p.cli_closed());
        if !unknown_keys.is_empty() && seen.trim() != unknown_keys.join(",") {
            // Shown once (E12): remembered at once, so the next start is quiet.
            let _ = write_file_atomic(&config_dir.join(UNKNOWN_SEEN), unknown_keys.join(",").as_bytes(), true);
            p.unknown_keys = unknown_keys;
        }
        if p.has_drops() {
            // E1: a copy before anything can overwrite the file.
            p.bak = settings::backup(&p.user_path).ok().flatten();
        }
        p.merge();
        p
    }

    fn has_drops(&self) -> bool {
        !self.dropped.is_empty() || !self.hk.migrated.is_empty() || !self.hk.duplicates.is_empty()
    }

    /// Save new user settings and merge (E1, K-R3 rule 3). Refused only
    /// while the file has a YAML syntax error. The first save after a
    /// dropped value keeps a timestamped `.bak` first.
    pub(crate) fn save_user_file(&mut self, next: Settings) -> AppResult<()> {
        if let Some(e) = &self.parse_error {
            return Err(AppError::Other(e.refusal()));
        }
        settings::validate(&next).map_err(|e| AppError::Other(e.to_string()))?;
        if self.has_drops() && self.bak.is_none() {
            self.bak = settings::backup(&self.user_path)?;
        }
        settings::save(&self.user_path, &next)?;
        self.user = next;
        self.load_notice = None;
        self.merge();
        Ok(())
    }

    /// The notices for Settings and Home (contract K).
    pub(crate) fn notices(&self) -> Vec<Notice> {
        let user_file = self.user_path.display().to_string();
        let bak = self
            .bak
            .as_ref()
            .map_or_else(|| user_file.clone(), |b| b.display().to_string());
        let mut out = Vec::new();
        for d in &self.dropped {
            let at = d.line.map(|n| format!(", line {n},")).unwrap_or_default();
            out.push(Notice {
                id: format!("dropped:{}", d.key),
                kind: "dropped",
                text: format!(
                    "{} in {user_file}{at} wasn't valid, so the default is used. A copy is in {bak}.",
                    config::label(&d.key)
                ),
                actions: vec![action("remove", "Remove it"), action("showFile", "Show file")],
            });
        }
        for d in &self.merged.dropped {
            out.push(Notice {
                id: format!("droppedShared:{}:{}", d.path.display(), d.key),
                kind: "droppedShared",
                text: shared_drop_text(d),
                actions: vec![action("showFile", "Show file"), action("dismiss", "OK")],
            });
        }
        for (a, kept, key) in self.hk_dups() {
            let key = hotkeys::parse(key).map_or_else(|_| key.clone(), |sc| hotkeys::display(&sc));
            let (an, bn) = (hotkeys::label(a), hotkeys::label(kept));
            out.push(Notice {
                id: format!("hkDup:{a}"),
                kind: "hkDup",
                text: format!("{an} and {bn} had the same key ({key}). {bn} keeps it."),
                actions: vec![set_key(a, format!("Set a key for {an}"))],
            });
        }
        for (a, key) in &self.hk.migrated {
            let key = hotkeys::parse(key).map_or_else(|_| key.clone(), |sc| hotkeys::display(&sc));
            out.push(Notice {
                id: format!("hkMigrated:{a}"),
                kind: "hkMigrated",
                text: format!(
                    "Your key for {} ({key}) can't be used any more.",
                    hotkeys::label(a).to_lowercase()
                ),
                actions: vec![set_key(a, "Set key")],
            });
        }
        if !self.unknown_keys.is_empty() {
            out.push(Notice {
                id: "unknownKeys".into(),
                kind: "unknownKeys",
                text: format!(
                    "{user_file} has settings from a newer version of the app ({}). They are kept.",
                    self.unknown_keys.join(", ")
                ),
                actions: vec![action("dismiss", "OK")],
            });
        }
        // A team file that can't be used shows on Home too (F22-2).
        if let Some(text) = self.cli_problem() {
            let mut actions = Vec::new();
            if self.cli.is_some() {
                actions.push(action("showFile", "Show file"));
            }
            actions.push(action("dismiss", "OK"));
            out.push(Notice {
                id: "cliConfigError".into(),
                kind: "cliConfigError",
                text,
                actions,
            });
        }
        // Personal keys a `--config` file tried to set are never applied
        // silently (basics rule: every refusal is visible).
        if let Some(text) = self.cli_user_only_text() {
            out.push(Notice {
                id: "cliUserOnly".into(),
                kind: "cliUserOnly",
                text,
                actions: vec![action("dismiss", "OK")],
            });
        }
        // Keys that are no setting at all (typos) are never ignored silently.
        if let Some(keys) = self.cli.as_ref().and_then(|f| self.merged.unknown.get(&f.path)) {
            out.push(Notice {
                id: "cliUnknown".into(),
                kind: "cliUnknown",
                text: format!(
                    "{} (--config) has settings Testmate doesn't know: {}. Ask whoever manages that file to check the spelling.",
                    self.cli.as_ref().map(|f| f.path.display().to_string()).unwrap_or_default(),
                    capped_list(keys, 5)
                ),
                actions: vec![action("dismiss", "OK")],
            });
        }
        let project = self.project.as_ref().filter(|_| self.project_trusted() == Some(true));
        if let Some(keys) = project.and_then(|f| self.merged.unknown.get(&f.path)) {
            out.push(Notice {
                id: "projectUnknown".into(),
                kind: "projectUnknown",
                text: format!(
                    "The project settings file has settings Testmate doesn't know: {}. Check the spelling.",
                    capped_list(keys, 5)
                ),
                actions: vec![action("dismiss", "OK")],
            });
        }
        if let Some(b) = &self.trust_bak {
            out.push(Notice {
                id: "trustLost".into(),
                kind: "dropped",
                text: format!(
                    "{} couldn't be read, so you'll be asked again before a shared settings file is used. A copy is in {}.",
                    self.trust_path.display(),
                    b.display()
                ),
                actions: vec![action("dismiss", "OK")],
            });
        }
        out.retain(|n| !self.dismissed.contains(&n.id));
        out
    }

    /// The `--config` file can't be used (F22-2): not found, not a regular
    /// file, too large, unreadable or not valid YAML. The same text goes to
    /// stderr at start and into the `cliConfigError` notice; the path is
    /// absolute (F22-11).
    pub(crate) fn cli_problem(&self) -> Option<String> {
        let path = self.cli_path.as_ref()?;
        let tail = "Team settings are not applied; your own settings are used.";
        match &self.cli {
            None => Some(format!(
                "The team settings file {} (--config) was not found. {tail}",
                path.display()
            )),
            Some(f) => f
                .error
                .as_ref()
                .map(|e| format!("The team settings file (--config) can't be used: {e} {tail}")),
        }
    }

    /// The `cliUserOnly` notice text: the Settings labels of the user-only
    /// keys the `--config` file tried to set, or `None`.
    fn cli_user_only_text(&self) -> Option<String> {
        let f = self.cli.as_ref()?;
        let labels: Vec<&str> = self
            .merged
            .ignored
            .get(&f.path)?
            .iter()
            .filter(|k| config::USER_ONLY.contains(&k.as_str()))
            .map(|k| config::user_only_label(k))
            .collect();
        (!labels.is_empty()).then(|| {
            format!(
                "{} (--config) can't change these personal settings: {}. Your own values are used; ask whoever manages that file to remove them.",
                f.path.display(),
                labels.join(", ")
            )
        })
    }

    /// Is this notice about the `--config` file (closed per file SHA, F20-13)?
    fn is_cli_notice(&self, id: &str) -> bool {
        let Some(f) = &self.cli else { return false };
        id == "cliUserOnly" || id == "cliUnknown" || id.starts_with(&format!("droppedShared:{}:", f.path.display()))
    }

    /// The `--config` notices closed for the file as it is now.
    fn cli_closed(&self) -> Vec<String> {
        let Some(f) = &self.cli else { return Vec::new() };
        std::fs::read_to_string(self.config_dir.join(CLI_DISMISSED))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter(|(sha, _)| *sha == f.sha256)
            .map(|(_, id)| id.to_string())
            .collect()
    }

    /// Close a notice; a `--config` one stays closed until that file changes.
    pub(crate) fn dismiss(&mut self, id: String) {
        if self.is_cli_notice(&id) {
            if let Some(f) = &self.cli {
                let mut lines: Vec<String> = std::fs::read_to_string(self.config_dir.join(CLI_DISMISSED))
                    .unwrap_or_default()
                    .lines()
                    .filter(|l| l.starts_with(&format!("{} ", f.sha256)))
                    .map(str::to_string)
                    .collect();
                lines.push(format!("{} {id}", f.sha256));
                lines.sort();
                lines.dedup();
                let _ = write_file_atomic(
                    &self.config_dir.join(CLI_DISMISSED),
                    (lines.join("\n") + "\n").as_bytes(),
                    true,
                );
            }
        }
        self.dismissed.insert(id);
    }

    /// The Jira notices (E4 `tokenUnused`, E5 `queueLost`), from the Jira side.
    pub(crate) fn jira_notices(&self, unused: &[String], queue_lost: Option<(usize, PathBuf)>) -> Vec<Notice> {
        let mut out: Vec<Notice> = unused
            .iter()
            .map(|email| Notice {
                id: format!("tokenUnused:{email}"),
                kind: "tokenUnused",
                text: format!("A saved token for {email} isn't used any more."),
                actions: vec![action("removeToken", "Remove it")],
            })
            .collect();
        if let Some((n, _)) = queue_lost {
            out.push(Notice {
                id: "queueLost".into(),
                kind: "queueLost",
                text: format!(
                    "{n} queued uploads couldn't be read. The runs are safe: upload them again from Recent runs."
                ),
                actions: vec![action("dismiss", "OK")],
            });
        }
        out.retain(|n| !self.dismissed.contains(&n.id));
        out
    }

    /// Hotkey actions dropped as duplicates (counted in the Home banner).
    /// Duplicates dropped in the user file and in the merged set (E2).
    fn hk_dups(&self) -> impl Iterator<Item = &(&'static str, &'static str, String)> {
        self.hk.duplicates.iter().chain(&self.merged.hk_dups)
    }

    /// Dropped duplicate keys still shown: action → "same key as <Action>"
    /// (K-R2 item 2, the Home banner).
    pub(crate) fn dropped_hotkeys(&self) -> BTreeMap<String, String> {
        self.hk_dups()
            .filter(|(a, _, _)| !self.dismissed.contains(&format!("hkDup:{a}")))
            .map(|(a, kept, _)| (a.to_string(), format!("same key as {}", hotkeys::label(kept))))
            .collect()
    }

    /// The project file's trust answer now (`None` = not asked yet).
    pub(crate) fn project_trusted(&self) -> Option<bool> {
        let f = self.project.as_ref()?;
        self.trust.answer(&f.path, &f.sha256)
    }

    /// The project file the Settings in force use (F20-5): the loaded
    /// file's for Run setup and new runs, none for a Quick run, the run's
    /// own for a resumed run.
    pub(crate) fn run_project(&self) -> Option<&LevelFile> {
        match &self.run_level {
            RunLevel::Import => self.project.as_ref(),
            RunLevel::Quick => None,
            RunLevel::Resumed(f) => f.as_ref(),
        }
    }

    /// Merge the levels: project (when trusted), then `--config`. A project
    /// file that could not be read is passed too: it sets nothing, but its
    /// error shows in `configError` (P2-2).
    pub(crate) fn merge(&mut self) {
        let mut levels: Vec<&LevelFile> = Vec::new();
        if let Some(f) = self.run_project() {
            if f.error.is_some() || self.trust.answer(&f.path, &f.sha256) == Some(true) {
                levels.push(f);
            }
        }
        if let Some(f) = &self.cli {
            levels.push(f);
        }
        self.merged = config::merge_with(&self.user, &levels, self.home.as_deref());
    }

    /// `configError`: the user file notice and the level notices. A user
    /// file that did not parse has its own box (`userConfigError`), so its
    /// notice is not repeated here (F20-1).
    pub(crate) fn config_error(&self) -> Option<String> {
        let all: Vec<String> = self
            .load_notice
            .iter()
            .filter(|_| self.parse_error.is_none())
            .cloned()
            .chain(
                self.merged
                    .notices
                    .iter()
                    // The `--config` error has its own notice (F22-2).
                    .filter(|n| self.cli.as_ref().and_then(|f| f.error.as_ref()) != Some(*n))
                    .cloned(),
            )
            .collect();
        (!all.is_empty()).then(|| all.join(" "))
    }
}

/// The `droppedShared` text (F20-7, F22 P2-4): the Settings label, the
/// reason, and the truth that the tester's own value stays.
fn shared_drop_text(d: &config::SharedDrop) -> String {
    let at = d.line.map(|n| format!(", line {n},")).unwrap_or_default();
    let (label, path) = (config::label(&d.key), d.path.display());
    if d.key == "outputDir" {
        let why = d.reason.as_deref().unwrap_or_default();
        let why = why.split_once(": ").map_or(why, |(w, _)| w);
        return format!(
            "{label} in {path}{at} wasn't used: {why}. A shared settings file may only use a folder that starts with ~/ or one inside its own folder. Your own setting is used."
        );
    }
    if d.key.starts_with("run.") || d.key == config::RUN_KEY {
        let why = d.reason.as_deref().map(|r| format!(": {r}")).unwrap_or_default();
        return format!("{label} in {path}{at} isn't used in Run setup{why}. Ask whoever manages that file to fix it.");
    }
    format!("{label} in {path}{at} wasn't valid, so your own setting is used. Ask whoever manages that file to fix it.")
}

/// "a, b, c, d, e and 2 more": at most `max` names.
fn capped_list(names: &[String], max: usize) -> String {
    let shown = names.iter().take(max).cloned().collect::<Vec<_>>().join(", ");
    match names.len().saturating_sub(max) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// `projectConfig` key lists: (known keys a project may not set, keys that
/// are no setting). From the merge when the file was used; otherwise worked
/// out the same way against the user's settings.
fn project_key_lists(p: &Prefs, f: &LevelFile) -> (Vec<String>, Vec<String>) {
    let unknown = p.merged.unknown.get(&f.path).cloned().unwrap_or_else(|| {
        let known = match serde_json::to_value(&p.user) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        f.values
            .keys()
            .filter(|k| !known.contains_key(*k) && *k != config::RUN_KEY)
            .cloned()
            .collect()
    });
    let ignored = p
        .merged
        .ignored
        .get(&f.path)
        .cloned()
        .unwrap_or_else(|| {
            f.values
                .keys()
                .filter(|k| !Level::Project.allows(k) && *k != config::RUN_KEY)
                .cloned()
                .collect()
        })
        .into_iter()
        .filter(|k| !unknown.contains(k))
        .map(|k| config::label(&k))
        .collect();
    (ignored, unknown)
}

/// Apply the merged settings to the engine, and the trusted project
/// file's `run:` defaults (F05-14).
pub(crate) fn apply(state: &AppState) {
    let (effective, project, cli) = {
        let p = prefs(state);
        // An untrusted or ignored project file gives nothing (F20).
        let project = p
            .project
            .as_ref()
            .filter(|_| p.project_trusted() == Some(true))
            .and_then(config::run_defaults);
        let cli = p.cli.as_ref().and_then(config::run_defaults);
        (p.merged.settings.clone(), project, cli)
    };
    let mut eng = lock(state);
    eng.set_settings(effective);
    eng.set_run_defaults(project, cli);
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
    /// Action → why its key is not working: "same key as Capture" or
    /// "used by another app" (Home banner, E2-2).
    hotkey_failure_reasons: BTreeMap<String, String>,
    first_key_check_done: bool,
    /// Key → path, only for values from a level above the user file.
    sources: BTreeMap<String, String>,
    project_config: Option<ProjectConfigView>,
    notices: Vec<Notice>,
    /// Emails with a saved token that no setting uses (E4).
    jira_unused_tokens: Vec<String>,
    /// The warning when the report folder syncs to a cloud (EC-1.07, F20-11).
    output_cloud_warning: Option<String>,
    /// This system can hide Testmate from screen shares (macOS, Windows
    /// build 19041 or later). Older Windows only hides it while it captures
    /// (F21-1, P2-3); Settings says so.
    protection_supported: bool,
}

/// Build the settings view.
pub(crate) fn view(state: &AppState) -> AppResult<SettingsView> {
    let unused = crate::jira::token::unused_accounts(&prefs(state).merged.settings);
    let queue_lost = state.jira.queue_lost();
    let (merged, config_error, user_error, project, notices, dropped_keys) = {
        let p = prefs(state);
        let project = p.project.as_ref().map(|f| {
            let (ignored, unknown) = project_key_lists(&p, f);
            ProjectConfigView {
                path: f.path.display().to_string(),
                trusted: p.project_trusted(),
                ignored_keys: ignored,
                unknown_keys: unknown,
                contents: f.text.clone(),
                changes: config::project_changes(&p.user, f, p.cli.as_ref(), p.home.as_deref()),
                error: f.error.clone(),
                load_id: p.load_id,
            }
        });
        (
            p.merged.clone(),
            p.config_error(),
            p.parse_error.clone(),
            project,
            p.notices()
                .into_iter()
                .chain(p.jira_notices(&unused, queue_lost))
                .collect::<Vec<_>>(),
            p.dropped_hotkeys(),
        )
    };
    let (conflicts, reasons) = {
        let k = keys(state);
        let mut reasons = dropped_keys;
        for a in &k.conflicts {
            reasons
                .entry(a.clone())
                .or_insert_with(|| "used by another app".to_string());
        }
        (k.conflicts.clone(), reasons)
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
        hotkey_failures: reasons.len(),
        hotkey_failure_reasons: reasons,
        first_key_check_done: state.config_dir.join(KEY_CHECK_FLAG).exists(),
        sources: merged.sources,
        project_config: project,
        notices,
        jira_unused_tokens: unused,
        output_cloud_warning: config::cloud_warning(&settings.output_dir),
        protection_supported: crate::commands::capture::protection_supported(),
        settings,
    })
}

// ---------------------------------------------------------------- saving

/// Save new user settings, merge, apply. Editing the Jira site or email
/// never deletes a saved token (E4): only Remove token does.
pub(crate) fn save_user(state: &AppState, next: Settings) -> AppResult<SettingsView> {
    prefs(state).save_user_file(next)?;
    apply(state);
    view(state)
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
/// value is refused with `"<field>: <reason>"` and nothing is saved. A
/// `hotkeys` patch is refused: keys change only through `hotkey_set` (E2).
#[tauri::command]
pub(crate) fn settings_set(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    patch: serde_json::Value,
) -> AppResult<SettingsView> {
    let current = {
        let p = prefs(&state);
        if let Some(e) = &p.parse_error {
            return Err(AppError::Other(e.refusal()));
        }
        p.user.clone()
    };
    if patch.get("hotkeys").is_some() {
        return Err(AppError::Other(settings::HOTKEYS_PATCH.into()));
    }
    let mut next = settings::apply_patch(&current, &patch).map_err(|e| AppError::Other(e.to_string()))?;
    if next.jira_site != current.jira_site {
        next.jira_cloud_id.clear();
    }
    let v = save_user(&state, next)?;
    protect(&app, &state);
    Ok(v)
}

/// Apply `captureProtection` as merged now to every window (at once).
/// Uses the one effective value (setting AND NOT the run's "Show Testmate in
/// screen shares" override, F21 P2-2), so a save never undoes the override.
fn protect(app: &AppHandle, _state: &AppState) {
    crate::commands::capture::apply_effective(app);
}

/// `settings_reset`: back to the defaults (the UI confirms first). The old
/// file is kept as `testmate.yml.bak`; Jira sign-in details are kept.
#[tauri::command]
pub(crate) fn settings_reset(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    settings::backup(&state.config_dir.join(SETTINGS_FILE))?;
    // The keys registered now are the merged set (user file + --config).
    let (old, keep) = {
        let mut p = prefs(&state);
        p.parse_error = None;
        (p.merged.settings.hotkeys.clone(), p.user.clone())
    };
    let next = Settings {
        use_jira: keep.use_jira,
        jira_site: keep.jira_site,
        jira_email: keep.jira_email,
        jira_token_expiry: keep.jira_token_expiry,
        jira_token_kind: keep.jira_token_kind,
        jira_cloud_id: keep.jira_cloud_id,
        jira_bug_project: keep.jira_bug_project,
        jira_bug_link_type: keep.jira_bug_link_type,
        jira_bug_issue_type: keep.jira_bug_issue_type,
        ..Settings::default()
    };
    {
        let mut p = prefs(&state);
        p.dropped.clear();
        p.hk = hotkeys::Sanitized::default();
    }
    save_user(&state, next)?;
    protect(&app, &state);
    // F20-10: register what is in force after the reset (defaults plus any
    // --config keys), the same set as at start-up.
    hotkeys::unregister_all(&app, &old);
    let now = prefs(&state).merged.settings.hotkeys.clone();
    keys(&state).conflicts = hotkeys::register_all(&app, &now);
    view(&state)
}

// ---------------------------------------------------------------- project file

/// Use `testmate.yml` next to a loaded test-case file, or none.
pub(crate) fn load_project_for(state: &AppState, case_file: &Path) {
    let file = config::project_file_for(case_file).and_then(|p| config::read_level(Level::Project, &p));
    {
        let mut p = prefs(state);
        p.project = file;
        p.run_level = RunLevel::Import;
        p.load_id += 1;
        p.merge();
    }
    apply(state);
}

/// Run ids → (project file path, SHA-256), in the app data folder.
type RunProjects = BTreeMap<String, (String, String)>;

fn run_projects_path(p: &Prefs) -> PathBuf {
    p.trust_path.with_file_name(RUN_PROJECTS)
}

impl Prefs {
    /// A run started (F20-5): a Quick run uses no project file; any other
    /// run uses the loaded file's, and that file is remembered for the run
    /// so Resume and later exports use it too.
    pub(crate) fn bind_run(&mut self, run_id: &str, quick: bool) {
        self.run_level = if quick { RunLevel::Quick } else { RunLevel::Import };
        if let Some(f) = self.project.as_ref().filter(|_| !quick) {
            let path = run_projects_path(self);
            let mut all: RunProjects = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            all.insert(run_id.to_string(), (f.path.display().to_string(), f.sha256.clone()));
            if let Ok(body) = serde_json::to_vec_pretty(&all) {
                let _ = write_file_atomic(&path, &body, true);
            }
        }
        self.merge();
    }

    /// A run was opened again (Resume, Review, export after a restart):
    /// its own project file, read again; the trust answer for that file and
    /// content decides, as at first use. No file → no project level.
    pub(crate) fn use_run_project(&mut self, run_id: &str) {
        let all: RunProjects = std::fs::read(run_projects_path(self))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let file = all
            .get(run_id)
            .and_then(|(path, _)| config::read_level(Level::Project, Path::new(path)));
        self.run_level = match (&file, &self.project) {
            (Some(f), Some(cur)) if f.path == cur.path && f.sha256 == cur.sha256 => RunLevel::Import,
            _ => RunLevel::Resumed(file),
        };
        self.merge();
    }
}

/// `bind_run` + apply, for `run_start`.
pub(crate) fn bind_run(state: &AppState, run_id: &str, quick: bool) {
    prefs(state).bind_run(run_id, quick);
    apply(state);
}

/// `use_run_project` + apply, for `run_resume`.
pub(crate) fn use_run_project(state: &AppState, run_id: &str) {
    prefs(state).use_run_project(run_id);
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

/// The `--config` file that sets `action`'s key, if any (F07-23): its key
/// wins over the user file, so Record there would save a key that never runs.
fn hotkey_source(state: &AppState, action: &str) -> Option<String> {
    prefs(state).merged.sources.get(&format!("hotkeys.{action}")).cloned()
}

/// Set one action's key. On a registration failure the old key stays
/// registered with its state, nothing is saved, and the error names both
/// keys (J-R1 item 8, F07-2).
fn set_hotkey(app: &AppHandle, state: &AppState, action: &str, accel: &str) -> AppResult<()> {
    let accel = accel.trim();
    let old_set = prefs(state).user.hotkeys.clone();
    let Some(old) = old_set.get(action).map(str::to_string) else {
        return Err(AppError::Other(format!("Unknown hotkey action {action:?}.")));
    };
    if let Some(path) = hotkey_source(state, action) {
        return Err(AppError::Other(format!(
            "The {} key is set by {path}. Change it there.",
            hotkeys::label(action)
        )));
    }
    if accel == old {
        if !accel.is_empty() && keys(state).conflicts.contains(action) && hotkeys::register(app, accel) {
            keys(state).conflicts.remove(action);
        }
        return Ok(());
    }
    if !accel.is_empty() {
        let effective = prefs(state).merged.settings.hotkeys.clone();
        if let Some(r) = hotkeys::check_for(&effective, action, accel) {
            return Err(AppError::Other(r.text));
        }
        let old_works = !old.is_empty() && !keys(state).conflicts.contains(action);
        hotkeys::register_new(&mut hotkeys::AppRegistrar(app), accel, &old, old_works).map_err(AppError::Other)?;
    }
    keys(state).conflicts.remove(action);
    let mut next_keys = old_set.clone();
    next_keys.set(action, accel);
    update_user(state, |s| s.hotkeys = next_keys.clone())?;
    if !old.is_empty() {
        hotkeys::release(app, &next_keys, &old);
    }
    let mut p = prefs(state);
    p.dismissed.insert(format!("hkDup:{action}"));
    p.dismissed.insert(format!("hkMigrated:{action}"));
    Ok(())
}

/// `hotkey_check {action, accelerator}`: `null` when the key can be used,
/// else `{code, text}` (K-R3 rule 1). The same rules as `hotkey_set`.
#[tauri::command]
pub(crate) fn hotkey_check(
    state: tauri::State<'_, AppState>,
    action: String,
    accelerator: String,
) -> AppResult<Option<hotkeys::Refusal>> {
    let hk = prefs(&state).merged.settings.hotkeys.clone();
    if hk.get(&action).is_none() {
        return Err(AppError::Other(format!("Unknown hotkey action {action:?}.")));
    }
    Ok(hotkeys::check_for(&hk, &action, accelerator.trim()))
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

/// `hotkey_alternatives_apply`: ⌘⌥⇧ / Ctrl+Alt+Shift + 7, 8, 9, 0, as one
/// set (E7, K-R2 item 3): the final 12 keys are checked first, then the four
/// are registered; if one fails the new ones are released and the old keys
/// stay. The set is saved once.
#[tauri::command]
pub(crate) fn hotkey_alternatives_apply(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    let current = prefs(&state).user.hotkeys.clone();
    hotkeys::apply_alternatives(&current, &mut hotkeys::AppRegistrar(&app), |next| {
        let next = next.clone();
        update_user(&state, |s| s.hotkeys = next)
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .map_err(AppError::Other)?;
    for (action, _) in hotkeys::ALTERNATIVES {
        keys(&state).conflicts.remove(action);
        let mut p = prefs(&state);
        p.dismissed.insert(format!("hkDup:{action}"));
        p.dismissed.insert(format!("hkMigrated:{action}"));
    }
    view(&state)
}

/// `notice_action {noticeId, actionId}`: remove a dropped setting from the
/// user file, show the file, close a hotkey notice (the UI opens Record),
/// or close a notice.
#[tauri::command]
pub(crate) fn notice_action(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    notice_id: String,
    action_id: String,
) -> AppResult<SettingsView> {
    let unused = crate::jira::token::unused_accounts(&prefs(&state).merged.settings);
    let queue_lost = state.jira.queue_lost();
    let notice = {
        let p = prefs(&state);
        p.notices()
            .into_iter()
            .chain(p.jira_notices(&unused, queue_lost))
            .collect::<Vec<_>>()
    }
    .into_iter()
    .find(|n| n.id == notice_id)
    .ok_or_else(|| AppError::Other("That notice is no longer shown.".into()))?;
    if !notice.actions.iter().any(|a| a.id == action_id) {
        return Err(AppError::Other(format!("Unknown action {action_id:?}.")));
    }
    match action_id.as_str() {
        "remove" => {
            // The value is already left out of the settings in use: saving
            // writes the file without it (a copy was kept at load).
            let user = prefs(&state).user.clone();
            prefs(&state).save_user_file(user)?;
            prefs(&state).dismiss(notice_id);
        }
        "showFile" => {
            use tauri_plugin_opener::OpenerExt;
            let path = match notice.kind {
                "droppedShared" => notice_id
                    .strip_prefix("droppedShared:")
                    .and_then(|r| r.rsplit_once(':'))
                    .map(|(p, _)| PathBuf::from(p)),
                "cliConfigError" => prefs(&state).cli_path.clone(),
                _ => Some(prefs(&state).user_path.clone()),
            };
            if let Some(p) = path {
                app.opener()
                    .reveal_item_in_dir(&p)
                    .map_err(|e| AppError::Other(format!("{}: {e}", p.display())))?;
            }
        }
        "removeToken" => {
            let email = notice_id.trim_start_matches("tokenUnused:").to_string();
            return crate::jira::commands::jira_token_forget(state, email);
        }
        // "setKey": the UI opens Record.
        _ => {
            prefs(&state).dismiss(notice_id);
        }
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

/// `hotkey_retry`: register every key again, after the tester closed the
/// app that held one (F07-9). While Record listens the keys stay released.
#[tauri::command]
pub(crate) fn hotkey_retry(app: AppHandle, state: tauri::State<'_, AppState>) -> AppResult<SettingsView> {
    if !keys(&state).suspended {
        let hk = prefs(&state).merged.settings.hotkeys.clone();
        let failed = hotkeys::register_all(&app, &hk);
        keys(&state).conflicts = failed;
    }
    view(&state)
}

/// `hotkey_suspend {on}`: release the keys while Record listens; ends by
/// itself after 10 s or when the window loses focus (J-R1 item 9). The UI
/// renews it every 8 s while it records, and stops recording when the
/// window loses focus (F07-1).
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
        // ★ F20-1: the broken user file has its own box (userConfigError);
        // configError does not say it a second time.
        assert_eq!(p.config_error(), None);
    }

    /// ★ A `--config` file that tries to set personal keys is never silent:
    /// ★ F22-2: a missing or broken `--config` file gives a `cliConfigError`
    /// notice (Home and Settings) with the absolute path and the truth (your
    /// own settings are used), not the user-file text; a user-file notice is
    /// kept, and a settings save does not clear it.
    #[test]
    fn a_missing_or_broken_cli_file_shows_on_home_f22_2() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("cases").join("team.yml");
        let mut p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        let text = format!(
            "The team settings file {} (--config) was not found. Team settings are not applied; your own settings are used.",
            cli.display()
        );
        assert_eq!(p.cli_problem().as_deref(), Some(text.as_str()));
        let n: Vec<Notice> = p.notices().into_iter().filter(|n| n.kind == "cliConfigError").collect();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].text, text);
        assert_eq!(n[0].actions.iter().map(|a| a.id).collect::<Vec<_>>(), ["dismiss"]);
        assert_eq!(p.config_error(), None, "not the user-file text in Settings");
        let next = p.user.clone();
        p.save_user_file(next).unwrap();
        assert!(
            p.notices().iter().any(|n| n.kind == "cliConfigError"),
            "a save keeps it"
        );

        std::fs::create_dir_all(cli.parent().unwrap()).unwrap();
        std::fs::write(&cli, "stamp: true\n\tformatPdf: false\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        let n = p.notices().into_iter().find(|n| n.kind == "cliConfigError");
        let n = n.expect("a cliConfigError notice");
        assert!(
            n.text.starts_with("The team settings file (--config) can't be used: "),
            "{}",
            n.text
        );
        assert!(
            n.text.contains(&cli.display().to_string()) && n.text.contains("line "),
            "{}",
            n.text
        );
        assert!(n.text.ends_with("your own settings are used."), "{}", n.text);
        assert_eq!(n.actions[0].id, "showFile");
        assert_eq!(p.config_error(), None, "shown once, in the notice");
        assert_eq!(Prefs::load(dir.path(), dir.path(), None).cli_problem(), None);
    }

    /// `cliUserOnly` lists their Settings labels (not raw keys), the values
    /// stay the user's, and OK dismisses it.
    #[test]
    fn cli_user_only_keys_give_a_visible_notice() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(
            &cli,
            "captureProtection: false\nfixedRegion: null\njiraTokenKind: scoped\nstamp: true\nnoSuchKey: 1\n",
        )
        .unwrap();
        let mut p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(p.merged.settings.capture_protection && p.merged.settings.stamp);
        let ignored = &p.merged.ignored[&cli];
        assert!(ignored.contains(&"captureProtection".to_string()), "{ignored:?}");
        let n: Vec<Notice> = p.notices().into_iter().filter(|n| n.kind == "cliUserOnly").collect();
        assert_eq!(n.len(), 1, "one notice for the file");
        assert_eq!(
            n[0].text,
            format!(
                "{} (--config) can't change these personal settings: Hide Testmate from screenshots and screen sharing, \
                 Fixed region, Jira token type. Your own values are used; ask whoever manages that file to remove them.",
                cli.display()
            )
        );
        assert!(!n[0].text.contains("captureProtection") && !n[0].text.contains("noSuchKey"));
        assert_eq!(n[0].actions.len(), 1);
        p.dismissed.insert(n[0].id.clone());
        assert!(!p.notices().iter().any(|n| n.kind == "cliUserOnly"), "dismissed");
        // A --config file with only allowed keys gives no such notice.
        std::fs::write(&cli, "stamp: true\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(!p.notices().iter().any(|n| n.kind == "cliUserOnly"));
    }

    /// ★ Unknown keys (typos) in a `--config` or trusted project file are
    /// never silent: `cliUnknown` / `projectUnknown` name them as typed,
    /// at most 5 then "and N more"; known keys give no such notice.
    #[test]
    fn unknown_config_keys_give_a_visible_notice() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(
            &cli,
            "formatPfd: true\nstamp: true\ncaptureProtection: false\nhotkeys: {jump: F1}\na1: 1\na2: 1\na3: 1\na4: 1\n",
        )
        .unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(p.merged.settings.stamp, "known keys still apply");
        let n: Vec<Notice> = p.notices().into_iter().filter(|n| n.kind == "cliUnknown").collect();
        assert_eq!(n.len(), 1);
        assert_eq!(
            n[0].text,
            format!(
                "{} (--config) has settings Testmate doesn't know: a1, a2, a3, a4, formatPfd and 1 more. \
                 Ask whoever manages that file to check the spelling.",
                cli.display()
            )
        );
        assert!(
            !n[0].text.contains("captureProtection"),
            "user-only keys have their own notice"
        );
        assert!(p.merged.unknown[&cli].contains(&"hotkeys.jump".to_string()));

        // A trusted project file with a typo.
        // (In its own folder: testmate.yml is also the user file's name.)
        std::fs::create_dir(dir.path().join("cases")).unwrap();
        let case = dir.path().join("cases/TC.csv");
        let project = config::project_file_for(&case).unwrap();
        std::fs::write(&project, "formatPfd: false\nstamp: true\n").unwrap();
        let mut p = Prefs::load(dir.path(), dir.path(), None);
        p.project = config::read_level(Level::Project, &project);
        assert!(
            !p.notices().iter().any(|n| n.kind == "projectUnknown"),
            "not merged until trusted"
        );
        // ★ projectConfig splits typos from keys a project may not set, before and after trust.
        std::fs::write(&project, "formatPfd: false\nstamp: true\njiraSite: https://x.example\n").unwrap();
        p.project = config::read_level(Level::Project, &project);
        let f = p.project.clone().unwrap();
        let split = (vec!["Jira site".to_string()], vec!["formatPfd".to_string()]);
        assert_eq!(project_key_lists(&p, &f), split);
        p.trust.remember(&f.path, &f.sha256, true);
        p.merge();
        assert_eq!(project_key_lists(&p, &f), split);
        let n: Vec<Notice> = p.notices().into_iter().filter(|n| n.kind == "projectUnknown").collect();
        assert_eq!(
            n[0].text,
            "The project settings file has settings Testmate doesn't know: formatPfd. Check the spelling."
        );
        // Only known keys: no notice.
        std::fs::write(&cli, "stamp: true\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(!p.notices().iter().any(|n| n.kind.ends_with("Unknown")));
        assert_eq!(capped_list(&["x".into()], 5), "x");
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

    /// E1-1 ★: a bad value drops only its key; the next save keeps a
    /// timestamped `.bak` of the file as it was, and the other keys stay.
    #[test]
    fn a_bad_value_is_dropped_and_backed_up_before_save_e1_1() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(SETTINGS_FILE);
        std::fs::write(&file, "theme: dark\nstampPosition: middle\ntester: Jordan\n").unwrap();
        let mut p = Prefs::load(dir.path(), dir.path(), None);
        assert!(p.parse_error.is_none());
        assert_eq!(p.merged.settings.theme, crate::settings::Theme::Dark);
        assert_eq!(p.merged.settings.tester, "Jordan");
        let n = p.notices();
        let dropped = n.iter().find(|n| n.kind == "dropped").expect("dropped notice");
        assert!(dropped.text.starts_with("Stamp position in "), "{}", dropped.text);
        assert!(dropped.text.contains("line 2"), "{}", dropped.text);
        // Change a hotkey (what hotkey_set saves): not blocked by the drop.
        let mut next = p.user.clone();
        next.hotkeys.pass = "CommandOrControl+Alt+Shift+KeyP".into();
        p.save_user_file(next).unwrap();
        let baks = || -> Vec<std::path::PathBuf> {
            std::fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.to_string_lossy().ends_with(".bak"))
                .collect()
        };
        let first = baks();
        assert_eq!(first.len(), 1, "one .bak");
        let name = first[0].file_name().unwrap().to_string_lossy().to_string();
        // testmate.yml.YYYYMMDD-HHMMSS.bak
        let stamp = name
            .strip_prefix(&format!("{SETTINGS_FILE}."))
            .and_then(|r| r.strip_suffix(".bak"))
            .unwrap_or_default();
        assert!(
            stamp.len() == 15
                && stamp.as_bytes()[8] == b'-'
                && stamp.chars().filter(char::is_ascii_digit).count() == 14,
            "{name}"
        );
        let bak_text = std::fs::read_to_string(&first[0]).unwrap();
        assert!(bak_text.contains("stampPosition: middle"));
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(
            saved.contains("theme: dark") && saved.contains("tester: Jordan"),
            "{saved}"
        );
        assert!(saved.contains("pass: CommandOrControl+Alt+Shift+KeyP"), "{saved}");
        assert!(!saved.contains("middle"), "the dropped value is not written back");
        // A later save leaves the .bak alone.
        let next = Settings {
            stamp: true,
            ..p.user.clone()
        };
        p.save_user_file(next).unwrap();
        assert_eq!(baks(), first);
        assert_eq!(std::fs::read_to_string(&first[0]).unwrap(), bak_text);
    }

    /// E2-2 ★: `--config` sets Pass=X and the user file sets Capture=X. On
    /// the merged set Capture (first in the fixed order) keeps X, Pass is
    /// dropped, and the Home banner reason is "same key as Capture".
    #[test]
    fn a_config_key_that_repeats_a_user_key_is_dropped_e2_2() {
        let dir = tempfile::tempdir().unwrap();
        let x = "CommandOrControl+Alt+Shift+KeyK";
        std::fs::write(dir.path().join(SETTINGS_FILE), format!("hotkeys:\n  capture: {x}\n")).unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(
            &cli,
            format!("hotkeys:\n  pass: {x}\n  fail: CommandOrControl+Alt+Shift+KeyL\n"),
        )
        .unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        let hk = &p.merged.settings.hotkeys;
        assert_eq!(hk.capture, x);
        assert_eq!(hk.pass, "", "Pass is dropped");
        assert_eq!(hk.fail, "CommandOrControl+Alt+Shift+KeyL", "other --config keys apply");
        let reasons = p.dropped_hotkeys();
        assert_eq!(reasons.get("pass").map(String::as_str), Some("same key as Capture"));
        let n = p.notices();
        let dup = n.iter().find(|n| n.id == "hkDup:pass").expect("hkDup notice");
        assert_eq!(dup.actions[0].action, Some("pass"));
        assert!(
            dup.text.starts_with("Pass and Capture had the same key ("),
            "{}",
            dup.text
        );
    }

    /// E2 (user file): two actions on one key: the first keeps it, the
    /// second goes back to its default and a notice says so.
    #[test]
    fn a_duplicate_key_in_the_file_keeps_only_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(SETTINGS_FILE);
        let d = crate::settings::Hotkeys::default();
        std::fs::write(&file, format!("hotkeys:\n  capture: {0}\n  pass: {0}\n", d.capture)).unwrap();
        let p = Prefs::load(dir.path(), dir.path(), None);
        let hk = &p.merged.settings.hotkeys;
        assert_eq!(hk.capture, d.capture);
        assert_eq!(hk.pass, d.pass, "the duplicate goes back to its default");
        assert!(
            p.notices().iter().any(|n| n.id.starts_with("hkDup")),
            "{:?}",
            p.notices()
        );
    }

    /// E12-1 ★: a key from a newer version is kept on save.
    #[test]
    fn unknown_keys_are_kept_when_saving_e12_1() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(SETTINGS_FILE);
        std::fs::write(&file, "theme: dark\nfutureThing:\n  a: 1\n").unwrap();
        let mut p = Prefs::load(dir.path(), dir.path(), None);
        let next = Settings {
            stamp: true,
            ..p.user.clone()
        };
        p.save_user_file(next).unwrap();
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(saved.contains("futureThing:"), "{saved}");
        assert!(saved.contains("a: 1"), "{saved}");
        assert!(p.notices().iter().any(|n| n.kind == "unknownKeys"));
    }

    /// ★ F20-5: a run keeps its project file. A Quick run uses none, even
    /// with a case file loaded; Resume of a run reads that run's file again,
    /// whatever file is loaded now; an untrusted or changed file gives nothing.
    #[test]
    fn a_run_keeps_its_project_file_f20_5() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join(SETTINGS_FILE), "stamp: true\ncaptureMode: region\n").unwrap();
        std::fs::write(b.join(SETTINGS_FILE), "captureMode: ask\n").unwrap();
        let mut p = Prefs::load(&cfg, dir.path(), None);
        let load = |p: &mut Prefs, dir: &Path| {
            p.project = config::read_level(Level::Project, &dir.join(SETTINGS_FILE));
            p.run_level = RunLevel::Import;
            p.load_id += 1;
            let f = p.project.clone().unwrap();
            p.trust.remember(&f.path, &f.sha256, true);
            p.merge();
        };
        load(&mut p, &a);
        assert!(p.merged.settings.stamp);
        p.bind_run("run-a", false);
        assert!(p.merged.settings.stamp, "a run of the loaded file uses its project");
        p.bind_run("quick-1", true);
        assert!(!p.merged.settings.stamp, "a Quick run uses no project file");
        assert_eq!(p.merged.settings.capture_mode, crate::settings::CaptureChoice::Full);
        // Another case file is loaded; then run-a is resumed (as after a restart).
        load(&mut p, &b);
        let mut fresh = Prefs::load(&cfg, dir.path(), None);
        fresh.trust = p.trust.clone();
        fresh.project = p.project.clone();
        fresh.use_run_project("run-a");
        assert!(fresh.merged.settings.stamp, "Resume uses the run's own project file");
        assert_eq!(
            fresh.merged.settings.capture_mode,
            crate::settings::CaptureChoice::Region
        );
        fresh.use_run_project("quick-1");
        assert!(!fresh.merged.settings.stamp, "a run without a project file gets none");
        // The run's file changed since: not trusted at that content, so nothing applies.
        std::fs::write(
            a.join(SETTINGS_FILE),
            "stamp: true\ncaptureMode: region\noutputDir: x\n",
        )
        .unwrap();
        fresh.use_run_project("run-a");
        assert!(!fresh.merged.settings.stamp, "a changed file asks again");
    }

    /// ★ F20-13: a closed `--config` notice stays closed at the next start
    /// while the file is the same, and comes back when the file changes.
    #[test]
    fn cli_notices_stay_closed_per_file_sha_f20_13() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(&cli, "formatPfd: true\n").unwrap();
        let mut p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(p.notices().iter().any(|n| n.id == "cliUnknown"));
        p.dismiss("cliUnknown".into());
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(
            !p.notices().iter().any(|n| n.id == "cliUnknown"),
            "still closed after a restart"
        );
        std::fs::write(&cli, "formatPfd: true\nformatPdff: true\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        assert!(
            p.notices().iter().any(|n| n.id == "cliUnknown"),
            "a changed file shows it again"
        );
        // A user-file notice is not remembered across starts.
        let mut p = p;
        p.dismiss("unknownKeys".into());
        assert!(!std::fs::read_to_string(dir.path().join(CLI_DISMISSED))
            .unwrap()
            .contains("unknownKeys"));
    }

    /// ★ F22 P2-4 / F20-7: a refused shared value is named by its Settings
    /// label with the reason, and says the tester's own value stays (not
    /// "the default"). A project file that can't be read shows in configError.
    #[test]
    fn shared_drop_notices_tell_the_truth() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("team.yml");
        std::fs::write(&cli, "outputDir: /Users/Shared/drop\nrun:\n  baseUrl: ftp://x\n").unwrap();
        let p = Prefs::load(dir.path(), dir.path(), Some(&cli));
        let n = p.notices();
        let out = n
            .iter()
            .find(|n| n.id.ends_with(":outputDir"))
            .expect("outputDir notice");
        assert_eq!(
            out.text,
            format!(
                "Save reports to in {}, line 1, wasn't used: a full path isn't allowed. A shared settings file may \
                 only use a folder that starts with ~/ or one inside its own folder. Your own setting is used.",
                cli.display()
            )
        );
        assert!(!out.text.contains("outputDir") && !out.text.contains("default is used"));
        let run = n.iter().find(|n| n.id.ends_with(":run.baseUrl")).expect("run notice");
        assert!(run.text.starts_with("Run setup: Base URL in "), "{}", run.text);
        assert!(run.text.contains("must start with http:// or https://"), "{}", run.text);
        // A project file over the cap: named in configError, no values.
        std::fs::create_dir(dir.path().join("cases")).unwrap();
        let proj = dir.path().join("cases").join(SETTINGS_FILE);
        std::fs::write(&proj, "x".repeat(70 * 1024)).unwrap();
        let mut p = Prefs::load(&dir.path().join("cfg"), dir.path(), None);
        p.project = config::read_level(Level::Project, &proj);
        p.merge();
        assert!(
            p.config_error().unwrap().contains("larger than 64 KB"),
            "{:?}",
            p.config_error()
        );
    }
}
