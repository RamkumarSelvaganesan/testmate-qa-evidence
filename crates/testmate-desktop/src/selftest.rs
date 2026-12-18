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
pub const SAMPLE_CSV: &str = include_str!("../../../samples/TC-014.csv");
/// The bundled plain-text sample.
pub const SAMPLE_TXT: &str = include_str!("../../../samples/TC-014.txt");

/// One verified fact.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

/// What a check of an export folder found.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verified {
    pub docx_bytes: u64,
    pub docx_images: usize,
    pub pdf_bytes: u64,
    pub pdf_pages: usize,
    /// The case title was found by text extraction (fonts embedded as Identity-H may not extract).
    pub pdf_text_has_title: bool,
    pub manifest_files: usize,
    pub images: usize,
}

/// Text of `word/document.xml` and the number of images in `word/media/`.
pub fn read_docx(path: &Path) -> Result<(String, usize), String> {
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

/// Page count and text of a PDF.
pub fn read_pdf(path: &Path) -> Result<(usize, String, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("the PDF does not start with %PDF-".into());
    }
    let doc = printpdf::PdfDocument::parse(&bytes, &Default::default(), &mut Vec::new())?;
    let text = doc
        .extract_text()
        .into_iter()
        .map(|page| page.join(" "))
        .collect::<Vec<_>>()
        .join("\n");
    Ok((doc.page_count(), text, bytes))
}

/// Check an export: both reports exist and hold the title, step texts and
/// result; every image is in the DOCX; the manifest hash of every file matches.
pub fn verify_export(v: &ExportView, title: &str, step_texts: &[String]) -> Result<Verified, String> {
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
    let image_files = m.files.keys().filter(|k| k.starts_with("images/")).count();
    Ok(Verified {
        docx_bytes: std::fs::metadata(folder.join(&v.docx)).map(|m| m.len()).unwrap_or(0),
        docx_images: media,
        pdf_bytes: pdf.len() as u64,
        pdf_pages: pages,
        pdf_text_has_title: text.contains(title),
        manifest_files: m.files.len(),
        images: image_files,
    })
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
pub struct Synthetic {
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
pub fn synthetic(base: &Path) -> Result<Synthetic, String> {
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
    );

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

    let first = done(eng.export(false).map_err(e2s)?)?;
    let title = "Place an order as a guest";
    let v1 = verify_export(&first, title, &step_texts)?;
    ok(
        "export",
        format!(
            "{} + {} ({} pages), {} images, manifest of {} files verified",
            first.docx, first.pdf, v1.pdf_pages, v1.images, v1.manifest_files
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
        .correct_status(&ids[3], StepStatus::Pass, ResultInput::default())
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
    let change_line = format!("Changed in review: Skipped → Pass, {}.", st.changes[0].at);
    ok(
        "reviewEdit",
        format!("step 2 renamed; step 4 {}; attempts unchanged", change_line),
    );
    let second = done(eng.export(false).map_err(e2s)?)?;
    let (xml, _) = read_docx(&Path::new(&second.folder).join(&second.docx))?;
    for needle in ["Name edited in review.", change_line.as_str()] {
        if !xml.contains(needle) {
            return Err(format!("v2 DOCX lacks {needle:?}"));
        }
    }
    if second.run.changed_since_export {
        return Err("still marked changed after export".into());
    }
    let v2 = verify_export(&second, title, &step_texts)?;
    if second.version != 2
        || !second.docx.ends_with("_v2.docx")
        || second.folder != first.folder
        || !Path::new(&first.folder).join(&first.docx).exists()
    {
        return Err(format!("re-export wrote {} in {}", second.docx, second.folder));
    }
    ok("reexport", format!("{} written; version 1 kept", second.docx));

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
    eng.edit_step(&sid, "Check the order email").map_err(e2s)?;
    eng.capture(&mut cap).map_err(e2s)?;
    eng.set_status(&sid, StepStatus::Pass, pass()).map_err(e2s)?;
    let fin2 = eng.finish().map_err(e2s)?;
    if !fin2.finished || fin2.reopened_at.len() != 1 || fin2.steps[new_step].images.len() != 1 {
        return Err("reopened run did not finish with the new capture".into());
    }
    let third = done(eng.export(false).map_err(e2s)?)?;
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

    let retest = eng.retest().map_err(e2s)?;
    if retest.retest_of != Some(first.run.run_id) || retest.steps.iter().any(|s| s.status != "notRun") {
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
    eng.finish().map_err(e2s)?;
    let qv = done(eng.export(true).map_err(e2s)?)?;
    verify_export(&qv, &q.title, &[])?;
    ok("quickRun", format!("{} exported with 1 image", q.title));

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
pub fn run(precheck: Option<serde_json::Value>) -> (serde_json::Value, bool) {
    let started = std::time::Instant::now();
    let base = std::env::temp_dir().join(format!("testmate-selftest-{}", uuid::Uuid::new_v4().simple()));
    let result = std::fs::create_dir_all(&base)
        .map_err(|e| e.to_string())
        .and_then(|()| synthetic(&base));
    let ok = result.is_ok();
    let summary = serde_json::json!({
        "selftest": if ok { "passed" } else { "failed" },
        "app": format!("Testmate QA Evidence {}", env!("CARGO_PKG_VERSION")),
        "capturer": "fake (generated PNG); real screen capture is not exercised",
        "precheck": precheck,
        "synthetic": match &result {
            Ok(s) => serde_json::to_value(s).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }),
        },
        "tempFolder": base.display().to_string(),
        "elapsedMs": started.elapsed().as_millis() as u64,
    });
    if ok {
        let _ = std::fs::remove_dir_all(&base);
    }
    (summary, ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_run_passes_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let s = synthetic(dir.path()).unwrap();
        assert_eq!(s.overall, "blocked");
        assert_eq!(s.checks.len(), 8);
        assert!(s.files.iter().any(|f| f.ends_with("_v2.pdf")));
        assert!(s.files.contains(&"manifest.json".to_string()));
        assert_eq!(s.captures, 7);
        assert_eq!(s.first.docx_images, 5);
        assert_eq!(s.reexport.docx_images, 4, "the removed image is left out of v2");
    }

    #[test]
    fn run_reports_json_and_success() {
        let (json, ok) = run(None);
        assert!(ok, "{json}");
        assert_eq!(json["selftest"], "passed");
    }
}
