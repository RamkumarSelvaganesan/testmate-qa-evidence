//! Export (PRD M8, M13): the report model from `testmate_core::report` goes to
//! two writers (DOCX, PDF); originals, the log and a manifest are written
//! next to them.

pub mod docx;
pub mod manifest;
pub mod pdf;

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::ImageFormat;
use testmate_core::naming;
use uuid::Uuid;

/// Report images are downscaled to this width (PRD Report layout).
pub const REPORT_IMAGE_MAX_WIDTH: u32 = 1600;

/// An export failure. The message names the path and reason (Export: Error state).
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("image {file} could not be read: {reason}")]
    Image { file: String, reason: String },
    #[error("image {0} changed after capture (checksum differs); it was not exported")]
    Integrity(String),
    #[error("the Word report could not be written: {0}")]
    Docx(String),
    #[error("the PDF report could not be written: {0}")]
    Pdf(String),
    #[error(transparent)]
    Storage(#[from] crate::storage::StorageError),
    #[error("the file name pattern is invalid: {0}")]
    Pattern(#[from] naming::PatternError),
    #[error("the manifest could not be encoded: {0}")]
    Json(#[from] serde_json::Error),
}

/// Wrap an io error with its path.
pub fn io_at(path: &Path) -> impl FnOnce(io::Error) -> ExportError + '_ {
    move |source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// A report rendition of one image: PNG, at most 1,600 px wide. The
/// original is never changed (AC-M13.R8).
#[derive(Debug, Clone)]
pub struct Rendition {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Make the report rendition of an original PNG.
pub fn rendition(file: &str, original: &[u8]) -> Result<Rendition, ExportError> {
    let bad = |e: image::ImageError| ExportError::Image {
        file: file.to_string(),
        reason: e.to_string(),
    };
    let img = image::load_from_memory_with_format(original, ImageFormat::Png).map_err(bad)?;
    if img.width() <= REPORT_IMAGE_MAX_WIDTH {
        return Ok(Rendition {
            png: original.to_vec(),
            width: img.width(),
            height: img.height(),
        });
    }
    let h = (u64::from(img.height()) * u64::from(REPORT_IMAGE_MAX_WIDTH) / u64::from(img.width())).max(1) as u32;
    let small = img.resize_exact(REPORT_IMAGE_MAX_WIDTH, h, FilterType::Triangle);
    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, ImageFormat::Png).map_err(bad)?;
    Ok(Rendition {
        png: out.into_inner(),
        width: small.width(),
        height: small.height(),
    })
}

/// Renditions keyed by evidence ID.
pub type Renditions = HashMap<Uuid, Rendition>;

/// Create the run folder `results/<rel>` atomically (create-new). If it
/// exists, `_2`, `_3`… is added to the last part (AC-M13.R6).
pub fn create_run_folder(results: &Path, rel: &str) -> Result<PathBuf, ExportError> {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let leaf = parts.pop().unwrap_or("NA").to_string();
    let parent = parts.iter().fold(results.to_path_buf(), |p, part| p.join(part));
    std::fs::create_dir_all(&parent).map_err(io_at(&parent))?;
    loop {
        let name = naming::first_free(&leaf, |c| parent.join(c).exists());
        let dir = parent.join(&name);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(ExportError::Io { path: dir, source: e }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{encode_png, fake_image};

    #[test]
    fn wide_images_are_downscaled_and_small_ones_kept() {
        let big = encode_png(&fake_image(3200, 2000, 1)).unwrap();
        let r = rendition("a.png", &big).unwrap();
        assert_eq!((r.width, r.height), (1600, 1000));
        let small = encode_png(&fake_image(800, 500, 1)).unwrap();
        let r = rendition("b.png", &small).unwrap();
        assert_eq!(r.png, small);
        assert!(matches!(
            rendition("c.png", b"not a png"),
            Err(ExportError::Image { .. })
        ));
    }

    #[test]
    fn run_folder_clash_adds_suffix_ec_3_06() {
        let dir = tempfile::tempdir().unwrap();
        let a = create_run_folder(dir.path(), "2026-12-18/TC-014").unwrap();
        let b = create_run_folder(dir.path(), "2026-12-18/TC-014").unwrap();
        let c = create_run_folder(dir.path(), "2026-12-18/TC-014").unwrap();
        assert!(a.ends_with("2026-12-18/TC-014"));
        assert!(b.ends_with("2026-12-18/TC-014_2"));
        assert!(c.ends_with("2026-12-18/TC-014_3"));
    }
}
