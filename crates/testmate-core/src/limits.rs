//! One limits table for every text the tester types (spec K5 E8, K-R2
//! item 7, K-R3 rule 7). The UI reads it with the `limits` command and shows
//! a counter; the core refuses an over-long value with
//! `"<Field> is too long (<n> / <max>)."` and never cuts typed text.
//!
//! Lengths are Unicode scalars after trimming. The Jira summary is counted
//! in UTF-16 units, as Jira counts it.

/// A limited text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Tester,
    /// Each environment field (base URL, build, browser, account).
    Env,
    StepText,
    Expected,
    Actual,
    Reason,
    BugSummary,
    BugText,
    Search,
}

impl Field {
    pub const ALL: [Field; 10] = [
        Field::Title,
        Field::Tester,
        Field::Env,
        Field::StepText,
        Field::Expected,
        Field::Actual,
        Field::Reason,
        Field::BugSummary,
        Field::BugText,
        Field::Search,
    ];

    /// Most characters allowed.
    pub fn max(self) -> usize {
        match self {
            Field::Title => 200,
            Field::Tester => 80,
            Field::Env => 200,
            Field::StepText | Field::Expected => 2_000,
            Field::Actual | Field::BugText => 5_000,
            Field::Reason => 1_000,
            Field::BugSummary => 255,
            Field::Search => 200,
        }
    }

    /// The contract key in `limits`.
    pub fn key(self) -> &'static str {
        match self {
            Field::Title => "title",
            Field::Tester => "tester",
            Field::Env => "env",
            Field::StepText => "stepText",
            Field::Expected => "expected",
            Field::Actual => "actual",
            Field::Reason => "reason",
            Field::BugSummary => "bugSummary",
            Field::BugText => "bugText",
            Field::Search => "search",
        }
    }

    /// The word the message starts with.
    pub fn label(self) -> &'static str {
        match self {
            Field::Title => "Title",
            Field::Tester => "Tester",
            Field::Env => "Environment",
            Field::StepText => "Step",
            Field::Expected => "Expected result",
            Field::Actual => "Actual result",
            Field::Reason => "Reason",
            Field::BugSummary => "Summary",
            Field::BugText => "Description",
            Field::Search => "Search",
        }
    }

    /// The length of `s` as this field counts it (after trimming).
    pub fn length(self, s: &str) -> usize {
        let t = s.trim();
        match self {
            Field::BugSummary => t.encode_utf16().count(),
            _ => t.chars().count(),
        }
    }
}

/// A value over its limit.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", too_long(.label, *.n, *.max))]
pub struct TooLong {
    pub field: Field,
    /// The field's name on screen.
    pub label: &'static str,
    pub n: usize,
    pub max: usize,
}

/// len: `<Field> is too long (<n> / <max>).` (one copy for every limit).
pub fn too_long(field: &str, n: usize, max: usize) -> String {
    format!("{field} is too long ({n} / {max}).")
}

/// Check a value. Whitespace-only is fine here (it is empty); required
/// fields check emptiness themselves.
pub fn check(field: Field, s: &str) -> Result<(), TooLong> {
    let n = field.length(s);
    if n > field.max() {
        Err(TooLong {
            field,
            label: field.label(),
            n,
            max: field.max(),
        })
    } else {
        Ok(())
    }
}

/// Trim and check; `None` when the value is empty or whitespace only.
pub fn clean(field: Field, s: &str) -> Result<Option<String>, TooLong> {
    check(field, s)?;
    let t = s.trim();
    Ok((!t.is_empty()).then(|| t.to_string()))
}

/// The `limits` command's answer: contract key → max.
pub fn table() -> std::collections::BTreeMap<&'static str, usize> {
    Field::ALL.iter().map(|f| (f.key(), f.max())).collect()
}

/// Shorten generated text (never typed text) to at most `max` UTF-16 units
/// including a final "…", without splitting a surrogate pair or leaving a
/// combining mark without its base (K-R3 rule 7).
pub fn shorten_utf16(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.encode_utf16().count() <= max {
        return s.to_string();
    }
    let budget = max.saturating_sub(1);
    let mut used = 0;
    let mut end = 0;
    for (i, c) in s.char_indices() {
        if used + c.len_utf16() > budget {
            break;
        }
        used += c.len_utf16();
        end = i + c.len_utf8();
    }
    // Back off so the next character is not a combining mark of the last kept one.
    let mut cut = &s[..end];
    while s[cut.len()..]
        .chars()
        .next()
        .is_some_and(|c| unicode_normalization::char::is_combining_mark(c) || c == '\u{200D}')
    {
        match cut.char_indices().next_back() {
            Some((i, _)) => cut = &cut[..i],
            None => break,
        }
    }
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_matches_the_contract_e8() {
        let t = table();
        assert_eq!(t["title"], 200);
        assert_eq!(t["tester"], 80);
        assert_eq!(t["env"], 200);
        assert_eq!(t["stepText"], 2000);
        assert_eq!(t["expected"], 2000);
        assert_eq!(t["actual"], 5000);
        assert_eq!(t["reason"], 1000);
        assert_eq!(t["bugSummary"], 255);
        assert_eq!(t["bugText"], 5000);
        assert_eq!(t["search"], 200);
        assert_eq!(t.len(), 10);
    }

    #[test]
    fn over_long_is_refused_with_the_field_and_counts_scalars() {
        assert!(check(Field::StepText, &"é".repeat(2000)).is_ok(), "scalars, not bytes");
        let e = check(Field::StepText, &"a".repeat(2001)).unwrap_err();
        assert_eq!(e.to_string(), "Step is too long (2001 / 2000).");
        assert!(
            check(Field::Tester, &format!("  {}  ", "a".repeat(80))).is_ok(),
            "trimmed first"
        );
        assert_eq!(clean(Field::Tester, "   ").unwrap(), None, "whitespace only is empty");
        assert_eq!(clean(Field::Tester, " Ana ").unwrap().as_deref(), Some("Ana"));
        // The summary counts UTF-16 units: an emoji is 2.
        assert!(check(Field::BugSummary, &"😀".repeat(127)).is_ok());
        assert!(check(Field::BugSummary, &"😀".repeat(128)).is_err());
    }

    #[test]
    fn generated_text_is_shortened_with_an_ellipsis_on_a_boundary() {
        assert_eq!(shorten_utf16("short", 10), "short");
        let s = shorten_utf16(&"a".repeat(300), 255);
        assert_eq!(s.encode_utf16().count(), 255);
        assert!(s.ends_with('…'));
        // No half surrogate pair.
        let s = shorten_utf16(&"😀".repeat(200), 255);
        assert!(s.encode_utf16().count() <= 255 && s.ends_with('…'));
        assert!(s.trim_end_matches('…').chars().all(|c| c == '😀'));
        // A combining accent is never split from its letter.
        let base = format!("{}e\u{0301}tail", "a".repeat(8));
        let s = shorten_utf16(&base, 10);
        assert!(!s.contains('e') && s.ends_with('…'), "{s}");
    }
}
