//! Jira upload rules that need no network (spec J, J-R1, J-R2): the site
//! address check, the run marker, the ADF comment, idempotency, 429
//! back-off, the size fallback order and how a failure is queued. The
//! desktop app does the HTTP; the browser edition can reuse all of this.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

/// Log bug and Link bug rules (spec K4).
#[path = "jira_bug.rs"]
pub mod bug;

/// Most tries of one request when Jira answers 429 (spec J2).
pub const MAX_TRIES: u32 = 3;
/// A `Retry-After` longer than this is not waited for: the item is queued.
pub const MAX_WAIT_MS: u64 = 60_000;
/// Upper bound of the random extra wait after `Retry-After`.
pub const MAX_JITTER_MS: u64 = 1_000;
/// The scoped-token gateway (J-R1 item 3); the cloudId follows.
pub const GATEWAY: &str = "https://api.atlassian.com/ex/jira/";
/// The message queued when nothing fits.
pub const TOO_LARGE: &str = "Too large for this Jira site.";

// ---------------------------------------------------------------- site

/// Check a site address: `https://<host>` with no path, user info, port,
/// query or fragment (J-R1 item 2). Returns the clean `https://host`.
pub fn clean_site(raw: &str) -> Result<String, String> {
    let s = raw.trim().trim_end_matches('/');
    let Some(rest) = s.strip_prefix("https://") else {
        return Err("Use an https:// address, for example https://your-site.atlassian.net.".into());
    };
    if rest.is_empty() {
        return Err("Enter the site name after https://.".into());
    }
    if rest.contains(['/', '?', '#', '\\']) {
        return Err("Enter only the site address, without a path.".into());
    }
    if rest.contains('@') {
        return Err("Remove the user name from the address.".into());
    }
    if rest.contains(':') {
        return Err("Remove the port from the address.".into());
    }
    let ok = rest
        .split('.')
        .all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    if !ok {
        return Err("This is not a valid site address.".into());
    }
    Ok(format!("https://{}", rest.to_ascii_lowercase()))
}

/// The host part of a clean site.
pub fn site_host(site: &str) -> &str {
    site.strip_prefix("https://").unwrap_or(site)
}

/// Addresses the token must never go to: loopback, private, link-local,
/// unspecified and similar (J-R1 item 2).
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])) // carrier-grade NAT
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_blocked_ip(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (first & 0xfe00) == 0xfc00 // unique local
                || (first & 0xffc0) == 0xfe80 // link-local
        }
    }
}

// ---------------------------------------------------------------- marker

/// The run marker for one report version: `testmate-run:<uuid> v<N>`.
pub fn marker(run_id: Uuid, version: u32) -> String {
    format!("testmate-run:{run_id} v{version}")
}

/// True when `text` holds `marker` as a whole token (`v1` does not match `v12`).
pub fn has_marker(text: &str, marker: &str) -> bool {
    text.match_indices(marker).any(|(i, m)| {
        text[i + m.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

/// A comment's text: its ADF text nodes joined (J-R2 item 11). Paragraphs
/// are separated by a newline, so a marker split across nodes of one
/// paragraph still matches.
pub fn adf_text(v: &Value) -> String {
    fn walk(v: &Value, out: &mut String) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(t)) = m.get("text") {
                    out.push_str(t);
                }
                if let Some(c) = m.get("content") {
                    walk(c, out);
                }
                if m.get("type").and_then(Value::as_str) == Some("paragraph") {
                    out.push('\n');
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::String(s) => out.push_str(s),
            _ => {}
        }
    }
    let mut out = String::new();
    walk(v, &mut out);
    out
}

// ---------------------------------------------------------------- comment

/// What the upload comment says (spec J2 step 4).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommentInput {
    pub run_id: Uuid,
    pub version: u32,
    pub title: String,
    pub overall: String,
    /// `("Pass", 3)`, in Glossary order.
    pub counts: Vec<(String, usize)>,
    /// Failed steps per severity, most severe first, zero counts left out:
    /// `("Critical", 1)` (F10-16).
    pub severities: Vec<(String, usize)>,
    pub tester: String,
    pub date: String,
    pub os: String,
    pub app_version: String,
    /// F16 P2-2: build under test, base URL and browser, when known.
    pub build: String,
    pub base_url: String,
    pub browser: String,
    /// F16-5: the readable earlier run this one retests ("the run of 18 Dec
    /// 2026, 14:05 (Failed) · run ID …"); empty when it is not a retest.
    pub retest_of: String,
    pub files: Vec<String>,
    pub manifest_sha256: String,
    /// The report version this upload replaces, if an earlier one was uploaded.
    pub replaces: Option<u32>,
    /// Images left out at the privacy check.
    pub left_out: usize,
}

fn para(text: &str) -> Option<Value> {
    let t = text.trim();
    (!t.is_empty()).then(|| json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}))
}

/// The ADF document `{type:"doc",version:1,content:[paragraph…]}`, with no
/// empty text nodes (J-R1 item 12).
pub fn build_comment(c: &CommentInput) -> Value {
    let counts: Vec<String> = c.counts.iter().map(|(s, n)| format!("{s} {n}")).collect();
    let mut lines = vec![
        format!("Testmate QA Evidence: {} · {}", c.overall, c.title),
        format!("Steps: {}", counts.join(", ")),
    ];
    if !c.severities.is_empty() {
        let sev: Vec<String> = c.severities.iter().map(|(s, n)| format!("{s} {n}")).collect();
        lines.push(format!("Fail severity: {}", sev.join(", ")));
    }
    if !c.retest_of.trim().is_empty() {
        lines.push(format!("Retest of {}", c.retest_of.trim()));
    }
    lines.push(format!("Tester: {} · {}", c.tester, c.date));
    lines.push(format!("Environment: {} · Testmate {}", c.os, c.app_version));
    for (label, v) in [("Build", &c.build), ("Base URL", &c.base_url), ("Browser", &c.browser)] {
        if !v.trim().is_empty() {
            lines.push(format!("{label}: {}", v.trim()));
        }
    }
    lines.push(format!("Report version {}", c.version));
    if let Some(r) = c.replaces {
        lines.push(format!("Replaces report version {r} (earlier files are kept)."));
    }
    if c.left_out > 0 {
        let s = if c.left_out == 1 { "" } else { "s" };
        lines.push(format!("{} image{s} removed before upload.", c.left_out));
    }
    if !c.files.is_empty() {
        lines.push(format!("Files: {}", c.files.join(", ")));
    }
    if !c.manifest_sha256.is_empty() {
        lines.push(format!("manifest.json SHA-256: {}", c.manifest_sha256));
    }
    lines.push(marker(c.run_id, c.version));
    let content: Vec<Value> = lines.iter().filter_map(|l| para(l)).collect();
    json!({"type": "doc", "version": 1, "content": content})
}

/// The comment POST body: `{ "body": <ADF doc> }` (J-R2 item 11).
pub fn comment_body(c: &CommentInput) -> Value {
    json!({ "body": build_comment(c) })
}

// ---------------------------------------------------------------- idempotency

/// A file already on the issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFile {
    pub id: String,
    pub name: String,
    pub size: u64,
}

/// The remote attachment that is the same file (name and size match), if any.
pub fn already_attached<'a>(name: &str, size: u64, remote: &'a [RemoteFile]) -> Option<&'a RemoteFile> {
    remote.iter().find(|r| r.name == name && r.size == size)
}

/// The ID of a comment (id, joined text) that already carries `marker`.
pub fn existing_comment<'a>(comments: &'a [(String, String)], marker: &str) -> Option<&'a str> {
    comments
        .iter()
        .find(|(_, text)| has_marker(text, marker))
        .map(|(id, _)| id.as_str())
}

// ---------------------------------------------------------------- failures

/// Why an upload did not finish: the contract's `reasonCode` (J-R2 item 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    /// No connection, a timeout or another unexpected answer.
    Network,
    /// F18-5: Jira answered 5xx (it was reached, but had a problem).
    Server,
    /// F18 P2-5: another 4xx (400, 409, 422…): Jira refused the request, so
    /// sending it again unchanged can't help.
    Rejected,
    RateLimited,
    /// 401 or an expired token.
    Auth,
    Forbidden,
    NotFound,
    TooLarge,
    AttachmentsOff,
    Cancelled,
}

impl Failure {
    /// The failure for an HTTP status that is not a success.
    pub fn from_status(code: u16) -> Failure {
        match code {
            401 => Failure::Auth,
            403 => Failure::Forbidden,
            404 => Failure::NotFound,
            413 => Failure::TooLarge,
            429 => Failure::RateLimited,
            500..=599 => Failure::Server,
            400..=499 => Failure::Rejected,
            _ => Failure::Network,
        }
    }

    /// The queue state an item gets after this failure (J-R1 item 7, J-R2 item 4).
    pub fn queue_state(self) -> QueueState {
        match self {
            Failure::Network | Failure::Server | Failure::RateLimited => QueueState::Queued,
            Failure::Cancelled => QueueState::Stopped,
            Failure::Auth => QueueState::Reconnect,
            Failure::Forbidden
            | Failure::NotFound
            | Failure::TooLarge
            | Failure::AttachmentsOff
            | Failure::Rejected => QueueState::NeedsAction,
        }
    }
}

/// A queue item's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueState {
    /// Retried by itself when the network is back.
    Queued,
    /// The run changed (new export) since the check: Retry now checks again.
    NeedsCheck,
    /// Sign-in failed or the token expired: fix Settings → Jira first.
    Reconnect,
    /// 403, 404, 413 or attachments off: Retry now, Change issue key, Remove.
    NeedsAction,
    /// F18-4: the tester stopped an upload after some files were sent;
    /// never retried by itself (Retry now sends the rest).
    Stopped,
    /// P2-1 (F17): checked for another Jira site or account than the one in
    /// Settings now; never sent by itself. Computed, never stored.
    OtherSite,
}

impl QueueState {
    /// Only `Queued` items are retried in the background.
    pub fn auto_retry(self) -> bool {
        self == QueueState::Queued
    }
}

/// After a 429 on try `attempt` (1-based): the wait in ms before the next
/// try, or `None` to stop and queue. `jitter_ms` is random in 0..=1000.
pub fn retry_wait(attempt: u32, retry_after_s: Option<u64>, jitter_ms: u64) -> Option<u64> {
    if attempt >= MAX_TRIES {
        return None;
    }
    let base = retry_after_s.unwrap_or(1 << attempt).saturating_mul(1000);
    if base > MAX_WAIT_MS {
        return None;
    }
    Some(base + jitter_ms.min(MAX_JITTER_MS))
}

/// What to send when a file is too large for the site (spec J2, 413).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SizePlan {
    /// The files confirmed in the privacy check.
    AsChosen,
    /// The PDF report only (the Word report when PDF is off).
    PdfOnly,
    /// The PDF only, with its images as JPEG (a new report version).
    PdfJpeg,
    /// Nothing fits: queue with "Too large for this Jira site".
    TooLarge,
}

impl SizePlan {
    /// The next, smaller plan.
    pub fn next(self) -> SizePlan {
        match self {
            SizePlan::AsChosen => SizePlan::PdfOnly,
            SizePlan::PdfOnly => SizePlan::PdfJpeg,
            SizePlan::PdfJpeg | SizePlan::TooLarge => SizePlan::TooLarge,
        }
    }
}

/// True when every size fits a known limit (`None` = limit unknown, J-R2 item 5).
pub fn fits(sizes: &[u64], limit: Option<u64>) -> bool {
    limit.is_none_or(|l| sizes.iter().all(|s| *s <= l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_must_be_https_host_only() {
        assert_eq!(
            clean_site(" https://Acme.atlassian.net/ ").unwrap(),
            "https://acme.atlassian.net"
        );
        for bad in [
            "http://acme.atlassian.net",
            "acme.atlassian.net",
            "https://",
            "https://acme.atlassian.net/jira",
            "https://me@acme.atlassian.net",
            "https://acme.atlassian.net:8443",
            "https://acme..net",
            "https://acme.net?x=1",
        ] {
            assert!(clean_site(bad).is_err(), "{bad}");
        }
        assert_eq!(site_host("https://acme.atlassian.net"), "acme.atlassian.net");
    }

    #[test]
    fn private_addresses_are_blocked() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_blocked_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["104.192.136.1", "2606:4700::1"] {
            assert!(!is_blocked_ip(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn marker_matches_whole_version_only() {
        let id = Uuid::nil();
        let m1 = marker(id, 1);
        assert_eq!(m1, format!("testmate-run:{id} v1"));
        assert!(has_marker(&format!("x {m1}"), &m1));
        assert!(has_marker(&format!("{m1}."), &m1));
        assert!(!has_marker(&marker(id, 12), &m1), "v1 is not v12");
        assert!(!has_marker("nothing", &m1));
    }

    #[test]
    fn marker_split_across_text_nodes_is_found() {
        let m = marker(Uuid::nil(), 3);
        let (a, b) = m.split_at(10);
        let doc = json!({"type":"doc","version":1,"content":[
            {"type":"paragraph","content":[{"type":"text","text":"hello"}]},
            {"type":"paragraph","content":[{"type":"text","text":a},{"type":"text","text":b}]}
        ]});
        assert!(has_marker(&adf_text(&doc), &m));
    }

    #[test]
    fn adf_comment_has_marker_and_no_empty_text() {
        let c = CommentInput {
            run_id: Uuid::nil(),
            version: 2,
            title: "Checkout".into(),
            overall: "Failed".into(),
            counts: vec![("Pass".into(), 3), ("Fail".into(), 1)],
            severities: vec![("Major".into(), 1)],
            tester: "Ana".into(),
            date: "19 Dec 2026".into(),
            os: "macOS 15".into(),
            app_version: "0.1.0".into(),
            build: "2026.12.18-rc1".into(),
            base_url: "https://demo.store.test".into(),
            browser: "Chrome 131".into(),
            retest_of: "the run of 18 Dec 2026, 14:05 (Failed) · run ID 1".into(),
            files: vec!["a_v2.pdf".into()],
            manifest_sha256: "ab".repeat(32),
            replaces: Some(1),
            left_out: 1,
        };
        let body = comment_body(&c);
        let doc = &body["body"];
        assert_eq!(doc["type"], "doc");
        assert_eq!(doc["version"], 1);
        for p in doc["content"].as_array().unwrap() {
            assert_eq!(p["type"], "paragraph");
            assert!(!p["content"][0]["text"].as_str().unwrap().trim().is_empty());
        }
        let text = adf_text(doc);
        assert!(text.contains("Pass 3, Fail 1"), "{text}");
        // F10-16: the Fail severity line, and none when nothing has one.
        assert!(text.contains("Fail severity: Major 1"), "{text}");
        assert!(!adf_text(&build_comment(&CommentInput::default())).contains("severity"));
        assert!(text.contains("Replaces report version 1"), "{text}");
        // F16 P2-2: build, base URL and browser lines.
        for l in [
            "Build: 2026.12.18-rc1",
            "Base URL: https://demo.store.test",
            "Browser: Chrome 131",
        ] {
            assert!(text.contains(l), "{l} in {text}");
        }
        // F16-5: the retest line, and none for a first run.
        assert!(
            text.contains("Retest of the run of 18 Dec 2026, 14:05 (Failed)"),
            "{text}"
        );
        assert!(!adf_text(&build_comment(&CommentInput::default())).contains("Retest"));
        assert!(text.contains("1 image removed before upload"), "{text}");
        assert!(text.contains("a_v2.pdf") && text.contains(&"ab".repeat(32)));
        assert!(has_marker(&text, &marker(Uuid::nil(), 2)));
        let bare = build_comment(&CommentInput::default());
        for p in bare["content"].as_array().unwrap() {
            assert!(!p["content"][0]["text"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn idempotency_decisions() {
        let remote = vec![RemoteFile {
            id: "10".into(),
            name: "r_v1.pdf".into(),
            size: 100,
        }];
        assert_eq!(
            already_attached("r_v1.pdf", 100, &remote).map(|r| r.id.as_str()),
            Some("10")
        );
        assert!(already_attached("r_v1.pdf", 101, &remote).is_none(), "size differs");
        assert!(already_attached("r_v2.pdf", 100, &remote).is_none());
        let m = marker(Uuid::nil(), 1);
        let comments = vec![
            ("1".to_string(), "hello".to_string()),
            ("2".to_string(), format!("… {m}")),
        ];
        assert_eq!(existing_comment(&comments, &m), Some("2"));
        assert_eq!(existing_comment(&comments, &marker(Uuid::nil(), 2)), None);
    }

    #[test]
    fn retry_waits_then_gives_up() {
        assert_eq!(retry_wait(1, Some(2), 300), Some(2_300));
        assert_eq!(retry_wait(2, Some(0), 5_000), Some(1_000), "jitter is capped");
        assert_eq!(retry_wait(1, None, 0), Some(2_000), "no header: back off");
        assert_eq!(retry_wait(3, Some(1), 0), None, "at most 3 tries");
        assert_eq!(retry_wait(1, Some(120), 0), None, "too long: queue");
    }

    #[test]
    fn size_fallback_order_413() {
        let mut p = SizePlan::AsChosen;
        let mut seen = vec![p];
        while p != SizePlan::TooLarge {
            p = p.next();
            seen.push(p);
        }
        assert_eq!(
            seen,
            [
                SizePlan::AsChosen,
                SizePlan::PdfOnly,
                SizePlan::PdfJpeg,
                SizePlan::TooLarge
            ]
        );
        assert!(fits(&[10, 20], None), "unknown limit");
        assert!(fits(&[10, 20], Some(20)));
        assert!(!fits(&[10, 21], Some(20)));
    }

    #[test]
    fn failures_map_to_queue_states() {
        assert_eq!(Failure::from_status(401).queue_state(), QueueState::Reconnect);
        for code in [403, 404, 413] {
            assert_eq!(
                Failure::from_status(code).queue_state(),
                QueueState::NeedsAction,
                "{code}"
            );
        }
        assert_eq!(Failure::AttachmentsOff.queue_state(), QueueState::NeedsAction);
        assert_eq!(Failure::from_status(429).queue_state(), QueueState::Queued);
        assert_eq!(
            Failure::from_status(503),
            Failure::Server,
            "F18-5: 5xx is not 'can't reach'"
        );
        assert_eq!(Failure::from_status(503).queue_state(), QueueState::Queued);
        assert_eq!(Failure::Cancelled.queue_state(), QueueState::Stopped, "F18-4");
        assert!(
            !Failure::Cancelled.queue_state().auto_retry(),
            "F18 P2-1: a Stop is never re-sent by itself"
        );
        // F18 P2-5 ★: other 4xx answers are not retried forever as "can't reach".
        for code in [400, 409, 415, 422] {
            assert_eq!(Failure::from_status(code), Failure::Rejected, "{code}");
            assert_eq!(
                Failure::from_status(code).queue_state(),
                QueueState::NeedsAction,
                "{code}"
            );
        }
        assert!(TOO_LARGE.ends_with('.'), "F18-5: a full stop");
        assert_eq!(
            serde_json::to_value(Failure::AttachmentsOff).unwrap(),
            json!("attachmentsOff")
        );
        assert!(QueueState::Queued.auto_retry());
        for s in [
            QueueState::NeedsAction,
            QueueState::NeedsCheck,
            QueueState::Reconnect,
            QueueState::Stopped,
            QueueState::OtherSite,
        ] {
            assert!(!s.auto_retry());
        }
    }
}
