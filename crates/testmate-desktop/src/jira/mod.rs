//! Jira Cloud upload (PRD M9, M10; spec J, J-R1, J-R2).
//!
//! - [`token`]: the API token in the OS keychain.
//! - [`client`]: the REST calls, 429 back-off, address checks.
//! - [`queue`]: the "Not uploaded" queue file.
//! - [`push`]: the idempotent send of one file set and its comment.
//! - [`flow`]: prepare, upload, fallbacks and the background retry.
//! - [`bug`]: Log bug and Link bug from a failed step (spec K4).
//! - [`commands`]: the Tauri commands.

pub(crate) mod bug;
pub(crate) mod client;
pub(crate) mod commands;
pub(crate) mod flow;
pub(crate) mod queue;
pub(crate) mod token;

use std::sync::atomic::{AtomicBool, Ordering};

use testmate_core::jira::{self as rules, CommentInput, Failure, SizePlan};

pub(crate) use client::{Client, JiraError};

/// Install ring as the rustls crypto provider once (reqwest is built
/// without a provider so no C toolchain is needed beyond ring).
pub(crate) fn install_tls() {
    // ring's provider has no post-quantum key exchange (hence the
    // deprecation); aws-lc-rs would need cmake and NASM on Windows CI.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.install_default();
}

/// One file to attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalFile {
    /// `docx`, `pdf`, `zip`, or the relative path of an API or console file.
    pub id: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What a push sent or found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Pushed {
    /// Every attachment of this file set (new or already there).
    pub attachment_ids: Vec<String>,
    pub comment_id: String,
    /// Names actually sent now (not found on the issue).
    pub sent: Vec<String>,
    pub comment_added: bool,
}

/// The files a size plan sends: all, or just the report (PDF, else Word).
pub(crate) fn plan_files(plan: SizePlan, files: &[LocalFile]) -> Vec<&LocalFile> {
    match plan {
        SizePlan::AsChosen => files.iter().collect(),
        SizePlan::PdfOnly | SizePlan::PdfJpeg => files
            .iter()
            .find(|f| f.id == "pdf")
            .or_else(|| files.iter().find(|f| f.id == "docx"))
            .into_iter()
            .collect(),
        SizePlan::TooLarge => Vec::new(),
    }
}

/// Progress callback: (file name, bytes done, bytes of the file). F18-12:
/// `total == 0 && done > 0` means "Jira is busy; the next try is in `done`
/// seconds" (a 429 back-off) for that file.
pub(crate) type Progress<'a> = &'a (dyn Fn(&str, usize, usize) + Sync);

/// F18-12/F18-13: one job's Stop. The interactive upload and each background
/// pass have their own, so neither can lose or take the other's Stop, and a
/// Stop interrupts a request in flight (and a 429 wait) at once.
#[derive(Debug, Default)]
pub(crate) struct Cancel {
    flag: AtomicBool,
    notify: tokio::sync::Notify,
}

impl Cancel {
    pub(crate) fn new() -> Cancel {
        Cancel::default()
    }

    pub(crate) fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub(crate) fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }

    pub(crate) fn is_set(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Resolves once Stop was asked for (at once if it already was).
    pub(crate) async fn cancelled(&self) {
        let n = self.notify.notified();
        tokio::pin!(n);
        n.as_mut().enable();
        if self.is_set() {
            return;
        }
        n.await;
    }
}

/// F18-3: what a Stop left behind, in words.
pub(crate) fn stopped_text(on_issue: usize, total: usize, key: &str) -> String {
    match on_issue {
        0 => "Upload stopped. Nothing was sent.".to_string(),
        n if n >= total => {
            format!("Upload stopped. All {total} files are on {key}, but no comment was added. Retry now adds it.")
        }
        1 => format!("Upload stopped. 1 of {total} files is on {key}; no comment was added. Retry now sends the rest."),
        n => format!(
            "Upload stopped. {n} of {total} files are on {key}; no comment was added. Retry now sends the rest."
        ),
    }
}

fn cancelled(on_issue: usize, total: usize, key: &str) -> JiraError {
    let mut e = JiraError::new(Failure::Cancelled, stopped_text(on_issue, total, key));
    e.sent_files = on_issue;
    e
}

/// Run `f` unless Stop comes first; while it waits on a 429, report the wait.
async fn step<T>(
    c: &Client,
    cancel: &Cancel,
    stop: impl FnOnce() -> JiraError,
    wait_for: &str,
    progress: Progress<'_>,
    f: impl std::future::Future<Output = Result<T, JiraError>>,
) -> Result<T, JiraError> {
    tokio::pin!(f);
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
    let mut shown = 0;
    loop {
        tokio::select! {
            r = &mut f => return r,
            () = cancel.cancelled() => return Err(stop()),
            _ = tick.tick() => {
                let w = c.waiting_s();
                if w != shown {
                    shown = w;
                    if w > 0 {
                        progress(wait_for, w as usize, 0);
                    }
                }
            }
        }
    }
}

/// Send `files` and the comment to `key`, idempotently (spec J2 step 2,
/// J-R1 item 6): files already on the issue with the same name and size are
/// skipped, and so is the comment when one already holds the marker of this
/// report version. Stop ends the request in flight at once (a dropped file
/// is sent again on the next try; one that landed is skipped then).
pub(crate) async fn push(
    c: &Client,
    key: &str,
    files: &[&LocalFile],
    comment: &CommentInput,
    cancel: &Cancel,
    progress: Progress<'_>,
) -> Result<Pushed, JiraError> {
    let total = files.len();
    let remote = step(c, cancel, || cancelled(0, total, key), "", progress, c.attachments(key)).await?;
    let mut out = Pushed::default();
    let mut on_issue = 0;
    for f in files {
        let len = f.bytes.len();
        if let Some(r) = rules::already_attached(&f.name, len as u64, &remote) {
            out.attachment_ids.push(r.id.clone());
        } else {
            if cancel.is_set() {
                return Err(cancelled(on_issue, total, key));
            }
            progress(&f.name, 0, len);
            let done = on_issue;
            let ids = step(
                c,
                cancel,
                || cancelled(done, total, key),
                &f.name,
                progress,
                c.attach(key, &f.name, &f.bytes),
            )
            .await?;
            out.attachment_ids.extend(ids);
            out.sent.push(f.name.clone());
        }
        on_issue += 1;
        progress(&f.name, len, len);
    }
    if cancel.is_set() {
        return Err(cancelled(on_issue, total, key));
    }
    let marker = rules::marker(comment.run_id, comment.version);
    let comments = step(
        c,
        cancel,
        || cancelled(on_issue, total, key),
        "",
        progress,
        c.comments(key),
    )
    .await?;
    match rules::existing_comment(&comments, &marker) {
        Some(id) => out.comment_id = id.to_string(),
        None => {
            if cancel.is_set() {
                return Err(cancelled(on_issue, total, key));
            }
            out.comment_id = c.add_comment(key, &rules::comment_body(comment)).await?;
            out.comment_added = true;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;
