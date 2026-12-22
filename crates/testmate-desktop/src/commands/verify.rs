//! Verify run (S3b, spec K3, F15 fixes): the folder check from the app and
//! from the command line. The rules live in `testmate_core::verify`; this
//! module reads the folder: it is canonicalized once, walked without
//! following links (`symlink_metadata`, which also sees Windows junctions),
//! and only regular files are opened ([`open_regular`]: never a link, pipe
//! or device, and never more than a set number of bytes for whole reads).

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use sha2::{Digest, Sha256};
use testmate_core::eventlog::LOG_FILE;
use testmate_core::manifest::{Manifest, MANIFEST_FILE};
use testmate_core::verify::{self, escaped, Entry, EntryKind, ManifestFile, VerifyError, VerifyHost};
use testmate_core::Run;

use super::*;

/// Event: `{done, total}` while a folder is checked.
pub(crate) const VERIFY_PROGRESS: &str = "verify-progress";
/// The largest `session.jsonl` read for the Jira key (P2-1).
const MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;

/// Set by `verify_cancel`; cleared when a check starts (F15-20).
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Text of the error for a file that is not a regular file.
const NOT_REGULAR: &str = "not a regular file";

/// `O_NONBLOCK`: opening a pipe that appeared after the walk returns at
/// once instead of waiting for a writer (P2-1). Values from the platform
/// headers; 0 where unknown (the type check after open still refuses it).
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
const O_NONBLOCK: i32 = 0x0004;
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "loongarch64"
    )
))]
const O_NONBLOCK: i32 = 0o4000;
#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        all(
            any(target_os = "linux", target_os = "android"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64",
                target_arch = "riscv64",
                target_arch = "powerpc64",
                target_arch = "s390x",
                target_arch = "loongarch64"
            )
        )
    ))
))]
const O_NONBLOCK: i32 = 0;

/// Open a regular file for reading, refusing links, pipes, devices and
/// sockets (P2-1). The type is checked before the open (`symlink_metadata`,
/// which never opens anything) and again on the open handle; on Unix the
/// two must be the same file, so a swap in between is refused too.
pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
    let before = std::fs::symlink_metadata(path)?;
    if !before.file_type().is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, NOT_REGULAR));
    }
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: open a link itself, never its target.
        o.custom_flags(0x0020_0000);
    }
    let f = o.open(path)?;
    let after = f.metadata()?;
    if !after.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, NOT_REGULAR));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (before.dev(), before.ino()) != (after.dev(), after.ino()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, NOT_REGULAR));
        }
    }
    Ok(f)
}

/// Read a whole regular file of at most `cap` bytes (P2-1: no unbounded reads).
pub(crate) fn read_regular(path: &Path, cap: u64) -> io::Result<Vec<u8>> {
    let f = open_regular(path)?;
    let mut out = Vec::new();
    f.take(cap + 1).read_to_end(&mut out)?;
    if out.len() as u64 > cap {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too large"));
    }
    Ok(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `manifest.json` of a folder, read safely; `Ok(None)` when there is none.
pub(crate) fn read_manifest(root: &Path) -> Result<Option<ManifestFile>, VerifyError> {
    let p = root.join(MANIFEST_FILE);
    match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(VerifyError::BadManifest(e.to_string())),
        Ok(m) if !m.is_file() => Err(VerifyError::BadManifest("manifest.json is not a plain file".into())),
        Ok(m) if m.len() > verify::MAX_MANIFEST_BYTES => {
            Err(VerifyError::BadManifest("manifest.json is too large".into()))
        }
        Ok(_) => {
            let bytes =
                read_regular(&p, verify::MAX_MANIFEST_BYTES).map_err(|e| VerifyError::BadManifest(e.to_string()))?;
            let sha256 = hex(&Sha256::digest(&bytes));
            let text = String::from_utf8(bytes).map_err(|e| VerifyError::BadManifest(e.to_string()))?;
            Ok(Some(ManifestFile { text, sha256 }))
        }
    }
}

/// A run folder on disk.
pub(crate) struct FsHost {
    root: PathBuf,
    /// The folder as given, escaped, for messages.
    label: String,
    cancel: Option<&'static AtomicBool>,
}

impl FsHost {
    /// The folder, canonicalized once (K-R1 item 6). Each failure has its
    /// own message (F15-8).
    pub(crate) fn new(folder: &Path) -> Result<FsHost, VerifyError> {
        let label = escaped(&folder.display().to_string());
        let meta = std::fs::metadata(folder).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => VerifyError::NoFolder(label.clone()),
            io::ErrorKind::PermissionDenied => VerifyError::CantOpen(label.clone(), "permission denied".into()),
            _ => VerifyError::CantOpen(label.clone(), e.to_string()),
        })?;
        if !meta.is_dir() {
            return Err(VerifyError::NotAFolder(label));
        }
        let root = std::fs::canonicalize(folder).map_err(|e| VerifyError::CantOpen(label.clone(), e.to_string()))?;
        if let Err(e) = std::fs::read_dir(&root) {
            let why = if e.kind() == io::ErrorKind::PermissionDenied {
                "permission denied".to_string()
            } else {
                e.to_string()
            };
            return Err(VerifyError::CantOpen(label, why));
        }
        Ok(FsHost {
            root,
            label,
            cancel: None,
        })
    }

    fn path_of(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.root.clone(), |p, part| p.join(part))
    }
}

impl VerifyHost for FsHost {
    fn manifest(&self) -> Result<Option<ManifestFile>, VerifyError> {
        read_manifest(&self.root)
    }

    fn has(&self, name: &str) -> bool {
        std::fs::symlink_metadata(self.root.join(name)).is_ok()
    }

    fn entries(&self) -> Result<Vec<Entry>, VerifyError> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        let unreadable = |p: &Path, e: io::Error| {
            let rel = p.strip_prefix(&self.root).unwrap_or(p).display().to_string();
            VerifyError::Unreadable(format!("{}: {e}", escaped(&rel)))
        };
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).map_err(|e| unreadable(&dir, e))? {
                if self.cancelled() {
                    return Err(VerifyError::Cancelled);
                }
                let entry = entry.map_err(|e| unreadable(&dir, e))?;
                let path = entry.path();
                let meta = std::fs::symlink_metadata(&path).map_err(|e| unreadable(&path, e))?;
                let ft = meta.file_type();
                let rel = match path.strip_prefix(&self.root) {
                    Ok(r) => r
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/"),
                    Err(_) => continue,
                };
                let (kind, bytes) = if ft.is_symlink() {
                    (EntryKind::Link, 0)
                } else if ft.is_dir() {
                    stack.push(path);
                    continue;
                } else if ft.is_file() {
                    (EntryKind::File, meta.len())
                } else {
                    (EntryKind::Other, 0)
                };
                out.push(Entry { path: rel, kind, bytes });
            }
        }
        Ok(out)
    }

    fn sha256(&self, rel: &str) -> Result<String, String> {
        // `rel` comes from the walk above, so it is inside the folder.
        let mut f = open_regular(&self.path_of(rel)).map_err(|e| e.to_string())?;
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if self.cancelled() {
                return Err("cancelled".into());
            }
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        Ok(hex(&h.finalize()))
    }

    fn head(&self, rel: &str, n: usize) -> Result<Vec<u8>, String> {
        let f = open_regular(&self.path_of(rel)).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        f.take(n as u64).read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }

    fn cancelled(&self) -> bool {
        self.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
    }
}

/// The Jira key in a folder's `session.jsonl`, only when that file is a
/// regular file whose bytes match the manifest (P2-1, P2-3): a tamperer
/// can't choose the issue. The latest upload's issue, else the case's key.
pub(crate) fn folder_jira_key(root: &Path) -> Option<String> {
    let file = read_manifest(root).ok()??;
    let m: Manifest = verify::parse_manifest(&file.text).ok()?;
    let entry = m.files.get(LOG_FILE)?;
    if entry.bytes > MAX_LOG_BYTES {
        return None;
    }
    let bytes = read_regular(&root.join(LOG_FILE), entry.bytes).ok()?;
    if bytes.len() as u64 != entry.bytes || !hex(&Sha256::digest(&bytes)).eq_ignore_ascii_case(&entry.sha256) {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    let run = Run::replay(&testmate_core::eventlog::read_log(&text).events).ok()?;
    run.jira_uploads
        .last()
        .map(|u| u.issue_key.clone())
        .or_else(|| run.header.case.jira_key.clone())
        .and_then(|k| testmate_core::model::normalize_jira_key(&k))
}

/// The issue to check, from one rule for the app's button and the check
/// itself (F15-2): this machine's upload record of that report version
/// (with its comment ID), else the verified folder log's key, else this
/// machine's latest upload of the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyPick {
    pub key: String,
    /// The upload comment Testmate posted for this version, when known here.
    pub comment_id: Option<String>,
    /// Every upload comment this machine posted for the run on that issue:
    /// their author is the expected author of the records (P2-3).
    pub known_ids: Vec<String>,
}

pub(crate) fn pick_key(local: Option<&Run>, report_version: u32, folder_key: Option<String>) -> Option<KeyPick> {
    let clean = |k: &str| testmate_core::model::normalize_jira_key(k);
    let ups = local.map(|r| r.jira_uploads.as_slice()).unwrap_or_default();
    let (key, comment_id) = match ups.iter().rev().find(|u| u.report_version == report_version) {
        Some(u) if clean(&u.issue_key).is_some() => (clean(&u.issue_key)?, u.comment_id.clone()),
        _ => (
            folder_key
                .and_then(|k| clean(&k))
                .or_else(|| ups.last().and_then(|u| clean(&u.issue_key)))?,
            None,
        ),
    };
    let known_ids = ups
        .iter()
        .filter(|u| clean(&u.issue_key).as_deref() == Some(key.as_str()))
        .filter_map(|u| u.comment_id.clone())
        .collect();
    Some(KeyPick {
        key,
        comment_id,
        known_ids,
    })
}

/// The `verify_run` answer (contract K).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VerifyView {
    #[serde(flatten)]
    pub report: verify::Report,
    /// The canonical folder (pass it back to `verify_against_jira`).
    pub folder: String,
    /// The same, escaped for display (P2-2).
    pub folder_display: String,
    /// The Jira issue Check against Jira will use ([`pick_key`]); `None`
    /// when there is none or `session.jsonl` did not verify Unchanged.
    pub jira_key: Option<String>,
    /// The result block for "Copy result" (F15-15), verdict last.
    pub result_text: String,
}

/// Now, UTC, as `2026-12-19T10:00:00Z`.
fn now_iso() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    testmate_core::manifest::utc_iso(ms)
}

/// Check a folder; `progress(done, total)` after each file.
pub(crate) fn check(folder: &Path, progress: &mut dyn FnMut(usize, usize)) -> Result<VerifyView, VerifyError> {
    check_with(folder, progress, None)
}

/// The folder check alone: the host it read and the core report. Shared by
/// the app's and the command line's check ([`check_with`]) and by MCP
/// `run_verify` ([`verify_dir`]).
fn verify_host(
    folder: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: Option<&'static AtomicBool>,
) -> Result<(FsHost, verify::Report), VerifyError> {
    let mut host = FsHost::new(folder)?;
    host.cancel = cancel;
    let report = verify::verify(&host, progress).map_err(|e| match e {
        VerifyError::NotARun(_) => VerifyError::NotARun(host.label.clone()),
        e => e,
    })?;
    Ok((host, report))
}

/// `verify_dir` (L-E3 E3, split out of `verify_run`): check one run folder
/// and return only the core report: no folder text, no Jira key, no
/// progress events, no dialog. MCP `run_verify` turns it into counts.
pub(crate) fn verify_dir(folder: &Path) -> Result<verify::Report, VerifyError> {
    verify_host(folder, &mut |_, _| {}, None).map(|(_, r)| r)
}

fn check_with(
    folder: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: Option<&'static AtomicBool>,
) -> Result<VerifyView, VerifyError> {
    let (host, report) = verify_host(folder, progress, cancel)?;
    let log_ok = report
        .rows
        .iter()
        .any(|r| r.path == LOG_FILE && r.state == verify::RowState::Unchanged);
    let jira_key = if log_ok { folder_jira_key(&host.root) } else { None };
    let shown = host.root.display().to_string();
    let result_text = verify::result_text(&report, &shown, &now_iso(), env!("CARGO_PKG_VERSION"));
    Ok(VerifyView {
        report,
        folder_display: escaped(&shown),
        folder: shown,
        jira_key,
        result_text,
    })
}

/// `verify_run {folder?, runId?}`: a folder, a run's export folder, or (with
/// neither) a folder picked in the native dialog; `null` when cancelled.
#[tauri::command]
pub(crate) async fn verify_run(
    app: AppHandle,
    folder: Option<String>,
    run_id: Option<String>,
) -> AppResult<Option<VerifyView>> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let folder = match (folder, run_id) {
            (Some(f), _) => PathBuf::from(f),
            (None, Some(id)) => lock(&a.state::<AppState>()).output_of(&id)?.0,
            (None, None) => {
                let picked = a
                    .dialog()
                    .file()
                    .set_title("Verify a run folder")
                    .blocking_pick_folder();
                match picked {
                    Some(p) => p.into_path().map_err(|e| AppError::Other(e.to_string()))?,
                    None => return Ok(None),
                }
            }
        };
        CANCEL.store(false, Ordering::Relaxed);
        let mut last = std::time::Instant::now();
        let mut emit = |done: usize, total: usize| {
            if done == total || last.elapsed() > Duration::from_millis(100) {
                last = std::time::Instant::now();
                let _ = a.emit(VERIFY_PROGRESS, serde_json::json!({ "done": done, "total": total }));
            }
        };
        let mut view = check_with(&folder, &mut emit, Some(&CANCEL)).map_err(|e| {
            if let VerifyError::BadManifest(detail) = &e {
                eprintln!(
                    "verify: manifest.json in {}: {detail}",
                    escaped(&folder.display().to_string())
                );
            }
            AppError::Other(e.to_string())
        })?;
        // This machine's own upload record of the run, when it has one.
        let local = lock(&a.state::<AppState>()).load_run(&view.report.run_id).ok();
        view.jira_key = pick_key(local.as_ref(), view.report.report_version, view.jira_key.take()).map(|p| p.key);
        Ok(Some(view))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
}

/// `verify_cancel`: stop the check that is running (F15-20). The open
/// `verify_run` then fails with "Verify was cancelled."
#[tauri::command]
pub(crate) fn verify_cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// `<program> verify <folder>` (also `--verify <folder>`, parsed in
/// [`super::cli`]): prints the rows, a separator and the result block
/// (verdict last), never opens a window, never uses the network. Exit codes
/// (K-R3 rule 15): 0 unchanged, 1 changed/extra/unsafe/not regular/name
/// clash/removed but present, 2 missing/can't read/no manifest/unfinished/
/// nothing to verify, 3 usage. With its streams, for tests.
pub(crate) fn cli_main(folder: &Path, out: &mut impl Write, err: &mut impl Write) -> i32 {
    match check(folder, &mut |_, _| {}) {
        Ok(v) => {
            let text = verify::cli_text(&v.report, &v.folder, &now_iso(), env!("CARGO_PKG_VERSION"));
            let _ = write!(out, "{text}");
            let _ = out.flush();
            v.report.exit_code
        }
        Err(e) => {
            let _ = writeln!(err, "{e}");
            e.exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_usage_and_missing_manifest_exit_codes_k3_1() {
        let dir = tempfile::tempdir().unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(cli_main(dir.path(), &mut out, &mut err), 2);
        let e = check(dir.path(), &mut |_, _| {}).unwrap_err().to_string();
        assert!(
            e.starts_with("No manifest.json in ") && e.ends_with(". This isn't an exported run folder."),
            "{e}"
        );
        assert!(!e.contains("Choose"), "no app wording on the command line: {e}");
    }

    /// A folder with a manifest listing `files` (name → bytes).
    fn run_folder(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let mut m = testmate_core::manifest::Manifest::new(uuid::Uuid::nil(), 1);
        for (name, bytes) in files {
            let p = dir.path().join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, bytes).unwrap();
            m.files.insert(
                (*name).into(),
                testmate_core::manifest::FileEntry {
                    sha256: crate::storage::sha256_hex(bytes),
                    bytes: bytes.len() as u64,
                    excluded_from_upload: false,
                },
            );
        }
        std::fs::write(dir.path().join(MANIFEST_FILE), m.to_json().unwrap()).unwrap();
        dir
    }

    fn cli_on(folder: &Path) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = cli_main(folder, &mut out, &mut err);
        (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }

    /// Run `f` on another thread; fail if it takes longer than 5 s (a FIFO
    /// read would block forever). Only the Unix FIFO/link tests use it.
    #[cfg(unix)]
    fn within_5s<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        rx.recv_timeout(Duration::from_secs(5))
            .expect("finished within 5 s (no blocking read)")
    }

    #[cfg(unix)]
    fn mkfifo(p: &Path) {
        let ok = std::process::Command::new("mkfifo").arg(p).status().unwrap().success();
        assert!(ok, "mkfifo");
    }

    /// ★ P2-1: `session.jsonl` replaced by a FIFO, or by a link to a FIFO
    /// outside the folder: the check ends at once with "Not a regular file"
    /// / "Not checked", and nothing is opened (the old code hung).
    #[cfg(unix)]
    #[test]
    fn fifo_and_linked_session_log_never_block_p2_1() {
        let dir = run_folder(&[("session.jsonl", b"{}\n"), ("a.pdf", b"pdf")]);
        std::fs::remove_file(dir.path().join("session.jsonl")).unwrap();
        mkfifo(&dir.path().join("session.jsonl"));
        let p = dir.path().to_path_buf();
        let (code, out, _) = within_5s(move || cli_on(&p));
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("Not a regular file  session.jsonl"), "{out}");
        // A link to a FIFO outside the folder.
        let outside = tempfile::tempdir().unwrap();
        mkfifo(&outside.path().join("pipe"));
        std::fs::remove_file(dir.path().join("session.jsonl")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("pipe"), dir.path().join("session.jsonl")).unwrap();
        let p = dir.path().to_path_buf();
        let v = within_5s(move || check(&p, &mut |_, _| {}).unwrap());
        let row = v.report.rows.iter().find(|r| r.path == "session.jsonl").unwrap();
        assert_eq!(row.state, verify::RowState::Unsafe);
        assert_eq!(v.jira_key, None);
        // An extra FIFO is reported, not skipped.
        std::fs::remove_file(dir.path().join("session.jsonl")).unwrap();
        std::fs::write(dir.path().join("session.jsonl"), b"{}\n").unwrap();
        mkfifo(&dir.path().join("extra-pipe"));
        let p = dir.path().to_path_buf();
        let (code, out, _) = within_5s(move || cli_on(&p));
        assert_eq!(code, 1);
        assert!(out.contains("Not a regular file  extra-pipe"), "{out}");
        // open_regular refuses a FIFO and a link without blocking.
        let f = dir.path().join("extra-pipe");
        assert!(within_5s(move || open_regular(&f).is_err()));
    }

    /// ★ P2-1: a manifest.json bigger than the cap is refused, not read.
    #[test]
    fn huge_manifest_is_refused_p2_1() {
        let dir = tempfile::tempdir().unwrap();
        let f = File::create(dir.path().join(MANIFEST_FILE)).unwrap();
        f.set_len(verify::MAX_MANIFEST_BYTES + 1).unwrap();
        let e = check(dir.path(), &mut |_, _| {}).unwrap_err();
        assert!(matches!(e, VerifyError::BadManifest(_)), "{e:?}");
        assert_eq!(e.to_string(), verify::DAMAGED);
    }

    /// ★ P2-2: a planted file name with newlines and ESC can't forge the
    /// verdict: names are escaped and the last line is the real result.
    #[cfg(unix)]
    #[test]
    fn planted_names_cannot_forge_the_cli_verdict_p2_2() {
        let dir = run_folder(&[("a.pdf", b"pdf")]);
        let forged = "z\nUnchanged  a.pdf\nAll 1 files are unchanged since export.\u{1b}[2K";
        std::fs::write(dir.path().join(forged), b"x").unwrap();
        std::fs::write(dir.path().join("evil\u{202e}gnp.exe"), b"x").unwrap();
        let (code, out, _) = cli_on(dir.path());
        assert_eq!(code, 1);
        assert!(!out.contains('\u{1b}') && !out.contains('\u{202e}'), "{out}");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.last().unwrap(), &"Result: 2 extra: evil\\u{202e}gnp.exe", "{out}");
        assert!(out.contains(verify::SEPARATOR));
        assert!(out.contains("manifest.json SHA-256: "), "{out}");
        assert!(!lines.contains(&"All 1 files are unchanged since export."), "{out}");
    }

    /// ★ F15-8: no folder, a file and an unreadable folder each have their
    /// own message (the old code said "isn't a run folder" for all).
    #[test]
    fn path_errors_are_separate_f15_8() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("nope");
        let (code, _, err) = cli_on(&gone);
        assert_eq!(code, 2);
        assert_eq!(err.trim(), format!("No folder at {}.", gone.display()));
        let file = dir.path().join("f.txt");
        std::fs::write(&file, b"x").unwrap();
        let (code, _, err) = cli_on(&file);
        assert_eq!(
            (code, err.trim()),
            (2, format!("{} is a file, not a run folder.", file.display()).as_str())
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = dir.path().join("locked");
            std::fs::create_dir(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
            let readable = std::fs::read_dir(&locked).is_ok(); // root reads anyway
            let (code, _, err) = cli_on(&locked);
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
            if !readable {
                assert_eq!(
                    (code, err.trim()),
                    (
                        2,
                        format!("Can't open {}: permission denied.", locked.display()).as_str()
                    )
                );
            }
        }
    }

    /// ★ F15-9: an unreadable file is "Can't read" (exit 2), not Missing.
    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_cant_read_f15_9() {
        use std::os::unix::fs::PermissionsExt;
        let dir = run_folder(&[("session.jsonl", b"{}\n"), ("a.pdf", b"pdf")]);
        let p = dir.path().join("a.pdf");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&p).is_ok() {
            return; // running as root
        }
        let (code, out, _) = cli_on(dir.path());
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(code, 2);
        assert!(
            out.contains("Can't read  a.pdf") || out.contains("Can't read") && out.contains("a.pdf"),
            "{out}"
        );
        assert!(!out.contains("Missing"), "{out}");
    }

    /// ★ P2-7: an empty file list in an empty folder is exit 2, "nothing to verify".
    #[test]
    fn empty_manifest_is_nothing_to_verify_p2_7() {
        let dir = run_folder(&[]);
        let (code, out, err) = cli_on(dir.path());
        assert_eq!((code, out.as_str()), (2, ""));
        assert_eq!(err.trim(), verify::NOTHING);
    }

    /// ★ F15-7: a 690 KB PDF saved as `Desktop.ini` and hidden files are
    /// reported; a real `.DS_Store` is not.
    #[test]
    fn fake_os_files_and_dotfiles_are_reported_f15_7() {
        let dir = run_folder(&[("a.pdf", b"pdf")]);
        let mut pdf = b"%PDF-1.7\n".to_vec();
        pdf.resize(690 * 1024, b'x');
        std::fs::write(dir.path().join("Desktop.ini"), &pdf).unwrap();
        std::fs::create_dir(dir.path().join(".cache")).unwrap();
        std::fs::write(dir.path().join(".cache/swap.png"), b"png").unwrap();
        std::fs::write(dir.path().join(".DS_Store"), b"\0\0\0\x01Bud1\0\0").unwrap();
        let v = check(dir.path(), &mut |_, _| {}).unwrap();
        let st = |p: &str| v.report.rows.iter().find(|r| r.path == p).map(|r| r.state);
        assert_eq!(st("Desktop.ini"), Some(verify::RowState::Extra));
        assert_eq!(st(".cache/swap.png"), Some(verify::RowState::Extra));
        assert_eq!(st(".DS_Store"), None);
        assert_eq!(v.report.exit_code, 1);
    }

    /// ★ F15-6/F15-15: the result block carries the manifest SHA-256 of the
    /// real file, the versions and the verdict last; `verify_run` gives
    /// the same text for Copy result.
    #[test]
    fn result_block_has_the_manifest_hash_f15_6() {
        let dir = run_folder(&[("a.pdf", b"pdf")]);
        let sha = crate::storage::sha256_hex(&std::fs::read(dir.path().join(MANIFEST_FILE)).unwrap());
        let v = check(dir.path(), &mut |_, _| {}).unwrap();
        assert_eq!(v.report.manifest_sha256, sha);
        assert_eq!((v.report.manifest_version, v.report.report_version), (1, 1));
        assert!(
            v.result_text.contains(&format!("manifest.json SHA-256: {sha}\n")),
            "{}",
            v.result_text
        );
        assert!(v
            .result_text
            .ends_with("Result: All 1 files are unchanged since export.\n"));
        let (code, out, _) = cli_on(dir.path());
        assert_eq!(code, 0);
        assert!(
            out.ends_with(&v.result_text[v.result_text.find("Run:").unwrap()..]),
            "{out}"
        );
    }

    /// F15-20: Cancel stops a running check.
    #[test]
    fn cancel_flag_stops_the_check_f15_20() {
        static STOP: AtomicBool = AtomicBool::new(true);
        let dir = run_folder(&[("a.pdf", b"pdf")]);
        let e = check_with(dir.path(), &mut |_, _| {}, Some(&STOP)).unwrap_err();
        assert_eq!(e, VerifyError::Cancelled);
    }

    /// F15-2: the key rule: this machine's record of that version first
    /// (with its comment), else the verified folder key, else the latest
    /// local upload; bad keys are dropped.
    #[test]
    fn pick_key_order_f15_2() {
        assert_eq!(pick_key(None, 2, None), None);
        assert_eq!(
            pick_key(None, 2, Some("qa-9".into())),
            Some(KeyPick {
                key: "QA-9".into(),
                comment_id: None,
                known_ids: Vec::new(),
            })
        );
        assert_eq!(pick_key(None, 2, Some("not a key".into())), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_out_of_the_folder_is_never_read_k3_2() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), b"x").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.txt"), dir.path().join("a.pdf")).unwrap();
        let mut m = testmate_core::manifest::Manifest::new(uuid::Uuid::nil(), 1);
        m.files.insert(
            "a.pdf".into(),
            testmate_core::manifest::FileEntry {
                sha256: crate::storage::sha256_hex(b"x"),
                bytes: 1,
                excluded_from_upload: false,
            },
        );
        std::fs::write(dir.path().join(MANIFEST_FILE), m.to_json().unwrap()).unwrap();
        let v = check(dir.path(), &mut |_, _| {}).unwrap();
        assert_eq!(v.report.rows[0].state, verify::RowState::Unsafe);
        assert_eq!(v.report.exit_code, 1);
    }
}
