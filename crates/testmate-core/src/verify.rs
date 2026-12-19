//! Verify run (S3b, spec K3 with K-R1 items 5–11, K-R3 rule 15 and the F15
//! review fixes): compare a run's output folder with its `manifest.json`.
//! Nothing is repaired or rewritten. Pure logic: the folder is read through
//! [`VerifyHost`], so the desktop app, the command line and tests share it
//! (and it builds for wasm).
//!
//! What it proves: every listed file has the same bytes as at export, and
//! nothing unexpected was added. What it can't: an edit to both a file and
//! `manifest.json` (Check against Jira covers that), dates, extended
//! attributes, empty folders and hard links (content only).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::manifest::{Manifest, MANIFEST_FILE, MANIFEST_VERSION};

/// The marker an export leaves until its manifest is written.
pub const IN_PROGRESS_MARKER: &str = ".export-in-progress";
/// The marker listing older reports being moved to the Trash (K-R2 item 10).
pub const TRASH_PENDING_MARKER: &str = ".trash-pending";
/// K-R3 copy `v.unfinished`.
pub const UNFINISHED: &str = "This export didn't finish. Export the run again.";
/// F15-12: a manifest that can't be parsed.
pub const DAMAGED: &str = "manifest.json is damaged or not from Testmate.";
/// P2-7: a manifest that lists nothing.
pub const NOTHING: &str = "manifest.json lists no files, so there is nothing to verify.";
/// The largest `manifest.json` read (P2-1: no unbounded reads). A run with
/// 20,000 files has a manifest of about 3 MB.
pub const MAX_MANIFEST_BYTES: u64 = 32 * 1024 * 1024;

/// What the folder holds at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    /// A symlink or Windows junction: never followed or read.
    Link,
    /// A pipe, device or socket: never opened (P2-1).
    Other,
}

/// One entry of the folder walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `/`-separated, relative to the folder.
    pub path: String,
    pub kind: EntryKind,
    /// Size in bytes (0 for links and other entries).
    pub bytes: u64,
}

/// `manifest.json` as read: its text and the SHA-256 of its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFile {
    pub text: String,
    pub sha256: String,
}

/// How verify reads a folder. Paths are `/`-separated and relative.
pub trait VerifyHost {
    /// `manifest.json` (a regular file, at most [`MAX_MANIFEST_BYTES`]);
    /// `Ok(None)` when there is none.
    fn manifest(&self) -> Result<Option<ManifestFile>, VerifyError>;
    /// Whether a file (a marker) exists at the top of the folder.
    fn has(&self, name: &str) -> bool;
    /// Every file, link and other entry under the folder (links are not followed).
    fn entries(&self) -> Result<Vec<Entry>, VerifyError>;
    /// SHA-256 (lower-case hex) of a regular file, streamed. Never follows
    /// a link or opens a pipe or device.
    fn sha256(&self, rel: &str) -> Result<String, String>;
    /// The first `n` bytes of a regular file (for the OS-file check).
    fn head(&self, rel: &str, n: usize) -> Result<Vec<u8>, String>;
    /// True once the tester pressed Cancel (F15-20).
    fn cancelled(&self) -> bool {
        false
    }
}

/// The state of one row (contract: `state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowState {
    Unchanged,
    Changed,
    Missing,
    Extra,
    /// Listed as removed and not in the folder.
    Removed,
    /// Listed as removed but still in the folder.
    RemovedPresent,
    /// The manifest path points outside the folder, or at a link: not read.
    Unsafe,
    /// A pipe, device or socket: never opened (P2-1).
    NotRegular,
    /// There, but it could not be read (F15-9).
    Unreadable,
    /// Two names that are the same after Unicode normalisation (P2-5).
    NameClash,
}

/// Every state, in the order the summary and the counts list them.
const ORDER: [RowState; 10] = [
    RowState::Changed,
    RowState::Missing,
    RowState::Unreadable,
    RowState::Extra,
    RowState::NotRegular,
    RowState::NameClash,
    RowState::RemovedPresent,
    RowState::Unsafe,
    RowState::Unchanged,
    RowState::Removed,
];

impl RowState {
    /// The words on screen and on the command line (K-R3 copy `v.rows`).
    pub fn words(self) -> &'static str {
        match self {
            RowState::Unchanged => "Unchanged",
            RowState::Changed => "Changed",
            RowState::Missing => "Missing",
            RowState::Extra => "Extra file",
            RowState::Removed => "Removed (as recorded)",
            RowState::RemovedPresent => "Removed but still here",
            RowState::Unsafe => "Not checked: points outside the folder",
            RowState::NotRegular => "Not a regular file",
            RowState::Unreadable => "Can't read",
            RowState::NameClash => "Name clash",
        }
    }

    /// The exit code this state alone gives (K-R3 rule 15).
    pub fn exit_code(self) -> i32 {
        match self {
            RowState::Unchanged | RowState::Removed => 0,
            RowState::Changed
            | RowState::Extra
            | RowState::RemovedPresent
            | RowState::Unsafe
            | RowState::NotRegular
            | RowState::NameClash => 1,
            RowState::Missing | RowState::Unreadable => 2,
        }
    }

    /// Lower-case word for the summary line.
    fn summary_word(self) -> &'static str {
        match self {
            RowState::Changed => "changed",
            RowState::Missing => "missing",
            RowState::Extra => "extra",
            RowState::RemovedPresent => "removed but still here",
            RowState::Unsafe => "not checked",
            RowState::NotRegular => "not a regular file",
            RowState::Unreadable => "can't read",
            RowState::NameClash => "name clash",
            RowState::Unchanged => "unchanged",
            RowState::Removed => "removed as recorded",
        }
    }
}

/// One file's result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// The name as found (may hold control or bidi characters).
    pub path: String,
    /// The name safe to show: see [`display_name`] (P2-2).
    pub display: String,
    /// True when `display` had to escape something.
    pub odd_name: bool,
    pub state: RowState,
}

impl Row {
    fn new(path: String, state: RowState) -> Row {
        let (display, odd_name) = display_name(&path);
        Row {
            path,
            display,
            odd_name,
            state,
        }
    }
}

/// The whole result (contract: `verify_run`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub rows: Vec<Row>,
    /// "All 14 files are unchanged since export." or "1 changed: …" (names escaped).
    pub summary: String,
    pub exit_code: i32,
    /// The manifest layout version (P2-4; before the fix this held the report version).
    pub manifest_version: u32,
    pub report_version: u32,
    pub run_id: String,
    /// SHA-256 of `manifest.json` itself: the value in the Jira upload comment.
    pub manifest_sha256: String,
    /// From the manifest, escaped; `None` in manifests from older builds.
    pub app_version: Option<String>,
    pub exported_at: Option<String>,
    pub run_started_at: Option<String>,
    pub run_ended_at: Option<String>,
}

/// Why a folder could not be verified at all (exit code 2). Paths in the
/// messages are already escaped with [`display_name`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VerifyError {
    #[error("No folder at {0}.")]
    NoFolder(String),
    #[error("{0} is a file, not a run folder.")]
    NotAFolder(String),
    #[error("Can't open {0}: {1}.")]
    CantOpen(String, String),
    #[error("No manifest.json in {0}. This isn't an exported run folder.")]
    NotARun(String),
    #[error("{UNFINISHED}")]
    Unfinished,
    /// The detail is for the app log only (F15-12).
    #[error("{DAMAGED}")]
    BadManifest(String),
    #[error("This run was exported by a newer Testmate (manifest version {0}). Update Testmate to verify it.")]
    NewerManifest(u32),
    #[error("{NOTHING}")]
    Nothing,
    #[error("The folder can't be read: {0}")]
    Unreadable(String),
    #[error("Verify was cancelled.")]
    Cancelled,
}

impl VerifyError {
    pub fn exit_code(&self) -> i32 {
        2
    }
}

/// P2-2: a name safe to print on a terminal or show in the app. C0/C1
/// controls, DEL, bidi controls, zero-width and line-separator characters
/// become `\u{…}`, so a planted file name can't add a line, move the cursor
/// or reorder letters. The flag is true when a dangerous character was
/// escaped.
///
/// A `\` is doubled only where it could be read as part of an escape: a
/// run of `\` just before an escaped character or a literal `u{`. So a
/// literal `\u{202e}` in a name still shows apart from a real U+202E, while
/// a Windows path keeps its plain separators (`C:\Users\a`, not
/// `C:\\Users\\a`). Reading back: before `u{`, an odd run of `\` ends in
/// an escape and an even run is literal; elsewhere every `\` is literal.
pub fn display_name(s: &str) -> (String, bool) {
    let hidden = |c: char| {
        let u = c as u32;
        u < 0x20
            || (0x7f..=0x9f).contains(&u)
            || matches!(u, 0x00ad | 0x061c | 0x180e | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x2064 | 0x2066..=0x206f | 0xfeff | 0xfff9..=0xfffb)
    };
    let mut out = String::with_capacity(s.len());
    let mut odd = false;
    let mut slashes = 0usize; // the run of `\` not yet written
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        let is_hidden = hidden(c);
        let escape_like = is_hidden || (c == 'u' && chars.peek() == Some(&'{'));
        let width = if escape_like { slashes * 2 } else { slashes };
        out.extend(std::iter::repeat_n('\\', width));
        slashes = 0;
        if is_hidden {
            odd = true;
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    (out, odd)
}

/// [`display_name`] without the flag.
pub fn escaped(s: &str) -> String {
    display_name(s).0
}

/// OS files the system writes into any folder, ignored only when they are
/// what they claim to be (F15-7, pass 2): the exact name, a small size and
/// the file format's signature. Anything else, a dotfile included, is an
/// Extra file. `head` is the start of the file (up to [`OS_FILE_HEAD`] bytes).
pub fn os_file(rel: &str, bytes: u64, head: &[u8]) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match name {
        // Finder view settings: "\0\0\0\x01Bud1".
        ".DS_Store" => bytes <= 1024 * 1024 && head.starts_with(b"\0\0\0\x01Bud1"),
        // Windows thumbnail cache: an OLE compound file.
        "Thumbs.db" => bytes <= 4 * 1024 * 1024 && head.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        // Windows folder settings: a short INI text.
        "desktop.ini" => bytes <= 4096 && bytes == head.len() as u64 && ini_text(head),
        // macOS AppleDouble on non-Apple disks: "._name", magic 0x00051607.
        n if n.starts_with("._") && n.len() > 2 => bytes <= 1024 * 1024 && head.starts_with(&[0, 5, 0x16, 7]),
        _ => false,
    }
}

/// How much of a candidate OS file [`os_file`] needs.
pub const OS_FILE_HEAD: usize = 4097;

/// A name that may be an OS file (only these are read for [`os_file`]).
pub fn maybe_os_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") || (name.starts_with("._") && name.len() > 2)
}

/// INI text: UTF-8 (optional BOM) or UTF-16LE with BOM, whose first
/// non-blank character is `[` or `;`, with no NUL or control bytes.
fn ini_text(b: &[u8]) -> bool {
    let text: Option<String> = if let Some(rest) = b.strip_prefix(&[0xff, 0xfe]) {
        if rest.len() % 2 != 0 {
            return false;
        }
        let units: Vec<u16> = rest.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()
    } else {
        std::str::from_utf8(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b))
            .ok()
            .map(str::to_string)
    };
    let Some(t) = text else { return false };
    if t.chars().any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')) {
        return false;
    }
    matches!(t.trim_start().chars().next(), Some('[' | ';'))
}

/// Testmate's own files in the folder that the manifest never lists:
/// `manifest.json` and the two markers at the top. The trash marker is a
/// short text list; anything else under that name is an Extra file.
pub fn testmate_file(rel: &str, bytes: u64, head: &[u8]) -> bool {
    rel == MANIFEST_FILE
        || rel == IN_PROGRESS_MARKER
        || (rel == TRASH_PENDING_MARKER && bytes <= 64 * 1024 && std::str::from_utf8(head).is_ok())
}

/// One rule for the manifest writer and the verifier: true for files that
/// are not part of the run (Testmate's own markers and real OS files).
pub fn skipped(rel: &str, bytes: u64, head: &[u8]) -> bool {
    testmate_file(rel, bytes, head) || os_file(rel, bytes, head)
}

/// True when [`skipped`] needs the file's first bytes to decide.
pub fn needs_head(rel: &str) -> bool {
    rel == TRASH_PENDING_MARKER || maybe_os_file(rel)
}

/// A manifest path that is safe to open (K-R1 item 6): split on `/` only;
/// no `\`, `:`, leading `/`, `..`, `.` or empty part.
fn safe_path(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.contains(['\\', ':', '\0'])
        && !rel.starts_with('/')
        && rel.split('/').all(|p| !p.is_empty() && p != ".." && p != ".")
}

fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// Only the version, read first so a newer layout gets the right message.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionOnly {
    manifest_version: u32,
}

/// Parse `manifest.json` text with the F15-10/F15-12 rules: a newer layout
/// is refused clearly, anything unparsable is "damaged".
pub fn parse_manifest(text: &str) -> Result<Manifest, VerifyError> {
    let v: VersionOnly = serde_json::from_str(text).map_err(|e| VerifyError::BadManifest(e.to_string()))?;
    if v.manifest_version > MANIFEST_VERSION {
        return Err(VerifyError::NewerManifest(v.manifest_version));
    }
    if v.manifest_version == 0 {
        return Err(VerifyError::BadManifest("manifestVersion 0".into()));
    }
    serde_json::from_str(text).map_err(|e| VerifyError::BadManifest(e.to_string()))
}

/// Verify a folder. `progress(done, total)` is called after each file.
pub fn verify(host: &dyn VerifyHost, progress: &mut dyn FnMut(usize, usize)) -> Result<Report, VerifyError> {
    // The marker first (F12 P2-4): a crash before the manifest leaves a
    // folder with the marker and no manifest, which is an unfinished
    // export, not "not a run folder".
    if host.has(IN_PROGRESS_MARKER) {
        return Err(VerifyError::Unfinished);
    }
    let Some(file) = host.manifest()? else {
        return Err(VerifyError::NotARun(String::new()));
    };
    let manifest = parse_manifest(&file.text)?;
    if manifest.files.is_empty() {
        return Err(VerifyError::Nothing);
    }
    // Folder entries by NFC name → (real name, kind). Two names that are
    // the same after NFC (possible on NTFS and ext4) are both reported.
    let mut on_disk: HashMap<String, (String, EntryKind)> = HashMap::new();
    let mut rows: BTreeMap<String, RowState> = BTreeMap::new();
    let mut clashed: std::collections::HashSet<String> = std::collections::HashSet::new();
    for e in host.entries()? {
        if host.cancelled() {
            return Err(VerifyError::Cancelled);
        }
        if e.kind == EntryKind::File && needs_head(&e.path) {
            let head = host.head(&e.path, OS_FILE_HEAD).unwrap_or_default();
            if skipped(&e.path, e.bytes, &head) {
                continue;
            }
        } else if e.path == MANIFEST_FILE && e.kind == EntryKind::File {
            continue;
        }
        let key = nfc(&e.path);
        if let Some((other, _)) = on_disk.remove(&key) {
            rows.insert(other, RowState::NameClash);
            clashed.insert(key.clone());
        }
        if clashed.contains(&key) {
            rows.insert(e.path, RowState::NameClash);
        } else {
            on_disk.insert(key, (e.path, e.kind));
        }
    }
    let total = manifest.files.len() + manifest.removed.len();
    let mut done = 0;
    for (path, entry) in &manifest.files {
        if host.cancelled() {
            return Err(VerifyError::Cancelled);
        }
        let key = nfc(path);
        let state = if !safe_path(path) {
            on_disk.remove(&key);
            RowState::Unsafe
        } else if clashed.contains(&key) {
            RowState::NameClash
        } else {
            match on_disk.remove(&key) {
                None => RowState::Missing,
                Some((_, EntryKind::Link)) => RowState::Unsafe,
                Some((_, EntryKind::Other)) => RowState::NotRegular,
                Some((real, EntryKind::File)) => match host.sha256(&real) {
                    Ok(h) if h.eq_ignore_ascii_case(&entry.sha256) => RowState::Unchanged,
                    Ok(_) => RowState::Changed,
                    Err(_) if host.cancelled() => return Err(VerifyError::Cancelled),
                    Err(_) => RowState::Unreadable,
                },
            }
        };
        rows.insert(path.clone(), state);
        done += 1;
        progress(done, total);
    }
    for r in &manifest.removed {
        let state = if !safe_path(&r.file) {
            RowState::Unsafe
        } else if on_disk.remove(&nfc(&r.file)).is_some() {
            RowState::RemovedPresent
        } else {
            RowState::Removed
        };
        rows.entry(r.file.clone()).or_insert(state);
        done += 1;
        progress(done, total);
    }
    for (_, (real, kind)) in on_disk {
        let state = if kind == EntryKind::Other {
            RowState::NotRegular
        } else {
            RowState::Extra
        };
        rows.insert(real, state);
    }
    let rows: Vec<Row> = rows.into_iter().map(|(path, state)| Row::new(path, state)).collect();
    let exit_code = rows.iter().map(|r| r.state.exit_code()).max().unwrap_or(0);
    let opt = |v: &Option<String>| v.as_deref().map(escaped);
    Ok(Report {
        summary: summary(&rows),
        exit_code,
        manifest_version: manifest.manifest_version,
        report_version: manifest.report_version,
        run_id: manifest.run_id.to_string(),
        manifest_sha256: file.sha256,
        app_version: opt(&manifest.app_version),
        exported_at: opt(&manifest.exported_at),
        run_started_at: opt(&manifest.run_started_at),
        run_ended_at: opt(&manifest.run_ended_at),
        rows,
    })
}

/// "All 14 files are unchanged since export." or "1 changed: images/fig-3.png".
/// Built from counts and escaped names only.
fn summary(rows: &[Row]) -> String {
    let bad: Vec<&Row> = rows.iter().filter(|r| r.state.exit_code() > 0).collect();
    if bad.is_empty() {
        let n = rows.iter().filter(|r| r.state == RowState::Unchanged).count();
        return format!("All {n} files are unchanged since export.");
    }
    let mut parts = Vec::new();
    for state in ORDER.iter().copied().filter(|s| s.exit_code() > 0) {
        let of: Vec<&&Row> = bad.iter().filter(|r| r.state == state).collect();
        if let Some(first) = of.first() {
            parts.push(format!("{} {}: {}", of.len(), state.summary_word(), first.display));
        }
    }
    parts.join(" · ")
}

/// "13 unchanged · 1 changed" (every state present, in a fixed order).
pub fn counts(r: &Report) -> String {
    let parts: Vec<String> = ORDER
        .iter()
        .filter_map(|s| {
            let n = r.rows.iter().filter(|row| row.state == *s).count();
            (n > 0).then(|| format!("{n} {}", s.summary_word()))
        })
        .collect();
    parts.join(" · ")
}

/// `2026-12-18T09:11:08Z` → `2026-12-18 09:11:08 UTC`; anything else as is.
fn utc_words(iso: &str) -> String {
    match iso.strip_suffix('Z') {
        Some(t) if t.len() == 19 && t.as_bytes().get(10) == Some(&b'T') => format!("{} {} UTC", &t[..10], &t[11..]),
        _ => iso.to_string(),
    }
}

/// The result block for "Copy result" and the end of the command-line
/// output (F15-6, F15-15). Built from structured fields; every name and
/// manifest value is escaped. The last line is always the verdict.
/// `folder` is the checked folder as typed or picked, `checked_at` an ISO
/// UTC time and `app` the checking Testmate's version.
pub fn result_text(r: &Report, folder: &str, checked_at: &str, app: &str) -> String {
    let exported = match (&r.exported_at, &r.app_version) {
        (Some(t), Some(v)) => format!("{} by Testmate {v}", utc_words(t)),
        (Some(t), None) => utc_words(t),
        (None, Some(v)) => format!("time not recorded, by Testmate {v}"),
        (None, None) => "not recorded (manifest from an older Testmate)".into(),
    };
    let mut out = String::new();
    out.push_str("Testmate QA Evidence: Verify result\n");
    out.push_str(&format!("Folder: {}\n", escaped(folder)));
    out.push_str(&format!(
        "Checked: {} by Testmate {}\n",
        utc_words(checked_at),
        escaped(app)
    ));
    out.push_str(&format!(
        "Run: {} · report version {} · manifest version {}\n",
        r.run_id, r.report_version, r.manifest_version
    ));
    out.push_str(&format!("Exported: {exported}\n"));
    out.push_str(&format!("manifest.json SHA-256: {}\n", r.manifest_sha256));
    out.push_str(&format!("Files: {}\n", counts(r)));
    out.push_str(&format!("Result: {}\n", r.summary));
    out
}

/// The line between the rows and the result block on the command line.
pub const SEPARATOR: &str = "----------------------------------------";

/// The command-line text: one row per file (problems first), a separator,
/// then [`result_text`]. A name can't start a new line (P2-2), so the last
/// line is always the real verdict.
pub fn cli_text(r: &Report, folder: &str, checked_at: &str, app: &str) -> String {
    let width = ORDER
        .iter()
        .filter(|s| r.rows.iter().any(|row| row.state == **s))
        .map(|s| s.words().chars().count())
        .max()
        .unwrap_or(0);
    let rank = |s: RowState| ORDER.iter().position(|o| *o == s).unwrap_or(0);
    let mut rows: Vec<&Row> = r.rows.iter().collect();
    rows.sort_by_key(|row| rank(row.state));
    let mut out = String::new();
    for row in rows {
        let w = row.state.words();
        let pad = width.saturating_sub(w.chars().count());
        let note = if row.odd_name {
            "  (name has hidden characters)"
        } else {
            ""
        };
        out.push_str(&format!("{w}{}  {}{note}\n", " ".repeat(pad), row.display));
    }
    out.push_str(SEPARATOR);
    out.push('\n');
    out.push_str(&result_text(r, folder, checked_at, app));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{FileEntry, RemovedEntry};
    use std::cell::RefCell;

    /// A folder in memory: path → (kind, sha, content head).
    #[derive(Default)]
    struct Mem {
        manifest: Option<String>,
        markers: Vec<String>,
        files: Vec<(String, EntryKind, String)>,
        /// Content of files that are read with `head` (OS files).
        content: Vec<(String, Vec<u8>)>,
        unreadable: Vec<String>,
        read: RefCell<Vec<String>>,
    }

    impl VerifyHost for Mem {
        fn manifest(&self) -> Result<Option<ManifestFile>, VerifyError> {
            Ok(self.manifest.clone().map(|text| ManifestFile {
                text,
                sha256: "m".repeat(64),
            }))
        }
        fn has(&self, name: &str) -> bool {
            self.markers.iter().any(|m| m == name)
        }
        fn entries(&self) -> Result<Vec<Entry>, VerifyError> {
            Ok(self
                .files
                .iter()
                .map(|(p, k, _)| Entry {
                    path: p.clone(),
                    kind: *k,
                    bytes: self
                        .content
                        .iter()
                        .find(|(c, _)| c == p)
                        .map_or(1, |(_, b)| b.len() as u64),
                })
                .collect())
        }
        fn sha256(&self, rel: &str) -> Result<String, String> {
            self.read.borrow_mut().push(rel.to_string());
            if self.unreadable.iter().any(|u| u == rel) {
                return Err("permission denied".into());
            }
            self.files
                .iter()
                .find(|(p, k, _)| p == rel && *k == EntryKind::File)
                .map(|(_, _, h)| h.clone())
                .ok_or_else(|| "gone".to_string())
        }
        fn head(&self, rel: &str, n: usize) -> Result<Vec<u8>, String> {
            Ok(self
                .content
                .iter()
                .find(|(c, _)| c == rel)
                .map(|(_, b)| b[..b.len().min(n)].to_vec())
                .unwrap_or_default())
        }
    }

    fn sha(c: char) -> String {
        c.to_string().repeat(64)
    }

    fn folder(files: &[(&str, char)], removed: &[&str]) -> Mem {
        let mut m = Manifest::new(uuid::Uuid::nil(), 2);
        for (p, c) in files {
            m.files.insert(
                (*p).into(),
                FileEntry {
                    sha256: sha(*c),
                    bytes: 1,
                    excluded_from_upload: false,
                },
            );
        }
        m.removed = removed
            .iter()
            .map(|f| RemovedEntry {
                file: (*f).into(),
                sha256: sha('r'),
            })
            .collect();
        Mem {
            manifest: Some(m.to_json().unwrap()),
            files: files
                .iter()
                .map(|(p, c)| ((*p).to_string(), EntryKind::File, sha(*c)))
                .collect(),
            ..Mem::default()
        }
    }

    fn run(m: &Mem) -> Result<Report, VerifyError> {
        verify(m, &mut |_, _| {})
    }

    fn state(r: &Report, p: &str) -> Option<RowState> {
        r.rows.iter().find(|row| row.path == p).map(|row| row.state)
    }

    /// K3-1: all unchanged gives 0; one edited image gives Changed and 1;
    /// no manifest gives "not a run folder" (exit 2).
    #[test]
    fn unchanged_changed_and_no_manifest_k3_1() {
        let mut m = folder(&[("a.pdf", 'a'), ("images/step-x_1.png", 'b')], &[]);
        m.files.push((MANIFEST_FILE.into(), EntryKind::File, sha('m')));
        let r = run(&m).unwrap();
        assert_eq!(r.exit_code, 0);
        assert_eq!(r.summary, "All 2 files are unchanged since export.");
        m.files[1].2 = sha('c');
        let r = run(&m).unwrap();
        assert_eq!(r.exit_code, 1);
        assert_eq!(r.rows[1].state, RowState::Changed);
        assert_eq!(r.summary, "1 changed: images/step-x_1.png");
        m.manifest = None;
        let e = run(&m).unwrap_err();
        assert!(matches!(e, VerifyError::NotARun(_)) && e.exit_code() == 2);
        let mut p = 0;
        let m = folder(&[("a.pdf", 'a'), ("b.pdf", 'b')], &["images/r.png"]);
        verify(&m, &mut |done, total| {
            p = done;
            assert_eq!(total, 3);
        })
        .unwrap();
        assert_eq!(p, 3, "progress reaches the end");
    }

    /// ★ P2-4: `manifestVersion` is the layout version (1), and the report
    /// version is its own field; the manifest hash is passed through.
    #[test]
    fn manifest_and_report_version_are_separate_p2_4() {
        let m = folder(&[("a.pdf", 'a')], &[]);
        let r = run(&m).unwrap();
        assert_eq!((r.manifest_version, r.report_version), (MANIFEST_VERSION, 2));
        assert_eq!(r.manifest_sha256, "m".repeat(64));
        assert_eq!(r.run_id, uuid::Uuid::nil().to_string());
    }

    /// K3-2: `../x`, `C:\x`, an absolute path or a link: "unsafe", never
    /// opened, exit 1.
    #[test]
    fn unsafe_paths_are_never_read_k3_2() {
        let mut m = folder(
            &[("../x", 'a'), ("C:\\x", 'b'), ("/etc/passwd", 'c'), ("ok.pdf", 'd')],
            &[],
        );
        m.files.push(("link.pdf".into(), EntryKind::Link, sha('e')));
        let mut man: Manifest = serde_json::from_str(m.manifest.as_deref().unwrap()).unwrap();
        man.files.insert(
            "link.pdf".into(),
            FileEntry {
                sha256: sha('e'),
                bytes: 1,
                excluded_from_upload: false,
            },
        );
        m.manifest = Some(man.to_json().unwrap());
        let r = run(&m).unwrap();
        for p in ["../x", "C:\\x", "/etc/passwd", "link.pdf"] {
            assert_eq!(state(&r, p), Some(RowState::Unsafe), "{p}");
        }
        assert_eq!(*m.read.borrow(), ["ok.pdf"], "only the safe file was read");
        assert_eq!(r.exit_code, 1);
        for bad in ["a//b", "a/./b", "", "a\\b", "a:b"] {
            assert!(!safe_path(bad), "{bad}");
        }
        assert!(safe_path("images/step-1_2.png"));
    }

    /// ★ P2-1: a pipe or device in place of a listed file, or as an extra,
    /// is "Not a regular file" and is never opened.
    #[test]
    fn pipes_and_devices_are_never_opened_p2_1() {
        let mut m = folder(&[("session.jsonl", 'a'), ("b.pdf", 'b')], &[]);
        m.files[0].1 = EntryKind::Other;
        m.files.push(("images/fifo".into(), EntryKind::Other, String::new()));
        let r = run(&m).unwrap();
        assert_eq!(state(&r, "session.jsonl"), Some(RowState::NotRegular));
        assert_eq!(state(&r, "images/fifo"), Some(RowState::NotRegular));
        assert_eq!(*m.read.borrow(), ["b.pdf"]);
        assert_eq!(r.exit_code, 1);
        assert_eq!(RowState::NotRegular.words(), "Not a regular file");
    }

    /// K3-3: removed as recorded is not Missing; removed but present gives 1;
    /// real OS files are ignored; a missing file wins with 2.
    #[test]
    fn removed_ignored_and_exit_code_order_k3_3() {
        let mut m = folder(&[("a.pdf", 'a')], &["images/gone.png", "images/back.png"]);
        m.files.push(("images/back.png".into(), EntryKind::File, sha('r')));
        let ds = b"\0\0\0\x01Bud1\0\0".to_vec();
        m.files.push((".DS_Store".into(), EntryKind::File, sha('z')));
        m.content.push((".DS_Store".into(), ds));
        m.files.push((TRASH_PENDING_MARKER.into(), EntryKind::File, sha('z')));
        m.content.push((TRASH_PENDING_MARKER.into(), b"/x/old.pdf\n".to_vec()));
        let r = run(&m).unwrap();
        assert_eq!(state(&r, "images/gone.png"), Some(RowState::Removed));
        assert_eq!(state(&r, "images/back.png"), Some(RowState::RemovedPresent));
        assert_eq!(state(&r, ".DS_Store"), None);
        assert_eq!(state(&r, TRASH_PENDING_MARKER), None);
        assert_eq!(r.exit_code, 1);
        // An extra file is 1; a missing file is 2 and beats it.
        m.files.push(("notes.txt".into(), EntryKind::File, sha('n')));
        m.files.retain(|(p, _, _)| p != "a.pdf");
        let r = run(&m).unwrap();
        assert_eq!(r.exit_code, 2);
        assert!(
            r.summary.contains("1 missing: a.pdf") && r.summary.contains("1 extra: notes.txt"),
            "{}",
            r.summary
        );
        // The export did not finish.
        m.markers.push(IN_PROGRESS_MARKER.into());
        assert_eq!(run(&m).unwrap_err(), VerifyError::Unfinished);
    }

    /// ★ F12 P2-4: a half export (the marker, no manifest yet) says the
    /// export didn't finish, not "not a run folder".
    #[test]
    fn marker_without_manifest_is_unfinished_f12_p2_4() {
        let mut m = folder(&[("a.pdf", 'a')], &[]);
        m.manifest = None;
        m.markers.push(IN_PROGRESS_MARKER.into());
        assert_eq!(run(&m).unwrap_err(), VerifyError::Unfinished);
    }

    /// ★ F15-7: dotfiles and dot-folders are Extra files; OS file names are
    /// ignored only when size and format match (a 690 KB PDF named
    /// `Desktop.ini`, a PNG named `THUMBS.DB`, a fake `.DS_Store`: Extra).
    #[test]
    fn dotfiles_and_fake_os_files_are_extra_f15_7() {
        let mut m = folder(&[("a.pdf", 'a')], &[]);
        let pdf = {
            let mut b = b"%PDF-1.7\n".to_vec();
            b.resize(690 * 1024, b'x');
            b
        };
        let png = b"\x89PNG\r\n\x1a\n....".to_vec();
        let cases: Vec<(&str, Vec<u8>)> = vec![
            (".hidden-evidence.png", png.clone()),
            (".cache/swap.png", png.clone()),
            ("Desktop.ini", pdf.clone()),
            ("desktop.ini", pdf),
            ("images/THUMBS.DB", png.clone()),
            ("images/Thumbs.db", png.clone()),
            (".DS_Store", png.clone()),
            ("._a.pdf", png),
            (".x.0123.tmp", b"x".to_vec()),
            (TRASH_PENDING_MARKER, vec![0xff, 0xfe, 0x00]),
        ];
        for (p, b) in &cases {
            m.files.push(((*p).into(), EntryKind::File, sha('z')));
            m.content.push(((*p).into(), b.clone()));
        }
        // The real ones stay ignored.
        let real: Vec<(&str, Vec<u8>)> = vec![
            ("images/.DS_Store", b"\0\0\0\x01Bud1\0\0\x10\0".to_vec()),
            (
                "images/sub/Thumbs.db",
                vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0],
            ),
            (
                "desktop.ini".replace("desktop", "images/desktop").leak(),
                b"\xef\xbb\xbf\r\n[.ShellClassInfo]\r\nIconResource=x\r\n".to_vec(),
            ),
            ("images/._a.png", vec![0, 5, 0x16, 7, 0, 2]),
        ];
        for (p, b) in &real {
            m.files.push(((*p).into(), EntryKind::File, sha('z')));
            m.content.push(((*p).into(), b.clone()));
        }
        let r = run(&m).unwrap();
        for (p, _) in &cases {
            assert_eq!(state(&r, p), Some(RowState::Extra), "{p}");
        }
        for (p, _) in &real {
            assert_eq!(state(&r, p), None, "{p}");
        }
        assert_eq!(r.exit_code, 1);
    }

    /// ★ F15-9: a file that is there but can't be read is "Can't read"
    /// (exit 2), not Missing.
    #[test]
    fn unreadable_is_not_missing_f15_9() {
        let mut m = folder(&[("a.pdf", 'a'), ("session.jsonl", 'b')], &[]);
        m.unreadable.push("session.jsonl".into());
        let r = run(&m).unwrap();
        assert_eq!(state(&r, "session.jsonl"), Some(RowState::Unreadable));
        assert_eq!(r.exit_code, 2);
        assert_eq!(r.summary, "1 can't read: session.jsonl");
    }

    /// ★ F15-10, F15-12, P2-7: a newer manifest is refused with a clear
    /// message, a damaged one is plain words, and an empty file list is
    /// "nothing to verify" (all exit 2).
    #[test]
    fn newer_damaged_and_empty_manifests_are_refused() {
        let mut m = folder(&[("a.pdf", 'a')], &[]);
        let good = m.manifest.clone().unwrap();
        m.manifest = Some(good.replace("\"manifestVersion\": 1", "\"manifestVersion\": 99"));
        let e = run(&m).unwrap_err();
        assert_eq!(e, VerifyError::NewerManifest(99));
        assert_eq!(
            e.to_string(),
            "This run was exported by a newer Testmate (manifest version 99). Update Testmate to verify it."
        );
        for bad in ["{}", "", "not json", "{\"manifestVersion\": 0}"] {
            m.manifest = Some(bad.into());
            let e = run(&m).unwrap_err();
            assert!(matches!(e, VerifyError::BadManifest(_)), "{bad}: {e:?}");
            assert_eq!(e.to_string(), DAMAGED);
        }
        let mut empty = Manifest::new(uuid::Uuid::nil(), 1);
        empty.files.clear();
        let m = Mem {
            manifest: Some(empty.to_json().unwrap()),
            ..Mem::default()
        };
        let e = run(&m).unwrap_err();
        assert_eq!((e.clone(), e.exit_code()), (VerifyError::Nothing, 2));
    }

    /// ★ P2-5: two names that are the same after NFC are both reported as a
    /// name clash, not merged.
    #[test]
    fn nfc_name_clashes_are_reported_p2_5() {
        let mut m = folder(&[("caf\u{e9}.pdf", 'a'), ("b.pdf", 'b')], &[]);
        m.files.push(("cafe\u{301}.pdf".into(), EntryKind::File, sha('x')));
        let r = run(&m).unwrap();
        assert_eq!(state(&r, "caf\u{e9}.pdf"), Some(RowState::NameClash));
        assert_eq!(state(&r, "cafe\u{301}.pdf"), Some(RowState::NameClash));
        assert_eq!(state(&r, "b.pdf"), Some(RowState::Unchanged));
        assert_eq!(r.exit_code, 1);
    }

    #[test]
    fn names_compare_after_nfc() {
        // "é" composed in the manifest, decomposed on disk (macOS-style).
        let mut m = folder(&[("caf\u{e9}.pdf", 'a')], &[]);
        m.files[0].0 = "cafe\u{301}.pdf".into();
        let r = run(&m).unwrap();
        assert_eq!(r.exit_code, 0, "{:?}", r.rows);
        let text = cli_text(&r, "/f", "2026-12-19T10:00:00Z", "0.1.0");
        assert!(text.starts_with("Unchanged  caf"), "{text}");
        assert!(
            text.ends_with("Result: All 1 files are unchanged since export.\n"),
            "{text}"
        );
    }

    /// ★ P2-2: a planted name with a newline, ESC or U+202E is printed
    /// escaped and flagged; the output's last line is the real verdict.
    #[test]
    fn hostile_names_are_escaped_and_the_verdict_is_last_p2_2() {
        let forged = "z\nUnchanged  session.jsonl\nResult: All 6 files are unchanged since export.";
        let names = [
            forged,
            "e\u{1b}[2K\u{1b}[1Gx",
            "images/evil\u{202e}gnp.exe",
            "zero\u{200b}width",
        ];
        let mut m = folder(&[("a.pdf", 'a')], &[]);
        for n in names {
            m.files.push((n.into(), EntryKind::File, sha('z')));
        }
        let r = run(&m).unwrap();
        assert_eq!(r.exit_code, 1);
        let text = cli_text(&r, "/runs/x\ny", "2026-12-19T10:00:00Z", "0.1.0");
        for c in ['\u{1b}', '\u{202e}', '\u{200b}'] {
            assert!(!text.contains(c), "{c:?} in {text}");
        }
        assert!(
            text.contains("images/evil\\u{202e}gnp.exe  (name has hidden characters)"),
            "{text}"
        );
        assert!(text.contains("Folder: /runs/x\\u{a}y"), "{text}");
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines.last().unwrap().starts_with("Result: 4 extra: "), "{text}");
        assert_eq!(lines.iter().filter(|l| l.starts_with("Result:")).count(), 1, "{text}");
        assert!(r.summary.lines().count() == 1);
        let row = r.rows.iter().find(|row| row.path == names[2]).unwrap();
        assert!(row.odd_name && row.display == "images/evil\\u{202e}gnp.exe");
        assert_eq!(display_name("plain é.png"), ("plain é.png".into(), false));
    }

    /// ★ Windows CI: a Windows path keeps its plain `\` separators (the old
    /// code showed `C:\\Users\\…`), and a `\` is still doubled where it
    /// could be read as an escape, so every shown name reads back one way.
    #[test]
    fn windows_paths_keep_single_backslashes() {
        let win = r"C:\Users\RUNNER~1\AppData\Local\Temp\nope";
        assert_eq!(display_name(win), (win.to_string(), false));
        assert_eq!(escaped(r"a\b.png"), r"a\b.png");
        assert_eq!(escaped(r"\\server\share\"), r"\\server\share\");
        // Hidden characters are still escaped and flagged.
        assert_eq!(display_name("C:\\a\u{202e}b"), (r"C:\a\u{202e}b".into(), true));
        // A literal `\u{202e}` can't pass for an escaped U+202E.
        let cases = [
            "\u{202e}",     // a real U+202E
            r"\u{202e}",    // the six literal characters
            "\\\u{202e}",   // a `\`, then a real U+202E
            r"\\u{202e}",   // `\\` then the literal text
            "\\\\\u{202e}", // `\\` then a real U+202E
            r"x\",
            r"x\\",
        ];
        let shown: Vec<String> = cases.iter().map(|c| escaped(c)).collect();
        assert_eq!(
            shown,
            [
                r"\u{202e}",
                r"\\u{202e}",
                r"\\\u{202e}",
                r"\\\\u{202e}",
                r"\\\\\u{202e}",
                r"x\",
                r"x\\",
            ]
        );
        let unique: std::collections::HashSet<&String> = shown.iter().collect();
        assert_eq!(unique.len(), cases.len(), "{shown:?}");
    }

    /// ★ F15-6/F15-15: the result block names the folder, times, versions,
    /// the manifest SHA-256 and counts, with the verdict last.
    #[test]
    fn result_text_has_every_field_f15_6() {
        let mut m = folder(&[("a.pdf", 'a'), ("b.pdf", 'b')], &[]);
        let mut man: Manifest = serde_json::from_str(m.manifest.as_deref().unwrap()).unwrap();
        man.app_version = Some("0.1.0".into());
        man.exported_at = Some("2026-12-18T09:11:08Z".into());
        m.manifest = Some(man.to_json().unwrap());
        m.files[1].2 = sha('c');
        let r = run(&m).unwrap();
        assert_eq!(r.exported_at.as_deref(), Some("2026-12-18T09:11:08Z"));
        let t = result_text(&r, "/r/TC-014", "2026-12-19T10:00:00Z", "0.2.0");
        assert_eq!(
            t,
            format!(
                "Testmate QA Evidence: Verify result\nFolder: /r/TC-014\nChecked: 2026-12-19 10:00:00 UTC by Testmate 0.2.0\n\
                 Run: {} · report version 2 · manifest version 1\nExported: 2026-12-18 09:11:08 UTC by Testmate 0.1.0\n\
                 manifest.json SHA-256: {}\nFiles: 1 changed · 1 unchanged\nResult: 1 changed: b.pdf\n",
                uuid::Uuid::nil(),
                "m".repeat(64)
            )
        );
        // An older manifest says so.
        let m = folder(&[("a.pdf", 'a')], &[]);
        let t = result_text(&run(&m).unwrap(), "/r", "2026-12-19T10:00:00Z", "0.2.0");
        assert!(
            t.contains("Exported: not recorded (manifest from an older Testmate)\n"),
            "{t}"
        );
    }

    /// F15-20: a cancelled check stops with Cancelled.
    #[test]
    fn cancel_stops_the_check() {
        struct Stop(Mem);
        impl VerifyHost for Stop {
            fn manifest(&self) -> Result<Option<ManifestFile>, VerifyError> {
                self.0.manifest()
            }
            fn has(&self, n: &str) -> bool {
                self.0.has(n)
            }
            fn entries(&self) -> Result<Vec<Entry>, VerifyError> {
                self.0.entries()
            }
            fn sha256(&self, rel: &str) -> Result<String, String> {
                self.0.sha256(rel)
            }
            fn head(&self, rel: &str, n: usize) -> Result<Vec<u8>, String> {
                self.0.head(rel, n)
            }
            fn cancelled(&self) -> bool {
                true
            }
        }
        let s = Stop(folder(&[("a.pdf", 'a')], &[]));
        assert_eq!(verify(&s, &mut |_, _| {}).unwrap_err(), VerifyError::Cancelled);
        assert!(s.0.read.borrow().is_empty());
    }
}
