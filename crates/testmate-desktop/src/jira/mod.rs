//! Jira Cloud upload (PRD M9, M10; spec J, J-R1, J-R2).
//!
//! - [`token`]: the API token in the OS keychain.
//! - [`client`]: the REST calls, 429 back-off, address checks.
//! - [`queue`]: the "Not uploaded" queue file.
//! - [`push`]: the idempotent send of one file set and its comment.
//! - [`flow`]: prepare, upload, fallbacks and the background retry.
//! - [`commands`]: the Tauri commands.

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

/// Progress callback: (file name, bytes done, bytes of the file).
pub(crate) type Progress<'a> = &'a (dyn Fn(&str, usize, usize) + Sync);

fn cancelled() -> JiraError {
    JiraError::new(
        Failure::Cancelled,
        "Upload cancelled. Files already sent stay on the issue.",
    )
}

/// Send `files` and the comment to `key`, idempotently (spec J2 step 2,
/// J-R1 item 6): files already on the issue with the same name and size are
/// skipped, and so is the comment when one already holds the marker of this
/// report version. Cancel stops before the next request.
pub(crate) async fn push(
    c: &Client,
    key: &str,
    files: &[&LocalFile],
    comment: &CommentInput,
    cancel: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Pushed, JiraError> {
    let remote = c.attachments(key).await?;
    let mut out = Pushed::default();
    for f in files {
        let len = f.bytes.len();
        if let Some(r) = rules::already_attached(&f.name, len as u64, &remote) {
            out.attachment_ids.push(r.id.clone());
        } else {
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            progress(&f.name, 0, len);
            out.attachment_ids.extend(c.attach(key, &f.name, &f.bytes).await?);
            out.sent.push(f.name.clone());
        }
        progress(&f.name, len, len);
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(cancelled());
    }
    let marker = rules::marker(comment.run_id, comment.version);
    let comments = c.comments(key).await?;
    match rules::existing_comment(&comments, &marker) {
        Some(id) => out.comment_id = id.to_string(),
        None => {
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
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
