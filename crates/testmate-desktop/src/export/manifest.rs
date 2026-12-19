//! Writes `manifest.json`: the SHA-256 of every file in the run's output
//! folder, plus the original checksums of removed images.

use std::path::Path;

use testmate_core::manifest::{utc_iso, FileEntry, Manifest, RemovedEntry, MANIFEST_FILE};
use testmate_core::Run;

use super::{io_at, ExportError};
use crate::storage::{sha256_file, write_file_atomic};

/// Every file under `dir`, as `/`-separated relative paths, sorted.
pub(crate) fn list_files(dir: &Path) -> Result<Vec<String>, ExportError> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).map_err(io_at(&d))? {
            let entry = entry.map_err(io_at(&d))?;
            let path = entry.path();
            let ft = entry.file_type().map_err(io_at(&path))?;
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                let rel = path
                    .strip_prefix(dir)
                    .map_err(|_| ExportError::Pdf(format!("unexpected path {}", path.display())))?;
                let rel: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.push(rel.join("/"));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// [`testmate_core::verify::skipped`] for a file of `dir`.
fn skipped_here(dir: &Path, rel: &str) -> bool {
    if rel == MANIFEST_FILE {
        return true;
    }
    if !testmate_core::verify::needs_head(rel) && rel != testmate_core::verify::IN_PROGRESS_MARKER {
        return false;
    }
    let path = rel.split('/').fold(dir.to_path_buf(), |p, part| p.join(part));
    let bytes = std::fs::symlink_metadata(&path).map_or(0, |m| m.len());
    let head = crate::commands::verify::open_regular(&path)
        .and_then(|f| {
            use std::io::Read;
            let mut out = Vec::new();
            f.take(testmate_core::verify::OS_FILE_HEAD as u64)
                .read_to_end(&mut out)?;
            Ok(out)
        })
        .unwrap_or_default();
    testmate_core::verify::skipped(rel, bytes, &head)
}

/// Hash the folder and write `manifest.json` (replaced on each report
/// version). Files in `excluded` (relative paths) are marked
/// `excludedFromUpload` (spec J3).
pub(crate) fn write(
    dir: &Path,
    run: &Run,
    version: u32,
    excluded: &std::collections::HashSet<String>,
) -> Result<Manifest, ExportError> {
    let mut m = Manifest::new(run.header.id, version);
    // AC-S03.1 (F15-4): who wrote it and when, in UTC.
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    m.app_version = Some(env!("CARGO_PKG_VERSION").to_string());
    m.exported_at = Some(utc_iso(now_ms));
    m.run_started_at = Some(utc_iso(run.started_at.utc_ms));
    m.run_ended_at = run.ended_at.map(|s| utc_iso(s.utc_ms));
    // One rule with Verify (F15-7): only Testmate's markers and real OS
    // files are left out; any other file, a dotfile included, is listed.
    let rels: Vec<String> = list_files(dir)?
        .into_iter()
        .filter(|rel| !skipped_here(dir, rel))
        .collect();
    // Hashed on all cores: the originals are most of the bytes.
    let hashes = super::par_map(super::STAGE_HASHES, &rels, |rel| {
        let path = dir.join(rel);
        sha256_file(&path).map_err(io_at(&path))
    })?;
    for (rel, (sha256, bytes)) in rels.into_iter().zip(hashes) {
        let excluded_from_upload = excluded.contains(&rel);
        m.files.insert(
            rel,
            FileEntry {
                sha256,
                bytes,
                excluded_from_upload,
            },
        );
    }
    m.removed = run
        .evidence
        .iter()
        .filter(|e| e.removed)
        .map(|e| RemovedEntry {
            file: e.file.clone(),
            sha256: e.sha256.clone(),
        })
        .collect();
    write_file_atomic(&dir.join(MANIFEST_FILE), m.to_json()?.as_bytes(), true)?;
    Ok(m)
}
