//! Output folder and file names (PRD Configuration, M13).

use unicode_normalization::UnicodeNormalization;

pub const TOKENS: [&str; 7] = ["case", "title", "result", "date", "time", "tester", "env"];
pub const DEFAULT_FILE_PATTERN: &str = "{case}_{title}_{result}_{date}_{time}";
pub const DEFAULT_FOLDER_PATTERN: &str = "{date}/{case}";
pub const MAX_TOKEN_CHARS: usize = 80;
pub const WINDOWS_PATH_BUDGET: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    #[error("unknown token {{{0}}}")]
    UnknownToken(String),
    #[error("a {{ has no closing }}")]
    Unclosed,
    #[error("the pattern is empty")]
    Empty,
    #[error("the pattern contains a character not allowed in file names: {0:?}")]
    BadLiteral(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Lit(String),
    Tok(&'static str),
}

/// A checked pattern such as `{case}_{title}_{result}_{date}_{time}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    parts: Vec<Part>,
}

/// Values for one run. Missing values are written as `NA` (AC-M13.R4).
#[derive(Debug, Clone, Default)]
pub struct Values {
    pub case: Option<String>,
    pub title: Option<String>,
    /// Fixed at the first export (AC-M13.R5); the caller passes that value.
    pub result: Option<String>,
    pub date: Option<String>,
    pub time: Option<String>,
    pub tester: Option<String>,
    pub env: Option<String>,
}

impl Values {
    fn get(&self, tok: &str) -> Option<&str> {
        match tok {
            "case" => self.case.as_deref(),
            "title" => self.title.as_deref(),
            "result" => self.result.as_deref(),
            "date" => self.date.as_deref(),
            "time" => self.time.as_deref(),
            "tester" => self.tester.as_deref(),
            "env" => self.env.as_deref(),
            _ => None,
        }
    }
}

impl Pattern {
    /// Parse a file-name pattern; `/` is allowed only when `allow_slash` (folder patterns).
    pub fn parse(src: &str, allow_slash: bool) -> Result<Pattern, PatternError> {
        if src.trim().is_empty() {
            return Err(PatternError::Empty);
        }
        let mut parts = Vec::new();
        let mut rest = src;
        while let Some(open) = rest.find('{') {
            push_lit(&mut parts, &rest[..open], allow_slash)?;
            let after = &rest[open + 1..];
            let close = after.find('}').ok_or(PatternError::Unclosed)?;
            let name = &after[..close];
            let tok = TOKENS
                .iter()
                .find(|t| **t == name)
                .ok_or_else(|| PatternError::UnknownToken(name.to_string()))?;
            parts.push(Part::Tok(tok));
            rest = &after[close + 1..];
        }
        push_lit(&mut parts, rest, allow_slash)?;
        Ok(Pattern { parts })
    }

    pub fn render(&self, v: &Values) -> String {
        let mut out = String::new();
        for p in &self.parts {
            match p {
                Part::Lit(s) => out.push_str(s),
                Part::Tok(t) => out.push_str(&sanitize_token(v.get(t).unwrap_or(""))),
            }
        }
        out
    }
}

fn push_lit(parts: &mut Vec<Part>, s: &str, allow_slash: bool) -> Result<(), PatternError> {
    if s.is_empty() {
        return Ok(());
    }
    for c in s.chars() {
        let bad =
            matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*') || c.is_control() || (c == '/' && !allow_slash);
        if bad {
            return Err(PatternError::BadLiteral(c));
        }
    }
    parts.push(Part::Lit(s.to_string()));
    Ok(())
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Clean one token value: NFC, characters not allowed on Windows or macOS
/// become `-`, spaces become `-`, runs of `-` collapse, trailing dots and
/// spaces go, reserved names get a `_`, 80 characters max, empty → `NA`.
pub fn sanitize_token(raw: &str) -> String {
    let nfc: String = raw.nfc().collect();
    let mut out = String::with_capacity(nfc.len());
    for c in nfc.chars() {
        let mapped =
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() || c.is_whitespace()
            {
                '-'
            } else {
                c
            };
        if mapped == '-' && out.ends_with('-') {
            continue;
        }
        out.push(mapped);
    }
    let mut s: String = out.trim_matches(|c: char| c == '-' || c == '.' || c == ' ').to_string();
    if s.chars().count() > MAX_TOKEN_CHARS {
        s = s
            .chars()
            .take(MAX_TOKEN_CHARS)
            .collect::<String>()
            .trim_end_matches(['-', '.', ' '])
            .to_string();
    }
    if s.is_empty() {
        return "NA".into();
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        s.push('_');
    }
    s
}

/// The folder name to use when `base` may exist: `base`, `base_2`, `base_3`…
/// `exists` is asked for each candidate; the caller still creates the folder
/// with create-new and calls again if it lost a race (AC-M13.R6).
pub fn first_free(base: &str, mut exists: impl FnMut(&str) -> bool) -> String {
    if !exists(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}_{n}"))
        .find(|c| !exists(c))
        .expect("unbounded")
}

/// File name for a report version: the first export has no suffix, later
/// ones `_v2`, `_v3` (Glossary: Report version).
pub fn versioned(stem: &str, version: u32, ext: &str) -> String {
    if version <= 1 {
        format!("{stem}.{ext}")
    } else {
        format!("{stem}_v{version}.{ext}")
    }
}

pub fn image_name(step_id: &uuid::Uuid, k: u32) -> String {
    format!("images/step-{step_id}_{k}.png")
}

/// Image file name with a readable prefix (F14-16, owner decision):
/// `images/step-03_fig-3.2_1a2b3c4d.png`. The step number and figure are
/// the ones at capture (a later edit can renumber the report's figures; the
/// checksum page maps each figure to its file); the 8 hex digits of the
/// evidence ID keep it unique. Older runs keep their `step-<uuid>_K` names.
pub fn image_file_name(step_number: usize, fig: usize, evidence_id: &uuid::Uuid) -> String {
    let short: String = evidence_id.simple().to_string().chars().take(8).collect();
    format!("images/step-{step_number:02}_fig-{step_number}.{fig}_{short}.png")
}

pub fn api_name(step_id: &uuid::Uuid, k: u32) -> String {
    format!("files/step-{step_id}_api-{k}.json")
}

pub fn console_name(step_id: &uuid::Uuid) -> String {
    format!("files/step-{step_id}_console.txt")
}

/// Shorten the title so the longest child path of a run fits the budget.
/// Returns the title to use and whether it was shortened.
pub fn fit_title(prefix_len: usize, title: &str, longest_suffix_len: usize, budget: usize) -> (String, bool) {
    let total = prefix_len + title.chars().count() + longest_suffix_len;
    if total <= budget {
        return (title.to_string(), false);
    }
    let keep = (title.chars().count() + budget).saturating_sub(total).max(8);
    (
        title
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end_matches(['-', '.'])
            .to_string(),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F14-16: a person can map an image file to its step and figure.
    #[test]
    fn image_files_have_a_readable_prefix() {
        let id = uuid::Uuid::parse_str("1a2b3c4d-0000-4000-8000-000000000000").unwrap();
        assert_eq!(image_file_name(3, 2, &id), "images/step-03_fig-3.2_1a2b3c4d.png");
        assert_eq!(image_file_name(120, 1, &id), "images/step-120_fig-120.1_1a2b3c4d.png");
        assert!(image_file_name(3, 2, &id).len() < image_name(&id, 2).len());
    }

    fn tc014() -> Values {
        Values {
            case: Some("TC-014".into()),
            title: Some("Place an order as a guest".into()),
            result: Some("Failed".into()),
            date: Some("2026-12-18".into()),
            time: Some("1441".into()),
            ..Default::default()
        }
    }

    #[test]
    fn default_pattern_matches_prd_example() {
        let p = Pattern::parse(DEFAULT_FILE_PATTERN, false).unwrap();
        assert_eq!(
            p.render(&tc014()),
            "TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441"
        );
        let f = Pattern::parse(DEFAULT_FOLDER_PATTERN, true).unwrap();
        assert_eq!(f.render(&tc014()), "2026-12-18/TC-014");
    }

    #[test]
    fn unknown_token_and_bad_literal_are_refused() {
        assert_eq!(
            Pattern::parse("{case}_{caseId}", false),
            Err(PatternError::UnknownToken("caseId".into()))
        );
        assert_eq!(
            Pattern::parse("{case}:{date}", false),
            Err(PatternError::BadLiteral(':'))
        );
        assert_eq!(
            Pattern::parse("{case}/{date}", false),
            Err(PatternError::BadLiteral('/'))
        );
        assert_eq!(Pattern::parse("{case", false), Err(PatternError::Unclosed));
    }

    #[test]
    fn empty_value_is_na() {
        let p = Pattern::parse("{case}_{env}", false).unwrap();
        assert_eq!(p.render(&tc014()), "TC-014_NA");
    }

    #[test]
    fn sanitising() {
        assert_eq!(sanitize_token("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(sanitize_token("  Trailing dots... "), "Trailing-dots");
        assert_eq!(sanitize_token("CON"), "CON_");
        assert_eq!(sanitize_token("nul.txt"), "nul.txt_");
        assert_eq!(sanitize_token(""), "NA");
        assert_eq!(sanitize_token(&"x".repeat(200)).chars().count(), 80);
        // NFD é becomes NFC é
        assert_eq!(sanitize_token("Cafe\u{301}"), "Caf\u{e9}");
    }

    #[test]
    fn collisions_and_versions() {
        let taken = ["TC-014", "TC-014_2"];
        assert_eq!(first_free("TC-014", |c| taken.contains(&c)), "TC-014_3");
        assert_eq!(first_free("TC-015", |c| taken.contains(&c)), "TC-015");
        assert_eq!(versioned("r", 1, "pdf"), "r.pdf");
        assert_eq!(versioned("r", 2, "pdf"), "r_v2.pdf");
    }

    #[test]
    fn title_is_shortened_to_fit() {
        let (t, cut) = fit_title(100, &"t".repeat(150), 60, WINDOWS_PATH_BUDGET);
        assert!(cut);
        assert!(100 + t.chars().count() + 60 <= WINDOWS_PATH_BUDGET);
        assert_eq!(fit_title(10, "short", 10, 240), ("short".into(), false));
    }
}
