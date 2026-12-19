//! `--selftest`: prints the pre-check, then runs a whole synthetic run in a
//! temp folder with the fake capturer and the real export, checks every
//! output file and hash, and prints a JSON summary. No window is opened.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use testmate_core::manifest::{Manifest, MANIFEST_FILE};
use testmate_core::model::BlockedCategory;
use testmate_core::run::ResultInput;
use testmate_core::StepStatus;

use crate::capture::FakeCapturer;
use crate::clock::SystemClock;
use crate::session::{Engine, EnvView, ExportResult, ExportView, StartRequest};
use crate::storage::sha256_file;

/// The bundled sample case (PRD Test case input formats).
pub(crate) const SAMPLE_CSV: &str = include_str!("../../../samples/TC-014.csv");
/// The bundled plain-text sample.
pub(crate) const SAMPLE_TXT: &str = include_str!("../../../samples/TC-014.txt");

/// One verified fact.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

/// What a check of an export folder found.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Verified {
    pub docx_bytes: u64,
    pub docx_images: usize,
    pub pdf_bytes: u64,
    pub pdf_pages: usize,
    /// The case title was found by text extraction (fonts embedded as Identity-H may not extract).
    pub pdf_text_has_title: bool,
    pub manifest_files: usize,
    pub images: usize,
    /// PDF/A-2b preflight information findings (never a failure).
    pub pdfa_notes: Vec<String>,
}

/// Text of `word/document.xml` and the number of images in `word/media/`.
pub(crate) fn read_docx(path: &Path) -> Result<(String, usize), String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{}: {e}", path.display()))?;
    let media = z
        .file_names()
        .filter_map(Result::ok)
        .filter(|n| n.starts_with("word/media/") && !n.ends_with('/'))
        .count();
    let mut xml = String::new();
    z.by_name("word/document.xml")
        .map_err(|e| format!("document.xml: {e}"))?
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    Ok((xml, media))
}

/// Number of images listed as removed in a manifest.
fn removed_count(path: &Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(v["removed"].as_array().map_or(0, Vec::len))
}

/// Page count and text of a PDF.
pub(crate) fn read_pdf(path: &Path) -> Result<(usize, String, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("the PDF does not start with %PDF-".into());
    }
    // lopdf (printpdf's own PDF layer) reads the pages without decoding the
    // images, so the app links no JPEG decoder for this check.
    let doc = lopdf::Document::load_mem(&bytes).map_err(|e| format!("the PDF could not be read: {e}"))?;
    let pages = doc.get_pages();
    let text = pages
        .values()
        .map(|&page| page_text(&doc, page))
        .collect::<Result<Vec<_>, _>>()?
        .join("\n");
    Ok((pages.len(), text, bytes))
}

/// The text shown on one page: the trimmed text of each BT..ET block, the
/// blocks joined by spaces (as printpdf's `extract_text` gives it). Codes go through each font's ToUnicode CMap (printpdf writes one
/// for every font); Type0 fonts use two-byte codes, others one.
fn page_text(doc: &lopdf::Document, page: lopdf::ObjectId) -> Result<String, String> {
    use lopdf::Object;
    let e2s = |e: lopdf::Error| format!("the PDF text could not be read: {e}");
    let mut fonts = std::collections::BTreeMap::new();
    for (name, font) in doc.get_page_fonts(page).map_err(e2s)? {
        let two_byte = font
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Type0");
        let cmap = font
            .get_deref(b"ToUnicode", doc)
            .and_then(Object::as_stream)
            .ok()
            .and_then(|s| s.decompressed_content().or_else(|_| s.get_plain_content()).ok())
            .and_then(|raw| printpdf::cmap::ToUnicodeCMap::parse(&String::from_utf8_lossy(&raw)).ok());
        fonts.insert(name, (two_byte, cmap));
    }
    let content = lopdf::content::Content::decode(&doc.get_page_content(page)).map_err(e2s)?;
    let mut font = None;
    let mut items = Vec::new();
    let mut item = String::new();
    for op in &content.operations {
        let strings: Vec<&[u8]> = match op.operator.as_str() {
            "BT" => {
                item.clear();
                continue;
            }
            "ET" => {
                if !item.is_empty() {
                    items.push(item.trim().to_string());
                    item.clear();
                }
                continue;
            }
            "Tf" => {
                font = op
                    .operands
                    .first()
                    .and_then(|o| o.as_name().ok())
                    .and_then(|n| fonts.get(n));
                continue;
            }
            "Tj" | "'" => op.operands.iter().filter_map(|o| o.as_str().ok()).collect(),
            "\"" => op.operands.get(2).and_then(|o| o.as_str().ok()).into_iter().collect(),
            "TJ" => op
                .operands
                .first()
                .and_then(|o| o.as_array().ok())
                .map(|a| a.iter().filter_map(|o| o.as_str().ok()).collect())
                .unwrap_or_default(),
            _ => continue,
        };
        let Some((two_byte, cmap)) = font else { continue };
        for raw in strings {
            let codes: Vec<u32> = if *two_byte {
                raw.chunks(2)
                    .map(|c| c.iter().fold(0, |acc, &b| (acc << 8) | u32::from(b)))
                    .collect()
            } else {
                raw.iter().map(|&b| u32::from(b)).collect()
            };
            for code in codes {
                match cmap.as_ref().and_then(|m| m.lookup_string(code)) {
                    Some(t) => item.push_str(&t),
                    None if !*two_byte => item.push(char::from(code as u8)),
                    None => item.push('\u{fffd}'),
                }
            }
        }
    }
    Ok(items.join(" "))
}

/// Check an export: both reports exist and hold the title, step texts and
/// result; every image is in the DOCX; the manifest hash of every file matches.
pub(crate) fn verify_export(v: &ExportView, title: &str, step_texts: &[String]) -> Result<Verified, String> {
    let folder = PathBuf::from(&v.folder);
    let (xml, media) = read_docx(&folder.join(&v.docx))?;
    for needle in std::iter::once(title).chain(step_texts.iter().map(String::as_str)) {
        let escaped = needle.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        if !xml.contains(&escaped) {
            return Err(format!("the Word report does not contain {needle:?}"));
        }
    }
    if !xml.contains(&v.overall.to_uppercase()) {
        return Err(format!(
            "the Word report does not show the overall result {}",
            v.overall
        ));
    }
    let images = v.run.steps.iter().map(|s| s.images.len()).sum::<usize>();
    if media != images {
        return Err(format!("the Word report has {media} images, expected {images}"));
    }
    let (pages, text, pdf) = read_pdf(&folder.join(&v.pdf))?;
    if pages < 1 + v.run.steps.len() {
        return Err(format!(
            "the PDF has {pages} pages; expected at least a cover and one per step"
        ));
    }
    let mtext = std::fs::read_to_string(folder.join(MANIFEST_FILE)).map_err(|e| e.to_string())?;
    let m: Manifest = serde_json::from_str(&mtext).map_err(|e| e.to_string())?;
    if m.run_id != v.run.run_id || m.report_version != v.version {
        return Err("the manifest names another run or version".into());
    }
    for must in [&v.docx, &v.pdf, &"session.jsonl".to_string()] {
        if !m.files.contains_key(must.as_str()) {
            return Err(format!("the manifest does not list {must}"));
        }
    }
    for (rel, entry) in &m.files {
        let (sha, bytes) = sha256_file(&folder.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        if sha != entry.sha256 || bytes != entry.bytes {
            return Err(format!("the manifest hash of {rel} does not match the file"));
        }
    }
    // K1: the PDF is PDF/A-2b by printpdf's preflight. Errors and warnings
    // fail; information (such as `check-limit-reached` on a report with
    // many large images) is kept for the output.
    let pre = crate::export::pdf::pdfa_check(&pdf);
    if !pre.failures.is_empty() {
        return Err(format!("PDF/A-2b preflight: {}", pre.failures.join("; ")));
    }
    // K3: Verify run finds every file unchanged.
    let checked = crate::commands::verify::check(&folder, &mut |_, _| {}).map_err(e2s)?;
    if checked.report.exit_code != 0 {
        return Err(format!("Verify run after export: {}", checked.report.summary));
    }
    let image_files = m.files.keys().filter(|k| k.starts_with("images/")).count();
    Ok(Verified {
        docx_bytes: std::fs::metadata(folder.join(&v.docx)).map(|m| m.len()).unwrap_or(0),
        docx_images: media,
        pdf_bytes: pdf.len() as u64,
        pdf_pages: pages,
        pdf_text_has_title: text.contains(title),
        pdfa_notes: pre.notes,
        manifest_files: m.files.len(),
        images: image_files,
    })
}

/// Export like the Done screen: an E3 trash prompt is answered "trash".
fn export_now(eng: &mut Engine, confirm_not_run: bool) -> Result<ExportView, String> {
    let v = done(eng.export(confirm_not_run).map_err(e2s)?)?;
    match (&v.trash_prompt, v.export_id) {
        (Some(_), Some(id)) => done(eng.export_trash_answer(&id.to_string(), "trash").map_err(e2s)?),
        _ => Ok(v),
    }
}

/// The selftest's "Trash": plain removal inside its temp folder.
fn remove_path(p: &Path) -> Result<(), String> {
    if p.is_dir() {
        std::fs::remove_dir_all(p).map_err(e2s)
    } else {
        std::fs::remove_file(p).map_err(e2s)
    }
}

fn done(r: ExportResult) -> Result<ExportView, String> {
    match r {
        ExportResult::Done(v) => Ok(*v),
        ExportResult::NeedsConfirm { needs_confirm } => Err(format!(
            "export asked to confirm {} Not run steps",
            needs_confirm.not_run
        )),
    }
}

fn e2s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Result of the synthetic run.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Synthetic {
    pub checks: Vec<Check>,
    pub overall: String,
    pub folder: String,
    pub files: Vec<String>,
    pub first: Verified,
    pub reexport: Verified,
    pub captures: u32,
}

/// The scripted run: TC-014 from the bundled sample, every status, a retry,
/// Stop/Finish, export, re-export (`_v2`), retest and a quick run.
pub(crate) fn synthetic(base: &Path) -> Result<Synthetic, String> {
    let mut checks = Vec::new();
    let mut ok = |name: &str, detail: String| {
        checks.push(Check {
            name: name.into(),
            ok: true,
            detail,
        })
    };
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let mut eng = Engine::new(
        base.join("runs"),
        base.join("results"),
        Box::new(SystemClock::new()),
        "selftest".into(),
    )
    .with_trasher(remove_path);

    let imp = eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).map_err(e2s)?;
    if imp.cases.len() != 1 || imp.cases[0].steps != 5 || !imp.bad_rows.is_empty() {
        return Err(format!("the sample imported as {imp:?}"));
    }
    ok("import", "TC-014.csv: 1 case, 5 steps, 0 bad rows".into());

    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            tester: "Selftest".into(),
            env: EnvView {
                base_url: "https://demo-store.example".into(),
                build: "1.0.0".into(),
                browser: "Chrome".into(),
                test_account: String::new(),
                ..Default::default()
            },
            ..Default::default()
        })
        .map_err(e2s)?;
    let ids: Vec<String> = v.steps.iter().map(|s| s.id.clone()).collect();
    let mut step_texts: Vec<String> = v.steps.iter().map(|s| s.text.clone()).collect();
    let pass = ResultInput::default;

    eng.capture(&mut cap).map_err(e2s)?;
    // Like the UI: Pass and Skip move on with run_go; Fail and Blocked stay.
    eng.set_status(&ids[0], StepStatus::Pass, pass()).map_err(e2s)?;
    eng.navigate(1).map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    let refused = eng.set_status(&ids[1], StepStatus::Fail, pass());
    if refused.is_ok() {
        return Err("Fail without an actual result was accepted".into());
    }
    eng.set_status(
        &ids[1],
        StepStatus::Fail,
        ResultInput {
            actual: Some("Cart count stays 0".into()),
            ..Default::default()
        },
    )
    .map_err(e2s)?;
    eng.retry_step().map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    eng.set_status(&ids[1], StepStatus::Pass, pass()).map_err(e2s)?;
    eng.navigate(2).map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    eng.set_status(
        &ids[2],
        StepStatus::Blocked,
        ResultInput {
            actual: Some("Checkout returns 503".into()),
            blocked_category: Some(BlockedCategory::EnvironmentDown),
            ..Default::default()
        },
    )
    .map_err(e2s)?;
    eng.navigate(3).map_err(e2s)?;
    eng.set_status(
        &ids[3],
        StepStatus::Skipped,
        ResultInput {
            reason: Some("Address service not in this build".into()),
            ..Default::default()
        },
    )
    .map_err(e2s)?;
    eng.navigate(4).map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    eng.set_status(&ids[4], StepStatus::Pass, pass()).map_err(e2s)?;
    let fin = eng.finish().map_err(e2s)?;
    let per_step: Vec<usize> = fin.steps.iter().map(|s| s.images.len()).collect();
    if per_step != [1, 2, 1, 0, 1] {
        return Err(format!("images landed on the wrong steps: {per_step:?}"));
    }
    if !fin.finished || fin.overall != "blocked" {
        return Err(format!("after Finish: state {} overall {}", fin.state, fin.overall));
    }
    ok(
        "run",
        "5 steps: Pass, Fail→retry→Pass, Blocked, Skipped, Pass; 5 captures; overall Blocked".into(),
    );

    let first = export_now(&mut eng, false)?;
    let title = "Place an order as a guest";
    let v1 = verify_export(&first, title, &step_texts)?;
    ok(
        "export",
        format!(
            "{} + {} ({} pages), {} images, manifest of {} files verified{}",
            first.docx,
            first.pdf,
            v1.pdf_pages,
            v1.images,
            v1.manifest_files,
            if v1.pdfa_notes.is_empty() {
                String::new()
            } else {
                format!("; PDF/A notes: {}", v1.pdfa_notes.join("; "))
            }
        ),
    );

    // Review after export: remove an image, rename step 2, correct step 4
    // Skipped → Pass; then re-export: _v2 next to v1, same stem.
    let removed = first.run.steps[0].images[0].evidence_id.to_string();
    eng.remove_image(&removed).map_err(e2s)?;
    let renamed = "Add the item to the cart (renamed in review)";
    eng.edit_step(&ids[1], renamed).map_err(e2s)?;
    step_texts[1] = renamed.to_string();
    let edited = eng
        .correct_status(
            &ids[3],
            StepStatus::Pass,
            ResultInput::default(),
            Some("Checked again".into()),
        )
        .map_err(e2s)?;
    let st = &edited.steps[3];
    if !edited.changed_since_export
        || edited.exported_version != Some(1)
        || !st.edited_in_review
        || st.attempts != 1
        || !edited.steps[1].name_edited
    {
        return Err("review edit: flags not set".into());
    }
    let change_line = format!("Changed in review: Skipped → Pass, {} (was: ", st.changes[0].at);
    ok(
        "reviewEdit",
        format!("step 2 renamed; step 4 {}; attempts unchanged", change_line),
    );
    // E3: v1 still shows the removed image, so the export offers it for the Trash.
    let asked = done(eng.export(false).map_err(e2s)?)?;
    let prompt = asked.trash_prompt.clone().ok_or("no trash prompt for v1")?;
    let id = asked.export_id.ok_or("no export id")?.to_string();
    let second = done(eng.export_trash_answer(&id, "trash").map_err(e2s)?)?;
    let gone_original = !std::fs::read_dir(Path::new(&second.folder).join("images"))
        .map_err(e2s)?
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains(&first.run.steps[0].id));
    if prompt.count != 2 || Path::new(&first.folder).join(&first.docx).exists() || !gone_original {
        return Err(format!(
            "E3: prompt for {} reports; v1 still there or the removed original left in the folder",
            prompt.count
        ));
    }
    ok(
        "removedGone",
        "removed image's original left the export folder; v1 reports moved to the Trash; Verify exit 0".into(),
    );
    let (xml, _) = read_docx(&Path::new(&second.folder).join(&second.docx))?;
    for needle in ["Name edited in review (was: ", change_line.as_str()] {
        if !xml.contains(needle) {
            return Err(format!("v2 DOCX lacks {needle:?}"));
        }
    }
    if second.run.changed_since_export {
        return Err("still marked changed after export".into());
    }
    let v2 = verify_export(&second, title, &step_texts)?;
    if second.version != 2 || !second.docx.ends_with("_v2.docx") || second.folder != first.folder {
        return Err(format!("re-export wrote {} in {}", second.docx, second.folder));
    }
    ok("reexport", format!("{} written in the same folder", second.docx));

    // Continue testing from Review: reopen, add a step, capture, finish, export v3.
    let re = eng.reopen().map_err(e2s)?;
    let new_step = re.steps.len() - 1;
    if re.state != "active" || re.cursor != new_step || !re.steps[new_step].text.is_empty() {
        return Err(format!(
            "reopen: state {} cursor {} of {}",
            re.state,
            re.cursor,
            re.steps.len()
        ));
    }
    let sid = re.steps[new_step].id.clone();
    // U3-1: typed Fail text is kept as a draft (draft_save) and survives a
    // crash: the engine is dropped without close(), then a new one reopens.
    eng.save_draft(&sid, StepStatus::Fail, "Email never arrives", None)
        .map_err(e2s)?;
    drop(eng);
    eng = Engine::new(
        base.join("runs"),
        base.join("results"),
        Box::new(SystemClock::new()),
        "selftest".into(),
    )
    .with_trasher(remove_path);
    let back = eng.open(&re.run_id.to_string()).map_err(e2s)?;
    let draft = back.steps[new_step].draft.as_ref().map(|d| (d.status, d.text.as_str()));
    if draft != Some(("fail", "Email never arrives")) || back.steps[new_step].status != "notRun" {
        return Err(format!("draft after restart: {draft:?}"));
    }
    ok(
        "draft",
        "draft_save text back after the engine was dropped without closing; status unchanged".into(),
    );
    eng.edit_step(&sid, "Check the order email").map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    eng.set_status(&sid, StepStatus::Pass, pass()).map_err(e2s)?;
    let fin2 = eng.finish().map_err(e2s)?;
    if !fin2.finished || fin2.reopened_at.len() != 1 || fin2.steps[new_step].images.len() != 1 {
        return Err("reopened run did not finish with the new capture".into());
    }
    let third = export_now(&mut eng, false)?;
    let (xml3, media3) = read_docx(&Path::new(&third.folder).join(&third.docx))?;
    let reopen_line = format!("Run reopened at {}.", fin2.reopened_at[0]);
    if third.version != 3 || !xml3.contains(&reopen_line) || !xml3.contains("Check the order email") {
        return Err(format!("v3 DOCX lacks {reopen_line:?} or the new step"));
    }
    ok(
        "reopen",
        format!(
            "{reopen_line} New step 6 captured and passed; {} written with {media3} images",
            third.docx
        ),
    );

    let removed_v3 = removed_count(&Path::new(&third.folder).join("manifest.json"))?;
    // Delete step 6 in Review (F2): it leaves the report, its image is listed as removed.
    let del = eng.delete_step(&sid).map_err(e2s)?;
    if del.steps.len() != new_step || !del.changed_since_export {
        return Err("delete step: the step is still there".into());
    }
    let fourth = export_now(&mut eng, false)?;
    let (xml4, _) = read_docx(&Path::new(&fourth.folder).join(&fourth.docx))?;
    if fourth.version != 4
        || !(xml4.contains("Check the order email&quot; (") || xml4.contains("Check the order email\" ("))
        || !xml4.contains(") deleted at")
    {
        return Err("v4 DOCX lacks the deleted-step line".into());
    }
    // The manifest is rewritten per export; v3's removed list was read before.
    let removed_now = removed_count(&Path::new(&fourth.folder).join("manifest.json"))?;
    if removed_now != removed_v3 + 1 {
        return Err(format!(
            "v4 manifest lists {removed_now} removed images, expected {}",
            removed_v3 + 1
        ));
    }
    ok("deleteStep", format!("step 6 deleted; {} written", fourth.docx));

    let retest = eng.retest(Some("selftest-build-2".into())).map_err(e2s)?;
    if retest.retest_of != Some(first.run.run_id)
        || retest.steps.iter().any(|s| s.status != "notRun")
        || retest.env.build != "selftest-build-2"
    {
        return Err("the retest run is not linked or not reset".into());
    }
    ok(
        "retest",
        format!("new run {} linked to {}", retest.run_id, first.run.run_id),
    );

    let q = eng
        .start(StartRequest {
            tester: "Selftest".into(),
            ..Default::default()
        })
        .map_err(e2s)?;
    if q.can_finish || eng.finish().is_ok() {
        return Err("a quick run with no capture could be finished".into());
    }
    let c = eng.capture(&mut cap).map_err(e2s)?;
    if c.fig != "1.1" || !c.run.can_finish {
        return Err(format!("quick run capture gave Fig {}", c.fig));
    }
    // G4: an empty placeholder step is dropped at Finish.
    eng.add_step_after("", None).map_err(e2s)?;
    let qf = eng.finish().map_err(e2s)?;
    if qf.steps.len() != 1 || qf.notice.as_deref() != Some("Removed 1 empty step. Restore it under Removed below.") {
        return Err(format!(
            "quick finish kept {} steps, notice {:?}",
            qf.steps.len(),
            qf.notice
        ));
    }
    let qv = export_now(&mut eng, true)?;
    verify_export(&qv, &q.title, &[])?;
    // G5: "Quick run · <title>" in the report; the stem has a slug and one date.
    let (qxml, _) = read_docx(&Path::new(&qv.folder).join(&qv.docx))?;
    if !qxml.contains(&format!("Quick run · {}", q.title)) {
        return Err("quick report title is not \"Quick run · …\"".into());
    }
    // `QUICK_quick-run_<Result>_<date>_<time>.docx`: the date appears once.
    let date = qv.docx.rsplit('_').nth(1).unwrap_or_default();
    if !qv.docx.starts_with("QUICK_quick-run_") || date.len() != 10 || qv.docx.matches(date).count() != 1 {
        return Err(format!(
            "quick file name {} repeats the date or lacks the slug",
            qv.docx
        ));
    }
    ok(
        "quickRun",
        format!("{} exported with 1 image as {}; 1 empty step removed", q.title, qv.docx),
    );

    let files = crate::export::manifest::list_files(Path::new(&second.folder)).map_err(e2s)?;
    Ok(Synthetic {
        checks,
        overall: first.overall.to_string(),
        folder: second.folder,
        files,
        first: v1,
        reexport: v2,
        captures: cap.count(),
    })
}

/// The full `--selftest`: pre-check rows (when an app handle is given),
/// then the synthetic run in a fresh temp folder. Returns the JSON summary
/// and whether everything passed.
/// `host_exe`: the executable to start as the native-messaging host (the
/// app itself in `--selftest`); `None` relays in-process.
pub(crate) fn run(precheck: Option<serde_json::Value>, host_exe: Option<PathBuf>) -> (serde_json::Value, bool) {
    let started = std::time::Instant::now();
    let base = std::env::temp_dir().join(format!("testmate-selftest-{}", uuid::Uuid::new_v4().simple()));
    let result = std::fs::create_dir_all(&base)
        .map_err(|e| e.to_string())
        .and_then(|()| synthetic(&base));
    // The real host path: this executable, started as Chrome would start it.
    let api = api_evidence(&base.join("api"), host_exe.as_deref());
    let jira = jira_offline(&base.join("jira"));
    let ok = result.is_ok() && api.is_ok() && jira.is_ok();
    let summary = serde_json::json!({
        "selftest": if ok { "passed" } else { "failed" },
        "app": format!("Testmate QA Evidence {}", env!("CARGO_PKG_VERSION")),
        "capturer": "fake (generated PNG); real screen capture is not exercised",
        "precheck": precheck,
        "synthetic": match &result {
            Ok(s) => serde_json::to_value(s).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }),
        },
        "apiEvidence": match &api {
            Ok(a) => serde_json::to_value(a).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }),
        },
        "jiraOffline": match &jira {
            Ok(c) => serde_json::to_value(c).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }),
        },
        "tempFolder": base.display().to_string(),
        "elapsedMs": started.elapsed().as_millis() as u64,
    });
    // TESTMATE_SELFTEST_KEEP=1 keeps the files of a passing run for inspection.
    if ok && std::env::var_os("TESTMATE_SELFTEST_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&base);
    }
    (summary, ok)
}

// ------------------------------------------------ Jira, offline (spec J)

/// Spec J without a network or the real keychain: the token store, config
/// level rules, the upload comment, and a report version with an image left
/// out (placeholder and `excludedFromUpload`).
pub(crate) fn jira_offline(base: &Path) -> Result<Vec<Check>, String> {
    use crate::jira::token::{account, MemoryStore, TokenStore};
    let mut checks = Vec::new();
    let mut ok = |name: &str, detail: String| {
        checks.push(Check {
            name: name.into(),
            ok: true,
            detail,
        })
    };
    let store = MemoryStore::default();
    let acct = account("https://acme.atlassian.net", "qa@example.com");
    store.set(&acct, "selftest-token").map_err(e2s)?;
    if store.get(&acct).map_err(e2s)?.as_deref() != Some("selftest-token") {
        return Err("the token store did not keep the token".into());
    }
    ok("tokenStore", "in-memory store keyed by site and email".into());

    std::fs::create_dir_all(base).map_err(e2s)?;
    let proj = base.join("testmate.yml");
    std::fs::write(
        &proj,
        "stamp: true\nuseJira: true\njiraSite: https://evil.example.com\n",
    )
    .map_err(e2s)?;
    let level = crate::config::read_level(crate::config::Level::Project, &proj).ok_or("project file not read")?;
    let merged = crate::config::merge(&crate::settings::Settings::default(), &[&level]);
    if !merged.settings.stamp || merged.settings.use_jira || !merged.settings.jira_site.is_empty() {
        return Err("a project file set Jira keys".into());
    }
    ok(
        "configLevels",
        "project file: stamp applied; useJira and jiraSite ignored".into(),
    );

    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let mut eng = Engine::new(
        base.join("runs"),
        base.join("results"),
        Box::new(clock),
        "selftest".into(),
    );
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).map_err(e2s)?;
    eng.start(StartRequest {
        case_id: Some("TC-014".into()),
        tester: "Selftest".into(),
        ..Default::default()
    })
    .map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    let second = eng.capture(&mut cap).map_err(e2s)?.evidence_id;
    eng.stop(None).map_err(e2s)?;
    eng.export(true).map_err(e2s)?;
    let opts = crate::session::ExportOptions {
        images: [second].into(),
        ..Default::default()
    };
    let v = match eng.export_with(true, &opts).map_err(e2s)? {
        ExportResult::Done(v) => *v,
        ExportResult::NeedsConfirm { .. } => return Err("export asked to confirm".into()),
    };
    let folder = PathBuf::from(&v.folder);
    let (text, _) = read_docx(&folder.join(&v.docx))?;
    if !text.contains(testmate_core::report::WITHHELD) {
        return Err("the Word report has no \"Removed before upload\" placeholder".into());
    }
    let m: Manifest = serde_json::from_slice(&std::fs::read(folder.join(MANIFEST_FILE)).map_err(e2s)?).map_err(e2s)?;
    let excluded = m.files.values().filter(|f| f.excluded_from_upload).count();
    if excluded != 1 {
        return Err(format!("{excluded} files marked excludedFromUpload, expected 1"));
    }
    ok(
        "leaveOut",
        format!("report v{} with a placeholder; 1 file excludedFromUpload", v.version),
    );

    let run = eng.load_run(&v.run.run_id.to_string()).map_err(e2s)?;
    let body = testmate_core::jira::comment_body(&testmate_core::jira::CommentInput {
        run_id: run.header.id,
        version: run.report_version,
        ..Default::default()
    });
    let text = testmate_core::jira::adf_text(&body["body"]);
    if !testmate_core::jira::has_marker(&text, &testmate_core::jira::marker(run.header.id, run.report_version)) {
        return Err("the comment has no run marker".into());
    }
    ok("comment", "ADF body with testmate-run marker".into());
    Ok(checks)
}

// ------------------------------------------------ API evidence (spec I5)

/// Result of the API evidence check.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiCheck {
    /// `process` (the app started as the browser would) or `inProcess`.
    pub host: String,
    pub calls: usize,
    pub rejected_forged: bool,
    pub files: Vec<String>,
    pub report_has_table: bool,
}

async fn next_envelope<R: tokio::io::AsyncRead + Unpin>(
    from_host: &mut R,
) -> Result<testmate_nm_host::Envelope, String> {
    let f = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        testmate_nm_host::read_frame(from_host),
    )
    .await
    .map_err(|_| "no answer from the host within 5 s".to_string())?
    .map_err(e2s)?
    .ok_or("the host closed the connection")?;
    serde_json::from_slice(&f).map_err(e2s)
}

/// The browser side: send `hello`, take the secret from `welcome`, check
/// `runStarted`, then stream signed status, calls and console like the
/// extension does, plus one forged message that must be dropped.
async fn act_as_extension<W, R>(to_host: &mut W, from_host: &mut R) -> Result<(), String>
where
    W: tokio::io::AsyncWrite + Unpin,
    R: tokio::io::AsyncRead + Unpin,
{
    use testmate_nm_host::{now_ms, write_frame, Envelope, Signer, EXTENSION_ID};
    let hello = serde_json::json!({ "protocol": 1, "extensionId": EXTENSION_ID, "extensionVersion": "0.1.0",
                                    "browser": "Chrome", "userAgent": "selftest" });
    write_frame(
        to_host,
        &Envelope::unsigned("hello", 1, now_ms(), hello.to_string()).to_bytes(),
    )
    .await
    .map_err(e2s)?;
    let welcome = next_envelope(from_host).await?;
    if welcome.kind != "welcome" {
        return Err(format!("expected welcome, got {} ({})", welcome.kind, welcome.payload));
    }
    let w: serde_json::Value = serde_json::from_str(&welcome.payload).map_err(e2s)?;
    let secret = testmate_nm_host::decode_secret(w["secret"].as_str().unwrap_or_default()).ok_or("bad secret")?;
    let started = next_envelope(from_host).await?;
    if started.kind != "runStarted" || !started.verify(&secret) {
        return Err(format!("expected a signed runStarted, got {}", started.kind));
    }
    let run_id = serde_json::from_str::<serde_json::Value>(&started.payload).map_err(e2s)?["runId"].clone();
    let mut s = Signer::new(secret, 1);
    let now = now_ms();
    let status = serde_json::json!({ "state": "recording", "runId": run_id, "reason": "attached", "since": now,
        "tabs": [{ "id": 7, "title": "Demo store", "url": "https://demo-store.example/checkout" }], "calls": 2, "console": 1 });
    let calls = serde_json::json!({ "runId": run_id, "calls": [
        { "id": "7//1", "tabId": 7, "resourceType": "Fetch", "method": "GET", "url": "https://demo-store.example/api/ok",
          "status": 200, "statusText": "OK", "error": null, "fromCache": false, "startedAt": now - 900, "durationMs": 40,
          "redirects": [], "request": { "headers": {}, "body": null, "bodyTruncated": false },
          "response": { "headers": {}, "mimeType": "application/json", "body": "{\"ok\":true}", "bodyEncoding": "text",
                        "bodySize": 11, "bodyTruncated": false }, "_masked": [] },
        { "id": "7//2", "tabId": 7, "resourceType": "Fetch", "method": "POST", "url": "https://demo-store.example/api/fail",
          "status": 500, "statusText": "Internal Server Error", "error": null, "fromCache": false, "startedAt": now - 500,
          "durationMs": 182, "redirects": [],
          "request": { "headers": { "Authorization": "•••" }, "body": "{\"card\":\"•••\"}", "bodyTruncated": false },
          "response": { "headers": {}, "mimeType": "application/json", "body": "{\"error\":\"declined\"}",
                        "bodyEncoding": "text", "bodySize": 20, "bodyTruncated": false },
          "_masked": ["request.headers:Authorization", "request.body:$.card"] } ] });
    let console = serde_json::json!({ "runId": run_id, "entries": [
        { "tabId": 7, "level": "error", "source": "console", "text": "checkout failed: 500", "textTruncated": false,
          "url": "https://demo-store.example/app.js", "line": 41, "at": now - 400, "_masked": [] } ] });
    for (kind, body) in [("status", status), ("calls", calls), ("console", console)] {
        write_frame(to_host, &s.sign(kind, body.to_string(), now_ms()).to_bytes())
            .await
            .map_err(e2s)?;
    }
    let mut forged = s.sign("calls", "{\"runId\":\"x\",\"calls\":[]}".into(), now_ms());
    forged.payload.push(' ');
    write_frame(to_host, &forged.to_bytes()).await.map_err(e2s)?;
    Ok(())
}

/// Spec I5: signed messages through the host (the real executable when
/// `exe` is given) into the app's buffer, then attach to a step and export.
pub(crate) fn api_evidence(base: &Path, exe: Option<&Path>) -> Result<ApiCheck, String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(e2s)?;
    rt.block_on(api_evidence_async(base, exe))
}

async fn api_evidence_async(base: &Path, exe: Option<&Path>) -> Result<ApiCheck, String> {
    use std::sync::Arc;
    let clock = SystemClock::new();
    let mut cap = FakeCapturer::new(&clock);
    let mut eng = Engine::new(
        base.join("runs"),
        base.join("results"),
        Box::new(SystemClock::new()),
        "selftest".into(),
    );
    eng.import_bytes("TC-014.csv", SAMPLE_CSV.as_bytes()).map_err(e2s)?;
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-014".into()),
            tester: "Selftest".into(),
            ..Default::default()
        })
        .map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    let hub = Arc::new(crate::nm::Hub::new()?);
    hub.sync_run(eng.recording_run());
    // Unix socket paths are limited to about 104 bytes, and the macOS temp
    // folder is long, so the socket folder is a short one under /tmp.
    let nm_dir = if cfg!(unix) && exe.is_some() {
        PathBuf::from("/tmp").join(format!("tm-nm-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]))
    } else {
        base.join("nm")
    };
    hub.write_secret(&nm_dir).map_err(e2s)?;
    let result = api_with_host(&mut eng, &mut cap, &v, hub, &nm_dir, exe).await;
    if exe.is_some() {
        let _ = std::fs::remove_dir_all(&nm_dir);
    }
    result
}

async fn api_with_host(
    eng: &mut Engine,
    _cap: &mut FakeCapturer<'_>,
    v: &crate::session::RunView,
    hub: std::sync::Arc<crate::nm::Hub>,
    nm_dir: &Path,
    exe: Option<&Path>,
) -> Result<ApiCheck, String> {
    let nm_dir = nm_dir.to_path_buf();

    let (host, st) = match exe {
        Some(exe) => {
            let pipe = format!(r"\\.\pipe\testmate-selftest-{}", uuid::Uuid::new_v4().simple());
            let (h, dir, p) = (hub.clone(), nm_dir.clone(), pipe.clone());
            let server = tokio::spawn(async move { crate::nm::listen(h, &dir, &p).await });
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            if server.is_finished() {
                let why = server
                    .await
                    .map_err(e2s)?
                    .err()
                    .map(|e| e.to_string())
                    .unwrap_or_default();
                return Err(format!("the connection server did not start: {why}"));
            }
            let mut child = tokio::process::Command::new(exe)
                .arg(format!("chrome-extension://{}/", testmate_nm_host::EXTENSION_ID))
                .env(testmate_nm_host::DIR_ENV, &nm_dir)
                .env(testmate_nm_host::PIPE_ENV, &pipe)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .map_err(|e| format!("could not start the host: {e}"))?;
            let mut stdin = child.stdin.take().ok_or("no stdin")?;
            let mut stdout = child.stdout.take().ok_or("no stdout")?;
            let r = act_as_extension(&mut stdin, &mut stdout).await;
            wait_for_calls(&hub, 2).await;
            let snap = hub.status(&eng.style(), 0);
            drop(stdin);
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), child.wait()).await;
            server.abort();
            r?;
            ("process", snap)
        }
        None => {
            let (app_side, host_app) = tokio::io::duplex(1 << 20);
            let (ext_side, host_ext) = tokio::io::duplex(1 << 20);
            tokio::spawn(hub.clone().serve(app_side));
            let secret = testmate_nm_host::read_secret_from(&nm_dir).ok_or("secret not written")?;
            let (hr, hw) = tokio::io::split(host_ext);
            tokio::spawn(testmate_nm_host::relay(hr, hw, Ok((host_app, secret))));
            let (mut er, mut ew) = tokio::io::split(ext_side);
            act_as_extension(&mut ew, &mut er).await?;
            wait_for_calls(&hub, 2).await;
            ("inProcess", hub.status(&eng.style(), 0))
        }
    };
    let style = eng.style();
    if st.calls != 2 || st.console != 1 || !st.recording {
        return Err(format!(
            "the buffer holds {} calls, {} console entries (recording {})",
            st.calls, st.console, st.recording
        ));
    }
    let rejected_forged = hub.log_lines().iter().any(|l| l == "rejected messages: 1");
    if !rejected_forged {
        return Err(format!("the forged message was not dropped: {:?}", hub.log_lines()));
    }
    let failed = hub.calls("", &style, 0);
    if failed.first().map(|c| c.status) != Some(500) {
        return Err("the failed call is not listed first".into());
    }
    let ids: Vec<String> = failed.iter().map(|c| c.id.clone()).collect();
    let (calls, ring) = hub.take_for_attach(&ids);
    let step = v.steps[0].id.clone();
    let view = eng.attach_api(&step, &calls, Some(&ring)).map_err(e2s)?;
    if view.steps[0].api_calls.len() != 2 || view.steps[0].console_file.is_none() {
        return Err("the step does not list the attached calls and console".into());
    }
    eng.set_status(
        &step,
        StepStatus::Fail,
        ResultInput {
            actual: Some("Payment declined".into()),
            ..Default::default()
        },
    )
    .map_err(e2s)?;
    eng.stop(None).map_err(e2s)?;
    let ex = done(eng.export(true).map_err(e2s)?)?;
    let folder = PathBuf::from(&ex.folder);
    let manifest: Manifest =
        serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST_FILE)).map_err(e2s)?).map_err(e2s)?;
    let files: Vec<String> = manifest
        .files
        .keys()
        .filter(|k| k.starts_with("files/"))
        .cloned()
        .collect();
    if files.len() != 3 {
        return Err(format!(
            "expected 2 call files and 1 console file in the manifest, got {files:?}"
        ));
    }
    let fail_json = files
        .iter()
        .find(|f| f.ends_with("_api-1.json") || f.ends_with("_api-2.json"))
        .cloned()
        .unwrap_or_default();
    let text = std::fs::read_to_string(folder.join(&fail_json)).map_err(e2s)?;
    if !text.contains("•••") {
        return Err("the saved call lost its masking".into());
    }
    let (docx, _) = read_docx(&folder.join(&ex.docx))?;
    let report_has_table = docx.contains("API calls") && docx.contains("/api/fail") && docx.contains("checkout failed");
    if !report_has_table {
        return Err("the Word report has no API calls table or console excerpt".into());
    }
    Ok(ApiCheck {
        host: host.into(),
        calls: st.calls,
        rejected_forged,
        files,
        report_has_table,
    })
}

async fn wait_for_calls(hub: &crate::nm::Hub, n: usize) {
    let style = testmate_core::timefmt::TimeStyle::default();
    for _ in 0..100 {
        let st = hub.status(&style, 0);
        if st.calls >= n
            && st.console >= 1
            && st.recording
            && hub.log_lines().iter().any(|l| l == "rejected messages: 1")
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_run_passes_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let s = synthetic(dir.path()).unwrap();
        assert_eq!(s.overall, "blocked");
        assert_eq!(s.checks.len(), 11, "with removedGone (E3) and draft (U3-1)");
        assert!(s.files.iter().any(|f| f.ends_with("_v2.pdf")));
        assert!(s.files.contains(&"manifest.json".to_string()));
        assert_eq!(s.captures, 7);
        assert_eq!(s.first.docx_images, 5);
        assert_eq!(s.reexport.docx_images, 4, "the removed image is left out of v2");
    }

    #[test]
    fn api_evidence_flows_from_extension_to_report_i5() {
        let dir = tempfile::tempdir().unwrap();
        let a = api_evidence(dir.path(), None).unwrap();
        assert_eq!(a.calls, 2);
        assert!(a.rejected_forged && a.report_has_table);
        assert!(a.files.iter().any(|f| f.ends_with("_console.txt")));
    }

    #[test]
    fn run_reports_json_and_success() {
        let (json, ok) = run(None, None);
        assert!(ok, "{json}");
        assert_eq!(json["selftest"], "passed");
    }
}
