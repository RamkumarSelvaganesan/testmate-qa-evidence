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
    sync_dir(dir);
    Ok(())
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

impl Storage for FsStorage {
    type Error = StorageError;

    fn append_line(&mut self, rel_path: &str, line: &str) -> Result<(), StorageError> {
        let path = self.resolve(rel_path)?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(io_err(&path))?;
        let mut buf = Vec::with_capacity(line.len() + 1);
        buf.extend_from_slice(line.as_bytes());
        buf.push(b'\n');
        f.write_all(&buf).map_err(io_err(&path))?;
        f.sync_all().map_err(io_err(&path))
    }

    fn read_to_string(&self, rel_path: &str) -> Result<Option<String>, StorageError> {
        let path = self.resolve(rel_path)?;
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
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
    use testmate_core::eventlog::{read_log, EventKind, EventWriter, LOG_FILE};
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
        let first = w.append(stamp(0), Run::start(header())).unwrap();
        let mut run = Run::replay(std::slice::from_ref(&first)).unwrap();
        let id = run.steps[0].step_id;
        let e = run
            .set_status(id, StepStatus::Pass, testmate_core::run::ResultInput::default())
            .unwrap();
        let ev = w.append(stamp(1), e).unwrap();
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
        let first = w.append(stamp(0), Run::start(header())).unwrap();
        w.append(stamp(1), EventKind::Navigated { index: 1 }).unwrap();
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
    fn known_sha256_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
