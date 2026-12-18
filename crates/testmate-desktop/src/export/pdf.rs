//! PDF report (PRD Report layout) written with `printpdf`, using the bundled
//! Noto Sans font (SIL OFL 1.1, see `fonts/OFL.txt`) so it reads the same on
//! every machine (EC-8.07). Same content and order as the Word report.
//! PDF/A-2b is not produced yet.

use printpdf::{
    Color, FontId, ImageCompression, ImageOptimizationOptions, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, RawImage, Rgb, TextItem, XObjectTransform,
};
use testmate_core::model::{OverallResult, StepStatus};
use testmate_core::report::Report;

use super::{ExportError, Renditions};

const REGULAR: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/NotoSans-Bold.ttf");

/// A4 in points.
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN: f32 = 56.0;
const TOP: f32 = PAGE_H - MARGIN - 10.0;
const BOTTOM: f32 = MARGIN + 18.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;

struct Font {
    parsed: ParsedFont,
    id: FontId,
}

impl Font {
    fn load(doc: &mut PdfDocument, bytes: &[u8]) -> Result<Font, ExportError> {
        let parsed = ParsedFont::from_bytes(bytes, 0, &mut Vec::new())
            .ok_or_else(|| ExportError::Pdf("the bundled font could not be read".into()))?;
        let id = doc.add_font(&parsed);
        Ok(Font { parsed, id })
    }

    /// Width of `s` in points at `size`.
    fn width(&self, s: &str, size: f32) -> f32 {
        let upem = f32::from(self.parsed.units_per_em.max(1));
        let units: f32 = s
            .chars()
            .map(|c| {
                self.parsed
                    .lookup_glyph_index(u32::from(c))
                    .and_then(|g| self.parsed.get_glyph_width(g))
                    .map_or(upem / 2.0, f32::from)
            })
            .sum();
        units * size / upem
    }
}

fn rgb(hex: u32) -> Color {
    let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
    Color::Rgb(Rgb::new(c(16), c(8), c(0), None))
}

const INK: u32 = 0x16181d;
const MUTED: u32 = 0x5b6270;

fn status_color(s: StepStatus) -> u32 {
    match s {
        StepStatus::Pass => 0x1f8a4c,
        StepStatus::Fail => 0xc8322e,
        StepStatus::Blocked => 0x8a5100,
        StepStatus::Skipped | StepStatus::NotRun => MUTED,
    }
}

fn overall_color(o: OverallResult) -> u32 {
    match o {
        OverallResult::Passed => 0x1f8a4c,
        OverallResult::Failed => 0xc8322e,
        OverallResult::Blocked => 0x8a5100,
        OverallResult::Incomplete => MUTED,
    }
}

/// Split text into lines that fit `max_w`, breaking at spaces and, for a
/// word longer than a line, inside the word.
fn wrap(font: &Font, s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if font.width(&candidate, size) <= max_w {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // The word alone may still be too long: cut it.
            let mut chunk = String::new();
            for ch in word.chars() {
                chunk.push(ch);
                if font.width(&chunk, size) > max_w && chunk.chars().count() > 1 {
                    chunk.pop();
                    lines.push(std::mem::take(&mut chunk));
                    chunk.push(ch);
                }
            }
            line = chunk;
        }
        lines.push(line);
    }
    lines
}

struct Writer {
    doc: PdfDocument,
    regular: Font,
    bold: Font,
    pages: Vec<Vec<Op>>,
    ops: Vec<Op>,
    y: f32,
}

impl Writer {
    fn new(title: &str) -> Result<Writer, ExportError> {
        let mut doc = PdfDocument::new(title);
        doc.metadata.info.document_title = title.to_string();
        let regular = Font::load(&mut doc, REGULAR)?;
        let bold = Font::load(&mut doc, BOLD)?;
        Ok(Writer {
            doc,
            regular,
            bold,
            pages: Vec::new(),
            ops: Vec::new(),
            y: TOP,
        })
    }

    fn new_page(&mut self) {
        self.pages.push(std::mem::take(&mut self.ops));
        self.y = TOP;
    }

    fn ensure(&mut self, h: f32) {
        if self.y - h < BOTTOM && self.y < TOP {
            self.new_page();
        }
    }

    fn draw(ops: &mut Vec<Op>, font: &Font, s: &str, size: f32, x: f32, y: f32, color: u32) {
        ops.push(Op::StartTextSection);
        ops.push(Op::SetFont {
            font: PdfFontHandle::External(font.id.clone()),
            size: Pt(size),
        });
        ops.push(Op::SetFillColor { col: rgb(color) });
        ops.push(Op::SetTextCursor {
            pos: Point { x: Pt(x), y: Pt(y) },
        });
        ops.push(Op::ShowText {
            items: vec![TextItem::Text(s.to_string())],
        });
        ops.push(Op::EndTextSection);
    }

    /// A wrapped paragraph, optionally with a bold label in front.
    fn para(&mut self, label: Option<&str>, s: &str, size: f32, bold: bool, color: u32) {
        let lh = size * 1.4;
        let font = if bold { &self.bold } else { &self.regular };
        let (label_w, label_text) = match label {
            Some(l) => {
                let t = format!("{l}: ");
                (self.bold.width(&t, size), Some(t))
            }
            None => (0.0, None),
        };
        let lines = wrap(font, s, size, CONTENT_W - label_w);
        for (i, line) in lines.iter().enumerate() {
            self.ensure(lh);
            self.y -= lh;
            if i == 0 {
                if let Some(t) = &label_text {
                    Self::draw(&mut self.ops, &self.bold, t, size, MARGIN, self.y, INK);
                }
            }
            let font = if bold { &self.bold } else { &self.regular };
            Self::draw(&mut self.ops, font, line, size, MARGIN + label_w, self.y, color);
        }
    }

    /// One table row: each cell wraps inside its column; the row is as tall
    /// as its tallest cell. Bold for the header row; a status cell keeps its colour.
    fn table_row(&mut self, cols: &[f32], cells: &[(&str, u32)], header: bool) {
        let size = 10.0;
        let lh = size * 1.4;
        let font = if header { &self.bold } else { &self.regular };
        let wrapped: Vec<Vec<String>> = cells
            .iter()
            .zip(cols)
            .map(|((t, _), w)| wrap(font, t, size, w - 6.0))
            .collect();
        let lines = wrapped.iter().map(Vec::len).max().unwrap_or(1);
        self.ensure(lh * lines as f32 + 4.0);
        let top = self.y;
        let mut x = MARGIN;
        for (((_, color), w), cell) in cells.iter().zip(cols).zip(&wrapped) {
            // Status words are bold so the colour reads as a badge.
            let f = if header || *color != INK {
                &self.bold
            } else {
                &self.regular
            };
            for (i, line) in cell.iter().enumerate() {
                Self::draw(&mut self.ops, f, line, size, x, top - lh * (i as f32 + 1.0), *color);
            }
            x += w;
        }
        self.y = top - lh * lines as f32 - 4.0;
    }

    fn gap(&mut self, h: f32) {
        self.y -= h;
    }

    /// Two runs on one line, the second coloured (a status badge: word + colour).
    fn badge_line(&mut self, lead: &str, word: &str, size: f32, color: u32) {
        let lh = size * 1.5;
        self.ensure(lh);
        self.y -= lh;
        let w = self.bold.width(lead, size);
        Self::draw(&mut self.ops, &self.bold, lead, size, MARGIN, self.y, INK);
        Self::draw(&mut self.ops, &self.bold, word, size, MARGIN + w, self.y, color);
    }

    fn image(&mut self, png: &[u8], w_px: u32, h_px: u32, caption: &str) -> Result<(), ExportError> {
        let raw = RawImage::decode_from_bytes(png, &mut Vec::new()).map_err(ExportError::Pdf)?;
        let id = self.doc.add_image(&raw);
        let (wp, hp) = (w_px.max(1) as f32, h_px.max(1) as f32);
        let max_h = TOP - BOTTOM - 30.0;
        let mut scale = CONTENT_W / wp;
        if hp * scale > max_h {
            scale = max_h / hp;
        }
        let h = hp * scale;
        self.ensure(h + 24.0);
        self.y -= h + 4.0;
        self.ops.push(Op::UseXobject {
            id,
            transform: XObjectTransform {
                translate_x: Some(Pt(MARGIN)),
                translate_y: Some(Pt(self.y)),
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(72.0),
                ..Default::default()
            },
        });
        self.para(None, caption, 9.0, false, MUTED);
        self.gap(8.0);
        Ok(())
    }

    fn finish(mut self, header: &str, footer: &str, jpeg: bool) -> Vec<u8> {
        if !self.ops.is_empty() || self.pages.is_empty() {
            self.pages.push(std::mem::take(&mut self.ops));
        }
        let total = self.pages.len();
        let mut pages = Vec::with_capacity(total);
        for (i, mut ops) in std::mem::take(&mut self.pages).into_iter().enumerate() {
            Self::draw(
                &mut ops,
                &self.regular,
                header,
                8.0,
                MARGIN,
                PAGE_H - MARGIN + 14.0,
                MUTED,
            );
            let f = format!("Page {} of {total} · {footer}", i + 1);
            Self::draw(&mut ops, &self.regular, &f, 8.0, MARGIN, MARGIN - 14.0, MUTED);
            pages.push(PdfPage::new(Mm(210.0), Mm(297.0), ops));
        }
        self.doc.with_pages(pages).save(&save_options(jpeg), &mut Vec::new())
    }
}

/// Save options. printpdf's defaults shrink every image to about 2 MB of
/// raw pixels, which blurs screen text; here images keep their size and are
/// stored lossless (Flate) or, when asked, as JPEG 90.
fn save_options(jpeg: bool) -> PdfSaveOptions {
    PdfSaveOptions {
        image_optimization: Some(ImageOptimizationOptions {
            quality: jpeg.then_some(0.9),
            max_image_size: None,
            dither_greyscale: Some(false),
            convert_to_greyscale: Some(false),
            auto_optimize: Some(false),
            format: Some(if jpeg {
                ImageCompression::Jpeg
            } else {
                ImageCompression::Flate
            }),
        }),
        ..PdfSaveOptions::default()
    }
}

/// Render the report as PDF bytes.
///
/// Images keep their full resolution; with `jpeg` they are stored as JPEG
/// quality 90 (Settings: report images), otherwise lossless.
pub fn render(
    report: &Report,
    images: &Renditions,
    consoles: &super::Consoles,
    jpeg: bool,
) -> Result<Vec<u8>, ExportError> {
    let r = report;
    let title = r.heading();
    let mut w = Writer::new(&title)?;

    // ---- Cover ----
    w.para(None, &title, 20.0, true, INK);
    w.gap(6.0);
    w.badge_line(
        "Overall result: ",
        &r.overall.as_str().to_uppercase(),
        14.0,
        overall_color(r.overall),
    );
    w.para(None, &r.counts_line(), 11.0, false, MUTED);
    w.para(None, &r.zone_line, 10.0, false, MUTED);
    for line in r.reopened.iter().chain(&r.deleted_steps) {
        w.para(None, line, 10.0, false, MUTED);
    }
    w.gap(8.0);
    if r.version > 1 {
        w.para(Some("Report version"), &r.version.to_string(), 11.0, false, INK);
    }
    if let Some(k) = &r.jira_key {
        w.para(Some("Jira issue"), k, 11.0, false, INK);
    }
    if let Some(id) = &r.retest_of {
        w.para(Some("Retest of run"), &id.to_string(), 11.0, false, INK);
    }
    w.para(Some("Tester"), &r.tester, 11.0, false, INK);
    w.para(Some("Started"), &r.started, 11.0, false, INK);
    w.para(Some("Finished"), &r.finished, 11.0, false, INK);
    w.para(Some("Duration"), &r.duration, 11.0, false, INK);
    w.para(Some("Run ID"), &r.run_id.to_string(), 11.0, false, INK);
    w.gap(8.0);
    w.para(None, "Environment", 13.0, true, INK);
    for (k, v) in &r.environment {
        w.para(Some(k), v, 11.0, false, INK);
    }
    if let Some(line) = r.not_recorded_line() {
        w.para(None, &line, 10.0, false, MUTED);
    }

    // ---- Summary ----
    w.gap(10.0);
    w.para(None, "Summary", 14.0, true, INK);
    w.gap(4.0);
    let cols = [24.0, CONTENT_W - 24.0 - 80.0 - 50.0, 80.0, 50.0];
    w.table_row(
        &cols,
        &[("#", INK), ("Step", INK), ("Result", INK), ("Images", INK)],
        true,
    );
    for s in &r.steps {
        w.table_row(
            &cols,
            &[
                (&s.number.to_string(), INK),
                (&s.text, INK),
                (s.status.as_str(), status_color(s.status)),
                (&s.images.len().to_string(), INK),
            ],
            false,
        );
    }

    // ---- Steps: each starts on a new page ----
    for s in &r.steps {
        w.new_page();
        w.badge_line(
            &format!("Step {} · ", s.number),
            s.status.as_str(),
            14.0,
            status_color(s.status),
        );
        if s.added {
            w.para(
                None,
                "Added during the run (not in the test case file).",
                10.0,
                false,
                MUTED,
            );
        }
        w.para(Some("Action"), &s.text, 11.0, false, INK);
        w.para(Some("Expected"), &s.expected, 11.0, false, INK);
        w.para(Some("Actual"), &s.actual, 11.0, false, INK);
        for note in &s.review_notes {
            w.para(None, note, 10.0, false, MUTED);
        }
        if let Some(td) = &s.test_data {
            w.para(Some("Test data"), td, 11.0, false, INK);
        }
        for (k, v) in &s.step_data {
            w.para(Some(k), v, 11.0, false, INK);
        }
        if !s.attempts.is_empty() {
            w.gap(4.0);
            w.para(None, "Attempts", 11.0, true, INK);
            for a in &s.attempts {
                w.para(
                    None,
                    &format!(
                        "Attempt {} · {} · {} · {} – {}",
                        a.number,
                        a.status.as_str(),
                        a.detail,
                        a.started,
                        a.finished
                    ),
                    10.0,
                    false,
                    INK,
                );
            }
        }
        w.gap(6.0);
        for img in &s.images {
            match images.get(&img.evidence_id) {
                Some(rd) => w.image(&rd.png, rd.width, rd.height, &img.caption)?,
                None => w.para(
                    None,
                    &format!("{} · image file missing: {}", img.caption, img.file),
                    10.0,
                    false,
                    0xc8322e,
                ),
            }
        }
        if s.images.is_empty() {
            w.para(None, "No images for this step.", 10.0, false, MUTED);
        }
        if !s.api_calls.is_empty() {
            w.gap(6.0);
            w.para(None, "API calls", 11.0, true, INK);
            let cols = [50.0, CONTENT_W - 230.0, 70.0, 110.0];
            w.table_row(
                &cols,
                &[("Method", INK), ("URL", INK), ("Status", INK), ("When", INK)],
                true,
            );
            for c in &s.api_calls {
                let failed = !c.status.chars().all(|ch| ch.is_ascii_digit()) || c.status.starts_with(['4', '5']);
                let color = if failed { 0xc8322e } else { INK };
                w.table_row(
                    &cols,
                    &[(&c.method, INK), (&c.url, INK), (&c.status, color), (&c.when, INK)],
                    false,
                );
            }
            w.para(
                None,
                "Full requests and responses (masked) are in the files folder.",
                9.0,
                false,
                MUTED,
            );
        }
        if let Some(c) = &s.console {
            w.gap(6.0);
            w.para(None, &format!("Console ({} entries)", c.entries), 11.0, true, INK);
            let body = consoles.get(&c.evidence_id).map(String::as_str).unwrap_or("");
            for line in super::console_excerpt(body, &c.file) {
                w.para(None, &line, 8.0, false, INK);
            }
        }
    }

    // ---- Audit ----
    w.new_page();
    w.para(None, "Checksums", 14.0, true, INK);
    w.para(
        None,
        "SHA-256 of each original image, taken at capture. The originals are in the images folder.",
        10.0,
        false,
        MUTED,
    );
    for s in &r.steps {
        for img in &s.images {
            w.para(None, &format!("{} · {}", img.caption, img.file), 9.0, false, INK);
            w.para(None, &img.sha256, 8.0, false, MUTED);
        }
    }
    if !r.removed_images.is_empty() {
        w.gap(6.0);
        w.para(None, "Images removed after capture", 11.0, true, INK);
        for img in &r.removed_images {
            w.para(None, &format!("{} · {}", img.file, img.sha256), 8.0, false, INK);
        }
    }

    let footer = format!("Run {} · Generated {}", r.run_id, r.generated);
    Ok(w.finish(&title, &footer, jpeg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_keeps_lines_inside_the_width() {
        let mut doc = PdfDocument::new("t");
        let f = Font::load(&mut doc, REGULAR).unwrap();
        let text = "Open the cart and click Proceed to checkout, then wait for the delivery address page to open";
        let lines = wrap(&f, text, 11.0, 150.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| f.width(l, 11.0) <= 150.0));
        assert_eq!(lines.join(" "), text);
        let long = "x".repeat(400);
        assert!(wrap(&f, &long, 11.0, 100.0).len() > 3);
    }
}
