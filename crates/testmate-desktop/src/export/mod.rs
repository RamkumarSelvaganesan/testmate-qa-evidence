//! Export (PRD M8, M13): the report model from `testmate_core::report` goes to
//! two writers (DOCX, PDF); originals, the log and a manifest are written
//! next to them.

pub mod docx;
pub mod manifest;
pub mod pdf;
pub mod stamp;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use image::ImageFormat;
use testmate_core::naming;
use uuid::Uuid;

use crate::settings::StampPosition;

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

/// A report rendition of one image: by default the original PNG at the
/// screen's own pixel size, so text stays as sharp as on screen; the page
/// only scales it to fit. With a stamp or JPEG 90 (Settings) it is a new
/// image at the same size. JPEG 90 is applied by each writer, once.
/// The original is never changed (AC-M13.R8).
#[derive(Debug, Clone)]
pub struct Rendition {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// How report images are made (Settings → Capture: date and time stamp).
#[derive(Debug, Clone, Default)]
pub struct RenditionOptions {
    /// Stamp text and position, drawn on the rendition only.
    pub stamp: Option<(String, StampPosition)>,
}

/// JPEG quality 90 of a PNG, for the Word report (Settings: report images).
pub fn jpeg90(png: &[u8]) -> Result<Vec<u8>, ExportError> {
    let bad = image_err("report image");
    let rgb = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(&bad)?
        .to_rgb8();
    let mut out = io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&rgb)
        .map_err(&bad)?;
    Ok(out.into_inner())
}

fn image_err(file: &str) -> impl Fn(image::ImageError) -> ExportError + '_ {
    move |e| ExportError::Image {
        file: file.to_string(),
        reason: e.to_string(),
    }
}

/// Make the report rendition of an original PNG.
pub fn rendition(file: &str, original: &[u8], opts: &RenditionOptions) -> Result<Rendition, ExportError> {
    let bad = image_err(file);
    let Some((text, pos)) = &opts.stamp else {
        // Fast path: read the size from the header; the bytes go in as they are.
        let (width, height) = image::ImageReader::with_format(io::Cursor::new(original), ImageFormat::Png)
            .into_dimensions()
            .map_err(&bad)?;
        return Ok(Rendition {
            png: original.to_vec(),
            width,
            height,
        });
    };
    let img = image::load_from_memory_with_format(original, ImageFormat::Png)
        .map_err(&bad)?
        .to_rgba8();
    let img = stamp::draw(img, text, *pos);
    let (width, height) = img.dimensions();
    let mut out = io::Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).map_err(&bad)?;
    Ok(Rendition {
        png: out.into_inner(),
        width,
        height,
    })
}

/// Console excerpt text keyed by evidence ID (spec I4).
pub type Consoles = HashMap<Uuid, String>;

/// Lines of a console file printed in the report; the file has them all.
pub const CONSOLE_LINES: usize = 40;

/// The first lines of a console file for the report, with a note when cut.
pub fn console_excerpt(text: &str, file: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = lines
        .iter()
        .take(CONSOLE_LINES)
        .map(|l| l.chars().take(400).collect())
        .collect();
    if lines.len() > CONSOLE_LINES {
        out.push(format!("… {} more lines in {file}", lines.len() - CONSOLE_LINES));
    }
    out
}

/// Renditions keyed by evidence ID.
pub type Renditions = HashMap<Uuid, Rendition>;

/// The folder a first export of `rel` would get now, without creating it:
/// the Settings preview uses it so the preview equals the real path (AC-M13.R2).
pub fn free_run_folder(results: &Path, rel: &str) -> PathBuf {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let leaf = parts.pop().unwrap_or("NA").to_string();
    let parent = parts.iter().fold(results.to_path_buf(), |p, part| p.join(part));
    parent.join(naming::first_free(&leaf, |c| parent.join(c).exists()))
}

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
    fn images_keep_their_screen_size_and_bytes() {
        let big = encode_png(&fake_image(3200, 2000, 1)).unwrap();
        let plain = RenditionOptions::default();
        let r = rendition("a.png", &big, &plain).unwrap();
        assert_eq!((r.width, r.height), (3200, 2000));
        assert_eq!(r.png, big);
        let small = encode_png(&fake_image(800, 500, 1)).unwrap();
        let r = rendition("b.png", &small, &plain).unwrap();
        assert_eq!(r.png, small);
        assert!(matches!(
            rendition("c.png", b"not a png", &plain),
            Err(ExportError::Image { .. })
        ));
    }

    #[test]
    fn jpeg_and_stamp_change_the_rendition_only_ac_m13_r8() {
        let original = encode_png(&fake_image(1600, 1000, 2)).unwrap();
        let before = original.clone();
        let j = jpeg90(&original).unwrap();
        assert!(j.starts_with(&[0xFF, 0xD8, 0xFF]));
        let back = image::load_from_memory_with_format(&j, ImageFormat::Jpeg).unwrap();
        assert_eq!((back.width(), back.height()), (1600, 1000), "full resolution");
        let below = RenditionOptions {
            stamp: Some(("18 Dec 2026, 2:41:08 PM IST".into(), StampPosition::Below)),
        };
        let r = rendition("a.png", &original, &below).unwrap();
        assert_eq!(r.width, 1600);
        assert!(r.height > 1000, "a strip is added under the image");
        let corner = RenditionOptions {
            stamp: Some(("14:41:08 IST".into(), StampPosition::TopRight)),
        };
        let r = rendition("a.png", &original, &corner).unwrap();
        assert_eq!((r.width, r.height), (1600, 1000));
        assert_ne!(r.png, original);
        assert_eq!(original, before, "the original bytes never change");
    }

    #[test]
    fn preview_folder_equals_the_created_one_ac_m13_r2() {
        let dir = tempfile::tempdir().unwrap();
        let preview = free_run_folder(dir.path(), "2026-12-18/TC-014");
        assert_eq!(preview, create_run_folder(dir.path(), "2026-12-18/TC-014").unwrap());
        let preview = free_run_folder(dir.path(), "2026-12-18/TC-014");
        assert!(preview.ends_with("TC-014_2"));
        assert_eq!(preview, create_run_folder(dir.path(), "2026-12-18/TC-014").unwrap());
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
