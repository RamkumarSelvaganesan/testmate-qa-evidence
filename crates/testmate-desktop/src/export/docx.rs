//! Word report (PRD Report layout) written with `docx-rs`. Text goes in as
//! runs, which `docx-rs` escapes as XML, so imported text stays text.

use std::io::Cursor;

use docx_rs::{
    AlignmentType, BreakType, Docx, Footer, Header, NumPages, PageNum, Paragraph, Pic, Run, Table, TableCell, TableRow,
    WidthType,
};
use testmate_core::model::{OverallResult, StepStatus};
use testmate_core::report::Report;

use super::{ExportError, Renditions};

/// Page content width in EMU (A4, 1-inch margins ≈ 6.27 in).
const MAX_W_EMU: u64 = 5_730_000;
/// Tallest image in EMU, so an image never spills over a page.
const MAX_H_EMU: u64 = 7_600_000;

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
pub fn render(report: &Report, images: &Renditions) -> Result<Vec<u8>, ExportError> {
    let r = report;
    let mut doc = Docx::new()
        .header(Header::new().add_paragraph(
            Paragraph::new().add_run(Run::new().add_text(format!("{} · {}", r.case_id, r.title)).size(18)),
        ))
        .footer(
            Footer::new().add_paragraph(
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
            ),
        );

    // ---- Cover ----
    doc = doc
        .add_paragraph(heading(&format!("{} {}", r.case_id, r.title), 40))
        .add_paragraph(
            Paragraph::new()
                .add_run(Run::new().add_text("Overall result: ").bold().size(28))
                .add_run(
                    Run::new()
                        .add_text(r.overall.as_str().to_uppercase())
                        .bold()
                        .size(28)
                        .color(overall_color(r.overall)),
                ),
        )
        .add_paragraph(text(&r.counts_line()));
    for line in &r.reopened {
        doc = doc.add_paragraph(text(line));
    }
    if r.version > 1 {
        doc = doc.add_paragraph(label_value("Report version", &r.version.to_string()));
    }
    if let Some(k) = &r.jira_key {
        doc = doc.add_paragraph(label_value("Jira issue", k));
    }
    if let Some(id) = &r.retest_of {
        doc = doc.add_paragraph(label_value("Retest of run", &id.to_string()));
    }
    doc = doc
        .add_paragraph(label_value("Tester", &r.tester))
        .add_paragraph(label_value("Started", &r.started))
        .add_paragraph(label_value("Finished", &r.finished))
        .add_paragraph(label_value("Duration", &r.duration))
        .add_paragraph(label_value("Run ID", &r.run_id.to_string()))
        .add_paragraph(heading("Environment", 24));
    let env_rows = r
        .environment
        .iter()
        .map(|(k, v)| TableRow::new(vec![head_cell(k), cell(v)]))
        .collect();
    doc = doc.add_table(Table::new(env_rows).width(5000, WidthType::Pct));

    // ---- Summary table ----
    doc = doc.add_paragraph(heading("Summary", 28));
    let mut rows = vec![TableRow::new(vec![
        head_cell("#"),
        head_cell("Step"),
        head_cell("Status"),
        head_cell("Evidence"),
    ])];
    for s in &r.steps {
        let n = s.images.len();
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
            cell(&format!("{n} image{}", if n == 1 { "" } else { "s" })),
        ]));
    }
    doc = doc.add_table(Table::new(rows).width(5000, WidthType::Pct));

    // ---- Steps ----
    for s in &r.steps {
        doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)));
        doc = doc.add_paragraph(
            Paragraph::new()
                .keep_next(true)
                .add_run(Run::new().add_text(format!("Step {} · ", s.number)).bold().size(28))
                .add_run(
                    Run::new()
                        .add_text(s.status.as_str())
                        .bold()
                        .size(28)
                        .color(status_color(s.status)),
                ),
        );
        if s.added {
            doc = doc.add_paragraph(text("Added during the run (not in the test case file)."));
        }
        doc = doc
            .add_paragraph(label_value("Action", &s.text))
            .add_paragraph(label_value("Expected", &s.expected))
            .add_paragraph(label_value("Actual", &s.actual));
        for note in &s.review_notes {
            doc = doc.add_paragraph(text(note));
        }
        if let Some(td) = &s.test_data {
            doc = doc.add_paragraph(label_value("Test data", td));
        }
        if !s.step_data.is_empty() {
            doc = doc.add_paragraph(heading("Step data", 22));
            for (k, v) in &s.step_data {
                doc = doc.add_paragraph(label_value(k, v));
            }
        }
        if !s.attempts.is_empty() {
            doc = doc.add_paragraph(heading("Attempts", 22));
            for a in &s.attempts {
                doc = doc.add_paragraph(text(&format!(
                    "Attempt {} · {} · {} · {} – {}",
                    a.number,
                    a.status.as_str(),
                    a.detail,
                    a.started,
                    a.finished
                )));
            }
        }
        for img in &s.images {
            let Some(rd) = images.get(&img.evidence_id) else {
                doc = doc.add_paragraph(text(&format!("{} · image file missing: {}", img.caption, img.file)));
                continue;
            };
            let w_px = u64::from(rd.width.max(1));
            let h_px = u64::from(rd.height.max(1));
            let mut w = MAX_W_EMU;
            let mut h = MAX_W_EMU * h_px / w_px;
            if h > MAX_H_EMU {
                w = w * MAX_H_EMU / h;
                h = MAX_H_EMU;
            }
            let pic = Pic::new_with_dimensions(rd.png.clone(), rd.width, rd.height).size(
                u32::try_from(w).unwrap_or(u32::MAX),
                u32::try_from(h).unwrap_or(u32::MAX),
            );
            doc = doc
                .add_paragraph(Paragraph::new().keep_next(true).add_run(Run::new().add_image(pic)))
                .add_paragraph(Paragraph::new().add_run(Run::new().add_text(&img.caption).size(18)));
        }
        if s.images.is_empty() {
            doc = doc.add_paragraph(text("No images for this step."));
        }
    }

    // ---- Audit ----
    doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)));
    doc = doc.add_paragraph(heading("Checksums", 28)).add_paragraph(text(
        "SHA-256 of each original image, taken at capture. The originals are in the images folder.",
    ));
    for s in &r.steps {
        for img in &s.images {
            doc = doc.add_paragraph(text(&format!("{} · {} · {}", img.caption, img.file, img.sha256)));
        }
    }
    if !r.removed_images.is_empty() {
        doc = doc.add_paragraph(heading("Images removed after capture", 22));
        for img in &r.removed_images {
            doc = doc.add_paragraph(text(&format!("{} · {}", img.file, img.sha256)));
        }
    }

    let mut out = Cursor::new(Vec::new());
    doc.build()
        .pack(&mut out)
        .map_err(|e| ExportError::Docx(e.to_string()))?;
    Ok(out.into_inner())
}
