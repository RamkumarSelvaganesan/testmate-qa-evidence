//! API and console evidence from the browser extension (PRD S7, spec I3–I4):
//! the per-run ring buffers and the search behind the Fail panel's
//! "API calls" tab. Everything here is already masked by the extension.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Calls kept per run (I3).
pub const MAX_CALLS: usize = 500;
/// Bytes of call JSON kept per run (I3).
pub const MAX_CALL_BYTES: usize = 50 * 1024 * 1024;
/// Console entries kept per run.
pub const MAX_CONSOLE: usize = 2000;
/// Bytes of console text kept per run.
pub const MAX_CONSOLE_BYTES: usize = 8 * 1024 * 1024;
/// "Failed in the last minute" window for the default list (I4).
pub const RECENT_FAILED_MS: i64 = 60_000;
/// Calls shown after the recent failures when nothing is searched (I4).
pub const RECENT_COUNT: usize = 5;

/// A bounded first-in-first-out buffer by count and bytes. The oldest items
/// go first, and the number dropped is kept.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    items: VecDeque<(T, usize)>,
    max_items: usize,
    max_bytes: usize,
    bytes: usize,
    dropped: usize,
}

impl<T> Ring<T> {
    pub fn new(max_items: usize, max_bytes: usize) -> Self {
        Ring {
            items: VecDeque::new(),
            max_items,
            max_bytes,
            bytes: 0,
            dropped: 0,
        }
    }

    /// Add an item of `size` bytes, dropping the oldest to make room. An item
    /// larger than the whole budget is dropped at once.
    pub fn push(&mut self, item: T, size: usize) {
        if size > self.max_bytes {
            self.dropped += 1;
            return;
        }
        while self.items.len() >= self.max_items || self.bytes + size > self.max_bytes {
            match self.items.pop_front() {
                Some((_, s)) => {
                    self.bytes -= s;
                    self.dropped += 1;
                }
                None => break,
            }
        }
        self.bytes += size;
        self.items.push_back((item, size));
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.items.iter().map(|(t, _)| t)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Items dropped to stay within the limits.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

/// The fields of a call the app reads (`extension/PROTOCOL.md`, Call).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallHead {
    pub id: String,
    #[serde(default)]
    pub tab_id: Option<i64>,
    #[serde(default)]
    pub resource_type: String,
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub status: u16,
    #[serde(default)]
    pub error: Option<String>,
    /// Browser clock, ms since the Unix epoch.
    pub started_at: i64,
    #[serde(default)]
    pub duration_ms: Option<f64>,
}

/// One call in the buffer: what the list shows, the app-clock time, and
/// the masked JSON exactly as the extension sent it.
#[derive(Debug, Clone, PartialEq)]
pub struct CallRecord {
    pub head: CallHead,
    /// `started_at` moved to the app's clock (browser clock offset applied).
    pub at_ms: i64,
    pub json: String,
}

impl CallRecord {
    /// Read one call; `offset_ms` = app clock − browser clock.
    pub fn parse(value: &serde_json::Value, offset_ms: i64) -> Option<CallRecord> {
        let head: CallHead = serde_json::from_value(value.clone()).ok()?;
        Some(CallRecord {
            at_ms: head.started_at.saturating_add(offset_ms),
            head,
            json: value.to_string(),
        })
    }

    /// Status ≥ 400, no response, or a network error (I4).
    pub fn failed(&self) -> bool {
        self.head.status >= 400 || self.head.error.is_some() || self.head.status == 0
    }

    /// The URL without query or fragment, for grouping polls ("×14").
    pub fn path(&self) -> &str {
        let u = self.head.url.as_str();
        let end = u.find(['?', '#']).unwrap_or(u.len());
        &u[..end]
    }

    fn matches(&self, q: &Query) -> bool {
        q.terms.iter().all(|t| match t {
            Term::Status(s) => self.head.status == *s,
            Term::Class(c) => self.head.status / 100 == u16::from(*c),
            Term::Text(t) => {
                self.head.method.eq_ignore_ascii_case(t)
                    || self.head.url.to_lowercase().contains(t)
                    || self.json.to_lowercase().contains(t)
            }
        })
    }
}

/// One console entry (errors and warnings only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleEntry {
    #[serde(default)]
    pub tab_id: Option<i64>,
    pub level: String,
    #[serde(default)]
    pub source: String,
    pub text: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub line: Option<i64>,
    /// Browser clock, ms since the Unix epoch.
    pub at: i64,
    /// `{runId}/console/{n}`, unique within the run (extension 0.1.2, F11-7).
    #[serde(default)]
    pub id: Option<String>,
    /// The extension's pre-tick for the include choice: errors yes, warnings no.
    #[serde(default)]
    pub suggested: Option<bool>,
}

/// A console entry with its app-clock time.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleRecord {
    pub entry: ConsoleEntry,
    pub at_ms: i64,
}

impl ConsoleRecord {
    pub fn parse(value: &serde_json::Value, offset_ms: i64) -> Option<ConsoleRecord> {
        let entry: ConsoleEntry = serde_json::from_value(value.clone()).ok()?;
        Some(ConsoleRecord {
            at_ms: entry.at.saturating_add(offset_ms),
            entry,
        })
    }

    /// Bytes counted against the buffer.
    pub fn size(&self) -> usize {
        self.entry.text.len() + self.entry.url.as_ref().map_or(0, String::len) + 64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Term {
    Status(u16),
    /// `4xx` → 4
    Class(u8),
    Text(String),
}

/// A parsed search: every word must match (URL, method, status, `4xx`, body).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    terms: Vec<Term>,
}

impl Query {
    pub fn parse(q: &str) -> Query {
        let terms = q
            .split_whitespace()
            .map(|w| {
                let lw = w.to_lowercase();
                let b = lw.as_bytes();
                if b.len() == 3 && b.iter().all(u8::is_ascii_digit) {
                    lw.parse().map_or(Term::Text(lw.clone()), Term::Status)
                } else if b.len() == 3 && b[0].is_ascii_digit() && &b[1..] == b"xx" {
                    Term::Class(b[0] - b'0')
                } else {
                    Term::Text(lw)
                }
            })
            .collect();
        Query { terms }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }
}

/// The calls the API tab lists, newest first. With no search: failed calls
/// from the last 60 s, then the 5 most recent others (I4). With a search:
/// every match in the buffer.
pub fn select<'a>(ring: &'a Ring<CallRecord>, query: &str, now_ms: i64) -> Vec<&'a CallRecord> {
    let q = Query::parse(query);
    if !q.is_empty() {
        return ring.iter().rev().filter(|c| c.matches(&q)).collect();
    }
    let mut out: Vec<&CallRecord> = ring
        .iter()
        .rev()
        .filter(|c| c.failed() && now_ms - c.at_ms <= RECENT_FAILED_MS)
        .collect();
    let recent: Vec<&CallRecord> = ring
        .iter()
        .rev()
        .filter(|c| !out.iter().any(|o| o.head.id == c.head.id))
        .take(RECENT_COUNT)
        .collect();
    out.extend(recent);
    out
}

/// Console entries in `[from, to]` (app clock), oldest first.
/// The entries the tester ticked in the Fail panel (F11-7), in buffer order.
pub fn console_picked<'a>(ring: &'a Ring<ConsoleRecord>, ids: &[String]) -> Vec<&'a ConsoleRecord> {
    ring.iter()
        .filter(|c| c.entry.id.as_ref().is_some_and(|id| ids.contains(id)))
        .collect()
}

pub fn console_window(ring: &Ring<ConsoleRecord>, from_ms: i64, to_ms: i64) -> Vec<&ConsoleRecord> {
    ring.iter().filter(|c| c.at_ms >= from_ms && c.at_ms <= to_ms).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(id: &str, method: &str, url: &str, status: u16, at: i64) -> CallRecord {
        CallRecord::parse(
            &json!({ "id": id, "tabId": 1, "resourceType": "Fetch", "method": method, "url": url,
                     "status": status, "error": null, "startedAt": at, "durationMs": 12,
                     "response": { "body": format!("reply-{id}-x") } }),
            0,
        )
        .unwrap()
    }

    #[test]
    fn ring_drops_oldest_by_count_and_bytes_i3() {
        let mut r = Ring::new(3, 100);
        for i in 0..5 {
            r.push(i, 10);
        }
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), vec![2, 3, 4]);
        assert_eq!(r.dropped(), 2);
        r.push(9, 80);
        assert_eq!(
            r.iter().copied().collect::<Vec<_>>(),
            vec![3, 4, 9],
            "count, then bytes"
        );
        assert_eq!(r.bytes(), 100);
        r.push(8, 15);
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), vec![9, 8], "bytes limit");
        r.push(10, 200);
        assert_eq!(r.len(), 2, "an item over the whole budget is dropped");
        assert_eq!(r.dropped(), 6);
        let mut big = Ring::new(MAX_CALLS, MAX_CALL_BYTES);
        for i in 0..600 {
            big.push(i, 1000);
        }
        assert_eq!(big.len(), MAX_CALLS);
        assert_eq!(big.dropped(), 100);
    }

    #[test]
    fn default_list_is_recent_failures_then_five_latest_i4() {
        let mut r = Ring::new(MAX_CALLS, MAX_CALL_BYTES);
        r.push(call("old-fail", "GET", "https://a.test/x", 500, 0), 1);
        for i in 0..8 {
            r.push(call(&format!("ok{i}"), "GET", "https://a.test/ok", 200, 100_000 + i), 1);
        }
        r.push(call("fail", "POST", "https://a.test/pay?x=1", 502, 100_050), 1);
        let ids: Vec<&str> = select(&r, "", 120_000).iter().map(|c| c.head.id.as_str()).collect();
        assert_eq!(ids[0], "fail", "recent failure first");
        assert!(!ids.contains(&"old-fail"), "failures older than 60 s are not pinned");
        assert_eq!(ids.len(), 1 + RECENT_COUNT);
        assert_eq!(ids[1], "ok7");
    }

    #[test]
    fn search_by_status_class_method_url_and_body_i4() {
        let mut r = Ring::new(MAX_CALLS, MAX_CALL_BYTES);
        r.push(call("a", "GET", "https://a.test/cart", 200, 1), 1);
        r.push(call("b", "POST", "https://a.test/pay", 500, 2), 1);
        r.push(call("c", "GET", "https://a.test/user", 404, 3), 1);
        let ids = |q: &str| select(&r, q, 10).iter().map(|c| c.head.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("500"), vec!["b"]);
        assert_eq!(ids("4xx"), vec!["c"]);
        assert_eq!(ids("post"), vec!["b"]);
        assert_eq!(ids("cart"), vec!["a"]);
        assert_eq!(ids("reply-c-x"), vec!["c"]);
        assert_eq!(ids("get 4xx"), vec!["c"], "all words must match");
        assert!(ids("nothing").is_empty());
    }

    #[test]
    fn calls_parse_with_clock_offset_and_group_path() {
        let c = CallRecord::parse(
            &json!({ "id": "1/s/2", "method": "GET", "url": "https://a.test/poll?t=1#x", "status": 0,
                     "error": "net::ERR_FAILED", "startedAt": 1000 }),
            250,
        )
        .unwrap();
        assert_eq!(c.at_ms, 1250);
        assert!(c.failed());
        assert_eq!(c.path(), "https://a.test/poll");
        assert!(CallRecord::parse(&json!({ "id": 1 }), 0).is_none());
        let e = ConsoleRecord::parse(&json!({ "level": "error", "text": "boom", "at": 5 }), 10).unwrap();
        assert_eq!(e.at_ms, 15);
        let mut ring = Ring::new(10, 10_000);
        ring.push(e.clone(), e.size());
        assert_eq!(console_window(&ring, 0, 20).len(), 1);
        assert!(console_window(&ring, 16, 20).is_empty());
    }
}
