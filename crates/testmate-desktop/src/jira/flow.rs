//! Prepare and upload a run (spec J2, J3, J-R1, J-R2), shared by the
//! commands and the background retry. No window code here, so the whole
//! flow runs in tests against the mock server.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use testmate_core::eventlog::EventKind;
use testmate_core::jira::{self as rules, CommentInput, Failure, QueueState, SizePlan};
use testmate_core::manifest::{Manifest, MANIFEST_FILE};
use testmate_core::model::{is_jira_key, EvidenceKind, StepStatus};
use testmate_core::{naming, Run};
use uuid::Uuid;

use super::client::{fetch_cloud_id, Client, Creds, JiraError};
use super::queue::{ItemKind, LeftOut, LeftOutStore, Queue, QueueItem, LEFT_OUT_FILE};
use super::token::{account, Accounts, TokenStore};
use super::{plan_files, push, Cancel, LocalFile, Progress};
use crate::session::{overall_word, status_word, Engine, ExportOptions, BUSY};
use crate::settings::{token_warning, Settings, TokenKind, TOKEN_EXPIRED};
use crate::storage::sha256_hex;

/// Jira state shared by the commands and the background retry.
pub(crate) struct JiraService {
    pub tokens: Box<dyn TokenStore>,
    /// Accounts with a saved token (E4).
    pub accounts: std::sync::Arc<Accounts>,
    queue: Mutex<Queue>,
    /// Each run's last confirmed left-out set (F17-1).
    left_out: Mutex<LeftOutStore>,
    prepared: Mutex<HashMap<String, Prepared>>,
    /// Bug forms being shown, by bug uuid (K4).
    pub(crate) prepared_bugs: Mutex<HashMap<Uuid, super::bug::PreparedBug>>,
    /// Wait between idempotency searches (K-R1 item 1); tests shorten it.
    pub search_gap_ms: u64,
    /// F18-13: the Stop of the interactive upload only (each background
    /// pass has its own, so neither can wipe or take the other's Stop).
    pub cancel: Cancel,
    /// Tests only: the mock server's base URL; compiled out of release builds.
    #[cfg(any(test, debug_assertions))]
    pub test_base: Option<String>,
}

/// One privacy check the UI is showing (J-R1 item 14: `prepareId`).
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    run_id: String,
    /// F18 P2-2: when the check opened; an open check holds off the
    /// background retry of its run (a forgotten one stops counting after
    /// [`OPEN_CHECK_MS`]).
    at: std::time::Instant,
    pub files: Vec<FileRow>,
    pub images: Vec<Uuid>,
}

/// F18 P2-2: how long a check nobody closed still holds off the background retry.
pub(crate) const OPEN_CHECK_MS: u128 = 15 * 60 * 1000;

/// An image row of the privacy check.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageRow {
    pub evidence_id: Uuid,
    /// `2.1`
    pub fig: String,
    /// The ID to pass to `evidence_thumb`.
    pub thumb_id: Uuid,
    /// The step number (1-based).
    pub step: usize,
    /// U10: ticked by default; unticked means "leave out". F17-1: an
    /// image left out at the run's last check comes back unticked.
    pub include: bool,
    /// F17-6: the image file's size, so the zip row and total follow the
    /// ticks (0 where the check has no export folder, as in Log bug).
    pub bytes: u64,
}

/// Where a file row's content goes (F17-4).
pub(crate) const SENT_FILE: &str = "file";
/// Only inside the Word/PDF report (API and console files not attached).
pub(crate) const SENT_REPORT: &str = "report";
/// Inside the report and attached as its own file.
pub(crate) const SENT_BOTH: &str = "reportAndFile";

/// A file row of the privacy check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileRow {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    /// `docx`, `pdf`, `zip`, `api`, `console`.
    pub kind: &'static str,
    /// U10: ticked by default. F17-1: a row left out at the run's last
    /// check comes back unticked.
    pub include: bool,
    /// F17-4: `file` (docx, pdf, zip), `report` (an API call or console
    /// excerpt printed in the report; its file is not attached, `bytes` 0)
    /// or `reportAndFile`. Unticking a `report*` row also removes it from
    /// the copy of the report that is sent.
    pub sent_as: &'static str,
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
    /// F17 P2-1: the Jira site host the check is for (the dialog names it).
    pub site: String,
}

/// `jira_upload` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UploadResult {
    /// `uploaded`, `uploadedLocalFail` (E10), `queued` or `cancelled`.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<Failure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue_url: Option<String>,
    /// F17-5: what was left out ("Fig 1.2", file names), on success.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    /// F17-5: the names actually sent (or already on the issue), on success.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sent: Vec<String>,
    /// F17-5 / F17 P2-3: `pdfOnly` / `wordOnly` (only that report went: too
    /// large as chosen) or `pdfJpeg` / `wordJpeg` (only that report, with
    /// JPEG images), on success. Named by the file that was really sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<&'static str>,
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

pub(crate) fn lock(m: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn auth(msg: impl Into<String>) -> JiraError {
    JiraError::new(Failure::Auth, msg)
}

/// A local failure (file, log or form), reported like a missing item.
pub(crate) fn not_found(msg: impl std::fmt::Display) -> JiraError {
    JiraError::new(Failure::NotFound, msg.to_string())
}

/// Today in the computer's time zone.
pub(crate) fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// E10: the upload worked but the run's log could not record it.
pub(crate) fn uploaded_local_fail(key: &str) -> String {
    format!("Uploaded to {key}; the local record could not be updated.")
}

/// What a finished upload did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Done {
    pub url: String,
    /// E10: the `JiraUploaded` event could not be written.
    pub local_error: Option<String>,
    /// F17-5: labels of what was left out.
    pub left_out: Vec<String>,
    /// F17-5: the file names of the set that went.
    pub sent: Vec<String>,
    /// F17-5: the size fallback used, if any.
    pub fallback: Option<&'static str>,
}

/// F17-2: too large, and the smaller fallback would need a report the tester left out.
pub(crate) const TOO_LARGE_KEPT: &str = "Too large for this Jira site. Testmate sends only what you kept, \
so the PDF you left out was not sent instead. Include the PDF or leave out some screenshots, then try again.";

impl JiraService {
    pub(crate) fn new(tokens: Box<dyn TokenStore>, queue_path: &Path) -> Self {
        let dir = queue_path.parent().unwrap_or_else(|| Path::new("."));
        let accounts = std::sync::Arc::new(Accounts::load(&dir.join(super::token::ACCOUNTS_FILE)));
        #[cfg(not(test))]
        super::token::register(accounts.clone());
        JiraService {
            tokens,
            accounts,
            queue: Mutex::new(Self::load_queue(queue_path)),
            left_out: Mutex::new(LeftOutStore::load(&dir.join(LEFT_OUT_FILE))),
            prepared: Mutex::new(HashMap::new()),
            prepared_bugs: Mutex::new(HashMap::new()),
            search_gap_ms: testmate_core::jira::bug::SEARCH_GAP_MS,
            cancel: Cancel::new(),
            #[cfg(any(test, debug_assertions))]
            test_base: None,
        }
    }

    /// Read the queue at start: F18 P2-1 / F19 P2-2 an item still in flight
    /// was cut off by a quit; F18 P2-4 items recovered from a damaged file
    /// are written back at once (a quit before any change kept nothing).
    fn load_queue(path: &Path) -> Queue {
        let mut q = Queue::load(path);
        let recovered = q.recover_in_flight();
        if recovered || q.bak.is_some() {
            save_queue(&q);
        }
        q
    }

    /// F18-1: after a successful Connect (or a saved token), items waiting
    /// for a reconnect to the same site and account go back to the queue.
    /// `true` when any did.
    pub(crate) fn requeue_reconnect(&self, s: &Settings) -> bool {
        let mut q = self.queue();
        let mut changed = false;
        for i in q.items.iter_mut() {
            if i.state == QueueState::Reconnect && same_site(i, s) {
                i.state = QueueState::Queued;
                i.reason = "Connected again. It is sent by itself shortly.".into();
                changed = true;
            }
        }
        if changed {
            save_queue(&q);
        }
        changed
    }

    /// F18 P2-2: is a privacy check of this run open now?
    pub(crate) fn check_open(&self, run_id: &str) -> bool {
        self.prepared
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .any(|p| p.run_id == run_id && p.at.elapsed().as_millis() < OPEN_CHECK_MS)
    }

    /// F18 P2-2: the tester closed a check without uploading.
    pub(crate) fn close_check(&self, prepare_id: &str) {
        self.prepared
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(prepare_id);
    }

    /// E5: how many queued uploads could not be read at start, and where
    /// the damaged file was kept (notice `queueLost` / e5.queue).
    pub(crate) fn queue_lost(&self) -> Option<(usize, PathBuf)> {
        let q = self.queue();
        q.bak.clone().filter(|_| q.lost > 0).map(|b| (q.lost, b))
    }

    /// Save a token for the settings' site and email (keychain + list).
    pub(crate) fn save_token(&self, s: &Settings, token: &str) -> Result<(), String> {
        let token = token.trim();
        if token.is_empty() {
            return Err("Paste the API token first.".into());
        }
        if s.jira_site.is_empty() || s.jira_email.is_empty() {
            return Err("Enter the site and email first, then the token.".into());
        }
        self.tokens.set(&account(&s.jira_site, &s.jira_email), token)?;
        self.accounts.remember(&s.jira_site, &s.jira_email);
        Ok(())
    }

    /// Bug drafts waiting in the queue (the bar's "Bug queued").
    pub(crate) fn queued_bug_uuids(&self) -> Vec<Uuid> {
        self.queue()
            .items
            .iter()
            .filter(|i| i.kind == ItemKind::Bug)
            .filter_map(|i| i.bug_uuid)
            .collect()
    }

    pub(crate) fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn left_out(&self) -> MutexGuard<'_, LeftOutStore> {
        self.left_out.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Remove every queue item of a run and save (the run was deleted).
    pub(crate) fn forget(&self, run_id: &str) {
        self.left_out().forget(run_id);
        let mut q = self.queue();
        if q.remove_run(run_id) {
            if let Err(e) = q.save() {
                eprintln!("warning: the Jira queue could not be saved: {e}");
            }
        }
    }

    /// Remove one queue item (a run ID or `bug:<uuid>`) and save (`jira_queue_remove`).
    pub(crate) fn forget_item(&self, id: &str) {
        let mut q = self.queue();
        if q.remove(id) {
            if let Err(e) = q.save() {
                eprintln!("warning: the Jira queue could not be saved: {e}");
            }
        }
    }

    /// Is a token stored for this site and email? A token saved before the
    /// account list existed is added to it here (E4).
    pub(crate) fn has_token(&self, s: &Settings) -> bool {
        let has = !s.jira_site.is_empty()
            && !s.jira_email.is_empty()
            && matches!(self.tokens.get(&account(&s.jira_site, &s.jira_email)), Ok(Some(_)));
        if has {
            self.accounts.remember(&s.jira_site, &s.jira_email);
        }
        has
    }

    /// Sign-in details, or why Jira can't be used now.
    pub(crate) fn creds(&self, s: &Settings, today: chrono::NaiveDate) -> Result<Creds, JiraError> {
        self.creds_with(s, today, None)
    }

    /// Sign-in details with `token` instead of the stored one (U6: test the pasted token).
    pub(crate) fn creds_with(
        &self,
        s: &Settings,
        today: chrono::NaiveDate,
        token: Option<&str>,
    ) -> Result<Creds, JiraError> {
        if !s.use_jira {
            return Err(auth("Turn on Use Jira in Settings → Jira."));
        }
        if s.jira_site.is_empty() || s.jira_email.is_empty() {
            return Err(auth("Enter the Jira site and email in Settings → Jira."));
        }
        if token_warning(&s.jira_token_expiry, today).as_deref() == Some(TOKEN_EXPIRED) {
            return Err(auth(TOKEN_EXPIRED));
        }
        let token = match token.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.to_string(),
            None => self
                .tokens
                .get(&account(&s.jira_site, &s.jira_email))
                .map_err(auth)?
                .ok_or_else(|| auth("Enter your API token in Settings → Jira."))?,
        };
        Ok(Creds {
            site: s.jira_site.clone(),
            email: s.jira_email.clone(),
            token,
            scoped: s.jira_token_kind == TokenKind::Scoped,
            cloud_id: s.jira_cloud_id.clone(),
        })
    }

    #[cfg(any(test, debug_assertions))]
    pub(crate) fn mock_base(&self) -> Option<&str> {
        self.test_base.as_deref()
    }

    #[cfg(not(any(test, debug_assertions)))]
    pub(crate) fn mock_base(&self) -> Option<&str> {
        None
    }

    pub(crate) async fn client(&self, c: &Creds) -> Result<Client, JiraError> {
        #[cfg(any(test, debug_assertions))]
        if let Some(base) = self.mock_base() {
            return Client::plain(base, super::client::auth_header(&c.email, &c.token)?);
        }
        Client::connect(c).await
    }
}

/// What a connection test found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tested {
    pub ok: bool,
    pub message: String,
    /// A new cloudId to store (scoped tokens).
    pub cloud: Option<String>,
    /// The failure when not ok (`Network` = can't reach, U6).
    pub failure: Option<Failure>,
}

/// `jira_test`: `Connected as …` (and the permissions on `issue_key`), or
/// the reason. A scoped token reads the site's cloudId first; the third
/// value is a new cloudId to store.
pub(crate) async fn test_connection(
    svc: &JiraService,
    s: &Settings,
    issue_key: Option<&str>,
) -> (bool, String, Option<String>) {
    let t = test_with(svc, s, issue_key, None).await;
    (t.ok, t.message, t.cloud)
}

/// The bug project's checks for the Settings test (K-R1 items 2 and 16):
/// permissions, the Bug type, Labels on its create screen, linking on.
/// Empty when all is well.
async fn bug_project_problems(c: &Client, s: &Settings, issue_key: Option<&str>) -> Vec<String> {
    use testmate_core::jira::bug;
    let project = Some(s.jira_bug_project.trim().to_string())
        .filter(|p| !p.is_empty())
        .or_else(|| {
            issue_key
                .and_then(bug::clean_key)
                .map(|k| bug::project_of(&k).to_string())
        });
    let Some(project) = project else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match c.missing_project_permissions(&project).await {
        Ok(m) if !m.is_empty() => out.push(format!("In {project} you may not {}.", m.join(" or "))),
        Ok(_) => {}
        Err(e) => return vec![e.message],
    }
    match super::bug::screen_for(c, &project, &s.jira_bug_issue_type).await {
        Ok(_) => {}
        Err(e) => out.push(e.message),
    }
    if let Err(e) = c.link_types().await {
        out.push(e.message);
    }
    out
}

/// The connection test, with an optional pasted token (U6).
pub(crate) async fn test_with(svc: &JiraService, s: &Settings, issue_key: Option<&str>, token: Option<&str>) -> Tested {
    let on = Settings {
        use_jira: true,
        ..s.clone()
    };
    let fail = |e: JiraError, cloud| Tested {
        ok: false,
        message: e.message,
        cloud,
        failure: Some(e.failure),
    };
    let mut creds = match svc.creds_with(&on, today(), token) {
        Ok(c) => c,
        Err(e) => return fail(e, None),
    };
    let mut cloud = None;
    if creds.scoped && svc.mock_base().is_none() {
        match fetch_cloud_id(&creds.site).await {
            Ok(id) => {
                creds.cloud_id = id.clone();
                cloud = Some(id);
            }
            Err(e) => return fail(e, None),
        }
    }
    let result = async {
        let c = svc.client(&creds).await?;
        let mut msg = format!("Connected as {}.", c.myself().await?);
        let key = issue_key.map(str::trim).filter(|k| !k.is_empty());
        if let Some(key) = key {
            c.attachments(key).await?;
            let missing = c.missing_permissions(key).await?;
            if missing.is_empty() {
                msg.push_str(&format!(" You can attach files and comment on {key}."));
            } else {
                msg.push_str(&format!(" On {key} you may not {}.", missing.join(" or ")));
            }
        }
        for p in bug_project_problems(&c, s, key).await {
            msg.push(' ');
            msg.push_str(&p);
        }
        Ok::<_, JiraError>(msg)
    }
    .await;
    match result {
        Ok(message) => Tested {
            ok: true,
            message,
            cloud,
            failure: None,
        },
        Err(e) => fail(e, cloud),
    }
}

// ---------------------------------------------------------------- run files

/// F17 P2-1: was the item checked for the site and account in Settings now?
/// Items from before the binding (no site stored) count as the same.
pub(crate) fn same_site(item: &QueueItem, s: &Settings) -> bool {
    item.site.is_empty()
        || (item
            .site
            .trim_end_matches('/')
            .eq_ignore_ascii_case(s.jira_site.trim_end_matches('/'))
            && item.email.trim().eq_ignore_ascii_case(s.jira_email.trim()))
}

/// The host of a site address, for the tester's eyes.
pub(crate) fn host_of(site: &str) -> String {
    rules::site_host(site.trim_end_matches('/')).to_string()
}

/// F17 P2-1: the reason shown on an item checked for another site.
pub(crate) fn other_site_text(item: &QueueItem, s: &Settings) -> String {
    format!(
        "Was for {} ({}). Jira is now set to {} ({}). Nothing is sent until you choose.",
        host_of(&item.site),
        item.email,
        host_of(&s.jira_site),
        s.jira_email
    )
}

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
                step: i + 1,
                include: true,
                bytes: 0,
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
                include: true,
                sent_as: SENT_FILE,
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
            include: true,
            sent_as: SENT_FILE,
        });
    }
    // F17-4 (L3): API calls and console excerpts printed in the report are
    // rows even when their files are not attached, so they can be left out.
    let printed = in_report(run);
    for e in run.evidence.iter().filter(|e| !e.removed) {
        let (Some(kind), Some(bytes)) = (evidence_kind(e.kind), size_of(&folder.join(&e.file))) else {
            continue;
        };
        let (sent_as, bytes) = match (s.jira_attach_api, printed.contains(&e.id)) {
            (true, true) => (SENT_BOTH, bytes),
            (true, false) => (SENT_FILE, bytes),
            (false, true) => (SENT_REPORT, 0),
            (false, false) => continue,
        };
        out.push(FileRow {
            id: e.file.clone(),
            name: e.file.rsplit('/').next().unwrap_or(&e.file).to_string(),
            bytes,
            kind,
            include: true,
            sent_as,
        });
    }
    Ok(out)
}

/// The API and console evidence the report prints (as `Report::from_run`:
/// every API call with its details, the last console file of each step).
fn in_report(run: &Run) -> HashSet<Uuid> {
    let mut out = HashSet::new();
    for s in &run.steps {
        let mut console = None;
        for e in run.evidence.iter().filter(|e| e.step_id == s.step_id && !e.removed) {
            match e.kind {
                EvidenceKind::Api if e.api.is_some() => {
                    out.insert(e.id);
                }
                EvidenceKind::Console => console = Some(e.id),
                _ => {}
            }
        }
        out.extend(console);
    }
    out
}

/// Image file sizes in the export folder, by evidence ID (F17-6).
fn image_sizes(run: &Run) -> HashMap<Uuid, u64> {
    let Ok((folder, _)) = folder_of(run) else {
        return HashMap::new();
    };
    run.evidence
        .iter()
        .filter(|e| !e.removed && e.is_image())
        .filter_map(|e| Some((e.id, size_of(&folder.join(&e.file))?)))
        .collect()
}

/// F17-1 (L2): what was left out before, from every place that remembers
/// it: the run's last confirmed check, its queue item and the latest
/// manifest's `excludedFromUpload`. Anything any of them left out stays
/// left out until the tester ticks it again.
fn earlier_left_out(svc: &JiraService, run: &Run, rows: &[FileRow]) -> LeftOut {
    let run_id = run.header.id.to_string();
    let mut left = svc.left_out().get(&run_id).cloned().unwrap_or_default();
    if let Some(item) = svc.queue().get(&run_id).filter(|i| i.kind == ItemKind::Run) {
        left.images.extend(item.leave_out.iter().copied());
        left.files.extend(
            rows.iter()
                .filter(|r| !item.files.contains(&r.id))
                .map(|r| r.id.clone()),
        );
    }
    if let Ok((folder, _)) = folder_of(run) {
        let excluded = excluded_now(&folder);
        left.images.extend(
            run.evidence
                .iter()
                .filter(|e| !e.removed && e.is_image() && excluded.contains(&e.file))
                .map(|e| e.id),
        );
        left.files
            .extend(excluded.into_iter().filter(|f| rows.iter().any(|r| &r.id == f)));
    }
    left
}

/// Untick the rows left out before (F17-1). The report rule still holds:
/// when no Word or PDF report would stay ticked, the reports are ticked.
fn apply_left_out(left: &LeftOut, images: &mut [ImageRow], files: &mut [FileRow]) {
    for i in images.iter_mut() {
        i.include = !left.images.contains(&i.evidence_id);
    }
    for f in files.iter_mut() {
        f.include = !left.files.contains(&f.id);
    }
    let is_report = |f: &FileRow| f.kind == "docx" || f.kind == "pdf";
    if !files.iter().any(|f| is_report(f) && f.include) {
        for f in files.iter_mut().filter(|f| is_report(f)) {
            f.include = true;
        }
    }
    let zip: u64 = images.iter().filter(|i| i.include).map(|i| i.bytes).sum();
    for f in files.iter_mut().filter(|f| f.kind == "zip") {
        f.bytes = zip;
    }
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
    let kept_images = run
        .evidence
        .iter()
        .any(|e| !e.removed && e.is_image() && !leave_out.contains(&e.id));
    let mut out = Vec::new();
    // `report` rows live only inside the report; an images zip with every
    // image left out is not sent.
    for row in version_files(run, s)?
        .into_iter()
        .filter(|r| ids.contains(&r.id) && r.sent_as != SENT_REPORT && (r.kind != "zip" || kept_images))
    {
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
    if lock(ctx.engine).busy().is_busy(run_id) {
        return Err(BUSY.into());
    }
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
                site: host_of(&ctx.settings.jira_site),
            });
        }
        // F18 P2-6: one export at a time (a double click exported twice).
        let _guard = lock(ctx.engine).busy_guard(run_id).map_err(|e| e.to_string())?;
        run = export_run(ctx.engine, run_id, &ExportOptions::default()).map_err(|e| e.message)?;
    }
    let key = resolve_key(&run, issue_key)?;
    let c = ctx.svc.client(&creds).await.map_err(|e| e.message)?;
    let upload_limit = preflight(&c, &key).await.map_err(|e| e.message)?;
    let mut files = version_files(&run, &ctx.settings).map_err(|e| e.message)?;
    let mut images = figures(&run);
    let sizes = image_sizes(&run);
    for i in &mut images {
        i.bytes = sizes.get(&i.evidence_id).copied().unwrap_or(0);
    }
    apply_left_out(&earlier_left_out(ctx.svc, &run, &files), &mut images, &mut files);
    let prepare_id = Uuid::new_v4().to_string();
    ctx.svc.prepared.lock().unwrap_or_else(|p| p.into_inner()).insert(
        prepare_id.clone(),
        Prepared {
            run_id: run_id.to_string(),
            at: std::time::Instant::now(),
            files: files.clone(),
            images: images.iter().map(|i| i.evidence_id).collect(),
        },
    );
    lock(ctx.engine).set_peek(Some(run_id.to_string()));
    Ok(PrepareView {
        prepare_id,
        needs_export: false,
        issue_key: key,
        images,
        files,
        upload_limit,
        site: host_of(&ctx.settings.jira_site),
    })
}

/// `jira_retry` for a run item (E9): the new key is checked first, and the
/// queue item changes (and is saved) only after prepare succeeds. F17 P2-1:
/// an item checked for another Jira site is refused unless the tester chose
/// "Send to <new site>" (`to_new_site`); it then waits as `needsCheck` for
/// the new site until the check is confirmed.
pub(crate) async fn retry_prepare(
    ctx: &Ctx<'_>,
    run_id: &str,
    issue_key: Option<&str>,
    to_new_site: bool,
) -> Result<PrepareView, String> {
    if let Some(item) = ctx.svc.queue().get(run_id).filter(|i| !same_site(i, &ctx.settings)) {
        if !to_new_site {
            return Err(other_site_text(item, &ctx.settings));
        }
    }
    let new_key = match issue_key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => Some(testmate_core::jira::bug::clean_key(k).ok_or(testmate_core::jira::bug::B_KEY)?),
        None => None,
    };
    let key = new_key
        .clone()
        .or_else(|| ctx.svc.queue().get(run_id).map(|i| i.issue_key.clone()));
    let view = prepare(ctx, run_id, key.as_deref(), false).await?;
    let mut q = ctx.svc.queue();
    let mut changed = false;
    if let Some(item) = q.get_mut(run_id) {
        if let Some(k) = new_key.filter(|k| *k != item.issue_key) {
            item.issue_key = k;
            changed = true;
        }
        if !same_site(item, &ctx.settings) {
            item.site = ctx.settings.jira_site.clone();
            item.email = ctx.settings.jira_email.clone();
            item.state = QueueState::NeedsCheck;
            item.reason = format!("Check it again before it goes to {}.", host_of(&ctx.settings.jira_site));
            changed = true;
        }
    }
    if changed {
        save_queue(&q);
    }
    Ok(view)
}

/// Take a prepared check; refused when unknown or for another run.
pub(crate) fn take_prepared(svc: &JiraService, prepare_id: &str, run_id: &str) -> Result<Prepared, String> {
    svc.prepared
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(prepare_id)
        .filter(|p| p.run_id == run_id)
        .ok_or_else(|| "This check is out of date. Open the upload again.".into())
}

/// U10: turn the ticked `include` IDs (file IDs and image evidence IDs)
/// into the files to send and the images to leave out. Unknown IDs are refused.
pub(crate) fn split_include(p: &Prepared, include: &[String]) -> Result<(Vec<String>, Vec<Uuid>), String> {
    if let Some(bad) = include
        .iter()
        .find(|id| !p.files.iter().any(|f| &f.id == *id) && !p.images.iter().any(|i| i.to_string() == **id))
    {
        return Err(format!("{bad} is not one of this run's files."));
    }
    let files: Vec<String> = p
        .files
        .iter()
        .filter(|f| include.contains(&f.id))
        .map(|f| f.id.clone())
        .collect();
    let leave_out = p
        .images
        .iter()
        .filter(|i| !include.contains(&i.to_string()))
        .copied()
        .collect();
    check_files(&p.files, &files)?;
    Ok((files, leave_out))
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
        // F10-16: failed steps per severity, most severe first.
        severities: testmate_core::model::Severity::ALL
            .iter()
            .map(|v| {
                let n = run
                    .steps
                    .iter()
                    .filter_map(|s| s.attempts.last())
                    .filter(|a| a.status == StepStatus::Fail && a.severity == Some(*v))
                    .count();
                (v.as_str().to_string(), n)
            })
            .filter(|(_, n)| *n > 0)
            .collect(),
        tester: h.tester.clone(),
        date: eng.style().date_time(&eng.now()),
        os: h.environment.os.clone().unwrap_or_default(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        build: h.environment.build.clone().unwrap_or_default(),
        base_url: h.environment.base_url.clone().unwrap_or_default(),
        browser: format!(
            "{} {}",
            h.environment.browser.as_deref().unwrap_or_default(),
            h.environment.browser_version.as_deref().unwrap_or_default()
        )
        .trim()
        .to_string(),
        retest_of: h.retest_of.map(|e| eng.retest_label(e)).unwrap_or_default(),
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
/// too large), then log `JiraUploaded`. Returns the issue link; a failed
/// log write after a good upload is reported, never queued (E10).
/// `cancel` is this job's own Stop (F18-13). `exported` is set to the new
/// report version when the job re-exported the run itself (F18 P2-3).
pub(crate) async fn run_job(
    ctx: &Ctx<'_>,
    job: &Job,
    cancel: &Cancel,
    exported: &mut Option<u32>,
) -> Result<Done, JiraError> {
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
        prompt_trash: false,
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
        *exported = Some(run.report_version);
    }
    let mut files = local_files(&run, &ctx.settings, &job.files, &leave_out)?;
    // F17-2 (L1): the fallbacks pick only from the files the tester kept.
    let kept_reports: Vec<String> = ["pdf", "docx"]
        .into_iter()
        .filter(|k| job.files.iter().any(|f| f == k))
        .map(String::from)
        .collect();
    let pdf_left_out =
        !job.files.iter().any(|f| f == "pdf") && version_files(&run, &ctx.settings)?.iter().any(|r| r.kind == "pdf");
    let mut plan = SizePlan::AsChosen;
    loop {
        match plan {
            SizePlan::TooLarge => {
                let msg = if pdf_left_out { TOO_LARGE_KEPT } else { rules::TOO_LARGE };
                return Err(JiraError::new(Failure::TooLarge, msg));
            }
            SizePlan::PdfJpeg => {
                opts.jpeg = true;
                run = export_run(ctx.engine, &job.run_id, &opts)?;
                *exported = Some(run.report_version);
                files = local_files(&run, &ctx.settings, &kept_reports, &leave_out)?;
            }
            // F17 P2-3: "report only" that is the very set just refused
            // (only the Word file was kept) would upload it again.
            SizePlan::PdfOnly if plan_files(plan, &files).len() == files.len() => {
                plan = plan.next();
                continue;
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
        match push(&c, &job.issue_key, &chosen, &comment, cancel, ctx.progress).await {
            Ok(p) => {
                let kind = EventKind::JiraUploaded {
                    issue_key: job.issue_key.clone(),
                    report_version: run.report_version,
                    attachment_ids: p.attachment_ids,
                    comment_id: Some(p.comment_id).filter(|s| !s.is_empty()),
                };
                let local_error = lock(ctx.engine).log_jira_upload(&job.run_id, kind).err().map(|e| {
                    eprintln!(
                        "error: uploaded to {} but the run log could not be written: {e}",
                        job.issue_key
                    );
                    e.to_string()
                });
                return Ok(Done {
                    url: Client::issue_url(&creds.site, &job.issue_key),
                    local_error,
                    left_out: left_out_labels(&run, &ctx.settings, job),
                    sent: chosen.iter().map(|f| f.name.clone()).collect(),
                    fallback: fallback_name(plan, &chosen),
                });
            }
            Err(e) if e.failure == Failure::TooLarge => plan = plan.next(),
            Err(e) => return Err(e),
        }
    }
}

/// F17-5 / F17 P2-3: the fallback, named by the report that really went.
fn fallback_name(plan: SizePlan, sent: &[&LocalFile]) -> Option<&'static str> {
    let word = sent.first().is_some_and(|f| f.id == "docx");
    match (plan, word) {
        (SizePlan::PdfOnly, false) => Some("pdfOnly"),
        (SizePlan::PdfOnly, true) => Some("wordOnly"),
        (SizePlan::PdfJpeg, false) => Some("pdfJpeg"),
        (SizePlan::PdfJpeg, true) => Some("wordJpeg"),
        _ => None,
    }
}

/// F17-5: "Fig 1.2" for each image and the name of each file row left out.
fn left_out_labels(run: &Run, s: &Settings, job: &Job) -> Vec<String> {
    let images = figures(run)
        .into_iter()
        .filter(|i| job.leave_out.contains(&i.evidence_id))
        .map(|i| format!("Fig {}", i.fig));
    let files = version_files(run, s)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| !job.files.contains(&r.id))
        .map(|r| r.name);
    images.chain(files).collect()
}

/// The queue item for a failed job.
pub(crate) fn queue_item(job: &Job, title: &str, version: u32, e: &JiraError, now_ms: i64, s: &Settings) -> QueueItem {
    QueueItem {
        kind: ItemKind::Run,
        step_id: None,
        bug_uuid: None,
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
        site: s.jira_site.clone(),
        email: s.jira_email.clone(),
        key: None,
        in_flight: false,
    }
}

/// An item's state now: `otherSite` when Settings point at another Jira
/// site or account (F17 P2-1), `needsCheck` when its run changed (J-R1 item 4).
pub(crate) fn current_state(item: &QueueItem, run: Option<&Run>, s: &Settings) -> QueueState {
    if !same_site(item, s) {
        return QueueState::OtherSite;
    }
    if item.kind == ItemKind::Bug {
        return item.state;
    }
    match run {
        Some(r) if r.report_version == item.report_version && !r.changed_since_export => item.state,
        _ => QueueState::NeedsCheck,
    }
}

pub(crate) fn save_queue(q: &Queue) {
    if let Err(e) = q.save() {
        eprintln!("warning: the Jira queue could not be saved: {e}");
    }
}

/// An interactive upload (`jira_upload`): success clears the queue item;
/// a failure is queued with its reason. F18 P2-1: the item is written (in
/// flight) before anything is sent, so a quit leaves a `stopped` item.
/// F18-4: a Stop after some files reached the issue stays as `stopped`
/// (Retry now sends the rest); a Stop before anything went leaves no item.
/// Refused with [`BUSY`] while the same run is uploading (E14).
pub(crate) async fn upload(ctx: &Ctx<'_>, job: &Job) -> Result<UploadResult, String> {
    let _guard = lock(ctx.engine).busy_guard(&job.run_id).map_err(|e| e.to_string())?;
    remember_choice(ctx, job);
    ctx.svc.cancel.reset();
    let (title, version0, now) = run_facts(ctx, &job.run_id);
    let had_item = {
        let mut q = ctx.svc.queue();
        let had = q.get(&job.run_id).map(|i| (i.state, i.reason.clone(), i.reason_code));
        let mut item = queue_item(
            job,
            &title,
            version0,
            &JiraError::new(Failure::Cancelled, "Uploading…"),
            now,
            &ctx.settings,
        );
        item.state = QueueState::Stopped;
        item.in_flight = true;
        q.upsert(item);
        save_queue(&q);
        had
    };
    let mut exported = None;
    let out = run_job(ctx, job, &ctx.svc.cancel, &mut exported).await;
    let (_, version, _) = run_facts(ctx, &job.run_id);
    let mut q = ctx.svc.queue();
    let result = match out {
        Ok(done) => {
            q.remove(&job.run_id);
            UploadResult {
                status: if done.local_error.is_some() {
                    "uploadedLocalFail"
                } else {
                    "uploaded"
                },
                reason_code: None,
                reason: done.local_error.map(|_| uploaded_local_fail(&job.issue_key)),
                issue_url: Some(done.url),
                left_out: done.left_out,
                sent: done.sent,
                fallback: done.fallback,
            }
        }
        Err(e) if e.failure == Failure::Cancelled => {
            if e.sent_files > 0 {
                q.upsert(queue_item(job, &title, version, &e, now, &ctx.settings));
            } else if let Some((state, reason, code)) = had_item {
                // Nothing went: an item that was waiting before stays as it was.
                if let Some(i) = q.get_mut(&job.run_id) {
                    i.in_flight = false;
                    (i.state, i.reason, i.reason_code) = (state, reason, code);
                }
            } else {
                q.remove(&job.run_id);
            }
            UploadResult {
                status: "cancelled",
                reason_code: Some(Failure::Cancelled),
                reason: Some(e.message),
                issue_url: None,
                left_out: Vec::new(),
                sent: Vec::new(),
                fallback: None,
            }
        }
        Err(e) => {
            q.upsert(queue_item(job, &title, version, &e, now, &ctx.settings));
            UploadResult {
                status: "queued",
                reason_code: Some(e.failure),
                reason: Some(e.message),
                issue_url: None,
                left_out: Vec::new(),
                sent: Vec::new(),
                fallback: None,
            }
        }
    };
    save_queue(&q);
    Ok(result)
}

/// The run's title, report version and the time now.
fn run_facts(ctx: &Ctx<'_>, run_id: &str) -> (String, u32, i64) {
    let eng = lock(ctx.engine);
    let run = eng.load_run(run_id).ok();
    (
        run.as_ref().map(|r| r.header.case.title.clone()).unwrap_or_default(),
        run.as_ref().map_or(0, |r| r.report_version),
        eng.now().utc_ms,
    )
}

/// F17-1: keep the confirmed left-out set for the run's next check
/// (whatever this upload ends with).
fn remember_choice(ctx: &Ctx<'_>, job: &Job) {
    let rows = lock(ctx.engine)
        .load_run(&job.run_id)
        .ok()
        .and_then(|r| version_files(&r, &ctx.settings).ok())
        .unwrap_or_default();
    let left = LeftOut {
        files: rows
            .into_iter()
            .filter(|r| !job.files.contains(&r.id))
            .map(|r| r.id)
            .collect(),
        images: job.leave_out.clone(),
    };
    ctx.svc.left_out().set(&job.run_id, left);
}

/// What a background pass sent (F18-2, F18-20: the Home toast).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SentItem {
    pub kind: ItemKind,
    pub run_id: String,
    pub title: String,
    pub issue_key: String,
}

/// One background pass: send every `queued` item whose run did not change.
/// Never opens anything; a 401 only changes the item's state. Returns how
/// many were sent.
#[cfg(test)]
pub(crate) async fn retry_queue(ctx: &Ctx<'_>) -> usize {
    retry_queue_items(ctx).await.len()
}

/// The background pass, with what it sent. F18 P2-2: each item is read
/// again from the queue under its busy guard (a Remove, Change issue key or
/// a new set during the pass wins), and a run whose privacy check is open
/// is left alone. F17 P2-1: only to the site and account it was checked for.
pub(crate) async fn retry_queue_items(ctx: &Ctx<'_>) -> Vec<SentItem> {
    let due = ctx.svc.queue().due();
    let mut sent = Vec::new();
    for snap in due {
        if !same_site(&snap, &ctx.settings) {
            continue;
        }
        if snap.kind == ItemKind::Bug {
            if super::bug::retry_item(ctx, &snap).await {
                sent.push(SentItem {
                    kind: ItemKind::Bug,
                    run_id: snap.run_id.clone(),
                    title: snap.title.clone(),
                    issue_key: snap.issue_key.clone(),
                });
            }
            continue;
        }
        // E14: a run being uploaded by hand is skipped this pass.
        let Ok(_guard) = lock(ctx.engine).busy_guard(&snap.run_id) else {
            continue;
        };
        if ctx.svc.check_open(&snap.run_id) {
            continue;
        }
        let Some(item) = ctx
            .svc
            .queue()
            .get(&snap.run_id)
            .filter(|i| i.kind == ItemKind::Run && i.state.auto_retry() && !i.in_flight && same_site(i, &ctx.settings))
            .cloned()
        else {
            continue;
        };
        let run = lock(ctx.engine).load_run(&item.run_id).ok();
        let state = current_state(&item, run.as_ref(), &ctx.settings);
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
        let cancel = Cancel::new();
        let mut exported = None;
        let out = run_job(ctx, &job, &cancel, &mut exported).await;
        let mut q = ctx.svc.queue();
        match out {
            Ok(_) => {
                q.remove(&item.run_id);
                sent.push(SentItem {
                    kind: ItemKind::Run,
                    run_id: item.run_id.clone(),
                    title: item.title.clone(),
                    issue_key: item.issue_key.clone(),
                });
            }
            Err(e) => {
                if let Some(i) = q.get_mut(&item.run_id) {
                    i.reason = e.message.clone();
                    i.reason_code = e.failure;
                    i.state = e.failure.queue_state();
                    // F18 P2-3: the job's own re-export is still the set the
                    // tester confirmed: keep the item in step with it.
                    if let Some(v) = exported {
                        i.report_version = v;
                    }
                }
            }
        }
    }
    save_queue(&ctx.svc.queue());
    sent
}

/// `verify_against_jira` answer (K3, K-R1 item 10, F15-1, F15-2, P2-3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JiraCheck {
    /// `match`, `differs`, `olderVersion`, `noRecordForVersion`, `edited`,
    /// `notFound` (no Testmate record for the run, or no such issue) or
    /// `noKey` (no issue is recorded for the run).
    pub result: &'static str,
    /// The issue that was checked ("" for `noKey`).
    pub key: String,
    /// The folder's report version.
    pub version: u32,
    /// Report versions with a trusted Testmate upload record on the issue.
    pub versions: Vec<u32>,
    /// The highest of them.
    pub latest: Option<u32>,
    /// The matched comment's author (escaped) and time, when known.
    pub author: Option<String>,
    pub created: Option<String>,
    /// The words to show, starting "Jira record:" (names escaped).
    pub line: String,
}

/// The `manifest.json SHA-256:` value in a comment's text.
fn comment_sha(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("manifest.json SHA-256:"))
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty())
}

/// The report version of a Testmate upload comment for `run_id`: it must
/// look like what Testmate writes (first line, `Report version N`, the
/// manifest hash and the marker `testmate-run:<id> vN` for the same N).
fn upload_version(text: &str, run_id: Uuid) -> Option<u32> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if !lines.first().is_some_and(|l| l.starts_with("Testmate QA Evidence:")) || comment_sha(text).is_none() {
        return None;
    }
    let v: u32 = lines
        .iter()
        .find_map(|l| l.strip_prefix("Report version "))?
        .trim()
        .parse()
        .ok()?;
    rules::has_marker(text, &rules::marker(run_id, v)).then_some(v)
}

/// `2026-12-18T09:12:00.000+0000` → `2026-12-18 09:12 +0000`.
fn jira_time(t: &str) -> String {
    let t = testmate_core::verify::escaped(t);
    match (t.get(..10), t.get(11..16)) {
        (Some(d), Some(hm)) if t.as_bytes().get(10) == Some(&b'T') => {
            let zone = t.rfind(['+', '-']).filter(|i| *i > 18).map(|i| &t[i..]).unwrap_or("");
            format!("{d} {hm} {zone}").trim_end().to_string()
        }
        _ => t,
    }
}

/// Decide the Jira result from the issue's comments (P2-3). Only comments
/// shaped like a Testmate upload comment for this run count, and only by
/// the expected author: the author of a comment this machine posted for
/// the run (`own_id`, `known_ids`), else the author of the run's earliest
/// upload comment on the issue (the first uploader). For each version the
/// earliest such comment is the record. Pure, so it is tested offline.
pub(crate) fn judge(
    key: &str,
    run_id: Uuid,
    version: u32,
    manifest_sha: &str,
    comments: &[super::client::CommentRec],
    own_id: Option<&str>,
    known_ids: &[String],
) -> JiraCheck {
    let shaped: Vec<(u32, &super::client::CommentRec)> = comments
        .iter()
        .filter_map(|c| upload_version(&c.text, run_id).map(|v| (v, c)))
        .collect();
    let own = own_id.and_then(|id| {
        shaped
            .iter()
            .find(|(v, c)| c.id == id && *v == version)
            .map(|(_, c)| *c)
    });
    let author = own
        .or_else(|| shaped.iter().find(|(_, c)| known_ids.contains(&c.id)).map(|(_, c)| *c))
        .or_else(|| shaped.first().map(|(_, c)| *c))
        .and_then(|c| c.author_id.clone());
    let trusted: Vec<(u32, &super::client::CommentRec)> = shaped
        .into_iter()
        .filter(|(_, c)| author.is_none() || c.author_id == author)
        .collect();
    let mut versions: Vec<u32> = trusted.iter().map(|(v, _)| *v).collect();
    versions.sort_unstable();
    versions.dedup();
    let latest = versions.last().copied();
    let record = own.or_else(|| trusted.iter().find(|(v, _)| *v == version).map(|(_, c)| *c));
    let who = record
        .and_then(|c| c.author_name.as_deref())
        .map(testmate_core::verify::escaped);
    let when = record.and_then(|c| c.created.as_deref()).map(jira_time);
    let posted = match (&when, &who) {
        (Some(t), Some(a)) => format!(" (posted {t} by {a})"),
        (Some(t), None) => format!(" (posted {t})"),
        (None, Some(a)) => format!(" (posted by {a})"),
        (None, None) => String::new(),
    };
    let list = versions.iter().map(|v| format!("v{v}")).collect::<Vec<_>>().join(", ");
    let (result, line) = match record {
        Some(c) if c.created.is_some() && c.updated.is_some() && c.created != c.updated => (
            "edited",
            format!("The upload record for v{version} on {key} was edited after it was posted, so it can't be trusted{posted}."),
        ),
        Some(c) if comment_sha(&c.text).as_deref() != Some(&manifest_sha.to_ascii_lowercase()) => (
            "differs",
            format!("manifest.json differs from the upload record for v{version} on {key}: the file list was changed after upload{posted}."),
        ),
        Some(_) if latest.is_some_and(|l| l > version) => (
            "olderVersion",
            format!(
                "Matches an earlier version (v{version}), not the latest (v{}) on {key}{posted}.",
                latest.unwrap_or(version)
            ),
        ),
        Some(_) => (
            "match",
            format!("manifest.json matches the upload record for v{version} on {key}{posted}."),
        ),
        None if !versions.is_empty() => (
            "noRecordForVersion",
            format!("No matching upload for this report version (v{version}) on {key}. Jira has records for {list}."),
        ),
        None => ("notFound", format!("No Testmate upload record for this run on {key}.")),
    };
    JiraCheck {
        result,
        key: key.to_string(),
        version,
        versions,
        latest,
        author: who,
        created: when,
        line: format!("Jira record: {line}"),
    }
}

/// Compare a run folder's manifest.json with the Testmate upload comment
/// of the same report version on the issue. Read-only GETs; no privacy
/// check (nothing is sent). The issue comes from
/// [`crate::commands::verify::pick_key`]: this machine's upload record of
/// that version, else `session.jsonl` from the folder only when it matches
/// the manifest (so it works on an auditor's computer, F15-2, and a
/// tamperer can't choose the issue, P2-3).
pub(crate) async fn verify_against_jira(ctx: &Ctx<'_>, folder: &Path) -> Result<JiraCheck, String> {
    use crate::commands::verify::{folder_jira_key, pick_key, read_manifest};
    use testmate_core::verify::{escaped, parse_manifest, VerifyError};
    let file = read_manifest(folder)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| VerifyError::NotARun(escaped(&folder.display().to_string())).to_string())?;
    let m: Manifest = parse_manifest(&file.text).map_err(|e| e.to_string())?;
    let creds = ctx.svc.creds(&ctx.settings, today()).map_err(|e| e.message)?;
    let local = lock(ctx.engine).load_run(&m.run_id.to_string()).ok();
    let Some(pick) = pick_key(local.as_ref(), m.report_version, folder_jira_key(folder)) else {
        return Ok(JiraCheck {
            result: "noKey",
            key: String::new(),
            version: m.report_version,
            versions: Vec::new(),
            latest: None,
            author: None,
            created: None,
            line: "Jira record: No Jira issue is recorded for this run, so there is nothing to compare.".into(),
        });
    };
    let c = ctx.svc.client(&creds).await.map_err(|e| e.message)?;
    let comments = match c.comment_records(&pick.key).await {
        Ok(cs) => cs,
        Err(e) if e.failure == Failure::NotFound => {
            return Ok(JiraCheck {
                result: "notFound",
                line: format!("Jira record: {} was not found in Jira, or you can't see it.", pick.key),
                key: pick.key,
                version: m.report_version,
                versions: Vec::new(),
                latest: None,
                author: None,
                created: None,
            })
        }
        Err(e) => return Err(e.message),
    };
    Ok(judge(
        &pick.key,
        m.run_id,
        m.report_version,
        &file.sha256,
        &comments,
        pick.comment_id.as_deref(),
        &pick.known_ids,
    ))
}

#[cfg(test)]
#[path = "flow_tests.rs"]
pub(crate) mod tests;
