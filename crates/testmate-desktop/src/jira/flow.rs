//! Prepare and upload a run (spec J2, J3, J-R1, J-R2), shared by the
//! commands and the background retry. No window code here, so the whole
//! flow runs in tests against the mock server.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use testmate_core::eventlog::EventKind;
use testmate_core::jira::{self as rules, CommentInput, Failure, QueueState, SizePlan};
use testmate_core::manifest::{Manifest, MANIFEST_FILE};
use testmate_core::model::{is_jira_key, EvidenceKind, StepStatus};
use testmate_core::{naming, Run};
use uuid::Uuid;

use super::client::{fetch_cloud_id, Client, Creds, JiraError};
use super::queue::{Queue, QueueItem};
use super::token::{account, TokenStore};
use super::{plan_files, push, LocalFile, Progress};
use crate::session::{overall_word, status_word, Engine, ExportOptions};
use crate::settings::{token_warning, Settings, TokenKind, TOKEN_EXPIRED};
use crate::storage::sha256_hex;

/// Jira state shared by the commands and the background retry.
pub(crate) struct JiraService {
    pub tokens: Box<dyn TokenStore>,
    queue: Mutex<Queue>,
    prepared: Mutex<HashMap<String, Prepared>>,
    pub cancel: AtomicBool,
    /// Tests only: the mock server's base URL; compiled out of release builds.
    #[cfg(any(test, debug_assertions))]
    pub test_base: Option<String>,
}

/// One privacy check the UI is showing (J-R1 item 14: `prepareId`).
#[derive(Debug, Clone)]
struct Prepared {
    run_id: String,
    files: Vec<FileRow>,
}

/// An image row of the privacy check.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageRow {
    pub evidence_id: Uuid,
    /// `2.1`
    pub fig: String,
    /// The ID to pass to `evidence_thumb`.
    pub thumb_id: Uuid,
}

/// A file row of the privacy check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileRow {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    /// `docx`, `pdf`, `zip`, `api`, `console`.
    pub kind: &'static str,
}

/// `jira_prepare` answer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrepareView {
    pub prepare_id: String,
    pub needs_export: bool,
    pub issue_key: String,
    pub images: Vec<ImageRow>,
    pub files: Vec<FileRow>,
    pub upload_limit: Option<u64>,
}

/// `jira_upload` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UploadResult {
    /// `uploaded`, `queued` or `cancelled`.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<Failure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue_url: Option<String>,
}

/// What the tester confirmed in the privacy check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Job {
    pub run_id: String,
    pub issue_key: String,
    pub files: Vec<String>,
    pub leave_out: Vec<Uuid>,
}

/// What an upload needs from the app.
pub(crate) struct Ctx<'a> {
    pub engine: &'a Mutex<Engine>,
    pub settings: Settings,
    pub svc: &'a JiraService,
    pub progress: Progress<'a>,
}

fn lock(m: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn auth(msg: impl Into<String>) -> JiraError {
    JiraError::new(Failure::Auth, msg)
}

fn not_found(msg: impl Into<String>) -> JiraError {
    JiraError::new(Failure::NotFound, msg)
}

/// Today in the computer's time zone.
pub(crate) fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

impl JiraService {
    pub(crate) fn new(tokens: Box<dyn TokenStore>, queue_path: &Path) -> Self {
        JiraService {
            tokens,
            queue: Mutex::new(Queue::load(queue_path)),
            prepared: Mutex::new(HashMap::new()),
            cancel: AtomicBool::new(false),
            #[cfg(any(test, debug_assertions))]
            test_base: None,
        }
    }

    pub(crate) fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Remove a run's queue item and save (`jira_queue_remove`, run deleted).
    pub(crate) fn forget(&self, run_id: &str) {
        let mut q = self.queue();
        if q.remove(run_id) {
            if let Err(e) = q.save() {
                eprintln!("warning: the Jira queue could not be saved: {e}");
            }
        }
    }

    /// Is a token stored for this site and email?
    pub(crate) fn has_token(&self, s: &Settings) -> bool {
        !s.jira_site.is_empty()
            && !s.jira_email.is_empty()
            && matches!(self.tokens.get(&account(&s.jira_site, &s.jira_email)), Ok(Some(_)))
    }

    /// Sign-in details, or why Jira can't be used now.
    pub(crate) fn creds(&self, s: &Settings, today: chrono::NaiveDate) -> Result<Creds, JiraError> {
        if !s.use_jira {
            return Err(auth("Turn on Use Jira in Settings → Jira."));
        }
        if s.jira_site.is_empty() || s.jira_email.is_empty() {
            return Err(auth("Enter the Jira site and email in Settings → Jira."));
        }
        if token_warning(&s.jira_token_expiry, today).as_deref() == Some(TOKEN_EXPIRED) {
            return Err(auth(TOKEN_EXPIRED));
        }
        let token = self
            .tokens
            .get(&account(&s.jira_site, &s.jira_email))
            .map_err(auth)?
            .ok_or_else(|| auth("Enter your API token in Settings → Jira."))?;
        Ok(Creds {
            site: s.jira_site.clone(),
            email: s.jira_email.clone(),
            token,
            scoped: s.jira_token_kind == TokenKind::Scoped,
            cloud_id: s.jira_cloud_id.clone(),
        })
    }

    #[cfg(any(test, debug_assertions))]
    fn mock_base(&self) -> Option<&str> {
        self.test_base.as_deref()
    }

    #[cfg(not(any(test, debug_assertions)))]
    fn mock_base(&self) -> Option<&str> {
        None
    }

    async fn client(&self, c: &Creds) -> Result<Client, JiraError> {
        #[cfg(any(test, debug_assertions))]
        if let Some(base) = self.mock_base() {
            return Client::plain(base, super::client::auth_header(&c.email, &c.token)?);
        }
        Client::connect(c).await
    }
}

/// `jira_test`: `Connected as …` (and the permissions on `issue_key`), or
/// the reason. A scoped token reads the site's cloudId first; the third
/// value is a new cloudId to store.
pub(crate) async fn test_connection(
    svc: &JiraService,
    s: &Settings,
    issue_key: Option<&str>,
) -> (bool, String, Option<String>) {
    let on = Settings {
        use_jira: true,
        ..s.clone()
    };
    let mut creds = match svc.creds(&on, today()) {
        Ok(c) => c,
        Err(e) => return (false, e.message, None),
    };
    let mut cloud = None;
    if creds.scoped && svc.mock_base().is_none() {
        match fetch_cloud_id(&creds.site).await {
            Ok(id) => {
                creds.cloud_id = id.clone();
                cloud = Some(id);
            }
            Err(e) => return (false, e.message, None),
        }
    }
    let result = async {
        let c = svc.client(&creds).await?;
        let mut msg = format!("Connected as {}.", c.myself().await?);
        if let Some(key) = issue_key.map(str::trim).filter(|k| !k.is_empty()) {
            c.attachments(key).await?;
            let missing = c.missing_permissions(key).await?;
            if missing.is_empty() {
                msg.push_str(&format!(" You can attach files and comment on {key}."));
            } else {
                msg.push_str(&format!(" On {key} you may not {}.", missing.join(" or ")));
            }
        }
        Ok::<_, JiraError>(msg)
    }
    .await;
    match result {
        Ok(m) => (true, m, cloud),
        Err(e) => (false, e.message, cloud),
    }
}

// ---------------------------------------------------------------- run files

/// Not exported yet, or edited since the last export (J-R1 item 10).
pub(crate) fn needs_export(run: &Run) -> bool {
    run.last_export.is_none() || run.changed_since_export
}

/// Figure numbers of the run's images, as in the report.
pub(crate) fn figures(run: &Run) -> Vec<ImageRow> {
    let mut out = Vec::new();
    for (i, s) in run.steps.iter().enumerate() {
        for (k, e) in run.images_of(s.step_id).enumerate() {
            out.push(ImageRow {
                evidence_id: e.id,
                fig: format!("{}.{}", i + 1, k + 1),
                thumb_id: e.id,
            });
        }
    }
    out
}

fn folder_of(run: &Run) -> Result<(PathBuf, String), JiraError> {
    let info = run
        .last_export
        .as_ref()
        .ok_or_else(|| not_found("Export the run first."))?;
    Ok((PathBuf::from(&info.folder), info.stem.clone()))
}

fn size_of(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len())
}

fn evidence_kind(k: EvidenceKind) -> Option<&'static str> {
    match k {
        EvidenceKind::Api => Some("api"),
        EvidenceKind::Console => Some("console"),
        _ => None,
    }
}

/// The files the privacy check lists for the run's latest report version.
pub(crate) fn version_files(run: &Run, s: &Settings) -> Result<Vec<FileRow>, JiraError> {
    let (folder, stem) = folder_of(run)?;
    let v = run.report_version;
    let mut out = Vec::new();
    for kind in ["docx", "pdf"] {
        let name = naming::versioned(&stem, v, kind);
        if let Some(bytes) = size_of(&folder.join(&name)) {
            out.push(FileRow {
                id: kind.into(),
                name,
                bytes,
                kind,
            });
        }
    }
    if s.jira_attach_images_zip {
        let bytes = run
            .evidence
            .iter()
            .filter(|e| !e.removed && e.is_image())
            .filter_map(|e| size_of(&folder.join(&e.file)))
            .sum();
        out.push(FileRow {
            id: "zip".into(),
            name: naming::versioned(&format!("{stem}_images"), v, "zip"),
            bytes,
            kind: "zip",
        });
    }
    if s.jira_attach_api {
        for e in run.evidence.iter().filter(|e| !e.removed) {
            let (Some(kind), Some(bytes)) = (evidence_kind(e.kind), size_of(&folder.join(&e.file))) else {
                continue;
            };
            out.push(FileRow {
                id: e.file.clone(),
                name: e.file.rsplit('/').next().unwrap_or(&e.file).to_string(),
                bytes,
                kind,
            });
        }
    }
    Ok(out)
}

/// Files marked `excludedFromUpload` in the latest manifest.
fn excluded_now(folder: &Path) -> HashSet<String> {
    std::fs::read(folder.join(MANIFEST_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok())
        .map(|m| {
            m.files
                .into_iter()
                .filter(|(_, f)| f.excluded_from_upload)
                .map(|(k, _)| k)
                .collect()
        })
        .unwrap_or_default()
}

fn images_zip(run: &Run, folder: &Path, leave_out: &HashSet<Uuid>) -> Result<Vec<u8>, JiraError> {
    let bad = |e: String| not_found(format!("The images zip could not be made ({e})."));
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for e in run
        .evidence
        .iter()
        .filter(|e| !e.removed && e.is_image() && !leave_out.contains(&e.id))
    {
        let bytes = std::fs::read(folder.join(&e.file)).map_err(|x| bad(x.to_string()))?;
        z.start_file(e.file.as_str(), opts).map_err(|x| bad(x.to_string()))?;
        z.write_all(&bytes).map_err(|x| bad(x.to_string()))?;
    }
    Ok(z.finish().map_err(|x| bad(x.to_string()))?.into_inner())
}

/// Read the chosen files of the run's latest version.
fn local_files(
    run: &Run,
    s: &Settings,
    ids: &[String],
    leave_out: &HashSet<Uuid>,
) -> Result<Vec<LocalFile>, JiraError> {
    let (folder, _) = folder_of(run)?;
    let mut out = Vec::new();
    for row in version_files(run, s)?.into_iter().filter(|r| ids.contains(&r.id)) {
        let bytes = match row.kind {
            "zip" => images_zip(run, &folder, leave_out)?,
            "docx" | "pdf" => read(&folder.join(&row.name))?,
            _ => read(&folder.join(&row.id))?,
        };
        out.push(LocalFile {
            id: row.id,
            name: row.name,
            bytes,
        });
    }
    Ok(out)
}

fn read(p: &Path) -> Result<Vec<u8>, JiraError> {
    std::fs::read(p).map_err(|e| not_found(format!("{}: {e}", p.display())))
}

fn export_run(engine: &Mutex<Engine>, run_id: &str, opts: &ExportOptions) -> Result<Run, JiraError> {
    let mut eng = lock(engine);
    eng.with_run(run_id, |e| e.export_with(true, opts).map(|_| ()))
        .map_err(|e| not_found(format!("The report could not be exported: {e}")))?;
    eng.load_run(run_id).map_err(|e| not_found(e.to_string()))
}

/// The issue key: as typed, else the case's, else the last upload's.
pub(crate) fn resolve_key(run: &Run, asked: Option<&str>) -> Result<String, String> {
    let key = asked
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .or_else(|| run.header.case.jira_key.clone())
        .or_else(|| run.jira_uploads.last().map(|u| u.issue_key.clone()))
        .unwrap_or_default();
    if key.is_empty() {
        return Err("Enter the Jira issue key for this run, for example QA-123.".into());
    }
    if !is_jira_key(&key) {
        return Err("Use the format ABC-123 for the Jira key: project key, dash, number.".into());
    }
    Ok(key)
}

/// Check the issue, permissions and attachment settings before anything is sent.
async fn preflight(c: &Client, key: &str) -> Result<Option<u64>, JiraError> {
    c.attachments(key).await?;
    let missing = c.missing_permissions(key).await?;
    if !missing.is_empty() {
        return Err(JiraError::new(
            Failure::Forbidden,
            format!("Your Jira account may not {} on {key}.", missing.join(" or ")),
        ));
    }
    let meta = c.attachment_meta().await;
    if !meta.enabled {
        return Err(JiraError::new(
            Failure::AttachmentsOff,
            "Attachments are turned off on this Jira site. Ask a Jira admin to turn them on.",
        ));
    }
    Ok(meta.upload_limit)
}

/// `jira_prepare` / `jira_retry` (spec J2, J-R2 item 3). Without `export`,
/// a run that needs an export answers `needsExport: true` and no files.
pub(crate) async fn prepare(
    ctx: &Ctx<'_>,
    run_id: &str,
    issue_key: Option<&str>,
    export: bool,
) -> Result<PrepareView, String> {
    let creds = ctx.svc.creds(&ctx.settings, today()).map_err(|e| e.message)?;
    let mut run = lock(ctx.engine).load_run(run_id).map_err(|e| e.to_string())?;
    if needs_export(&run) {
        if !export {
            return Ok(PrepareView {
                prepare_id: String::new(),
                needs_export: true,
                issue_key: resolve_key(&run, issue_key).unwrap_or_default(),
                images: Vec::new(),
                files: Vec::new(),
                upload_limit: None,
            });
        }
        run = export_run(ctx.engine, run_id, &ExportOptions::default()).map_err(|e| e.message)?;
    }
    let key = resolve_key(&run, issue_key)?;
    let c = ctx.svc.client(&creds).await.map_err(|e| e.message)?;
    let upload_limit = preflight(&c, &key).await.map_err(|e| e.message)?;
    let files = version_files(&run, &ctx.settings).map_err(|e| e.message)?;
    let prepare_id = Uuid::new_v4().to_string();
    ctx.svc.prepared.lock().unwrap_or_else(|p| p.into_inner()).insert(
        prepare_id.clone(),
        Prepared {
            run_id: run_id.to_string(),
            files: files.clone(),
        },
    );
    lock(ctx.engine).set_peek(Some(run_id.to_string()));
    Ok(PrepareView {
        prepare_id,
        needs_export: false,
        issue_key: key,
        images: figures(&run),
        files,
        upload_limit,
    })
}

/// Take a prepared check; refused when unknown or for another run.
pub(crate) fn take_prepared(svc: &JiraService, prepare_id: &str, run_id: &str) -> Result<Vec<FileRow>, String> {
    svc.prepared
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(prepare_id)
        .filter(|p| p.run_id == run_id)
        .map(|p| p.files)
        .ok_or_else(|| "This check is out of date. Open the upload again.".into())
}

/// Check the confirmed set (spec J3): known files, at least one report.
pub(crate) fn check_files(rows: &[FileRow], chosen: &[String]) -> Result<(), String> {
    if let Some(bad) = chosen.iter().find(|c| !rows.iter().any(|r| &r.id == *c)) {
        return Err(format!("{bad} is not one of this run's files."));
    }
    let has_report = rows
        .iter()
        .any(|r| (r.kind == "docx" || r.kind == "pdf") && chosen.contains(&r.id));
    if has_report {
        Ok(())
    } else {
        Err("Keep the Word or PDF report.".into())
    }
}

fn comment_for(eng: &Engine, run: &Run, key: &str, files: &[&LocalFile], left_out: usize) -> CommentInput {
    let folder = run
        .last_export
        .as_ref()
        .map(|i| PathBuf::from(&i.folder))
        .unwrap_or_default();
    let manifest_sha256 = std::fs::read(folder.join(MANIFEST_FILE))
        .map(|b| sha256_hex(&b))
        .unwrap_or_default();
    let h = &run.header;
    CommentInput {
        run_id: h.id,
        version: run.report_version,
        title: format!("{} {}", h.case.case_id, h.case.title).trim().to_string(),
        overall: overall_word(run.overall()).to_string(),
        counts: StepStatus::ALL
            .iter()
            .map(|s| (status_word(*s).to_string(), run.count(*s)))
            .filter(|(_, n)| *n > 0)
            .collect(),
        tester: h.tester.clone(),
        date: eng.style().date_time(&eng.now()),
        os: h.environment.os.clone().unwrap_or_default(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        files: files.iter().map(|f| f.name.clone()).collect(),
        manifest_sha256,
        replaces: run
            .jira_uploads
            .iter()
            .filter(|u| u.issue_key == key && u.report_version < run.report_version)
            .map(|u| u.report_version)
            .max(),
        left_out,
    }
}

/// Send a confirmed job: re-export without what was left out when needed,
/// then the size fallbacks (as chosen → PDF only → PDF with JPEG images →
/// too large), then log `JiraUploaded`. Returns the issue link.
pub(crate) async fn run_job(ctx: &Ctx<'_>, job: &Job) -> Result<String, JiraError> {
    let creds = ctx.svc.creds(&ctx.settings, today())?;
    let c = ctx.svc.client(&creds).await?;
    let limit = preflight(&c, &job.issue_key).await?;
    let leave_out: HashSet<Uuid> = job.leave_out.iter().copied().collect();
    let mut run = lock(ctx.engine)
        .load_run(&job.run_id)
        .map_err(|e| not_found(e.to_string()))?;
    let mut opts = ExportOptions {
        images: leave_out.clone(),
        files: version_files(&run, &ctx.settings)?
            .into_iter()
            .filter(|r| (r.kind == "api" || r.kind == "console") && !job.files.contains(&r.id))
            .map(|r| r.id)
            .collect(),
        jpeg: false,
    };
    let wanted: HashSet<String> = run
        .evidence
        .iter()
        .filter(|e| !e.removed && leave_out.contains(&e.id))
        .map(|e| e.file.clone())
        .chain(opts.files.iter().cloned())
        .collect();
    if excluded_now(&folder_of(&run)?.0) != wanted {
        run = export_run(ctx.engine, &job.run_id, &opts)?;
    }
    let mut files = local_files(&run, &ctx.settings, &job.files, &leave_out)?;
    let mut plan = SizePlan::AsChosen;
    loop {
        match plan {
            SizePlan::TooLarge => return Err(JiraError::new(Failure::TooLarge, rules::TOO_LARGE)),
            SizePlan::PdfJpeg => {
                opts.jpeg = true;
                run = export_run(ctx.engine, &job.run_id, &opts)?;
                files = local_files(&run, &ctx.settings, &["pdf".into(), "docx".into()], &leave_out)?;
            }
            _ => {}
        }
        let chosen = plan_files(plan, &files);
        let sizes: Vec<u64> = chosen.iter().map(|f| f.bytes.len() as u64).collect();
        if chosen.is_empty() || !rules::fits(&sizes, limit) {
            plan = plan.next();
            continue;
        }
        let comment = comment_for(&lock(ctx.engine), &run, &job.issue_key, &chosen, leave_out.len());
        match push(&c, &job.issue_key, &chosen, &comment, &ctx.svc.cancel, ctx.progress).await {
            Ok(p) => {
                let kind = EventKind::JiraUploaded {
                    issue_key: job.issue_key.clone(),
                    report_version: run.report_version,
                    attachment_ids: p.attachment_ids,
                    comment_id: Some(p.comment_id).filter(|s| !s.is_empty()),
                };
                lock(ctx.engine)
                    .log_jira_upload(&job.run_id, kind)
                    .map_err(|e| JiraError::new(Failure::Network, e.to_string()))?;
                return Ok(Client::issue_url(&creds.site, &job.issue_key));
            }
            Err(e) if e.failure == Failure::TooLarge => plan = plan.next(),
            Err(e) => return Err(e),
        }
    }
}

/// The queue item for a failed job.
pub(crate) fn queue_item(job: &Job, title: &str, version: u32, e: &JiraError, now_ms: i64) -> QueueItem {
    QueueItem {
        run_id: job.run_id.clone(),
        title: title.to_string(),
        issue_key: job.issue_key.clone(),
        reason: e.message.clone(),
        reason_code: e.failure,
        state: e.failure.queue_state(),
        since_ms: now_ms,
        report_version: version,
        files: job.files.clone(),
        leave_out: job.leave_out.clone(),
    }
}

/// An item's state now: `needsCheck` when its run changed (J-R1 item 4).
pub(crate) fn current_state(item: &QueueItem, run: Option<&Run>) -> QueueState {
    match run {
        Some(r) if r.report_version == item.report_version && !r.changed_since_export => item.state,
        _ => QueueState::NeedsCheck,
    }
}

fn save_queue(q: &Queue) {
    if let Err(e) = q.save() {
        eprintln!("warning: the Jira queue could not be saved: {e}");
    }
}

/// An interactive upload (`jira_upload`): success clears the queue item;
/// a failure is queued with its reason; Cancel is not queued.
pub(crate) async fn upload(ctx: &Ctx<'_>, job: &Job) -> UploadResult {
    ctx.svc.cancel.store(false, Ordering::SeqCst);
    let out = run_job(ctx, job).await;
    let (title, version, now) = {
        let eng = lock(ctx.engine);
        let run = eng.load_run(&job.run_id).ok();
        (
            run.as_ref().map(|r| r.header.case.title.clone()).unwrap_or_default(),
            run.as_ref().map_or(0, |r| r.report_version),
            eng.now().utc_ms,
        )
    };
    let mut q = ctx.svc.queue();
    let result = match out {
        Ok(url) => {
            q.remove(&job.run_id);
            UploadResult {
                status: "uploaded",
                reason_code: None,
                reason: None,
                issue_url: Some(url),
            }
        }
        Err(e) if e.failure == Failure::Cancelled => UploadResult {
            status: "cancelled",
            reason_code: Some(Failure::Cancelled),
            reason: Some(e.message),
            issue_url: None,
        },
        Err(e) => {
            q.upsert(queue_item(job, &title, version, &e, now));
            UploadResult {
                status: "queued",
                reason_code: Some(e.failure),
                reason: Some(e.message),
                issue_url: None,
            }
        }
    };
    save_queue(&q);
    result
}

/// One background pass: send every `queued` item whose run did not change.
/// Never opens anything; a 401 only changes the item's state. Returns how
/// many were sent.
pub(crate) async fn retry_queue(ctx: &Ctx<'_>) -> usize {
    let due = ctx.svc.queue().due();
    let mut sent = 0;
    for item in due {
        let run = lock(ctx.engine).load_run(&item.run_id).ok();
        let state = current_state(&item, run.as_ref());
        if state != QueueState::Queued {
            if let Some(i) = ctx.svc.queue().get_mut(&item.run_id) {
                i.state = state;
            }
            continue;
        }
        let job = Job {
            run_id: item.run_id.clone(),
            issue_key: item.issue_key.clone(),
            files: item.files.clone(),
            leave_out: item.leave_out.clone(),
        };
        ctx.svc.cancel.store(false, Ordering::SeqCst);
        let out = run_job(ctx, &job).await;
        let mut q = ctx.svc.queue();
        match out {
            Ok(_) => {
                q.remove(&item.run_id);
                sent += 1;
            }
            Err(e) => {
                if let Some(i) = q.get_mut(&item.run_id) {
                    i.reason = e.message.clone();
                    i.reason_code = e.failure;
                    i.state = e.failure.queue_state();
                }
            }
        }
    }
    save_queue(&ctx.svc.queue());
    sent
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
