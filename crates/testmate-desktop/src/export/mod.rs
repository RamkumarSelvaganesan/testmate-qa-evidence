//! Export (PRD M8, M13): the report model from `testmate_core::report` goes to
//! two writers (DOCX, PDF); originals, the log and a manifest are written
//! next to them.

pub(crate) mod docx;
pub(crate) mod manifest;
pub(crate) mod pdf;
pub(crate) mod stamp;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use testmate_core::naming;
use uuid::Uuid;

use crate::settings::StampPosition;

/// An export failure. The message names the path and reason (Export: Error state).
#[derive(Debug, thiserror::Error)]
pub(crate) enum ExportError {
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
pub(crate) fn io_at(path: &Path) -> impl FnOnce(io::Error) -> ExportError + '_ {
    move |source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// A report rendition of one image: by default the original PNG at the
/// screen's own pixel size, so text stays as sharp as on screen; the page
/// only scales it to fit. With a stamp or JPEG 90 (Settings) it is a new
/// image at the same size. JPEG 90 is made once here and used by both
/// writers. The original is never changed (AC-M13.R8).
#[derive(Debug, Clone)]
pub(crate) struct Rendition {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The JPEG 90 of `png`, when report images are JPEG.
    pub jpeg: Option<Vec<u8>>,
}

/// How report images are made (Settings → Capture: date and time stamp).
#[derive(Debug, Clone, Default)]
pub(crate) struct RenditionOptions {
    /// Stamp text and position, drawn on the rendition only.
    pub stamp: Option<(String, StampPosition)>,
    /// Also make the JPEG 90 of the image (Settings: report images).
    pub jpeg: bool,
}

/// Decode a PNG with the PNG decoder alone and the given limits, as
/// `image::ImageReader::decode` does. Calling the PNG decoder directly (not the
/// format-guessing reader) keeps the decoders of formats the app never reads,
/// JPEG's above all, out of the binary.
pub(crate) fn decode_png_with(bytes: &[u8], mut limits: image::Limits) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder as _;
    let mut decoder = image::codecs::png::PngDecoder::with_limits(io::Cursor::new(bytes), limits.clone())?;
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    image::DynamicImage::from_decoder(decoder)
}

/// [`decode_png_with`] and `image`'s default limits.
pub(crate) fn decode_png(bytes: &[u8]) -> image::ImageResult<image::DynamicImage> {
    decode_png_with(bytes, image::Limits::default())
}

/// A PNG's size from its header, as `ImageReader::into_dimensions` reads it.
fn png_dimensions(bytes: &[u8]) -> image::ImageResult<(u32, u32)> {
    use image::ImageDecoder as _;
    let limits = image::Limits::default();
    let mut decoder = image::codecs::png::PngDecoder::with_limits(io::Cursor::new(bytes), limits.clone())?;
    decoder.set_limits(limits)?;
    Ok(decoder.dimensions())
}

/// JPEG quality 90 of a PNG, for the Word report (Settings: report images).
pub(crate) fn jpeg90(png: &[u8]) -> Result<Vec<u8>, ExportError> {
    let bad = image_err("report image");
    let rgb = decode_png(png).map_err(&bad)?.to_rgb8();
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
pub(crate) fn rendition(file: &str, original: Vec<u8>, opts: &RenditionOptions) -> Result<Rendition, ExportError> {
    let bad = image_err(file);
    let Some((text, pos)) = &opts.stamp else {
        // Fast path: read the size from the header; the bytes go in as they are.
        let (width, height) = png_dimensions(&original).map_err(&bad)?;
        let jpeg = opts.jpeg.then(|| jpeg90(&original)).transpose()?;
        return Ok(Rendition {
            png: original,
            width,
            height,
            jpeg,
        });
    };
    let img = decode_png(&original).map_err(&bad)?.to_rgba8();
    let img = stamp::draw(img, text, *pos);
    let (width, height) = img.dimensions();
    // The capture encoder: RGB when opaque, so the PDF embeds it as it is.
    let png = crate::capture::encode_png(&img).map_err(|e| ExportError::Image {
        file: file.to_string(),
        reason: e.to_string(),
    })?;
    let jpeg = opts.jpeg.then(|| jpeg90(&png)).transpose()?;
    Ok(Rendition {
        png,
        width,
        height,
        jpeg,
    })
}

/// The renditions of `(id, file, original, options)`, made on up to one
/// thread per core (each stamped 4K image is about 40 ms of work).
pub(crate) fn renditions(images: Vec<(Uuid, &str, Vec<u8>, RenditionOptions)>) -> Result<Renditions, ExportError> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    let per = images.len().div_ceil(threads).max(1);
    let mut chunks: Vec<Vec<_>> = Vec::new();
    let mut it = images.into_iter().peekable();
    while it.peek().is_some() {
        chunks.push(it.by_ref().take(per).collect());
    }
    std::thread::scope(|s| {
        let jobs: Vec<_> = chunks
            .into_iter()
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .into_iter()
                        .map(|(id, file, png, opts)| rendition(file, png, &opts).map(|r| (id, r)))
                        .collect::<Result<Vec<_>, _>>()
                })
            })
            .collect();
        let mut out = Renditions::new();
        for job in jobs {
            let done = job
                .join()
                .map_err(|_| ExportError::Pdf("a report image could not be prepared".into()))??;
            out.extend(done);
        }
        Ok(out)
    })
}

/// Console excerpt text keyed by evidence ID (spec I4).
pub(crate) type Consoles = HashMap<Uuid, String>;

/// Lines of a console file printed in the report; the file has them all.
pub(crate) const CONSOLE_LINES: usize = 40;

/// The first lines of a console file for the report, with a note when cut.
pub(crate) fn console_excerpt(text: &str, file: &str) -> Vec<String> {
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
pub(crate) type Renditions = HashMap<Uuid, Rendition>;

/// The folder a first export of `rel` would get now, without creating it:
/// the Settings preview uses it so the preview equals the real path (AC-M13.R2).
pub(crate) fn free_run_folder(results: &Path, rel: &str) -> PathBuf {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let leaf = parts.pop().unwrap_or("NA").to_string();
    let parent = parts.iter().fold(results.to_path_buf(), |p, part| p.join(part));
    parent.join(naming::first_free(&leaf, |c| parent.join(c).exists()))
}

/// Create the run folder `results/<rel>` atomically (create-new). If it
/// exists, `_2`, `_3`… is added to the last part (AC-M13.R6).
pub(crate) fn create_run_folder(results: &Path, rel: &str) -> Result<PathBuf, ExportError> {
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
    use image::ImageFormat;

    #[test]
    fn images_keep_their_screen_size_and_bytes() {
        let big = encode_png(&fake_image(3200, 2000, 1)).unwrap();
        let plain = RenditionOptions::default();
        let r = rendition("a.png", big.clone(), &plain).unwrap();
        assert_eq!((r.width, r.height), (3200, 2000));
        assert_eq!(r.png, big);
        let small = encode_png(&fake_image(800, 500, 1)).unwrap();
        let r = rendition("b.png", small.clone(), &plain).unwrap();
        assert_eq!(r.png, small);
        assert!(matches!(
            rendition("c.png", b"not a png".to_vec(), &plain),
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
            jpeg: false,
            stamp: Some(("18 Dec 2026, 2:41:08 PM IST".into(), StampPosition::Below)),
        };
        let r = rendition("a.png", original.clone(), &below).unwrap();
        assert_eq!(r.width, 1600);
        assert!(r.height > 1000, "a strip is added under the image");
        let corner = RenditionOptions {
            jpeg: false,
            stamp: Some(("14:41:08 IST".into(), StampPosition::TopRight)),
        };
        let r = rendition("a.png", original.clone(), &corner).unwrap();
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
