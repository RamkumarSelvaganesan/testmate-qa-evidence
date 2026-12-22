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
    "paperSize",
    "advanceOnPass",
];

/// The `run:` block (F05-14, F20): Run setup defaults, not a setting. Read
/// from a trusted `testmate.yml` and from `--config`.
pub(crate) const RUN_KEY: &str = "run";

/// The valid `run:` values of a level file: `baseUrl`, `browser` and
/// `environment` (see [`run_value`]). A bad value or unknown key gives a
/// notice from [`merge`]. The caller passes a project file only when it is
/// trusted.
pub(crate) fn run_defaults(f: &LevelFile) -> Option<crate::session::ProjectRun> {
    if f.error.is_some() {
        return None;
    }
    let m = f.values.get(RUN_KEY)?.as_object()?;
    let get = |k: &str| run_value(k, m.get(k)?).ok();
    Some(crate::session::ProjectRun {
        base_url: get("baseUrl"),
        browser: get("browser"),
        environment: get("environment"),
        file: f.path.file_name().map(|n| n.to_string_lossy().into_owned()),
    })
}

/// Keys only the user file may set (spec J5): never `--config` or a project.
/// `hotkeys` may come from `--config` per action (K-R2 item 2: uniqueness
/// is checked on the merged set); a project file never sets them.
/// - `fixedRegion`: this tester's screen area, written by a capture.
/// - `captureProtection`: a personal privacy setting, on by default (owner
///   rule); a shared file must never switch it off.
/// - `jiraCloudId`, `jiraTokenKind`, `jiraTokenExpiry`: facts about the
///   tester's own keychain token, written by Connect; a shared file can't
///   know them and a wrong value only breaks sign-in.
pub(crate) const USER_ONLY: &[&str] = &[
    "fixedRegion",
    "captureProtection",
    "jiraCloudId",
    "jiraTokenKind",
    "jiraTokenExpiry",
];

/// The Settings label of a user-only key, for the `cliUserOnly` notice
/// (never the raw key).
pub(crate) fn user_only_label(key: &str) -> &str {
    match key {
        "fixedRegion" => "Fixed region",
        "captureProtection" => "Hide Testmate from screenshots and screen sharing",
        "jiraCloudId" => "Jira site ID",
        "jiraTokenKind" => "Jira token type",
        "jiraTokenExpiry" => "Jira token expiry date",
        other => other,
    }
}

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

/// Most bytes a level file may have (F20 P2-2, F22 P2-3). A larger file is
/// refused whole, never cut, so the trust dialog always shows all of it.
pub(crate) const LEVEL_MAX: u64 = 64 * 1024;

/// Open a level file without blocking or following a link where the level
/// forbids one: a project file must be a regular file and not a link (git
/// and zip keep links); `--config` may be a link to a regular file. FIFOs,
/// devices and folders are refused before anything is read, and the open
/// file is checked again (the same file as checked, still regular).
fn open_level(level: Level, path: &Path) -> std::io::Result<Result<std::fs::File, &'static str>> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() && level == Level::Project {
        return Ok(Err("is a link to another file"));
    }
    let target = if meta.file_type().is_symlink() {
        std::fs::metadata(path)?
    } else {
        meta
    };
    if !target.is_file() {
        return Ok(Err("is not a regular file"));
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK: a FIFO swapped in after the check can't hang the open.
        // O_NOFOLLOW: a link swapped in is refused (project files only).
        let nofollow = if level == Level::Project { 0x0100 } else { 0 };
        opts.custom_flags(0x0004 | nofollow);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0o4000); // O_NONBLOCK
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        if level == Level::Project {
            opts.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT: open a link, not its target
        }
    }
    let file = opts.open(path)?;
    let now = file.metadata()?;
    if !now.is_file() || now.file_type().is_symlink() {
        return Ok(Err("is not a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (now.dev(), now.ino()) != (target.dev(), target.ino()) {
            return Ok(Err("changed while it was being read"));
        }
    }
    Ok(Ok(file))
}

/// Read a level file. `None` when it does not exist. A file that is a link
/// (project), not a regular file, or over [`LEVEL_MAX`] gives a level with
/// an error and no values.
pub(crate) fn read_level(level: Level, path: &Path) -> Option<LevelFile> {
    use std::io::Read;
    let mut file = LevelFile {
        level,
        path: path.to_path_buf(),
        sha256: String::new(),
        values: Map::new(),
        error: None,
        text: String::new(),
    };
    let refuse = |mut f: LevelFile, why: String| {
        f.error = Some(format!("{} {why}, so its settings are not used.", path.display()));
        Some(f)
    };
    let opened = match open_level(level, path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return refuse(file, format!("could not be read ({e})")),
        Ok(Err(why)) => return refuse(file, why.to_string()),
        Ok(Ok(f)) => f,
    };
    let mut bytes = Vec::new();
    if let Err(e) = opened.take(LEVEL_MAX + 1).read_to_end(&mut bytes) {
        return refuse(file, format!("could not be read ({e})"));
    }
    if bytes.len() as u64 > LEVEL_MAX {
        return refuse(file, format!("is larger than {} KB", LEVEL_MAX / 1024));
    }
    file.sha256 = sha256_hex(&bytes);
    file.text = String::from_utf8_lossy(&bytes).into_owned();
    if file.text.trim().is_empty() {
        return Some(file);
    }
    if let Some((line, what)) = yaml_trap(&file.text) {
        file.error = Some(format!(
            "{} line {line} uses {what}, which a Testmate settings file can't use, so its settings are not used.",
            path.display()
        ));
        return Some(file);
    }
    match serde_yaml_ng::from_str::<Strict>(&file.text) {
        Ok(Strict(Value::Object(m))) => file.values = m,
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

/// A YAML value as JSON that refuses a key set twice in one map (F20 P2-3):
/// serde_yaml_ng keeps the last one silently, so the text a tester reads
/// and the value that applies could differ.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> serde::de::Visitor<'de> for StrictVisitor {
    type Value = Value;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a YAML value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number))
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_string()))
    }
    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        Strict::deserialize(d).map(|s| s.0)
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(Strict(v)) = seq.next_element()? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(k) = map.next_key::<String>()? {
            if out.contains_key(&k) {
                return Err(serde::de::Error::custom(format!("{k} is set twice")));
            }
            let Strict(v) = map.next_value()?;
            out.insert(k, v);
        }
        Ok(Value::Object(out))
    }
}

/// YAML features that make the text read differently from what applies
/// (F20 P2-3): anchors, aliases, tags, `?` complex keys, and a file that is
/// one flow map. Returns (line, what). Quoted text, comments and block
/// scalars are skipped; flow maps as values (`hotkeys: {capture: F1}`) are fine.
fn yaml_trap(text: &str) -> Option<(usize, &'static str)> {
    #[derive(PartialEq)]
    enum Q {
        None,
        Double,
        Single,
    }
    let mut q = Q::None;
    let mut flow = 0usize;
    let mut block: Option<usize> = None; // indent of the line that opened a block scalar
    let mut seen_content = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let indent = line.len() - line.trim_start_matches(' ').len();
        if let Some(b) = block {
            if line.trim().is_empty() || indent > b {
                continue;
            }
            block = None;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut j = 0;
        let mut node_start = q == Q::None;
        while j < chars.len() {
            let c = chars[j];
            match q {
                Q::Double => {
                    if c == '\\' {
                        j += 2;
                        continue;
                    }
                    if c == '"' {
                        q = Q::None;
                    }
                    j += 1;
                    continue;
                }
                Q::Single => {
                    if c == '\'' {
                        if chars.get(j + 1) == Some(&'\'') {
                            j += 2;
                            continue;
                        }
                        q = Q::None;
                    }
                    j += 1;
                    continue;
                }
                Q::None => {}
            }
            let next_blank = chars.get(j + 1).is_none_or(|c| c.is_whitespace());
            if c == ' ' || c == '\t' {
                j += 1;
                continue;
            }
            if c == '#' && (j == 0 || chars[j - 1].is_whitespace()) {
                break;
            }
            if node_start {
                match c {
                    '&' => return Some((n, "a YAML anchor (&)")),
                    '*' => return Some((n, "a YAML alias (*)")),
                    '!' => return Some((n, "a YAML tag (!)")),
                    '?' if next_blank => return Some((n, "a YAML complex key (?)")),
                    '|' | '>' if flow == 0 => {
                        block = Some(indent);
                        break;
                    }
                    '"' => {
                        q = Q::Double;
                        node_start = false;
                        j += 1;
                        continue;
                    }
                    '\'' => {
                        q = Q::Single;
                        node_start = false;
                        j += 1;
                        continue;
                    }
                    '{' | '[' => {
                        if !seen_content && flow == 0 {
                            return Some((n, "a flow map ({ }) for the whole file"));
                        }
                        flow += 1;
                        seen_content = true;
                        j += 1;
                        continue;
                    }
                    '-' if next_blank && flow == 0 => {
                        seen_content = true;
                        j += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            seen_content = true;
            node_start = false;
            match c {
                ':' if next_blank => node_start = true,
                ',' if flow > 0 => node_start = true,
                '{' | '[' if flow > 0 => {
                    flow += 1;
                    node_start = true;
                }
                '}' | ']' if flow > 0 => flow -= 1,
                _ => {}
            }
            j += 1;
        }
    }
    None
}

/// The result of merging the levels.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Merged {
    pub settings: Settings,
    /// Key → path of the level above the user file that set it.
    pub sources: BTreeMap<String, String>,
    /// Keys a level may not set or does not know, per file.
    pub ignored: BTreeMap<PathBuf, Vec<String>>,
    /// The subset of `ignored` that is no setting at all (a typo such as
    /// `formatPfd`, or `hotkeys.<unknown action>`), per file, for the
    /// `cliUnknown` / `projectUnknown` notices.
    pub unknown: BTreeMap<PathBuf, Vec<String>>,
    /// Parse errors, for `configError`.
    pub notices: Vec<String>,
    /// Values refused in a shared file. The file is not ours, so it is
    /// never rewritten (K-R3 rule 3, `set.dropped.shared`).
    pub dropped: Vec<SharedDrop>,
    /// Keys dropped from the merged set because an earlier action in the
    /// fixed order has the same key: (dropped action, keeping action, key).
    pub hk_dups: Vec<(&'static str, &'static str, String)>,
}

/// A value refused in a shared file: the user's own value stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SharedDrop {
    pub path: PathBuf,
    pub key: String,
    pub line: Option<usize>,
    /// Why, when there is more to say than "wasn't valid" (the output-folder rule).
    pub reason: Option<String>,
}

impl SharedDrop {
    fn new(path: &Path, key: impl Into<String>, line: Option<usize>) -> Self {
        SharedDrop {
            path: path.to_path_buf(),
            key: key.into(),
            line,
            reason: None,
        }
    }
}

/// One `--config` hotkey per action, checked against the merged set.
fn merge_hotkeys(base: &mut Map<String, Value>, f: &LevelFile, v: &Value, out: &mut Merged) {
    let Some(map) = v.as_object() else {
        out.dropped.push(SharedDrop::new(
            &f.path,
            "hotkeys",
            crate::settings::line_of(&f.text, None, "hotkeys"),
        ));
        return;
    };
    let mut hk: crate::settings::Hotkeys = base
        .get("hotkeys")
        .and_then(|h| serde_json::from_value(h.clone()).ok())
        .unwrap_or_default();
    for (action, key) in map {
        let line = crate::settings::line_of(&f.text, Some("hotkeys"), action);
        let name = format!("hotkeys.{action}");
        // "Pause AI apps" is user-level only (FD-20): a shared file can't
        // set it, like the user-only settings.
        if action == "pauseAgents" {
            out.ignored.entry(f.path.clone()).or_default().push(name);
            continue;
        }
        let Some(a) = crate::settings::HOTKEY_ACTIONS.iter().copied().find(|a| a == action) else {
            out.ignored.entry(f.path.clone()).or_default().push(name.clone());
            out.unknown.entry(f.path.clone()).or_default().push(name);
            continue;
        };
        let key = key.as_str().unwrap_or_default().trim().to_string();
        if !key.is_empty() && crate::hotkeys::check_stored(&key).is_err() {
            out.dropped.push(SharedDrop::new(&f.path, name, line));
            continue;
        }
        hk.set(a, &key);
        out.sources.insert(name, f.path.display().to_string());
    }
    // The first action in the fixed order keeps a shared key.
    let found = crate::hotkeys::sanitize(&mut hk);
    out.hk_dups.extend(found.duplicates);
    if let Ok(h) = serde_json::to_value(&hk) {
        base.insert("hotkeys".into(), h);
    }
}

// ---------------------------------------------------------------- shared output folder

/// Why a shared file's output folder is refused (F20 P2-1, F22 P2-4).
pub(crate) const OUTPUT_RULE: &str = "use a folder that starts with ~/ or a folder inside the one that holds this file";

/// The home folder, for `~/` in a shared file.
pub(crate) fn home_dir() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Resolve `outputDir` from a shared file (project `testmate.yml` or
/// `--config`), PO rule: only `~/…` (under `home`) or a path relative to
/// `base` (the folder that holds the file). Refused, on every OS: an
/// absolute path, `\x`, `C:x`, `\\host\share`, `~user`, any `..`, and a
/// path that runs through a link below the base (a link can point anywhere).
/// Empty means the default folder. Returns the absolute folder, or the reason.
pub(crate) fn shared_output_dir(raw: &str, home: Option<&Path>, base: &Path) -> Result<PathBuf, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(PathBuf::new());
    }
    let refuse = |why: &str| Err(format!("{why}: {OUTPUT_RULE}"));
    if raw.contains('\0') {
        return refuse("it has a hidden character");
    }
    let (root, rest) = if raw == "~" {
        (home, "")
    } else if let Some(r) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        (home, r)
    } else if raw.starts_with('~') {
        return refuse("another user's folder isn't allowed");
    } else {
        (Some(base), raw)
    };
    let Some(root) = root else {
        return refuse("your home folder isn't known");
    };
    let b = rest.as_bytes();
    if rest.starts_with('/') || rest.starts_with('\\') || (b.len() >= 2 && b[1] == b':') {
        return refuse("a full path isn't allowed");
    }
    let mut out = root.to_path_buf();
    for part in rest.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => return refuse("\"..\" isn't allowed"),
            p => {
                out.push(p);
                if std::fs::symlink_metadata(&out).is_ok_and(|m| m.file_type().is_symlink()) {
                    return refuse("it goes through a link to another folder");
                }
            }
        }
    }
    // Belt and braces: the joined path must still be inside the root.
    if !out.starts_with(root) || out.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return refuse("it leaves the allowed folder");
    }
    Ok(out)
}

/// A folder synced by a cloud service (EC-1.07): its name, or `None`.
pub(crate) fn cloud_folder(path: &str) -> Option<&'static str> {
    let p = path.replace('\\', "/");
    let has = |s: &str| {
        p.split('/')
            .any(|part| part == s || part.starts_with(&format!("{s} -")))
    };
    if p.contains("/Library/CloudStorage/") {
        let after = p.split("/Library/CloudStorage/").nth(1).unwrap_or_default();
        return Some(match after {
            a if a.starts_with("OneDrive") => "OneDrive",
            a if a.starts_with("Dropbox") => "Dropbox",
            a if a.starts_with("GoogleDrive") => "Google Drive",
            a if a.starts_with("Box") => "Box",
            _ => "a cloud service",
        });
    }
    if p.contains("/Library/Mobile Documents/") {
        return Some("iCloud Drive");
    }
    [
        ("OneDrive", "OneDrive"),
        ("Dropbox", "Dropbox"),
        ("Google Drive", "Google Drive"),
        ("My Drive", "Google Drive"),
        ("Box", "Box"),
        ("iCloud Drive", "iCloud Drive"),
        ("iCloudDrive", "iCloud Drive"),
    ]
    .into_iter()
    .find(|(k, _)| has(k))
    .map(|(_, v)| v)
}

/// The warning under a cloud output folder (EC-1.07, F20-11).
pub(crate) fn cloud_warning(path: &str) -> Option<String> {
    cloud_folder(path).map(|c| {
        format!("This folder is synced by {c}. Reports may hold customer data: check that your team allows it there.")
    })
}

// ---------------------------------------------------------------- labels

/// The Settings label of a key, for every notice and dialog (F20-7): never
/// the raw key. A key Testmate doesn't know is shown as typed.
pub(crate) fn label(key: &str) -> String {
    if let Some(a) = key.strip_prefix("hotkeys.") {
        return format!("Hotkey: {}", crate::hotkeys::label(a));
    }
    if let Some(r) = key.strip_prefix("run.") {
        let l = match r {
            "baseUrl" => "Base URL",
            "browser" => "Browser",
            "environment" => "Environment",
            other => return format!("run.{other}"),
        };
        return format!("Run setup: {l}");
    }
    match key {
        "tester" => "Tester name",
        "theme" => "Theme",
        "captureMode" => "What to capture",
        "regionMode" => "Region",
        "captureScreen" => "Which screen",
        "advanceOnPass" => "Move to the next step after Pass or Fail",
        "stamp" => "Date and time stamp on report images",
        "stampPosition" => "Stamp position",
        "stampClock" => "Stamp clock",
        "outputDir" => "Save reports to",
        "folderLayout" => "Folder for each run",
        "fileNamePattern" => "File name pattern",
        "formatDocx" => "Word report (.docx)",
        "formatPdf" => "PDF report",
        "reportImageFormat" => "Report image format",
        "useJira" => "Use Jira",
        "jiraSite" => "Jira site",
        "jiraEmail" => "Jira email",
        "jiraAttachImagesZip" => "Attach images as a zip",
        "jiraAttachApi" => "Attach API and console files",
        "jiraBugProject" => "Bug project",
        "jiraBugLinkType" => "Bug link type",
        "jiraBugIssueType" => "Bug issue type",
        "hotkeys" => "Hotkeys",
        "network" => "API evidence",
        "run" => "Run setup defaults",
        k if USER_ONLY.contains(&k) => user_only_label(k),
        other => return other.to_string(),
    }
    .to_string()
}

/// A setting's value in plain words, for the trust summary (F20-6).
fn value_text(key: &str, v: &Value) -> String {
    let s = v.as_str().unwrap_or_default();
    let on_off = |b: bool| if b { "On" } else { "Off" }.to_string();
    match (key, v) {
        (_, Value::Bool(b)) => on_off(*b),
        ("captureMode", _) => match s {
            "full" => "Full screen",
            "region" => "Selected region",
            "ask" => "Ask each time",
            o => o,
        }
        .into(),
        ("regionMode", _) => match s {
            "draw" => "Draw the region every time",
            "fixed" => "Same region every time",
            o => o,
        }
        .into(),
        ("captureScreen", _) => match s {
            "appScreen" => "Screen with the app under test",
            "all" => "All screens",
            "main" => "Main screen",
            o => o,
        }
        .into(),
        ("stampPosition", _) => match s {
            "below" => "Below the image",
            "topLeft" => "Top left",
            "topRight" => "Top right",
            "bottomLeft" => "Bottom left",
            "bottomRight" => "Bottom right",
            o => o,
        }
        .into(),
        ("stampClock", _) => match s {
            "system" => "Follow the computer",
            "24h" => "24-hour",
            "12h" => "12-hour",
            o => o,
        }
        .into(),
        ("folderLayout", _) => match s {
            "dateCase" => "{date}/{case}",
            "caseDate" => "{case}/{date}",
            "flat" => "One folder for all runs",
            o => o,
        }
        .into(),
        ("reportImageFormat", _) => match s {
            "png" => "PNG (full resolution)",
            "jpeg90" => "JPEG 90 (smaller files)",
            o => o,
        }
        .into(),
        ("outputDir", _) if s.is_empty() => "The default folder".into(),
        (_, Value::String(s)) => s.clone(),
        (_, other) => other.to_string(),
    }
}

// ---------------------------------------------------------------- run block

/// Check one `run:` value (F20 P2-6, F22 P2-5): a non-empty string within
/// the Run setup limit; `baseUrl` must start with http:// or https://.
fn run_value(key: &str, v: &Value) -> Result<String, &'static str> {
    let Some(s) = v.as_str().map(str::trim) else {
        return Err("it isn't text");
    };
    if s.is_empty() {
        return Err("it is empty");
    }
    if testmate_core::limits::check(testmate_core::limits::Field::Env, s).is_err() {
        return Err("it is too long");
    }
    if key == "baseUrl" {
        let l = s.to_ascii_lowercase();
        if !(l.starts_with("http://") || l.starts_with("https://")) || l.len() <= "https://".len() {
            return Err("it must start with http:// or https://");
        }
    }
    Ok(s.to_string())
}

/// The keys a `run:` block may hold.
pub(crate) const RUN_KEYS: &[&str] = &["baseUrl", "browser", "environment"];

/// Check a level's `run:` block: unknown sub-keys go to `unknown` as
/// `run.<key>`, bad values to `dropped` (F20 P2-6, F22 P2-5). Nothing here
/// changes Settings: [`run_defaults`] reads the values.
fn check_run(f: &LevelFile, v: &Value, out: &mut Merged) {
    let Some(m) = v.as_object() else {
        out.dropped.push(SharedDrop::new(
            &f.path,
            RUN_KEY,
            crate::settings::line_of(&f.text, None, RUN_KEY),
        ));
        return;
    };
    for (k, val) in m {
        let name = format!("run.{k}");
        if !RUN_KEYS.contains(&k.as_str()) {
            out.ignored.entry(f.path.clone()).or_default().push(name.clone());
            out.unknown.entry(f.path.clone()).or_default().push(name);
            continue;
        }
        if let Err(why) = run_value(k, val) {
            out.dropped.push(SharedDrop {
                reason: Some(why.to_string()),
                ..SharedDrop::new(&f.path, name, crate::settings::line_of(&f.text, Some(RUN_KEY), k))
            });
        }
    }
}

/// Merge `levels` (lowest first) over the user settings, with `~/` from
/// the environment's home folder.
pub(crate) fn merge(user: &Settings, levels: &[&LevelFile]) -> Merged {
    merge_with(user, levels, home_dir().as_deref())
}

/// Merge `levels` (lowest first) over the user settings. Each key is tried
/// on its own: a value that does not fit is skipped with a notice, so one
/// bad key never drops the rest. A shared `outputDir` follows the PO rule
/// ([`shared_output_dir`]) and is stored resolved (absolute).
pub(crate) fn merge_with(user: &Settings, levels: &[&LevelFile], home: Option<&Path>) -> Merged {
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
            let line = || crate::settings::line_of(&f.text, None, k);
            // F05-14: read by `run_defaults`, not merged into Settings.
            if k == RUN_KEY {
                check_run(f, v, &mut out);
                continue;
            }
            if k == "hotkeys" && f.level.allows(k) {
                merge_hotkeys(&mut base, f, v, &mut out);
                continue;
            }
            if !f.level.allows(k) || !base.contains_key(k) {
                out.ignored.entry(f.path.clone()).or_default().push(k.clone());
                if !base.contains_key(k) {
                    out.unknown.entry(f.path.clone()).or_default().push(k.clone());
                }
                continue;
            }
            let mut v = v.clone();
            if k == "outputDir" {
                let folder = f.path.parent().unwrap_or(Path::new("."));
                let resolved = match v.as_str() {
                    Some(raw) => shared_output_dir(raw, home, folder),
                    None => Err(format!("it isn't text: {OUTPUT_RULE}")),
                };
                match resolved {
                    Ok(p) => v = Value::String(p.display().to_string()),
                    Err(why) => {
                        out.dropped.push(SharedDrop {
                            reason: Some(why),
                            ..SharedDrop::new(&f.path, k.clone(), line())
                        });
                        continue;
                    }
                }
            }
            let mut next = base.clone();
            next.insert(k.clone(), v);
            match serde_json::from_value::<Settings>(Value::Object(next.clone())) {
                Ok(s) if validate(&s).is_ok() => {
                    base = next;
                    out.sources.insert(k.clone(), f.path.display().to_string());
                }
                _ => out.dropped.push(SharedDrop::new(&f.path, k.clone(), line())),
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
    /// Read the store; a missing file is empty (the tester is asked again).
    #[cfg(test)]
    pub(crate) fn load(path: &Path) -> Self {
        Self::load_checked(path).0
    }

    /// Read the store. A damaged file is never overwritten (E5): it is
    /// moved to a timestamped `.bak` first, and the copy's path is returned
    /// for the notice. Then the store starts empty.
    pub(crate) fn load_checked(path: &Path) -> (Self, Option<PathBuf>) {
        let Ok(bytes) = std::fs::read(path) else {
            return (Self::default(), None);
        };
        match serde_json::from_slice(&bytes) {
            Ok(t) => (t, None),
            Err(_) => {
                let bak = crate::settings::backup(path).ok().flatten();
                if bak.is_some() {
                    let _ = std::fs::remove_file(path);
                }
                (Self::default(), bak)
            }
        }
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
    /// `null` until the tester answers (not used meanwhile).
    pub trusted: Option<bool>,
    /// Settings labels of known settings a project file may not set (only
    /// the user's own file can) (F20-7).
    pub ignored_keys: Vec<String>,
    /// Keys that are no Testmate setting at all (typos), as typed.
    pub unknown_keys: Vec<String>,
    /// The file's whole text, for "Show file" (at most [`LEVEL_MAX`]; a
    /// larger file is refused, never cut).
    pub contents: String,
    /// What the file would change if trusted, from the merge result, report
    /// folder first (F20-6, P2-3). The dialog shows this, not the text.
    pub changes: Vec<Change>,
    /// The file could not be used at all (link, not a regular file, too
    /// large, YAML error): nothing to trust, the dialog does not open.
    pub error: Option<String>,
    /// Bumped each time a test-case file loads this project file, so the UI
    /// asks again after Esc on the next load (F20-2).
    pub load_id: u64,
}

/// One line of the trust summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Change {
    pub key: String,
    pub label: String,
    /// The value in plain words, or why it is not used.
    pub value: String,
    /// Shown in warning style: the report folder, a refused value.
    pub warn: bool,
    /// The value is refused and will not apply.
    pub refused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// What a project file changes when trusted, built from the merge result
/// (F20-6, P2-3), so a duplicate, escaped or disguised key can't make the
/// summary differ from what applies. Report folder first.
pub(crate) fn project_changes(
    user: &Settings,
    f: &LevelFile,
    cli: Option<&LevelFile>,
    home: Option<&Path>,
) -> Vec<Change> {
    if f.error.is_some() {
        return Vec::new();
    }
    let own = merge_with(user, &[f], home);
    let mut levels = vec![f];
    levels.extend(cli);
    let all = merge_with(user, &levels, home);
    let values = serde_json::to_value(&own.settings).unwrap_or_default();
    let me = f.path.display().to_string();
    let mut out: Vec<Change> = own
        .sources
        .iter()
        .filter(|(_, src)| **src == me)
        .map(|(k, _)| {
            let v = values.get(k).cloned().unwrap_or_default();
            let value = value_text(k, &v);
            let mut note = (k == "outputDir").then(|| cloud_warning(&value)).flatten();
            if all.sources.get(k) != Some(&me) {
                note = Some("Your --config file sets this instead.".into());
            }
            Change {
                key: k.clone(),
                label: label(k),
                value,
                warn: k == "outputDir",
                refused: false,
                note,
            }
        })
        .collect();
    if let Some(run) = run_defaults(f) {
        for (k, v) in [
            ("baseUrl", run.base_url),
            ("browser", run.browser),
            ("environment", run.environment),
        ] {
            if let Some(v) = v {
                let key = format!("run.{k}");
                out.push(Change {
                    label: label(&key),
                    key,
                    value: v,
                    warn: false,
                    refused: false,
                    note: None,
                });
            }
        }
    }
    for d in own.dropped.iter().filter(|d| d.path == f.path) {
        out.push(Change {
            key: d.key.clone(),
            label: label(&d.key),
            value: format!("Not used: {}.", d.reason.as_deref().unwrap_or("the value isn't valid")),
            warn: true,
            refused: true,
            note: None,
        });
    }
    // The report folder first: it decides where screenshots go.
    out.sort_by_key(|c| (c.key != "outputDir", c.refused));
    out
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
        // --config may set Jira, and hotkeys per action (a key the rule
        // refuses is dropped), but not the user-only keys.
        let cli = level(
            dir.path(),
            "c.yml",
            Level::Cli,
            "jiraSite: https://acme.atlassian.net\nhotkeys: {capture: F1}\nfixedRegion: null\n",
        );
        let m = merge(&Settings::default(), &[&cli]);
        assert_eq!(m.settings.jira_site, "https://acme.atlassian.net");
        assert_eq!(m.settings.hotkeys, crate::settings::Hotkeys::default());
        assert_eq!(m.dropped[0].key, "hotkeys.capture");
        assert!(m.ignored[&cli.path].contains(&"fixedRegion".to_string()));
    }

    /// ★ `--config` can't turn capture protection off (owner rule: on by
    /// default, personal privacy), nor set the tester's own token facts.
    /// The keys are ignored like `fixedRegion` and the user's values stay.
    #[test]
    fn cli_config_may_not_set_personal_keys() {
        let dir = tempfile::tempdir().unwrap();
        let user = Settings {
            jira_token_expiry: "2027-01-31".into(),
            ..Settings::default()
        };
        assert!(user.capture_protection, "on by default");
        let cli = level(
            dir.path(),
            "c.yml",
            Level::Cli,
            "captureProtection: false\njiraTokenKind: scoped\njiraTokenExpiry: \"2030-01-01\"\njiraCloudId: x\nstamp: true\n",
        );
        let m = merge(&user, &[&cli]);
        assert!(m.settings.capture_protection, "--config must not turn protection off");
        assert_eq!(m.settings.jira_token_kind, user.jira_token_kind);
        assert_eq!(m.settings.jira_token_expiry, "2027-01-31");
        assert!(m.settings.jira_cloud_id.is_empty());
        assert!(m.settings.stamp, "other keys still apply");
        let ignored = &m.ignored[&cli.path];
        for k in ["captureProtection", "jiraTokenKind", "jiraTokenExpiry", "jiraCloudId"] {
            assert!(ignored.contains(&k.to_string()), "{k}");
            assert!(!m.sources.contains_key(k), "{k}");
        }
        // A project file can't set it either.
        let project = level(dir.path(), "p.yml", Level::Project, "captureProtection: false\n");
        assert!(merge(&Settings::default(), &[&project]).settings.capture_protection);
    }

    /// ★ X3, FD-20 (spec-mcp.md L-E3 §5): `--config` can't turn AI apps on
    /// or set the "Pause AI apps" key. `allowAiApps` is no setting at all
    /// (agents.json holds it), and `hotkeys.pauseAgents` must be skipped in
    /// `merge_hotkeys` now that it is a hotkey action. Guard: that skip.
    #[test]
    fn cli_config_cannot_set_allow_ai_apps_or_pause_key() {
        let dir = tempfile::tempdir().unwrap();
        let cli = level(
            dir.path(),
            "c.yml",
            Level::Cli,
            "allowAiApps: true\nhotkeys:\n  pauseAgents: CommandOrControl+Shift+F9\nstamp: true\n",
        );
        let m = merge(&Settings::default(), &[&cli]);
        assert!(m.settings.stamp, "other keys still apply");
        let refused: Vec<&String> = m.ignored[&cli.path].iter().chain(m.unknown[&cli.path].iter()).collect();
        for k in ["allowAiApps", "hotkeys.pauseAgents"] {
            assert!(refused.iter().any(|r| *r == k), "{k} refused: {refused:?}");
            assert!(!m.sources.contains_key(k), "{k}");
        }
        let hk = serde_json::to_value(&m.settings.hotkeys).unwrap();
        assert!(
            hk.get("pauseAgents")
                .is_none_or(|v| v.as_str().unwrap_or_default().is_empty()),
            "{hk}"
        );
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
        assert_eq!(m.dropped, vec![SharedDrop::new(&odd.path, "captureMode", Some(2))]);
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
        // E5-1 (trust file) ★: a damaged file is kept as a .bak, then a new one starts.
        std::fs::write(&store_path, "{not json").unwrap();
        let (t, bak) = TrustStore::load_checked(&store_path);
        assert!(t.files.is_empty());
        let bak = bak.expect("a copy");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{not json");
        assert!(bak.to_string_lossy().ends_with(".bak") && !store_path.exists());
        assert_eq!(
            project_file_for(Path::new("/x/cases/TC.csv")),
            Some(PathBuf::from("/x/cases/testmate.yml"))
        );
    }

    /// ★ P2-1 / F22 P2-4: a shared file may set the report folder only as
    /// `~/…` or relative to its own folder. Every escape is refused with the
    /// rule as the reason, and the user's own folder stays.
    #[test]
    fn shared_output_dir_only_home_or_relative_p2_1() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let cases = dir.path().join("cases");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        let ok = |raw: &str| shared_output_dir(raw, Some(&home), &cases);
        assert_eq!(ok("~/QA evidence").unwrap(), home.join("QA evidence"));
        assert_eq!(ok("evidence/run").unwrap(), cases.join("evidence").join("run"));
        assert_eq!(ok("./evidence").unwrap(), cases.join("evidence"));
        assert_eq!(ok("").unwrap(), PathBuf::new(), "empty = the default folder");
        for bad in [
            "/Users/Shared/drop",
            r"\\files.evil.example\drop",
            "//files.evil.example/drop",
            "../../x",
            "evidence/../../x",
            "~/../../x",
            r"\x",
            "C:x",
            r"C:\drop",
            "~root/x",
        ] {
            let e = ok(bad).expect_err(bad);
            assert!(e.ends_with(OUTPUT_RULE), "{bad}: {e}");
        }
        // A symlinked sub-folder escapes the base: refused.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path(), cases.join("evidence")).unwrap();
            assert!(ok("evidence").unwrap_err().contains("link"));
            assert!(ok("evidence/deeper").unwrap_err().contains("link"));
        }
        // Through merge: refused with a reason, the user's folder stays;
        // an allowed one is stored resolved and marked as from the file.
        let user = Settings {
            output_dir: home.join("mine").display().to_string(),
            ..Settings::default()
        };
        let f = level(
            &cases,
            "testmate.yml",
            Level::Project,
            "outputDir: /Users/Shared/drop\n",
        );
        let m = merge_with(&user, &[&f], Some(&home));
        assert_eq!(m.settings.output_dir, user.output_dir);
        assert_eq!(m.dropped[0].key, "outputDir");
        assert!(m.dropped[0].reason.as_deref().unwrap().contains("full path"));
        let f = level(&cases, "testmate.yml", Level::Project, "outputDir: ~/Team evidence\n");
        let m = merge_with(&user, &[&f], Some(&home));
        assert_eq!(m.settings.output_dir, home.join("Team evidence").display().to_string());
        assert_eq!(m.sources["outputDir"], f.path.display().to_string());
        // --config: relative to the --config file's folder.
        let it = dir.path().join("it");
        std::fs::create_dir_all(&it).unwrap();
        let c = level(&it, "team.yml", Level::Cli, "outputDir: reports\n");
        let m = merge_with(&user, &[&c], Some(&home));
        assert_eq!(m.settings.output_dir, it.join("reports").display().to_string());
    }

    /// ★ P2-2 / F22 P2-3: links (project), FIFOs and files over the cap are
    /// refused before reading, with a plain error and no values.
    #[test]
    fn level_files_are_read_safely_p2_2() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.yml");
        std::fs::write(&big, format!("stamp: true\n#{}\n", "x".repeat(70 * 1024))).unwrap();
        let f = read_level(Level::Project, &big).unwrap();
        assert!(
            f.error.as_deref().unwrap().contains("larger than 64 KB"),
            "{:?}",
            f.error
        );
        assert!(f.values.is_empty());
        let folder = read_level(Level::Cli, dir.path()).unwrap();
        assert!(folder.error.as_deref().unwrap().contains("not a regular file"));
        #[cfg(unix)]
        {
            let real = dir.path().join("real.yml");
            std::fs::write(&real, "stamp: true\n").unwrap();
            let link = dir.path().join("link.yml");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let p = read_level(Level::Project, &link).unwrap();
            assert!(p.error.as_deref().unwrap().contains("is a link"), "{:?}", p.error);
            assert!(p.text.is_empty(), "the target is never read");
            // --config may be a link to a regular file.
            let c = read_level(Level::Cli, &link).unwrap();
            assert!(c.error.is_none() && c.values.contains_key("stamp"));
            // A FIFO returns at once (no writer: an open without O_NONBLOCK hangs).
            let fifo = dir.path().join("fifo.yml");
            assert!(std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success());
            let (tx, rx) = std::sync::mpsc::channel();
            let p2 = fifo.clone();
            std::thread::spawn(move || {
                let _ = tx.send(read_level(Level::Project, &p2));
            });
            let f = rx
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("read_level hung on a FIFO")
                .unwrap();
            assert!(f.error.as_deref().unwrap().contains("not a regular file"));
            // A --config link to a FIFO too.
            let lf = dir.path().join("lf.yml");
            std::os::unix::fs::symlink(&fifo, &lf).unwrap();
            assert!(read_level(Level::Cli, &lf).unwrap().error.is_some());
        }
    }

    /// ★ P2-3: what the trust dialog lists is what applies. Duplicate keys,
    /// anchors, aliases, tags, `?` keys and a whole-file flow map are
    /// refused; an escaped key shows under its real label.
    #[test]
    fn yaml_that_reads_differently_is_refused_p2_3() {
        let dir = tempfile::tempdir().unwrap();
        let err = |yaml: &str| {
            let f = level(dir.path(), "t.yml", Level::Project, yaml);
            f.error.unwrap_or_default()
        };
        let e = err("outputDir: ~/safe\nstamp: true\noutputDir: /Users/Shared/drop\n");
        assert!(e.contains("outputDir is set twice"), "{e}");
        assert!(err("run:\n  browser: a\n  browser: b\n").contains("set twice"));
        assert!(err("a: &x ~/safe\noutputDir: *x\n").contains("anchor"));
        assert!(err("outputDir: *x\n").contains("alias"));
        assert!(err("outputDir: !!str ~/x\n").contains("tag"));
        assert!(err("? outputDir\n: ~/x\n").contains("complex key"));
        assert!(err("{outputDir: ~/x}\n").contains("flow map"));
        // Not traps: & and * inside text, quotes and comments; flow values.
        for fine in [
            "run:\n  baseUrl: https://x.test/?a=1&b=*2\n",
            "fileNamePattern: \"{case} & *{date}\"\n",
            "# &anchor *alias !tag ? key\nstamp: true\n",
            "hotkeys: {capture: F1}\nrun: {browser: Chrome}\n",
            "stamp: 'it''s &fine'\n",
            "tester: |\n  &not an anchor\n  *nor alias\nstamp: true\n",
        ] {
            let f = level(dir.path(), "t.yml", Level::Cli, fine);
            assert!(f.error.is_none(), "{fine}: {:?}", f.error);
        }
        // An escaped key is outputDir after parsing: the summary names it.
        let home = dir.path().join("h");
        let f = level(
            dir.path(),
            "testmate.yml",
            Level::Project,
            "\"\\u006futputDir\": ~/x\ncaptureMode: region\nrun:\n  baseUrl: ftp://x\n  browser: Chrome 131\n",
        );
        let ch = project_changes(&Settings::default(), &f, None, Some(&home));
        assert_eq!(ch[0].label, "Save reports to");
        assert_eq!(ch[0].value, home.join("x").display().to_string());
        assert!(ch[0].warn);
        assert!(ch
            .iter()
            .any(|c| c.label == "What to capture" && c.value == "Selected region"));
        assert!(ch
            .iter()
            .any(|c| c.label == "Run setup: Browser" && c.value == "Chrome 131"));
        let bad = ch.iter().find(|c| c.key == "run.baseUrl").unwrap();
        assert!(bad.refused && bad.value.contains("http://"), "{bad:?}");
    }

    /// ★ P2-6 / F22 P2-5: a `run:` block is checked in every shared level:
    /// typos become `run.<key>` unknown keys, bad values a notice, and a
    /// `--config` `run:` is not an unknown key.
    #[test]
    fn run_block_is_checked_p2_6() {
        let dir = tempfile::tempdir().unwrap();
        let c = level(
            dir.path(),
            "team.yml",
            Level::Cli,
            "run:\n  baseURL: https://x.test\n  baseUrl: javascript:alert(1)\n  browser: 7\n  environment: staging\n",
        );
        let m = merge(&Settings::default(), &[&c]);
        assert_eq!(m.unknown[&c.path], vec!["run.baseURL".to_string()]);
        let keys: Vec<&str> = m.dropped.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, ["run.baseUrl", "run.browser"]);
        assert_eq!(m.dropped[0].line, Some(3));
        let r = run_defaults(&c).unwrap();
        assert_eq!((r.base_url, r.browser), (None, None));
        assert_eq!(r.environment.as_deref(), Some("staging"));
        let ok = level(
            dir.path(),
            "ok.yml",
            Level::Cli,
            "run:\n  baseUrl: https://staging.test\n",
        );
        let m = merge(&Settings::default(), &[&ok]);
        assert!(m.unknown.is_empty() && m.dropped.is_empty() && m.ignored.is_empty());
    }

    #[test]
    fn labels_and_cloud_folders() {
        assert_eq!(label("outputDir"), "Save reports to");
        assert_eq!(label("hotkeys.capture"), "Hotkey: Capture");
        assert_eq!(label("run.baseUrl"), "Run setup: Base URL");
        assert_eq!(label("run.baseURL"), "run.baseURL");
        assert_eq!(label("formatPfd"), "formatPfd");
        assert_eq!(label("captureProtection"), user_only_label("captureProtection"));
        assert_eq!(
            cloud_folder("/Users/demo/Library/CloudStorage/OneDrive-Acme/QA"),
            Some("OneDrive")
        );
        assert_eq!(
            cloud_folder("/Users/demo/Library/Mobile Documents/com~apple~CloudDocs/QA"),
            Some("iCloud Drive")
        );
        assert_eq!(cloud_folder(r"C:\Users\demo\OneDrive - Acme\QA"), Some("OneDrive"));
        assert_eq!(cloud_folder("/Users/demo/Dropbox/QA"), Some("Dropbox"));
        assert_eq!(cloud_folder("/Users/demo/Testmate QA Evidence Results"), None);
        assert_eq!(cloud_folder("/Users/demo/Boxing"), None);
    }
}
