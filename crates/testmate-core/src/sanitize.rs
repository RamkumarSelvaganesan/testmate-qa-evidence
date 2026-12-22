//! Display sanitising for text that comes from outside Testmate: AI app
//! names and untrusted values in MCP tool results (spec-mcp.md L-D2 S-1 to
//! S-10, L-E3 §8 item 10). Rust is the only sanitiser: the UI renders the
//! results with `textContent`, and `testdata/sanitize-vectors.json` drives
//! both the tests here and the UI mock.
//!
//! Pure functions, no OS calls; builds for wasm32.

use serde::Serialize;
use sha2::{Digest, Sha256};
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

use crate::limits::{MCP_CLIENT_SHORT_CHARS, MCP_UNTRUSTED_MAX_BYTES};

/// Shown when an app sends no name, or nothing is left after sanitising.
pub const UNKNOWN_APP: &str = "Unknown AI app";

/// Leading marker characters an app name may not start with (S-4).
const MARKERS: [char; 8] = ['●', '‖', '◆', '⟨', '⟩', '…', '✓', '⚠'];

/// Words a name may not start with without being flagged (S-4), lower case.
const RESERVED: [&str; 5] = ["testmate", "allow", "deny", "don't allow", "agents"];

/// An untrusted value in a tool result (S-10). It serialises as
/// `{"untrusted": "<text>"}`, and can only be made by [`untrusted_for_agent`],
/// so every value an agent gets from a file, page or API passed S-3 and the
/// 4 KB cut (L-E2 should-fix 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Untrusted {
    untrusted: String,
}

impl Untrusted {
    pub fn as_str(&self) -> &str {
        &self.untrusted
    }
}

/// S-3 then the S-10 cap: at most [`MCP_UNTRUSTED_MAX_BYTES`] bytes, cut on a
/// character boundary and ending with "…" when cut.
pub fn untrusted_for_agent(s: &str) -> Untrusted {
    Untrusted {
        untrusted: cut_bytes(&clean_untrusted(s), MCP_UNTRUSTED_MAX_BYTES),
    }
}

/// S-3: drop Cc, Cf, Co, Cn, Zl and Zp, tag characters, variation
/// selectors and U+FFF9–FFFB; turn whitespace runs into one space; trim.
pub fn clean_untrusted(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if is_dropped(c) {
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out
}

/// What the UI and the agent texts show for an app name (S-1, S-2, S-4, S-5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientDisplay {
    /// At most 40 visible characters, then "…".
    pub short: String,
    /// The whole sanitised name, for `aria-label` and the tooltip.
    pub full: String,
    /// 4 hex characters of the raw name's SHA-256, only when another raw
    /// name looks the same after sanitising.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash4: Option<String>,
    /// The name starts with a word Testmate uses on its own buttons, so it is
    /// shown with "(unverified)".
    pub unverified: bool,
}

impl ClientDisplay {
    /// The name as it goes into a sentence: `“short”`, then " (unverified)"
    /// and " #hash4" when they apply (FD-2).
    pub fn quoted(&self) -> String {
        let mut s = format!("“{}”", self.short);
        if self.unverified {
            s.push_str(" (unverified)");
        }
        if let Some(h) = &self.hash4 {
            s.push_str(" #");
            s.push_str(h);
        }
        s
    }
}

/// Sanitise `raw` (the `clientInfo.name`, S-1) for display. `others` are the
/// other raw names the tester may see beside it; when one of them sanitises
/// to the same text, both get a hash (S-5).
pub fn client_display(raw: &str, others: &[&str]) -> ClientDisplay {
    let full = display_name(raw);
    let short = cut_chars(&full, MCP_CLIENT_SHORT_CHARS);
    let unverified = starts_reserved(&full);
    let clash = others.iter().any(|o| *o != raw && display_name(o) == full);
    ClientDisplay {
        short,
        full,
        hash4: clash.then(|| hash4(raw)),
        unverified,
    }
}

/// The S-7 untrusted box text: bidi and zero-width characters become
/// `⟨U+XXXX⟩` so the tester sees them, other S-3 characters are dropped, and
/// the text is cut to `max_lines` lines and `max_chars` characters, then "…".
pub fn untrusted_box(s: &str, max_lines: usize, max_chars: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in s.lines() {
        let mut out = String::new();
        let mut space = false;
        for c in line.chars() {
            if c.is_whitespace() {
                space = true;
                continue;
            }
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            if is_shown_as_code(c) {
                out.push_str(&format!("⟨U+{:04X}⟩", c as u32));
            } else if !is_dropped(c) {
                out.push(c);
            }
        }
        if !out.is_empty() {
            lines.push(out);
        }
    }
    let more_lines = lines.len() > max_lines;
    lines.truncate(max_lines);
    let joined = lines.join("\n");
    if joined.chars().count() > max_chars {
        cut_chars(&joined, max_chars)
    } else if more_lines {
        format!("{joined}…")
    } else {
        joined
    }
}

/// NFKC, S-3, leading markers, printable ASCII only.
fn display_name(raw: &str) -> String {
    let nfkc: String = strip_markers(&clean_untrusted(raw)).nfkc().collect();
    let ascii: String = strip_markers(&clean_untrusted(&nfkc))
        .chars()
        .map(|c| if (' '..='~').contains(&c) { c } else { '?' })
        .collect();
    let name = ascii.trim();
    if name.is_empty() {
        UNKNOWN_APP.to_string()
    } else {
        name.to_string()
    }
}

/// S-4 on the sanitised name, also when a symbol that isn't a marker
/// comes first (`◉ Allow` shows as `? Allow`) or a curly apostrophe became
/// "?" (`Don’t allow` shows as `Don?t allow`): leading non-alphanumerics
/// are skipped and "?" reads as "'" for this check only.
fn starts_reserved(full: &str) -> bool {
    let probe = full
        .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_lowercase()
        .replace('?', "'");
    RESERVED.iter().any(|w| probe.starts_with(w))
}

fn strip_markers(s: &str) -> &str {
    s.trim_start_matches(|c: char| MARKERS.contains(&c) || c.is_whitespace())
}

fn hash4(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())
        .iter()
        .take(2)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// At most `max` characters including a final "…".
fn cut_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let kept: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

/// At most `max` bytes including a final "…" (3 bytes), on a char boundary.
fn cut_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max.saturating_sub('…'.len_utf8());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

fn is_dropped(c: char) -> bool {
    use GeneralCategory as G;
    matches!(
        get_general_category(c),
        G::Control | G::Format | G::PrivateUse | G::Unassigned | G::LineSeparator | G::ParagraphSeparator
    ) || matches!(c as u32,
        0xE0000..=0xE007F // tags
        | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF // variation selectors
        | 0xFFF9..=0xFFFB) // interlinear annotation
}

/// Bidi controls and zero-width characters (S-7).
fn is_shown_as_code(c: char) -> bool {
    matches!(c as u32,
        0x061C | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn vectors() -> Value {
        serde_json::from_str(include_str!("../../../testdata/sanitize-vectors.json")).expect("vectors parse")
    }

    fn s(v: &Value) -> &str {
        v.as_str().expect("string")
    }

    /// S-1..S-5 and S-7 (FD-2): every vector in the shared file.
    #[test]
    fn sanitize_vectors_match() {
        let v = vectors();
        let names = v["clientDisplay"].as_array().expect("clientDisplay");
        assert!(names.len() >= 10);
        for t in names {
            let others: Vec<&str> = t["others"]
                .as_array()
                .map(|a| a.iter().map(s).collect())
                .unwrap_or_default();
            let got = client_display(s(&t["raw"]), &others);
            let id = s(&t["id"]);
            assert_eq!(got.full, s(&t["full"]), "{id} full");
            assert_eq!(got.short, s(&t["short"]), "{id} short");
            assert_eq!(
                got.unverified,
                t["unverified"].as_bool().expect("bool"),
                "{id} unverified"
            );
            assert_eq!(got.hash4.as_deref(), t["hash4"].as_str(), "{id} hash4");
            if let Some(q) = t["quoted"].as_str() {
                assert_eq!(got.quoted(), q, "{id} quoted");
            }
            assert!(got.full.chars().all(|c| (' '..='~').contains(&c)), "{id}: S-2");
        }
        for t in v["untrusted"].as_array().expect("untrusted") {
            let got = untrusted_for_agent(s(&t["input"]));
            assert_eq!(got.as_str(), s(&t["output"]), "{}", s(&t["id"]));
        }
        for t in v["box"].as_array().expect("box") {
            let got = untrusted_box(s(&t["input"]), 3, 200);
            assert_eq!(got, s(&t["output"]), "{}", s(&t["id"]));
        }
    }

    /// S-10: over 4 KB is cut on a char boundary and ends with "…".
    #[test]
    fn untrusted_cut_at_4k_char_boundary() {
        let fits = "a".repeat(MCP_UNTRUSTED_MAX_BYTES);
        assert_eq!(untrusted_for_agent(&fits).as_str(), fits);
        // 3-byte characters never line up with 4096 - 3.
        let long = "€".repeat(2000);
        let got = untrusted_for_agent(&long);
        assert!(got.as_str().len() <= MCP_UNTRUSTED_MAX_BYTES);
        assert!(got.as_str().ends_with('…'));
        assert!(got.as_str().trim_end_matches('…').chars().all(|c| c == '€'));
        let json = serde_json::to_value(&got).expect("json");
        assert!(json["untrusted"].is_string() && json.as_object().is_some_and(|o| o.len() == 1));
    }
}
