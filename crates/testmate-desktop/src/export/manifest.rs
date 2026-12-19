//! Writes `manifest.json`: the SHA-256 of every file in the run's output
//! folder, plus the original checksums of removed images.

use std::path::Path;

use testmate_core::manifest::{FileEntry, Manifest, RemovedEntry, MANIFEST_FILE};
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
    for rel in list_files(dir)? {
        let name = rel.rsplit('/').next().unwrap_or("");
        if rel == MANIFEST_FILE || name.starts_with('.') {
            continue;
        }
        let path = dir.join(&rel);
        let (sha256, bytes) = sha256_file(&path).map_err(io_at(&path))?;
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
