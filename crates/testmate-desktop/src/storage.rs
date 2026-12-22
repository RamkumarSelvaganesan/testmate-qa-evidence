//! File storage for one live run (PRD M7, Appendix E: write safety).
//!
//! Every event line is appended and flushed to disk before the call
//! returns; images and other files are written to a temp file, hashed,
//! flushed, then renamed. On Apple platforms `File::sync_all` issues
//! `F_FULLFSYNC`; on Windows it is `FlushFileBuffers`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};
use testmate_core::host::Storage;

/// A storage failure, with the path that failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StorageError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("not a path inside the run folder: {0}")]
    BadPath(String),
    #[error("{0} already exists and is never overwritten")]
    Exists(PathBuf),
}

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> StorageError + '_ {
    move |source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Lower-case hex SHA-256 of some bytes.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// SHA-256 and size of a file, read in chunks.
pub(crate) fn sha256_file(path: &Path) -> io::Result<(String, u64)> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        h.update(&buf[..n]);
    }
    Ok((hex(&h.finalize()), total))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[usize::from(b >> 4)] as char);
        s.push(DIGITS[usize::from(b & 0xf)] as char);
    }
    s
}

/// Make a folder that only this user can read (mode 0700 on Unix, PRD
/// Output folder and file names: live runs). Fails if it exists.
pub(crate) fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))] // `mode` is set on Unix only
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(path)
}

/// Make a folder and any missing parents owner-only (0700 on Unix, PRD
/// Security: data at rest). An existing folder is left as it is.
pub(crate) fn create_private_dir_all(path: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))] // `mode` is set on Unix only
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(path)
}

/// Flush a folder entry so a rename inside it survives a power loss.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Write `bytes` to `dest` through a temp file in the same folder: write,
/// flush, rename. With `overwrite` false an existing `dest` is an error.
pub(crate) fn write_file_atomic(dest: &Path, bytes: &[u8], overwrite: bool) -> Result<(), StorageError> {
    let dir = write_unsynced_dir(dest, bytes, overwrite)?;
    sync_dir(dir);
    Ok(())
}

/// [`write_file_atomic`] without the final folder flush; returns the folder.
fn write_unsynced_dir<'a>(dest: &'a Path, bytes: &[u8], overwrite: bool) -> Result<&'a Path, StorageError> {
    let dir = dest
        .parent()
        .ok_or_else(|| StorageError::BadPath(dest.display().to_string()))?;
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    if !overwrite && dest.exists() {
        return Err(StorageError::Exists(dest.to_path_buf()));
    }
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = (|| {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, dest)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(StorageError::Io {
            path: dest.to_path_buf(),
            source: e,
        });
    }
    Ok(dir)
}

/// Write many files as [`write_file_atomic`] does (each one written to a
/// temp file, flushed and renamed), on up to 8 threads, then flush each
/// folder once. On return every file is as safe on disk as after
/// `write_file_atomic`; a full flush costs milliseconds per call on macOS,
/// so this is much faster for the 20+ originals of an export. The first
/// error in `files` order is returned.
pub(crate) fn write_files_atomic<B: AsRef<[u8]> + Sync>(
    files: &[(PathBuf, B)],
    overwrite: bool,
) -> Result<(), StorageError> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    let per = files.len().div_ceil(threads).max(1);
    let results: Vec<Result<(), StorageError>> = std::thread::scope(|s| {
        let jobs: Vec<_> = files
            .chunks(per)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|(dest, bytes)| write_unsynced_dir(dest, bytes.as_ref(), overwrite).map(|_| ()))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|j| {
                j.join().unwrap_or_else(|_| {
                    vec![Err(StorageError::Io {
                        path: PathBuf::new(),
                        source: io::Error::other("a file writer stopped"),
                    })]
                })
            })
            .collect()
    });
    let mut dirs: Vec<&Path> = files.iter().filter_map(|(d, _)| d.parent()).collect();
    dirs.sort();
    dirs.dedup();
    for dir in dirs {
        sync_dir(dir);
    }
    results.into_iter().collect()
}

/// Whether the last byte of a file of length `len` is `\n` (an unreadable
/// end counts as no, which only adds a harmless empty line).
fn ends_with_newline(f: &mut fs::File, len: u64) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut last = [0u8; 1];
    f.seek(SeekFrom::Start(len - 1)).is_ok() && f.read_exact(&mut last).is_ok() && last[0] == b'\n'
}

#[cfg(test)]
thread_local! {
    /// Test seam (F10-20): the next append writes only this many bytes, then
    /// fails with the OS disk-full error.
    static SHORT_WRITE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Make the next `append_line` on this thread a short write of `n` bytes.
#[cfg(test)]
pub(crate) fn short_write_next_append(n: usize) {
    SHORT_WRITE.with(|c| c.set(Some(n)));
}

/// Cut a file back to `len` bytes and make the cut durable (F10-20). Its own
/// write handle: on Windows an append handle has FILE_APPEND_DATA but not
/// FILE_WRITE_DATA, which SetEndOfFile needs, so `set_len` on it fails and
/// the torn line would stay.
fn cut_back(path: &Path, len: u64) -> io::Result<()> {
    let f = OpenOptions::new().write(true).open(path)?;
    f.set_len(len)?;
    f.sync_all()
}

fn write_append(f: &mut fs::File, buf: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if let Some(n) = SHORT_WRITE.with(|c| c.take()) {
        f.write_all(&buf[..n.min(buf.len())])?;
        return Err(io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 }));
    }
    f.write_all(buf)
}

impl StorageError {
    /// The disk (or quota) is full (F10-21): ENOSPC/EDQUOT on Unix,
    /// ERROR_DISK_FULL / ERROR_HANDLE_DISK_FULL on Windows.
    pub(crate) fn is_disk_full(&self) -> bool {
        let StorageError::Io { source, .. } = self else {
            return false;
        };
        io_disk_full(source)
    }
}

/// Whether an OS error means the disk (or the user's quota) is full.
pub(crate) fn io_disk_full(source: &io::Error) -> bool {
    // By code: `ErrorKind::StorageFull` needs Rust 1.83 (MSRV is 1.82).
    // ENOSPC, plus EDQUOT (69 on macOS, 122 on Linux); Windows disk-full codes.
    let full: &[i32] = if cfg!(windows) {
        &[112, 39]
    } else if cfg!(target_os = "macos") {
        &[28, 69]
    } else {
        &[28, 122]
    };
    source.raw_os_error().is_some_and(|c| full.contains(&c))
}

/// The live folder of one run.
#[derive(Debug, Clone)]
pub(crate) struct FsStorage {
    root: PathBuf,
}

impl FsStorage {
    /// Storage rooted at a run folder (which must exist).
    pub(crate) fn new(root: impl Into<PathBuf>) -> Self {
        FsStorage { root: root.into() }
    }

    /// The run folder.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve a `/`-separated relative path; `..` and absolute paths are refused.
    pub(crate) fn resolve(&self, rel: &str) -> Result<PathBuf, StorageError> {
        let p = Path::new(rel);
        if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(StorageError::BadPath(rel.to_string()));
        }
        Ok(self.root.join(p))
    }

    /// Capture pipeline (AC-M05.1): hash the bytes, write a temp file, flush,
    /// rename to `rel`. Never overwrites. Returns the SHA-256.
    pub(crate) fn write_new_hashed(&mut self, rel: &str, bytes: &[u8]) -> Result<String, StorageError> {
        let sha = sha256_hex(bytes);
        let dest = self.resolve(rel)?;
        write_file_atomic(&dest, bytes, false)?;
        Ok(sha)
    }
}

/// A run's `session.jsonl`, read the one lenient way (F12 P2-1) by Home,
/// Resume, Review, delete and Open folder alike: a cut inside a multi-byte
/// character never hides the run. `Ok(None)` when there is no log.
pub(crate) fn read_run_log(dir: &Path) -> Result<Option<String>, StorageError> {
    FsStorage::new(dir).read_to_string(testmate_core::eventlog::LOG_FILE)
}

/// Why a save failed, in tester words (F12-4); the path and the OS text
/// go to the app log only.
pub(crate) fn save_failure_reason(source: &io::Error) -> &'static str {
    // EROFS on Unix, ERROR_WRITE_PROTECT on Windows (ErrorKind::ReadOnlyFilesystem needs Rust 1.83).
    let read_only = if cfg!(windows) { 19 } else { 30 };
    if source.raw_os_error() == Some(read_only) {
        "Testmate's data folder is on a read-only disk"
    } else if source.kind() == io::ErrorKind::PermissionDenied {
        "no permission to write to Testmate's data folder"
    } else if source.kind() == io::ErrorKind::NotFound {
        "the run's folder is missing from Testmate's data folder"
    } else {
        "the disk refused the write"
    }
}

impl Storage for FsStorage {
    type Error = StorageError;

    /// One line, durably (F10-20). A torn line can never swallow the next
    /// event: on any write or sync error the file is cut back to its length
    /// before the write, and if an earlier crash left a fragment with no
    /// newline, this line starts on a fresh line.
    fn append_line(&mut self, rel_path: &str, line: &str) -> Result<(), StorageError> {
        let path = self.resolve(rel_path)?;
        let mut f = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&path)
            .map_err(io_err(&path))?;
        let before = f.metadata().map_err(io_err(&path))?.len();
        let mut buf = Vec::with_capacity(line.len() + 2);
        if before > 0 && !ends_with_newline(&mut f, before) {
            buf.push(b'\n');
        }
        buf.extend_from_slice(line.as_bytes());
        buf.push(b'\n');
        let written = write_append(&mut f, &buf).and_then(|()| f.sync_all());
        if let Err(e) = written {
            // Roll back so the log holds whole lines only.
            drop(f);
            let _ = cut_back(&path, before);
            return Err(StorageError::Io { path, source: e });
        }
        Ok(())
    }

    fn read_to_string(&self, rel_path: &str) -> Result<Option<String>, StorageError> {
        let path = self.resolve(rel_path)?;
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(testmate_core::eventlog::log_text(&bytes).into_owned())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(StorageError::Io { path, source: e }),
        }
    }

    fn write_atomic(&mut self, rel_path: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.resolve(rel_path)?;
        write_file_atomic(&path, bytes, true)
    }

    fn create_dir_new(&mut self, rel_path: &str) -> Result<bool, StorageError> {
        let path = self.resolve(rel_path)?;
        match create_private_dir(&path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(StorageError::Io { path, source: e }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testmate_core::eventlog::{read_log, Actor, EventKind, EventWriter, LOG_FILE};
    use testmate_core::model::*;
    use testmate_core::Run;

    fn stamp(n: i64) -> Stamp {
        Stamp {
            utc_ms: 1_797_585_060_000 + n,
            utc_offset_min: 330,
            monotonic_ms: n as u64,
        }
    }

    fn header() -> RunHeader {
        RunHeader {
            id: uuid::Uuid::new_v4(),
            schema_version: SCHEMA_VERSION,
            app_version: "test".into(),
            retest_of: None,
            quick: false,
            case: TestCase {
                case_id: "TC-1".into(),
                title: "t".into(),
                steps: vec![
                    StepSpec {
                        text: "a".into(),
                        ..Default::default()
                    },
                    StepSpec {
                        text: "b".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            tester: "me".into(),
            environment: Environment::default(),
            source_file: None,
        }
    }

    #[test]
    fn append_then_replay_rebuilds_the_run_ac_m07_1() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = EventWriter::new(FsStorage::new(dir.path()), 0);
        let first = w.append(stamp(0), &Actor::Human, Run::start(header())).unwrap();
        let mut run = Run::replay(std::slice::from_ref(&first)).unwrap();
        let id = run.steps[0].step_id;
        let e = run
            .set_status(id, StepStatus::Pass, testmate_core::run::ResultInput::default())
            .unwrap();
        let ev = w.append(stamp(1), &Actor::Human, e).unwrap();
        run.apply(&ev);

        let text = std::fs::read_to_string(dir.path().join(LOG_FILE)).unwrap();
        assert!(text.ends_with('\n'));
        assert_eq!(text.lines().count(), 2);
        let rec = read_log(&text);
        assert!(rec.dropped_lines.is_empty());
        assert_eq!(Run::replay(&rec.events).unwrap(), run);
    }

    #[test]
    fn torn_last_line_is_dropped_on_read_ac_m07_n1() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = FsStorage::new(dir.path());
        let mut w = EventWriter::new(s.clone(), 0);
        let first = w.append(stamp(0), &Actor::Human, Run::start(header())).unwrap();
        w.append(stamp(1), &Actor::Human, EventKind::Navigated { index: 1 })
            .unwrap();
        // Simulate a crash in the middle of a write: half a line, no newline.
        let path = dir.path().join(LOG_FILE);
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{\"seq\":2,\"at\":{\"utc").unwrap();
        drop(f);
        let text = s.read_to_string(LOG_FILE).unwrap().unwrap();
        let rec = read_log(&text);
        assert_eq!(rec.dropped_lines, vec![3]);
        let run = Run::replay(&rec.events).unwrap();
        assert_eq!(run.header, Run::replay(&[first]).unwrap().header);
        assert_eq!(run.cursor, 1);
        assert!(s.write_atomic("x.txt", b"ok").is_ok());
    }

    // ---- F10-20 / F10-21: a failed append never swallows the next event ----

    #[test]
    fn star_short_write_is_rolled_back_so_the_next_event_survives_f10_20() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = EventWriter::new(FsStorage::new(dir.path()), 0);
        w.append(stamp(0), &Actor::Human, Run::start(header())).unwrap();
        let path = dir.path().join(LOG_FILE);
        let len = fs::metadata(&path).unwrap().len();
        short_write_next_append(12); // disk full partway through the line
        let err = w
            .append(stamp(1), &Actor::Human, EventKind::Navigated { index: 1 })
            .unwrap_err();
        match err {
            testmate_core::eventlog::LogError::Storage(e) => assert!(e.is_disk_full(), "{e}"),
            e => panic!("{e}"),
        }
        assert_eq!(fs::metadata(&path).unwrap().len(), len, "the fragment is cut off");
        // Space freed: the tester saves again.
        w.append(stamp(2), &Actor::Human, EventKind::Navigated { index: 1 })
            .unwrap();
        let rec = read_log(&fs::read_to_string(&path).unwrap());
        assert!(rec.dropped_lines.is_empty(), "{:?}", rec.dropped_lines);
        assert_eq!(Run::replay(&rec.events).unwrap().cursor, 1);
    }

    #[test]
    fn star_append_after_a_crash_fragment_starts_a_fresh_line_f10_20() {
        // A crash (no chance to roll back) left half a line with no newline.
        let dir = tempfile::tempdir().unwrap();
        let mut w = EventWriter::new(FsStorage::new(dir.path()), 0);
        w.append(stamp(0), &Actor::Human, Run::start(header())).unwrap();
        let path = dir.path().join(LOG_FILE);
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{\"seq\":1,\"at\":{\"utc").unwrap();
        drop(f);
        w.append(stamp(1), &Actor::Human, EventKind::Navigated { index: 1 })
            .unwrap();
        let rec = read_log(&fs::read_to_string(&path).unwrap());
        assert_eq!(rec.dropped_lines, vec![2], "only the fragment");
        assert_eq!(rec.events.len(), 2, "the saved event is kept");
        assert_eq!(Run::replay(&rec.events).unwrap().cursor, 1);
    }

    #[test]
    fn reader_recovers_an_event_glued_to_a_fragment_f10_20() {
        // A log written before the fix: the next event was appended to the fragment.
        let dir = tempfile::tempdir().unwrap();
        let mut w = EventWriter::new(FsStorage::new(dir.path()), 0);
        let first = w.append(stamp(0), &Actor::Human, Run::start(header())).unwrap();
        let next = serde_json::to_string(&testmate_core::eventlog::Event {
            seq: 1,
            at: stamp(1),
            actor: Actor::Human,
            kind: EventKind::Navigated { index: 1 },
        })
        .unwrap();
        let text = format!(
            "{}\n{{\"seq\":1,\"at\":{{\"utc{next}\n",
            serde_json::to_string(&first).unwrap()
        );
        let rec = read_log(&text);
        assert_eq!(rec.dropped_lines, vec![2]);
        assert_eq!(Run::replay(&rec.events).unwrap().cursor, 1, "the glued event is kept");
    }

    #[test]
    fn disk_full_codes_are_recognised_f10_21() {
        let full = |c| StorageError::Io {
            path: PathBuf::from("x"),
            source: io::Error::from_raw_os_error(c),
        };
        assert!(full(if cfg!(windows) { 112 } else { 28 }).is_disk_full());
        assert!(
            !full(if cfg!(windows) { 5 } else { 13 }).is_disk_full(),
            "access denied is not disk full"
        );
        assert!(!StorageError::BadPath("x".into()).is_disk_full());
    }

    #[test]
    fn atomic_write_replaces_whole_file_and_leaves_no_temp() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = FsStorage::new(dir.path());
        s.write_atomic("sub/a.json", b"first").unwrap();
        s.write_atomic("sub/a.json", b"second").unwrap();
        assert_eq!(std::fs::read(dir.path().join("sub/a.json")).unwrap(), b"second");
        let names: Vec<String> = std::fs::read_dir(dir.path().join("sub"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.json"]);
    }

    #[test]
    fn hashed_write_never_overwrites_ac_m05_1() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = FsStorage::new(dir.path());
        let sha = s.write_new_hashed("images/step-x_1.png", b"png bytes").unwrap();
        assert_eq!(sha, sha256_hex(b"png bytes"));
        assert_eq!(
            sha256_file(&dir.path().join("images/step-x_1.png")).unwrap(),
            (sha.clone(), 9)
        );
        assert!(matches!(
            s.write_new_hashed("images/step-x_1.png", b"other"),
            Err(StorageError::Exists(_))
        ));
    }

    #[test]
    fn create_dir_new_reports_existing_and_paths_cannot_escape() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = FsStorage::new(dir.path());
        assert!(s.create_dir_new("images").unwrap());
        assert!(!s.create_dir_new("images").unwrap());
        assert!(matches!(s.resolve("../etc/passwd"), Err(StorageError::BadPath(_))));
        assert!(matches!(s.resolve("/etc/passwd"), Err(StorageError::BadPath(_))));
        assert!(matches!(s.resolve(""), Err(StorageError::BadPath(_))));
    }

    #[test]
    fn batch_write_is_atomic_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<(PathBuf, Vec<u8>)> = (0..30)
            .map(|i| (dir.path().join(format!("images/f{i}.png")), vec![i as u8; 1000 + i]))
            .collect();
        write_files_atomic(&files, false).unwrap();
        for (p, b) in &files {
            assert_eq!(&fs::read(p).unwrap(), b);
        }
        let again = [(files[3].0.clone(), vec![9u8])];
        assert!(matches!(
            write_files_atomic(&again, false),
            Err(StorageError::Exists(_))
        ));
        assert_eq!(fs::read(&files[3].0).unwrap(), files[3].1, "not overwritten");
        let left: Vec<_> = fs::read_dir(dir.path().join("images"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "no temp files left");
    }

    #[test]
    fn known_sha256_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
