//! Export (PRD M8, M13): the report model from `testmate_core::report` goes to
//! two writers (DOCX, PDF); originals, the log and a manifest are written
//! next to them.

pub(crate) mod docx;
pub(crate) mod layout;
pub(crate) mod manifest;
pub(crate) mod pdf;
pub(crate) mod stamp;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    /// The label is "Fig 3.2 (step 3)" (F14-4).
    #[error("{0} was changed after capture, so it can't go in the report. Remove it in Review to export the rest.")]
    Integrity(String),
    /// Not enough room for this export (F14-4, F14-20).
    #[error("Not enough disk space to export. Free about {need_mb} MB, then click Export report again.")]
    NoSpace { need_mb: u64 },
    /// The output folder refuses writes (F14-4).
    #[error("Testmate can't write to {}. Choose another folder in Settings → Output and reports.", .folder.display())]
    NotWritable { folder: PathBuf },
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
    /// A worker thread stopped; the text names the stage it was in.
    #[error("{0}")]
    Stopped(&'static str),
}

/// [`par_map`] stage labels for a worker thread that stopped.
pub(crate) const STAGE_ORIGINALS: &str = "an original image could not be read";
pub(crate) const STAGE_RENDITIONS: &str = "a report image could not be prepared";
pub(crate) const STAGE_HASHES: &str = "the files could not be checked for the manifest";

/// Marker in the export folder while an export runs (K-R2 item 15): Verify
/// says "Export unfinished" while it is there.
pub(crate) const IN_PROGRESS: &str = testmate_core::verify::IN_PROGRESS_MARKER;
/// Marker listing older reports being moved to the Trash (K-R2 item 10).
pub(crate) const TRASH_PENDING: &str = testmate_core::verify::TRASH_PENDING_MARKER;

/// Write the trash marker: one path per line.
pub(crate) fn write_trash_marker(folder: &Path, paths: &[PathBuf]) -> Result<(), crate::storage::StorageError> {
    let body: String = paths.iter().map(|p| format!("{}\n", p.display())).collect();
    crate::storage::write_file_atomic(&folder.join(TRASH_PENDING), body.as_bytes(), false)
}

/// Finish an interrupted trash move: every listed file still inside
/// `folder` goes to the Trash, then the marker is removed.
pub(crate) fn recover_folder(folder: &Path, trasher: &dyn Fn(&Path) -> Result<(), String>) {
    let marker = folder.join(TRASH_PENDING);
    let Ok(text) = std::fs::read_to_string(&marker) else {
        return;
    };
    let mut left = false;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let p = PathBuf::from(line);
        // Only report files of this folder, never anything elsewhere.
        if p.parent() != Some(folder) || !p.is_file() {
            continue;
        }
        if let Err(e) = trasher(&p) {
            eprintln!("could not move {} to the Trash: {e}", p.display());
            left = true;
        }
    }
    if !left {
        let _ = std::fs::remove_file(marker);
    }
}

/// Whether the folder's drive has a Trash (E3 `hasTrash`). On macOS an
/// external or network volume needs a `.Trashes` folder; the system drive
/// and Windows drives have one.
pub(crate) fn has_trash(folder: &Path) -> bool {
    if cfg!(target_os = "macos") {
        let mut parts = folder.components();
        let first = parts.nth(1).map(|c| c.as_os_str().to_string_lossy().into_owned());
        if first.as_deref() == Some("Volumes") {
            return parts
                .next()
                .is_some_and(|v| Path::new("/Volumes").join(v.as_os_str()).join(".Trashes").exists());
        }
    }
    true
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
/// only scales it to fit. With a stamp it is a new image at the same size.
/// With JPEG 90 (Settings) the JPEG is made once here and used by both
/// writers, but only when it is smaller than the PNG (a flat page often
/// compresses better as PNG). The original is never changed (AC-M13.R8).
#[derive(Debug, Clone)]
pub(crate) struct Rendition {
    /// Shared with the export's copy of the original when unchanged.
    pub png: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    /// The JPEG 90 of `png`, when report images are JPEG and it is smaller.
    pub jpeg: Option<Vec<u8>>,
}

impl Rendition {
    /// The bytes a report embeds: the JPEG when there is one, else the PNG.
    pub(crate) fn embedded(&self) -> &[u8] {
        self.jpeg.as_deref().unwrap_or(&self.png)
    }
}

/// How report images are made (Settings → Capture: date and time stamp).
#[derive(Debug, Clone, Default)]
pub(crate) struct RenditionOptions {
    /// Stamp text and position, drawn on the rendition only.
    pub stamp: Option<(String, StampPosition)>,
    /// Also make the JPEG 90 of the image (Settings: report images).
    pub jpeg: bool,
}

/// What both writers need besides the report: page and image choices.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReportOptions {
    /// Report images as JPEG 90 where that is smaller (Settings).
    pub jpeg: bool,
    /// Portrait paper; wide steps turn it (F14-11).
    pub paper: layout::Paper,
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
pub(crate) fn png_dimensions(bytes: &[u8]) -> image::ImageResult<(u32, u32)> {
    use image::ImageDecoder as _;
    let limits = image::Limits::default();
    let mut decoder = image::codecs::png::PngDecoder::with_limits(io::Cursor::new(bytes), limits.clone())?;
    decoder.set_limits(limits)?;
    Ok(decoder.dimensions())
}

/// JPEG quality 90 of 8-bit pixels (`ch` 3 = RGB, 4 = RGBA, flattened).
fn jpeg90_pixels(buf: &[u8], w: u32, h: u32, ch: usize) -> image::ImageResult<Vec<u8>> {
    let mut out = io::Cursor::new(Vec::new());
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    if ch == 3 {
        enc.encode(buf, w, h, image::ExtendedColorType::Rgb8)?;
    } else {
        let rgb: Vec<u8> = buf.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8)?;
    }
    Ok(out.into_inner())
}

/// JPEG quality 90 of a PNG, for the reports (Settings: report images).
pub(crate) fn jpeg90(png: &[u8]) -> Result<Vec<u8>, ExportError> {
    let bad = image_err("report image");
    let rgb = decode_png(png).map_err(&bad)?.into_rgb8();
    let (w, h) = rgb.dimensions();
    jpeg90_pixels(rgb.as_raw(), w, h, 3).map_err(&bad)
}

fn image_err(file: &str) -> impl Fn(image::ImageError) -> ExportError + '_ {
    move |e| ExportError::Image {
        file: file.to_string(),
        reason: e.to_string(),
    }
}

/// Keep a JPEG only when it is smaller than the PNG it stands for.
fn smaller(jpeg: Vec<u8>, png: &[u8]) -> Option<Vec<u8>> {
    (jpeg.len() < png.len()).then_some(jpeg)
}

/// Decode `png` straight into a buffer with `extra_rows` more rows under
/// the image (the stamp strip), so no second full-size copy is made
/// (P2-2). Returns the pixels, width, image height and bytes per pixel
/// (3 RGB, 4 RGBA; other layouts are converted to RGBA).
fn decode_with_rows(png: &[u8], extra_rows: impl Fn(u32) -> u32) -> image::ImageResult<(Vec<u8>, u32, u32, usize)> {
    use image::{ColorType, ImageDecoder as _};
    let mut limits = image::Limits::default();
    let mut decoder = image::codecs::png::PngDecoder::with_limits(io::Cursor::new(png), limits.clone())?;
    let (w, h) = decoder.dimensions();
    let ch = match decoder.color_type() {
        ColorType::Rgb8 => 3,
        ColorType::Rgba8 => 4,
        _ => {
            let mut buf = decode_png(png)?.into_rgba8().into_raw();
            buf.resize(w as usize * (h + extra_rows(w)) as usize * 4, 0);
            return Ok((buf, w, h, 4));
        }
    };
    let own = usize::try_from(decoder.total_bytes()).unwrap_or(usize::MAX);
    let total = w as usize * (h + extra_rows(w)) as usize * ch;
    limits.reserve(total as u64)?;
    decoder.set_limits(limits)?;
    let mut buf = vec![0u8; total.max(own)];
    decoder.read_image(&mut buf[..own])?;
    Ok((buf, w, h, ch))
}

/// PNG of 8-bit pixels with the capture encoder's settings; RGB when every
/// pixel is opaque, so the PDF can embed it as it is.
fn encode_pixels(buf: Vec<u8>, w: u32, h: u32, ch: usize) -> image::ImageResult<Vec<u8>> {
    use image::ImageEncoder as _;
    let mut out = io::Cursor::new(Vec::new());
    let enc = image::codecs::png::PngEncoder::new(&mut out);
    if ch == 3 {
        enc.write_image(&buf, w, h, image::ExtendedColorType::Rgb8)?;
    } else if buf.as_chunks::<4>().0.iter().all(|p| p[3] == u8::MAX) {
        let rgb: Vec<u8> = buf.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        drop(buf);
        enc.write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)?;
    } else {
        enc.write_image(&buf, w, h, image::ExtendedColorType::Rgba8)?;
    }
    Ok(out.into_inner())
}

/// Make the report rendition of an original PNG.
pub(crate) fn rendition(file: &str, original: Arc<Vec<u8>>, opts: &RenditionOptions) -> Result<Rendition, ExportError> {
    let bad = image_err(file);
    let Some((text, pos)) = &opts.stamp else {
        // Fast path: read the size from the header; the bytes go in as they are.
        let (width, height) = png_dimensions(&original).map_err(&bad)?;
        let jpeg = match opts.jpeg {
            true => smaller(jpeg90(&original)?, &original),
            false => None,
        };
        return Ok(Rendition {
            png: original,
            width,
            height,
            jpeg,
        });
    };
    let below = *pos == StampPosition::Below;
    let (mut buf, width, h, ch) =
        decode_with_rows(&original, |w| if below { stamp::strip_height(w, text) } else { 0 }).map_err(&bad)?;
    drop(original);
    stamp::draw_in_place(&mut buf, width, ch, h, text, *pos);
    let height = u32::try_from(buf.len() / (width as usize * ch).max(1)).unwrap_or(h);
    let jpeg = match opts.jpeg {
        true => Some(jpeg90_pixels(&buf, width, height, ch).map_err(&bad)?),
        false => None,
    };
    let png = encode_pixels(buf, width, height, ch).map_err(&bad)?;
    Ok(Rendition {
        jpeg: jpeg.and_then(|j| smaller(j, &png)),
        png: Arc::new(png),
        width,
        height,
    })
}

/// `f` over `items` on up to one thread per core (at most 8), in order.
/// The first error in `items` order is returned; a thread that stops gives
/// `stage` (one of the `STAGE_*` labels).
pub(crate) fn par_map<T: Sync, R: Send>(
    stage: &'static str,
    items: &[T],
    f: impl Fn(&T) -> Result<R, ExportError> + Sync,
) -> Result<Vec<R>, ExportError> {
    par_map_on(stage, items, 8, f)
}

/// [`par_map`] on at most `max_threads` threads.
fn par_map_on<T: Sync, R: Send>(
    stage: &'static str,
    items: &[T],
    max_threads: usize,
    f: impl Fn(&T) -> Result<R, ExportError> + Sync,
) -> Result<Vec<R>, ExportError> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, max_threads.max(1));
    let per = items.len().div_ceil(threads).max(1);
    let f = &f;
    std::thread::scope(|s| {
        let jobs: Vec<_> = items
            .chunks(per)
            .map(|chunk| s.spawn(move || chunk.iter().map(f).collect::<Result<Vec<_>, _>>()))
            .collect();
        let mut out = Vec::with_capacity(items.len());
        for job in jobs {
            let done = job.join().map_err(|_| ExportError::Stopped(stage))??;
            out.extend(done);
        }
        Ok(out)
    })
}

/// Memory the decoding workers may use together (P2-2): each holds about
/// two full-size pixel buffers of its image.
const WORKER_BUDGET: u64 = 256 * 1024 * 1024;

/// Workers for renditions that decode: as many as fit [`WORKER_BUDGET`]
/// for the largest image, at least one, at most 8.
fn rendition_workers(largest_px: u64) -> usize {
    let per_worker = (largest_px * 4 * 2).max(1);
    usize::try_from(WORKER_BUDGET / per_worker).unwrap_or(8).clamp(1, 8)
}

/// The renditions of `(id, file, original, options)`, made on up to one
/// thread per core (each stamped 4K image is about 40 ms of work), fewer
/// for very large images. The inputs are dropped when this returns.
pub(crate) fn renditions(images: Vec<(Uuid, &str, Arc<Vec<u8>>, RenditionOptions)>) -> Result<Renditions, ExportError> {
    let largest = images
        .iter()
        .filter(|(_, _, _, o)| o.stamp.is_some() || o.jpeg)
        .filter_map(|(_, _, png, _)| png_dimensions(png).ok())
        .map(|(w, h)| u64::from(w) * u64::from(h))
        .max()
        .unwrap_or(0);
    let done = par_map_on(
        STAGE_RENDITIONS,
        &images,
        rendition_workers(largest),
        |(id, file, png, opts)| rendition(file, Arc::clone(png), opts).map(|r| (*id, r)),
    )?;
    Ok(done.into_iter().collect())
}

/// Read an original and check it against its capture checksum. `label`
/// names it for people: "Fig 3.2 (step 3)".
pub(crate) fn read_verified(src: &Path, label: &str, sha256: &str) -> Result<Vec<u8>, ExportError> {
    let bytes = std::fs::read(src).map_err(io_at(src))?;
    if crate::storage::sha256_hex(&bytes) != sha256 {
        return Err(ExportError::Integrity(label.to_string()));
    }
    Ok(bytes)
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

/// The in-progress marker's text. It names the run, so a retry after a
/// crash can tell its own half folder (F12 P2-4).
pub(crate) fn in_progress_body(run_id: &str) -> String {
    format!("export in progress\nrun {run_id}\n")
}

/// `folder` is a half export of this run: its marker names the run and
/// there is no manifest (a crash before the export finished).
pub(crate) fn is_half_export(folder: &Path, run_id: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(folder.join(IN_PROGRESS)) else {
        return false;
    };
    let want = format!("run {run_id}");
    text.lines().any(|l| l.trim() == want) && !folder.join(testmate_core::manifest::MANIFEST_FILE).exists()
}

/// The half folder a crashed first export of this run left: `results/<rel>`
/// or one of its `_2`, `_3`… siblings (F12 P2-4). A retry reuses it, so
/// no second folder is made.
pub(crate) fn half_export_folder(results: &Path, rel: &str, run_id: &str) -> Option<PathBuf> {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let leaf = parts.pop().unwrap_or("NA").to_string();
    let parent = parts.iter().fold(results.to_path_buf(), |p, part| p.join(part));
    (1..10_000)
        .map(|n| if n == 1 { leaf.clone() } else { format!("{leaf}_{n}") })
        .map(|name| parent.join(name))
        .take_while(|dir| dir.exists())
        .find(|dir| is_half_export(dir, run_id))
}

/// Before a retry in a folder with a stale marker (F12 P2-4): report files
/// of versions above `above` (never recorded in the run's log, so left by
/// the crashed attempt) and temp files of killed writes are removed, so
/// the retry reuses the version number.
pub(crate) fn remove_unrecorded_reports(folder: &Path, stems: &[String], above: u32) {
    let version_of = |name: &str| -> Option<u32> {
        stems.iter().find_map(|st| {
            ["docx", "pdf"].iter().find_map(|ext| {
                if name == format!("{st}.{ext}") {
                    return Some(1);
                }
                name.strip_prefix(&format!("{st}_v"))?
                    .strip_suffix(&format!(".{ext}"))?
                    .parse::<u32>()
                    .ok()
            })
        })
    };
    for dir in [folder.to_path_buf(), folder.join("images")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let temp = name.starts_with('.') && name.ends_with(".tmp");
            let report = dir == folder && version_of(&name).is_some_and(|v| v > above);
            if (temp || report) && e.file_type().is_ok_and(|t| t.is_file()) {
                if let Err(err) = std::fs::remove_file(e.path()) {
                    eprintln!("could not remove {}: {err}", e.path().display());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{encode_png, fake_image};
    use image::ImageFormat;

    /// ★ A worker that stops names its own stage (it used to say "a report
    /// image could not be prepared" even while reading originals).
    #[test]
    fn a_stopped_worker_names_its_stage() {
        let items = [1, 2, 3];
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let r = par_map(
            STAGE_ORIGINALS,
            &items,
            |i| if *i == 2 { panic!("boom") } else { Ok(*i) },
        );
        std::panic::set_hook(quiet);
        assert_eq!(r.unwrap_err().to_string(), "an original image could not be read");
        assert_eq!(par_map(STAGE_HASHES, &items, |i| Ok(i * 2)).unwrap(), vec![2, 4, 6]);
    }

    #[test]
    fn images_keep_their_screen_size_and_bytes() {
        let big = encode_png(&fake_image(3200, 2000, 1)).unwrap();
        let plain = RenditionOptions::default();
        let r = rendition("a.png", Arc::new(big.clone()), &plain).unwrap();
        assert_eq!((r.width, r.height), (3200, 2000));
        assert_eq!(*r.png, big);
        let small = encode_png(&fake_image(800, 500, 1)).unwrap();
        let r = rendition("b.png", Arc::new(small.clone()), &plain).unwrap();
        assert_eq!(*r.png, small);
        assert!(matches!(
            rendition("c.png", Arc::new(b"not a png".to_vec()), &plain),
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
        let r = rendition("a.png", Arc::new(original.clone()), &below).unwrap();
        assert_eq!(r.width, 1600);
        assert!(r.height > 1000, "a strip is added under the image");
        let corner = RenditionOptions {
            jpeg: false,
            stamp: Some(("14:41:08 IST".into(), StampPosition::TopRight)),
        };
        let r = rendition("a.png", Arc::new(original.clone()), &corner).unwrap();
        assert_eq!((r.width, r.height), (1600, 1000));
        assert_ne!(*r.png, original);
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
