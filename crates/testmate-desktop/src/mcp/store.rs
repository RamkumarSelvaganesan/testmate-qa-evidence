//! `<config>/agents.json` (spec-mcp.md L-E E5, FD-20): "Let AI apps use
//! Testmate", pause, the app list and the rotation stop. User-level by
//! construction: it is not a settings level, so `--config` and project
//! files can't reach it. Written private (0600 / user-only DACL) through a
//! temp file and a rename.
//!
//! A file that can't be read fails closed: AI apps are off until the
//! tester turns them on again, which rewrites it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(crate) const AGENTS_FILE: &str = "agents.json";
const VERSION: u32 = 1;

/// What the tester decided about one app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AppChoice {
    Allowed,
    Denied,
}

/// One app, by its raw `clientInfo.name` (never shown raw: the UI gets
/// `sanitize::client_display`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppEntry {
    pub name: String,
    pub state: AppChoice,
    /// Epoch ms.
    pub first_seen: i64,
    #[serde(default)]
    pub last_used: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct AgentsFile {
    pub version: u32,
    pub allow: bool,
    pub paused: bool,
    pub apps: Vec<AppEntry>,
    /// Times of [Don't allow] on new apps (FD-10), epoch ms.
    pub denies: Vec<i64>,
    pub rotation_stopped: bool,
}

/// The file and where it lives.
#[derive(Debug)]
pub(crate) struct Store {
    pub(crate) path: PathBuf,
    pub data: AgentsFile,
    /// The file was there but couldn't be read: everything is off.
    pub corrupt: bool,
}

/// An app's `id`: all 64 hex digits of `sha256(raw name)`. Never shortened:
/// a short id lets a crafted name share a real app's id, and Allow or Remove
/// on that row would then act on the crafted entry. Ids are not stored, so
/// nothing in agents.json changes.
pub(crate) fn app_id(raw: &str) -> String {
    super::hex(&Sha256::digest(raw.as_bytes()))
}

impl Store {
    /// Read `<config_dir>/agents.json`. Missing: everything off. Unreadable
    /// or damaged: everything off and `corrupt` (fails closed).
    pub(crate) fn load(config_dir: &Path) -> Store {
        let path = config_dir.join(AGENTS_FILE);
        let (data, corrupt) = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .filter(serde_json::Value::is_object)
                .and_then(|v| serde_json::from_value::<AgentsFile>(v).ok())
            {
                Some(d) if d.version <= VERSION => (d, false),
                _ => (AgentsFile::default(), true),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (AgentsFile::default(), false),
            Err(_) => (AgentsFile::default(), true),
        };
        Store { path, data, corrupt }
    }

    /// Write the file privately and atomically.
    pub(crate) fn save(&mut self) -> std::io::Result<()> {
        let dir = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        std::fs::create_dir_all(&dir)?;
        self.data.version = VERSION;
        let tmp = dir.join(format!(".{AGENTS_FILE}.tmp"));
        let _ = std::fs::remove_file(&tmp);
        let bytes = serde_json::to_vec_pretty(&self.data).map_err(std::io::Error::other)?;
        {
            let mut f = testmate_nm_host::create_private_file(&tmp)?;
            std::io::Write::write_all(&mut f, &bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        self.corrupt = false;
        Ok(())
    }

    pub(crate) fn app(&self, raw: &str) -> Option<&AppEntry> {
        self.data.apps.iter().find(|a| a.name == raw)
    }

    pub(crate) fn app_mut(&mut self, raw: &str) -> Option<&mut AppEntry> {
        self.data.apps.iter_mut().find(|a| a.name == raw)
    }

    pub(crate) fn by_id(&self, id: &str) -> Option<&AppEntry> {
        self.data.apps.iter().find(|a| app_id(&a.name) == id)
    }

    /// Take an app off the list; its entry, for Undo.
    pub(crate) fn remove(&mut self, id: &str) -> Option<AppEntry> {
        let i = self.data.apps.iter().position(|a| app_id(&a.name) == id)?;
        Some(self.data.apps.remove(i))
    }

    /// Set an app's choice, adding it when new.
    pub(crate) fn set_choice(&mut self, raw: &str, state: AppChoice, now_ms: i64) {
        match self.app_mut(raw) {
            Some(a) => a.state = state,
            None => self.data.apps.push(AppEntry {
                name: raw.to_string(),
                state,
                first_seen: now_ms,
                last_used: None,
            }),
        }
    }

    /// Every raw name, for the S-5 look-alike hash.
    pub(crate) fn names(&self) -> Vec<&str> {
        self.data.apps.iter().map(|a| a.name.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_everything_off_and_saves_privately() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::load(dir.path());
        assert!(!s.data.allow && !s.corrupt);
        s.data.allow = true;
        s.set_choice("Helper", AppChoice::Allowed, 5);
        s.save().unwrap();
        let back = Store::load(dir.path());
        assert!(back.data.allow);
        assert_eq!(back.app("Helper").unwrap().state, AppChoice::Allowed);
        assert_eq!(back.by_id(&app_id("Helper")).unwrap().first_seen, 5);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(dir.path().join(AGENTS_FILE)).unwrap();
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
        }
    }

    /// A damaged file turns AI apps off (fails closed), and a save repairs it.
    #[test]
    fn corrupt_agents_json_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        for bad in [
            "{\"allow\": tru",
            "[]",
            "{\"version\": 99, \"allow\": true}",
            "{\"allow\": \"yes\"}",
        ] {
            std::fs::write(dir.path().join(AGENTS_FILE), bad).unwrap();
            let s = Store::load(dir.path());
            assert!(s.corrupt && !s.data.allow, "{bad}");
        }
        // Positive half: a good file with allow on reads as on.
        std::fs::write(dir.path().join(AGENTS_FILE), "{\"version\":1,\"allow\":true}").unwrap();
        let mut s = Store::load(dir.path());
        assert!(!s.corrupt && s.data.allow);
        s.save().unwrap();
        assert!(!Store::load(dir.path()).corrupt);
    }

    #[test]
    fn app_id_is_the_whole_sha256() {
        let id = app_id("Helper");
        assert_eq!(id.len(), 64);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(app_id("Helper"), app_id("helper"));
    }

    /// ★ Two names whose sha256 share the first 8 hex digits (found by a
    /// birthday search, ~2^16 hashes) keep apart: Allow and Remove act on the
    /// row they name. (Guard: the full-length id; with 8 digits both rows had
    /// one id and the first row always won.)
    #[test]
    fn a_name_sharing_the_short_hash_prefix_never_takes_another_apps_row() {
        let mut seen = std::collections::HashMap::new();
        let (a, b) = (0u32..)
            .find_map(|i| {
                let n = format!("app-{i}");
                let k = super::super::hex(&Sha256::digest(n.as_bytes()))[..8].to_string();
                seen.insert(k, n.clone()).map(|old| (old, n))
            })
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::load(dir.path());
        s.set_choice(&a, AppChoice::Denied, 1);
        s.set_choice(&b, AppChoice::Denied, 2);
        assert_ne!(app_id(&a), app_id(&b));
        assert_eq!(s.by_id(&app_id(&b)).unwrap().name, b);
        let gone = s.remove(&app_id(&b)).unwrap();
        assert_eq!(gone.name, b, "Remove takes the row it names");
        assert_eq!(s.data.apps.len(), 1);
        assert_eq!(s.data.apps[0].name, a);
    }
}
