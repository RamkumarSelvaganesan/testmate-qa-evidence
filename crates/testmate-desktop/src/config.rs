//! Config levels (spec J5, J-R1 item 11): `--config <path>`, then
//! `testmate.yml` next to the loaded test-case file, then the user file,
//! then defaults, merged key by key. Settings always writes the user file.
//!
//! A project file may set only output, capture, report and import keys, and
//! only after the tester trusts it (remembered per path and SHA-256 in
//! `trusted-configs.json` in the app data folder, never in the project).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::settings::{validate, Settings};
use crate::storage::{sha256_hex, write_file_atomic, StorageError};

/// Trust answers, in the app data folder.
pub(crate) const TRUST_FILE: &str = "trusted-configs.json";

/// Keys a project file may set (spec J5).
pub(crate) const PROJECT_KEYS: &[&str] = &[
    "captureMode",
    "regionMode",
    "captureScreen",
    "stamp",
    "stampPosition",
    "stampClock",
    "outputDir",
    "folderLayout",
    "fileNamePattern",
    "formatDocx",
    "formatPdf",
    "reportImageFormat",
    "advanceOnPass",
];

/// Keys only the user file may set (spec J5): never `--config` or a project.
pub(crate) const USER_ONLY: &[&str] = &["fixedRegion", "hotkeys", "jiraCloudId"];

/// Which level a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// `--config <path>`.
    Cli,
    /// `testmate.yml` next to the test-case file.
    Project,
}

impl Level {
    /// May this level set `key`?
    pub(crate) fn allows(self, key: &str) -> bool {
        match self {
            Level::Cli => !USER_ONLY.contains(&key),
            Level::Project => PROJECT_KEYS.contains(&key),
        }
    }
}

/// One config file above the user file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LevelFile {
    pub level: Level,
    pub path: PathBuf,
    pub text: String,
    pub sha256: String,
    /// Top-level keys and values; empty when the file did not parse.
    pub values: Map<String, Value>,
    /// "<file> line N: …" when the YAML did not parse (the level then sets nothing).
    pub error: Option<String>,
}

/// Read a level file. `None` when it does not exist.
pub(crate) fn read_level(level: Level, path: &Path) -> Option<LevelFile> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let mut file = LevelFile {
        level,
        path: path.to_path_buf(),
        sha256: sha256_hex(&bytes),
        values: Map::new(),
        error: None,
        text,
    };
    if file.text.trim().is_empty() {
        return Some(file);
    }
    match serde_yaml_ng::from_str::<Value>(&file.text) {
        Ok(Value::Object(m)) => file.values = m,
        Ok(_) => file.error = Some(format!("{}: the file is not a list of settings.", path.display())),
        Err(e) => {
            let at = e.location().map(|l| format!(" line {}", l.line())).unwrap_or_default();
            file.error = Some(format!(
                "{}{at} could not be read: {e}. Its settings are not used.",
                path.display()
            ));
        }
    }
    Some(file)
}

/// The result of merging the levels.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Merged {
    pub settings: Settings,
    /// Key → path of the level above the user file that set it.
    pub sources: BTreeMap<String, String>,
    /// Keys a level may not set or does not know, per file.
    pub ignored: BTreeMap<PathBuf, Vec<String>>,
    /// Parse errors and refused values, for `configError`.
    pub notices: Vec<String>,
}

/// Merge `levels` (lowest first) over the user settings. Each key is tried
/// on its own: a value that does not fit is skipped with a notice, so one
/// bad key never drops the rest.
pub(crate) fn merge(user: &Settings, levels: &[&LevelFile]) -> Merged {
    let mut out = Merged {
        settings: user.clone(),
        ..Merged::default()
    };
    let Ok(Value::Object(mut base)) = serde_json::to_value(user) else {
        return out;
    };
    for f in levels {
        if let Some(e) = &f.error {
            out.notices.push(e.clone());
            continue;
        }
        for (k, v) in &f.values {
            if !f.level.allows(k) || !base.contains_key(k) {
                out.ignored.entry(f.path.clone()).or_default().push(k.clone());
                continue;
            }
            let mut next = base.clone();
            next.insert(k.clone(), v.clone());
            match serde_json::from_value::<Settings>(Value::Object(next.clone())) {
                Ok(s) if validate(&s).is_ok() => {
                    base = next;
                    out.sources.insert(k.clone(), f.path.display().to_string());
                }
                _ => out.notices.push(format!(
                    "{}: the value of {k} can't be used, so it was ignored.",
                    f.path.display()
                )),
            }
        }
    }
    if let Ok(s) = serde_json::from_value::<Settings>(Value::Object(base)) {
        out.settings = s;
    }
    out
}

// ---------------------------------------------------------------- trust

/// One remembered answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrustEntry {
    pub sha256: String,
    pub trust: bool,
}

/// Trust answers by project file path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TrustStore {
    pub files: BTreeMap<String, TrustEntry>,
}

impl TrustStore {
    /// Read the store; a missing or broken file is empty (the tester is asked again).
    pub(crate) fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self, path: &Path) -> Result<(), StorageError> {
        let body = serde_json::to_vec_pretty(self).unwrap_or_default();
        write_file_atomic(path, &body, true)
    }

    /// The answer for this file at this content, or `None` when not asked
    /// yet or the file changed since (spec J5).
    pub(crate) fn answer(&self, path: &Path, sha256: &str) -> Option<bool> {
        self.files
            .get(&path.display().to_string())
            .filter(|e| e.sha256 == sha256)
            .map(|e| e.trust)
    }

    pub(crate) fn remember(&mut self, path: &Path, sha256: &str, trust: bool) {
        self.files.insert(
            path.display().to_string(),
            TrustEntry {
                sha256: sha256.to_string(),
                trust,
            },
        );
    }
}

/// `projectConfig` in the settings view.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectConfigView {
    pub path: String,
    /// `null` until the tester answers.
    pub trusted: Option<bool>,
    pub ignored_keys: Vec<String>,
    /// The file's text for the trust dialog, at most 8 KB ("…" when cut).
    pub contents: String,
}

/// The project file for a test-case file: `testmate.yml` in its folder.
pub(crate) fn project_file_for(case_file: &Path) -> Option<PathBuf> {
    Some(case_file.parent()?.join(crate::settings::SETTINGS_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{CaptureChoice, Theme};

    fn level(dir: &Path, name: &str, level: Level, yaml: &str) -> LevelFile {
        let p = dir.join(name);
        std::fs::write(&p, yaml).unwrap();
        read_level(level, &p).unwrap()
    }

    #[test]
    fn levels_merge_key_by_key_with_sources() {
        let dir = tempfile::tempdir().unwrap();
        let user = Settings {
            theme: Theme::Dark,
            stamp: true,
            ..Settings::default()
        };
        let project = level(
            dir.path(),
            "p.yml",
            Level::Project,
            "captureMode: region\nstamp: false\n",
        );
        let cli = level(dir.path(), "c.yml", Level::Cli, "stamp: true\ntester: Team\n");
        let m = merge(&user, &[&project, &cli]);
        assert_eq!(m.settings.theme, Theme::Dark, "user value kept");
        assert_eq!(m.settings.capture_mode, CaptureChoice::Region, "project wins over user");
        assert!(m.settings.stamp, "--config wins over project");
        assert_eq!(m.settings.tester, "Team");
        assert_eq!(m.sources.get("stamp").map(String::as_str), cli.path.to_str());
        assert_eq!(m.sources.get("captureMode").map(String::as_str), project.path.to_str());
        assert!(!m.sources.contains_key("theme"), "only keys from above the user file");
    }

    #[test]
    fn project_files_may_not_set_jira_network_or_hotkeys() {
        let dir = tempfile::tempdir().unwrap();
        let project = level(
            dir.path(),
            "p.yml",
            Level::Project,
            "useJira: true\njiraSite: https://evil.example.com\nhotkeys: {capture: F1}\nfixedRegion: null\nnetwork: {mask: []}\nformatPdf: false\n",
        );
        let m = merge(&Settings::default(), &[&project]);
        assert!(!m.settings.use_jira && m.settings.jira_site.is_empty());
        assert!(!m.settings.format_pdf, "allowed key applied");
        let ignored = &m.ignored[&project.path];
        for k in ["useJira", "jiraSite", "hotkeys", "fixedRegion", "network"] {
            assert!(ignored.contains(&k.to_string()), "{k}");
        }
        // --config may set Jira but not the user-only keys.
        let cli = level(
            dir.path(),
            "c.yml",
            Level::Cli,
            "jiraSite: https://acme.atlassian.net\nhotkeys: {capture: F1}\n",
        );
        let m = merge(&Settings::default(), &[&cli]);
        assert_eq!(m.settings.jira_site, "https://acme.atlassian.net");
        assert_eq!(m.settings.hotkeys, crate::settings::Hotkeys::default());
    }

    #[test]
    fn a_broken_level_gives_a_notice_with_the_line_and_sets_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let bad = level(dir.path(), "p.yml", Level::Project, "stamp: true\ncaptureMode: [x\n");
        assert!(bad.error.as_deref().unwrap().contains("line"), "{:?}", bad.error);
        let m = merge(&Settings::default(), &[&bad]);
        assert!(!m.settings.stamp);
        assert_eq!(m.notices.len(), 1);
        // A bad value is skipped on its own.
        let odd = level(
            dir.path(),
            "q.yml",
            Level::Project,
            "stamp: true\ncaptureMode: sideways\n",
        );
        let m = merge(&Settings::default(), &[&odd]);
        assert!(m.settings.stamp);
        assert!(m.notices[0].contains("captureMode"));
        assert!(read_level(Level::Project, &dir.path().join("missing.yml")).is_none());
    }

    #[test]
    fn trust_is_by_path_and_sha() {
        let dir = tempfile::tempdir().unwrap();
        let store_path = dir.path().join(TRUST_FILE);
        let p = dir.path().join("testmate.yml");
        let mut t = TrustStore::load(&store_path);
        assert_eq!(t.answer(&p, "aa"), None);
        t.remember(&p, "aa", true);
        t.save(&store_path).unwrap();
        let t = TrustStore::load(&store_path);
        assert_eq!(t.answer(&p, "aa"), Some(true));
        assert_eq!(t.answer(&p, "bb"), None, "a changed file asks again");
        assert_eq!(t.answer(&dir.path().join("other.yml"), "aa"), None);
        assert_eq!(
            project_file_for(Path::new("/x/cases/TC.csv")),
            Some(PathBuf::from("/x/cases/testmate.yml"))
        );
    }
}
