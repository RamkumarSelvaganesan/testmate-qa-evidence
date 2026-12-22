//! Word report (PRD Report layout) written with `docx-rs`. Text goes in as
//! runs, which `docx-rs` escapes as XML, so imported text stays text.

use std::io::Cursor;

use docx_rs::{
    AlignmentType, Docx, Footer, Header, NumPages, PageMargin, PageNum, PageOrientationType, PageSize, Paragraph, Pic,
    Run, RunFonts, Section, Table, TableCell, TableRow, WidthType,
};
use testmate_core::model::{OverallResult, StepStatus};
use testmate_core::report::{Report, ReportStep};

use super::layout::{self, Paper, MARGIN_PT};
use super::{ExportError, Renditions, ReportOptions};

/// EMU per point.
const EMU_PT: f32 = 12_700.0;
/// Room kept under an image for its caption, in points.
const CAPTION_PT: f32 = 40.0;
/// Header and footer distance from the page edge, in twips (1 cm).
const HEADER_TWIPS: i32 = 567;
/// Body font (F14-14): a sans that every Word has, at the PDF's 11 pt.
const BODY_FONT: &str = "Calibri";

/// The page box of one section: page size in twips and the text area in points.
#[derive(Debug, Clone, Copy)]
struct Page {
    w_tw: u32,
    h_tw: u32,
    landscape: bool,
    content_w: f32,
    content_h: f32,
}

impl Page {
    fn new(paper: Paper, landscape: bool) -> Page {
        let (w, h) = paper.page(landscape);
        Page {
            w_tw: layout::twips(w),
            h_tw: layout::twips(h),
            landscape,
            content_w: w - 2.0 * MARGIN_PT,
            content_h: h - 2.0 * MARGIN_PT,
        }
    }

    fn size(&self) -> PageSize {
        PageSize::new().size(self.w_tw, self.h_tw).orient(if self.landscape {
            PageOrientationType::Landscape
        } else {
            PageOrientationType::Portrait
        })
    }
}

/// The same margins as the PDF on every side (P2-4: not docx-rs's
/// 3.5 cm / 3 cm defaults).
fn margin() -> PageMargin {
    let m = layout::twips(MARGIN_PT) as i32;
    PageMargin {
        top: m,
        left: m,
        bottom: m,
        right: m,
        header: HEADER_TWIPS,
        footer: HEADER_TWIPS,
        gutter: 0,
    }
}

/// Paragraphs and tables of one section, added in order.
#[derive(Default)]
struct Part(Vec<Block>);

enum Block {
    P(Box<Paragraph>),
    T(Box<Table>),
}

impl Part {
    fn p(&mut self, p: Paragraph) {
        self.0.push(Block::P(Box::new(p)));
    }
    fn t(&mut self, t: Table) {
        self.0.push(Block::T(Box::new(t)));
    }
    fn section(self, mut s: Section) -> Section {
        for b in self.0 {
            s = match b {
                Block::P(p) => s.add_paragraph(*p),
                Block::T(t) => s.add_table(*t),
            };
        }
        s
    }
    fn body(self, mut d: Docx) -> Docx {
        for b in self.0 {
            d = match b {
                Block::P(p) => d.add_paragraph(*p),
                Block::T(t) => d.add_table(*t),
            };
        }
        d
    }
}

/// Image size in EMU: as wide as the text column, at most `max_h_pt` tall.
fn image_emu(w_px: u32, h_px: u32, content_w: f32, max_h_pt: f32) -> (u32, u32) {
    let (wp, hp) = (w_px.max(1) as f32, h_px.max(1) as f32);
    let mut w = content_w;
    let mut h = content_w * hp / wp;
    if h > max_h_pt {
        w *= max_h_pt / h;
        h = max_h_pt;
    }
    ((w * EMU_PT).floor() as u32, (h * EMU_PT).floor() as u32)
}

/// Rough height in points of the text Word sets above a step's first
/// image, so that image can be shrunk to share the page (P2-3).
fn text_above_pt(s: &ReportStep, content_w: f32) -> f32 {
    let per_line = (content_w / 5.6).max(10.0);
    let lines = |t: &str| -> f32 {
        t.split('\n')
            .map(|l| (l.chars().count() as f32 / per_line).ceil().max(1.0))
            .sum()
    };
    let line = |label: &str, t: &str| 15.0 * lines(&format!("{label}: {t}"));
    // The "Step N · Status" heading, then the labelled paragraphs.
    let mut pt = 30.0 + line("Action", &s.text) + line("Expected", &s.expected) + line("Actual", &s.actual);
    pt += s.agent.as_ref().map_or(0.0, |a| line("", &a.text()));
    pt += s.severity.map_or(0.0, |v| line("Severity", v.as_str()));
    pt += s.review_notes.iter().map(|n| line("", n)).sum::<f32>();
    pt += s.test_data.as_deref().map_or(0.0, |td| line("Test data", td));
    if !s.step_data.is_empty() {
        pt += 18.0 + s.step_data.iter().map(|(k, v)| line(k, v)).sum::<f32>();
    }
    if !s.attempts.is_empty() {
        pt += 18.0 + 15.0 * s.attempts.len() as f32;
    }
    pt * 1.1
}

/// Hex colour for a step status (text colour; the word is always printed too).
fn status_color(s: StepStatus) -> &'static str {
    match s {
        StepStatus::Pass => "1F8A4C",
        StepStatus::Fail => "C8322E",
        StepStatus::Blocked => "8A5100",
        StepStatus::Skipped | StepStatus::NotRun => "5B6270",
    }
}

fn overall_color(o: OverallResult) -> &'static str {
    match o {
        OverallResult::Passed => "1F8A4C",
        OverallResult::Failed => "C8322E",
        OverallResult::Blocked => "8A5100",
        OverallResult::Incomplete => "5B6270",
    }
}

fn text(s: &str) -> Paragraph {
    Paragraph::new().add_run(Run::new().add_text(s))
}

fn label_value(label: &str, value: &str) -> Paragraph {
    Paragraph::new()
        .add_run(Run::new().add_text(format!("{label}: ")).bold())
        .add_run(Run::new().add_text(value))
}

fn heading(s: &str, size_half_pt: usize) -> Paragraph {
    Paragraph::new()
        .keep_next(true)
        .add_run(Run::new().add_text(s).bold().size(size_half_pt))
}

fn cell(s: &str) -> TableCell {
    TableCell::new().add_paragraph(text(s))
}

fn head_cell(s: &str) -> TableCell {
    TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(s).bold()))
}

/// Render the report as `.docx` bytes.
///
/// The page is the PDF's: the chosen paper, 2 cm margins, a landscape
/// section for each step with a wide image (F14-11). With `opts.jpeg`,
/// images go in as JPEG quality 90 where that is smaller.
pub(crate) fn render(
    report: &Report,
    images: &Renditions,
    consoles: &super::Consoles,
    opts: &ReportOptions,
) -> Result<Vec<u8>, ExportError> {
    let r = report;
    let portrait = Page::new(opts.paper, false);
    let header = Header::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(r.heading()).size(18)));
    let footer = Footer::new().add_paragraph(
        Paragraph::new()
            .align(AlignmentType::Center)
            .add_run(Run::new().add_text("Page ").size(16))
            .add_page_num(PageNum::new())
            .add_run(Run::new().add_text(" of ").size(16))
            .add_num_pages(NumPages::new())
            .add_run(
                Run::new()
                    .add_text(format!(" · Run {} · Generated {}", r.run_id, r.generated))
                    .size(16),
            ),
    );
    let mut doc = Docx::new()
        // docx-rs drops a Section's footer when it also has a header, so the
        // footer goes on the last section and the package pass points the
        // first section at it too (later sections inherit both).
        .footer(footer)
        .default_fonts(RunFonts::new().ascii(BODY_FONT).hi_ansi(BODY_FONT).cs(BODY_FONT))
        .default_size(22)
        .default_tab_stop(720)
        .page_size(portrait.w_tw, portrait.h_tw)
        .page_margin(margin());
    // Alt text for each picture, in document order (F14-13).
    let mut alts: Vec<String> = Vec::new();

    // ---- Cover and summary: the first section carries the header and
    // footer; later sections inherit them ----
    let mut part = Part::default();
    part.p(heading(&r.heading(), 40));
    part.p(Paragraph::new()
        .add_run(Run::new().add_text("Overall result: ").bold().size(28))
        .add_run(
            Run::new()
                .add_text(r.overall.as_str().to_uppercase())
                .bold()
                .size(28)
                .color(overall_color(r.overall)),
        ));
    part.p(text(&r.counts_line()));
    if let Some(sev) = r.severity_line() {
        part.p(text(&sev));
    }
    part.p(text(&r.zone_line));
    for line in r.overall_notes.iter().chain(&r.reopened).chain(&r.deleted_steps) {
        part.p(text(line));
    }
    if r.version > 1 {
        part.p(label_value("Report version", &r.version.to_string()));
    }
    if let Some(k) = &r.jira_key {
        part.p(label_value("Jira issue", k));
    }
    // F16-4: a readable line, not a bare run ID.
    if let Some(id) = &r.retest_of {
        let line = r.retest_label.clone().unwrap_or_else(|| format!("run ID {id}"));
        part.p(label_value("Retest of", &line));
    }
    part.p(label_value("Tester", &r.tester));
    part.p(label_value("Started", &r.started));
    part.p(label_value("Finished", &r.finished));
    part.p(label_value("Duration", &r.duration));
    part.p(label_value("Run ID", &r.run_id.to_string()));
    // D5: after the run details, only when AI apps acted.
    if let Some(a) = &r.agents {
        part.p(text(&a.cover));
        part.p(text(&a.names));
    }
    part.p(heading("Environment", 24));
    let env_rows = r
        .environment
        .iter()
        .map(|(k, v)| TableRow::new(vec![head_cell(k), cell(v)]))
        .collect();
    part.t(Table::new(env_rows).width(5000, WidthType::Pct));
    if let Some(line) = r.not_recorded_line() {
        part.p(text(&line));
    }
    part.p(heading("Summary", 28));
    let mut rows = vec![TableRow::new(vec![
        head_cell("#"),
        head_cell("Step"),
        head_cell("Result"),
        head_cell("Images"),
    ])];
    for s in &r.steps {
        rows.push(TableRow::new(vec![
            cell(&s.number.to_string()),
            cell(&s.text),
            TableCell::new().add_paragraph(
                Paragraph::new().add_run(
                    Run::new()
                        .add_text(s.status.as_str())
                        .bold()
                        .color(status_color(s.status)),
                ),
            ),
            cell(&s.images.len().to_string()),
        ]));
    }
    part.t(Table::new(rows).width(5000, WidthType::Pct));
    doc = doc.add_section(
        part.section(
            Section::new()
                .page_size(portrait.size())
                .page_margin(margin())
                .header(header),
        ),
    );

    // ---- Steps: each is a section, so it starts on a new page ----
    for s in &r.steps {
        let page = Page::new(opts.paper, layout::landscape(s, images));
        let part = step_part(s, page, images, consoles, opts, &mut alts)?;
        doc = doc.add_section(part.section(Section::new().page_size(page.size()).page_margin(margin())));
    }

    // ---- Audit: the last section (the body's own page settings) ----
    let mut part = Part::default();
    part.p(heading("Checksums", 28));
    part.p(text(
        "SHA-256 of each original image, taken at capture. The originals are in the images folder.",
    ));
    for s in &r.steps {
        for img in &s.images {
            part.p(text(&format!("{} · {} · {}", img.caption, img.file, img.sha256)));
        }
    }
    if !r.removed_images.is_empty() {
        part.p(heading("Images removed after capture", 22));
        for img in &r.removed_images {
            part.p(text(&format!("{} · {}", img.file, img.sha256)));
        }
    }
    // D5: the end appendix, only when AI apps acted; done writes only.
    if let Some(a) = r.agents.as_ref().filter(|a| !a.appendix.is_empty()) {
        part.p(heading(testmate_core::report::AGENT_APPENDIX_HEADING, 22));
        let mut rows = vec![TableRow::new(vec![
            head_cell("Time"),
            head_cell("App"),
            head_cell("Action"),
            head_cell("Step"),
        ])];
        for x in &a.appendix {
            rows.push(TableRow::new(vec![
                cell(&x.time),
                cell(&x.app),
                cell(&x.action),
                cell(&x.step),
            ]));
        }
        part.t(Table::new(rows).width(5000, WidthType::Pct));
    }
    doc = part.body(doc);

    let mut out = Cursor::new(Vec::new());
    doc.build()
        .pack(&mut out)
        .map_err(|e| ExportError::Docx(e.to_string()))?;
    let meta = CoreMeta {
        title: r.heading(),
        creator: r.tester.clone(),
        at: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    };
    finish_package(&out.into_inner(), &meta, &alts)
}

/// One step section's content.
fn step_part(
    s: &ReportStep,
    page: Page,
    images: &Renditions,
    consoles: &super::Consoles,
    opts: &ReportOptions,
    alts: &mut Vec<String>,
) -> Result<Part, ExportError> {
    let mut part = Part::default();
    // Until the first image, every paragraph keeps with the next, so the
    // heading, the step text and the first image share a page (P2-3).
    part.p(Paragraph::new()
        .keep_next(true)
        .add_run(Run::new().add_text(format!("Step {} · ", s.number)).bold().size(28))
        .add_run(
            Run::new()
                .add_text(s.status.as_str())
                .bold()
                .size(28)
                .color(status_color(s.status)),
        ));
    let keep = !s.images.is_empty();
    // D5: after the status line; NOT is bold, not colour.
    if let Some(a) = &s.agent {
        let mut p = Paragraph::new().keep_next(keep);
        for (t, bold) in a.segments() {
            let run = Run::new().add_text(t);
            p = p.add_run(if bold { run.bold() } else { run });
        }
        part.p(p);
    }
    if s.added {
        part.p(text("Added during the run (not in the test case file).").keep_next(keep));
    }
    part.p(label_value("Action", &s.text).keep_next(keep));
    part.p(label_value("Expected", &s.expected).keep_next(keep));
    part.p(label_value("Actual", &s.actual).keep_next(keep));
    if let Some(sev) = s.severity {
        part.p(label_value("Severity", sev.as_str()).keep_next(keep));
    }
    for note in &s.review_notes {
        part.p(text(note).keep_next(keep));
    }
    if let Some(td) = &s.test_data {
        part.p(label_value("Test data", td).keep_next(keep));
    }
    if !s.step_data.is_empty() {
        part.p(heading("Step data", 22));
        for (k, v) in &s.step_data {
            part.p(label_value(k, v).keep_next(keep));
        }
    }
    if !s.attempts.is_empty() {
        part.p(heading("Attempts", 22));
        for a in &s.attempts {
            part.p(text(&format!(
                "Attempt {} · {} · {} · {} – {}",
                a.number,
                a.status.as_str(),
                a.detail,
                a.started,
                a.finished
            ))
            .keep_next(keep));
        }
    }
    let full_h = page.content_h - CAPTION_PT;
    let first_h = page.content_h - CAPTION_PT - text_above_pt(s, page.content_w);
    let mut first = true;
    for img in &s.images {
        if img.withheld {
            part.p(text(&format!("{} · {}", img.caption, testmate_core::report::WITHHELD)));
            continue;
        }
        let Some(rd) = images.get(&img.evidence_id) else {
            part.p(text(&format!("{} · image file missing: {}", img.caption, img.file)));
            continue;
        };
        let mut max_h = full_h;
        if first {
            // Shrink the first image to fit under the step text, unless that
            // would leave it under half its height: then it gets a page.
            let (_, h) = image_emu(rd.width, rd.height, page.content_w, full_h);
            let need = h as f32 / EMU_PT;
            if need > first_h && first_h >= need / 2.0 {
                max_h = first_h;
            }
            first = false;
        }
        let (w, h) = image_emu(rd.width, rd.height, page.content_w, max_h);
        let bytes = if opts.jpeg { rd.embedded() } else { &rd.png[..] }.to_vec();
        let pic = Pic::new_with_dimensions(bytes, rd.width, rd.height).size(w, h);
        alts.push(format!("{} · step {} · {}", img.caption, s.number, s.status.as_str()));
        part.p(Paragraph::new().keep_next(true).add_run(Run::new().add_image(pic)));
        part.p(Paragraph::new().add_run(Run::new().add_text(&img.caption).size(18)));
    }
    if s.images.is_empty() {
        part.p(text("No images for this step."));
    }
    if !s.api_calls.is_empty() {
        part.p(heading("API calls", 22));
        let mut rows = vec![TableRow::new(vec![
            head_cell("Method"),
            head_cell("URL"),
            head_cell("Status"),
            head_cell("When"),
        ])];
        for c in &s.api_calls {
            rows.push(TableRow::new(vec![
                cell(&c.method),
                cell(&c.url),
                cell(&c.status),
                cell(&c.when),
            ]));
        }
        part.t(Table::new(rows).width(5000, WidthType::Pct));
        part.p(Paragraph::new().add_run(
            Run::new()
                .add_text("Full requests and responses (masked) are in the files folder.")
                .size(18),
        ));
    }
    if s.console.as_ref().is_some_and(|c| c.withheld) {
        part.p(heading("Console", 22));
        part.p(text(testmate_core::report::LEFT_OUT));
    } else if let Some(c) = &s.console {
        part.p(heading(&format!("Console ({} entries)", c.entries), 22));
        let body = consoles.get(&c.evidence_id).map(String::as_str).unwrap_or("");
        for line in super::console_excerpt(body, &c.file) {
            part.p(Paragraph::new().add_run(
                Run::new()
                    .add_text(line)
                    .size(16)
                    .fonts(RunFonts::new().ascii("Consolas").hi_ansi("Consolas")),
            ));
        }
    }
    Ok(part)
}

/// Word file properties (F14-2): the report title, the run's tester as
/// author, and the export time. Nothing else personal.
struct CoreMeta {
    title: String,
    creator: String,
    /// UTC, `2026-12-19T09:41:00Z`.
    at: String,
}

/// Text for an XML attribute or element: escaped, characters XML 1.0
/// forbids dropped.
fn xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn core_xml(m: &CoreMeta) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" "#,
            r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" "#,
            r#"xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#,
            r#"<dc:title>{title}</dc:title><dc:creator>{creator}</dc:creator><cp:revision>1</cp:revision>"#,
            r#"<dcterms:created xsi:type="dcterms:W3CDTF">{at}</dcterms:created>"#,
            r#"<dcterms:modified xsi:type="dcterms:W3CDTF">{at}</dcterms:modified></cp:coreProperties>"#
        ),
        title = xml_text(&m.title),
        creator = xml_text(&m.creator),
        at = m.at,
    )
}

/// docx-rs fills `docProps/core.xml` with "unknown" and 1970, gives every
/// picture `docPr id="1"` and no alt text, names every image `.png`, and
/// sets East Asian layout flags that change Latin spacing (P2-4). One pass
/// over the package fixes all of it; the image entries are copied as they
/// are, without unpacking them.
fn finish_package(docx: &[u8], meta: &CoreMeta, alts: &[String]) -> Result<Vec<u8>, ExportError> {
    use std::io::{Read, Write};
    let err = |e: &dyn std::fmt::Display| ExportError::Docx(e.to_string());
    let mut zin = zip::ZipArchive::new(Cursor::new(docx)).map_err(|e| err(&e))?;
    // JPEG images docx-rs named `.png` (checked by their first bytes).
    let mut renamed: Vec<(String, String)> = Vec::new();
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).map_err(|e| err(&e))?;
        let name = f.name().map_err(|e| err(&e))?.to_string();
        if name.starts_with("word/media/") && name.ends_with(".png") {
            let mut head = [0u8; 3];
            if f.read_exact(&mut head).is_ok() && head == [0xFF, 0xD8, 0xFF] {
                let old = name.trim_start_matches("word/").to_string();
                let new = format!("{}.jpeg", old.trim_end_matches(".png"));
                renamed.push((old, new));
            }
        }
    }
    let mut zout = zip::ZipWriter::new(Cursor::new(Vec::with_capacity(docx.len())));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).map_err(|e| err(&e))?;
        let name = f.name().map_err(|e| err(&e))?.to_string();
        if let Some((_, new)) = renamed.iter().find(|(old, _)| name == format!("word/{old}")) {
            zout.raw_copy_file_rename(f, format!("word/{new}"))
                .map_err(|e| err(&e))?;
            continue;
        }
        let text_part = name == "docProps/core.xml"
            || name == "word/settings.xml"
            || name == "word/document.xml"
            || name == "[Content_Types].xml"
            || name.ends_with(".xml.rels");
        if !text_part {
            zout.raw_copy_file(f).map_err(|e| err(&e))?;
            continue;
        }
        let mut text = String::new();
        f.read_to_string(&mut text).map_err(|e| err(&e))?;
        drop(f);
        let text = match name.as_str() {
            "docProps/core.xml" => core_xml(meta),
            "word/settings.xml" => text
                .replace("<w:balanceSingleByteDoubleByteWidth />", "")
                .replace("<w:useFELayout />", ""),
            "word/document.xml" => footer_on_first_section(&number_pictures(&text, alts)),
            "[Content_Types].xml" if !renamed.is_empty() && !text.contains("Extension=\"jpeg\"") => text.replacen(
                "<Default ",
                "<Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default ",
                1,
            ),
            _ if name.ends_with(".xml.rels") => renamed.iter().fold(text, |t, (old, new)| {
                t.replace(&format!("\"{old}\""), &format!("\"{new}\""))
            }),
            _ => text,
        };
        zout.start_file(name, opts).map_err(|e| err(&e))?;
        zout.write_all(text.as_bytes()).map_err(|e| err(&e))?;
    }
    Ok(zout.finish().map_err(|e| err(&e))?.into_inner())
}

/// Point the first section at the footer the last section names, so the
/// cover pages get it and later sections inherit it.
fn footer_on_first_section(xml: &str) -> String {
    let Some(start) = xml.rfind("<w:footerReference ") else {
        return xml.to_string();
    };
    let Some(len) = xml[start..].find("/>") else {
        return xml.to_string();
    };
    let footer = &xml[start..start + len + 2];
    let Some(first) = xml.find("</w:sectPr>") else {
        return xml.to_string();
    };
    if first >= start
        || xml[..first]
            .rfind("<w:sectPr>")
            .is_some_and(|o| xml[o..first].contains("<w:footerReference "))
    {
        return xml.to_string();
    }
    format!("{}{footer}{}", &xml[..first], &xml[first..])
}

/// Give each picture its own `docPr` id and its caption as alt text (F14-13).
fn number_pictures(xml: &str, alts: &[String]) -> String {
    const DOC_PR: &str = r#"<wp:docPr id="1" name="Figure""#;
    let mut out = String::with_capacity(xml.len() + alts.len() * 80);
    let mut rest = xml;
    let mut n = 0usize;
    while let Some(at) = rest.find(DOC_PR) {
        out.push_str(&rest[..at]);
        let alt = alts.get(n).map(|a| xml_text(a)).unwrap_or_default();
        n += 1;
        out.push_str(&format!(r#"<wp:docPr id="{n}" name="Figure {n}" descr="{alt}""#));
        rest = &rest[at + DOC_PR.len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ★ F14-1: an image is never wider than the text column (it was
    /// 15.9 cm in a 15.0 cm column), on A4 and Letter, portrait and landscape.
    #[test]
    fn images_fit_the_text_column_f14_1() {
        for paper in [Paper::A4, Paper::LETTER] {
            for landscape in [false, true] {
                let page = Page::new(paper, landscape);
                let text_w_emu = (f64::from(page.w_tw) - 2.0 * f64::from(margin().left)) * 635.0;
                for (w, h) in [(2880, 1800), (5120, 1440), (1440, 3000), (300, 200)] {
                    let (cx, cy) = image_emu(w, h, page.content_w, page.content_h - CAPTION_PT);
                    assert!(f64::from(cx) <= text_w_emu + 1.0, "{cx} > {text_w_emu}");
                    assert!(cy as f32 / EMU_PT <= page.content_h);
                }
            }
        }
    }

    /// JPEG pictures are renamed and typed as JPEG; PNG entries are copied
    /// as they are.
    #[test]
    fn jpeg_media_is_named_jpeg() {
        let png = crate::capture::encode_png(&crate::capture::fake_image(64, 40, 1)).unwrap();
        let jpg = super::super::jpeg90(&png).unwrap();
        let doc = Docx::new()
            .add_paragraph(Paragraph::new().add_run(Run::new().add_image(Pic::new_with_dimensions(jpg, 64, 40))))
            .add_paragraph(Paragraph::new().add_run(Run::new().add_image(Pic::new_with_dimensions(png, 64, 40))));
        let mut out = Cursor::new(Vec::new());
        doc.build().pack(&mut out).unwrap();
        let meta = CoreMeta {
            title: "t".into(),
            creator: "c".into(),
            at: "2026-12-19T00:00:00Z".into(),
        };
        let done = finish_package(&out.into_inner(), &meta, &["a".into(), "b".into()]).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(done)).unwrap();
        let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        let media: Vec<&String> = names
            .iter()
            .filter(|n| n.starts_with("word/media/") && !n.ends_with('/'))
            .collect();
        assert_eq!(media.iter().filter(|n| n.ends_with(".jpeg")).count(), 1, "{names:?}");
        assert_eq!(media.iter().filter(|n| n.ends_with(".png")).count(), 1, "{names:?}");
        let mut ct = String::new();
        std::io::Read::read_to_string(&mut z.by_name("[Content_Types].xml").unwrap(), &mut ct).unwrap();
        assert!(ct.contains("Extension=\"jpeg\""));
    }

    #[test]
    fn pictures_get_ids_and_alt_text_f14_13() {
        let xml = r#"<a><wp:docPr id="1" name="Figure" /><b/><wp:docPr id="1" name="Figure" /></a>"#;
        let out = number_pictures(xml, &["Fig 1.1 · step 1 · Pass".into(), "Fig <2> & \"x\"".into()]);
        assert_eq!(
            out,
            r#"<a><wp:docPr id="1" name="Figure 1" descr="Fig 1.1 · step 1 · Pass" /><b/><wp:docPr id="2" name="Figure 2" descr="Fig &lt;2&gt; &amp; &quot;x&quot;" /></a>"#
        );
    }

    #[test]
    fn core_properties_name_the_tester_and_the_time_f14_2() {
        let xml = core_xml(&CoreMeta {
            title: "TC-014 · Guest <checkout>".into(),
            creator: "Priya\u{7}".into(),
            at: "2026-12-19T09:41:00Z".into(),
        });
        assert!(xml.contains("<dc:title>TC-014 · Guest &lt;checkout&gt;</dc:title>"));
        assert!(xml.contains("<dc:creator>Priya</dc:creator>"));
        assert!(xml.contains(">2026-12-19T09:41:00Z</dcterms:created>"));
        assert!(!xml.contains("unknown") && !xml.contains("1970"));
    }
}
