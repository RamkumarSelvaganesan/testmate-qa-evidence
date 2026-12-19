//! Log bug and Link bug rules that need no network (spec K4, K-R1 items 1-3
//! and 13-16, K-R2 items 4-5, K-R3 items 7, 9-12): keys, JQL, the summary
//! cut, the ADF description, the create-screen field shapes, link checks,
//! and the copy the tester sees.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use uuid::Uuid;

// ---------------------------------------------------------------- limits

/// The Jira summary limit, in UTF-16 units (K-R2 item 7).
const SUMMARY_MAX: usize = 255;
/// Text the tester types into the bug description (E8 `bugText`).
const BUG_TEXT_MAX: usize = 5_000;
/// Search text, after cleaning (E8 `search`).
pub const SEARCH_MAX: usize = 200;
/// Most search results shown (K4).
pub const SEARCH_RESULTS: usize = 20;
/// The generated steps part of the description (K-R1 item 14).
const STEPS_PART_MAX: usize = 30_000;
/// A single-line text field on the create screen (Jira's own limit).
const TEXT_FIELD_MAX: usize = 255;
/// The fixed label on every bug Testmate creates.
const LABEL: &str = "testmate";
/// The idempotency search after an unknown create outcome: tries and spacing
/// (K-R1 item 1: 3 tries over 10 s).
pub const SEARCH_TRIES: u32 = 3;
pub const SEARCH_GAP_MS: u64 = 5_000;
/// Link type used when the setting is empty or unknown on the site.
const DEFAULT_LINK_TYPE: &str = "Relates";

// ---------------------------------------------------------------- copy (K-R3)

pub const B_NOTOKEN: &str = "Add your Jira token in Settings to log bugs.";
pub const B_CONFIRM: &str = "Jira shows no bug from the last try. Create it now?";
pub const B_NOLINK: &str = "Issue linking is turned off on this Jira site.";
pub const B_QUEUED: &str = "No connection. The bug is saved and will be created when you're back online.";
pub const B_JIRAOFF: &str = "Log bugs straight to Jira: set up Jira in Settings.";
pub const B_KEY: &str = "Use the format ABC-123 for the Jira key: project key, dash, number.";
pub const B_NEED_CONFIRM: &str = "Tick \"I checked these for personal data\" first.";
pub const B_ONLY_FAILED: &str = "Bugs can be logged only for a step that failed or was blocked.";
pub const B_SEARCH_NOTHING: &str = "Type a few words or a key to search.";
pub const B_NO_PROJECT: &str =
    "Set the bug project in Settings → Jira, or give this run a Jira key so its project can be used.";
const B_SUMMARY_EMPTY: &str = "Summary can't be empty.";
/// U6: the prefix of a `jira_connect` error when Jira can't be reached.
pub const UNREACHABLE_PREFIX: &str = "unreachable:";
pub const U6_UNREACH: &str = "Can't reach Jira right now.";

/// b.cantfill
pub fn cant_fill(project: &str, field: &str) -> String {
    format!("{project} needs {field}, which Testmate can't fill. Create the bug in Jira, then use Link existing bug.")
}

/// b.labels
pub fn labels_missing(project: &str) -> String {
    format!(
        "To avoid duplicate bugs, Testmate needs the Labels field on the Bug screen in {project}. Ask your Jira admin to add it."
    )
}

/// P2-5 (F19): a bug's busy guard is held (a background retry is sending it).
pub const B_BUSY: &str = "This bug is being sent in the background. Try again in a moment.";
/// P2-2 (F19): the reason of a bug item while its create runs.
pub const B_SENDING: &str = "Sending…";

/// b.done (F19-1): the result says only what really happened. `tested` is
/// the issue the bug was linked to (`None` in a run with no Jira issue);
/// `found` when an earlier try had created it.
pub fn bug_done(key: &str, tested: Option<&str>, found: bool) -> String {
    let head = if found {
        format!("Found bug {key} from the last try")
    } else {
        format!("Bug {key} created")
    };
    match tested {
        Some(t) => format!("{head} and linked to {t}."),
        None => format!("{head}. This run has no Jira issue, so it is not linked."),
    }
}

/// F19-1 / P2-1: the bug exists but its files or link are not sent yet.
pub fn bug_partial(key: &str, why: &str) -> String {
    format!(
        "Bug {key} was created, but its files or link were not sent: {}. Retry now sends only those; it never creates another bug.",
        why.trim().trim_end_matches('.')
    )
}

/// b.dup
pub fn already_linked(key: &str) -> String {
    format!("{key} is already linked to this step.")
}

/// b.search error
pub fn search_failed(reason: &str) -> String {
    format!("Couldn't search Jira: {reason}.")
}

/// e4.unused
pub fn token_unused(email: &str) -> String {
    format!("A saved token for {email} isn't used any more.")
}

pub use crate::limits::too_long;

// ---------------------------------------------------------------- keys

/// U8 / K-R3 item 9: trim, capitals, then `^[A-Z][A-Z0-9_]+-[1-9][0-9]*$`
/// (the model's one rule).
pub fn clean_key(raw: &str) -> Option<String> {
    crate::model::normalize_jira_key(raw)
}

/// A project key: `^[A-Z][A-Z0-9_]+$`.
pub fn is_project_key(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_uppercase())
        && s.len() >= 2
        && c.all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '_')
}

/// The project part of a clean issue key.
pub fn project_of(key: &str) -> &str {
    key.split_once('-').map_or(key, |(p, _)| p)
}

/// The idempotency label of one bug.
pub fn bug_label(uuid: Uuid) -> String {
    format!("{LABEL}-{uuid}")
}

// ---------------------------------------------------------------- text

/// Whitespace and newlines collapse to single spaces; ends trimmed (K-R1 item 13).
fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Length in UTF-16 units, as Jira counts the summary.
fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

fn is_regional(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// True when `c` belongs to the same user-perceived character as `prev`
/// (no new dependency: combining marks, joiners, variation selectors, emoji
/// modifiers and tags, and the second half of a flag).
fn extends(prev: char, c: char, regional_run: usize) -> bool {
    unicode_normalization::char::is_combining_mark(c)
        || prev == '\u{200D}'
        || matches!(c, '\u{200D}' | '\u{200C}' | '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
        || (is_regional(prev) && is_regional(c) && regional_run % 2 == 1)
}

/// Byte offsets where a cut keeps whole characters (grapheme boundaries).
fn boundaries(s: &str) -> Vec<usize> {
    let mut out = vec![0];
    let mut prev: Option<char> = None;
    let mut regional = 0usize;
    for (i, c) in s.char_indices() {
        if let Some(p) = prev {
            if !extends(p, c, regional) {
                out.push(i);
            }
        }
        regional = if is_regional(c) { regional + 1 } else { 0 };
        prev = Some(c);
    }
    out.push(s.len());
    out
}

/// Cut generated text to `max` UTF-16 units on a grapheme boundary, ending
/// with a visible "…" when cut (K-R3 item 7). Text that fits is unchanged.
fn cut_utf16(s: &str, max: usize) -> String {
    if utf16_len(s) <= max {
        return s.to_string();
    }
    let room = max.saturating_sub(1);
    let end = boundaries(s)
        .into_iter()
        .take_while(|&b| utf16_len(&s[..b]) <= room)
        .last()
        .unwrap_or(0);
    format!("{}…", s[..end].trim_end())
}

/// Cut generated text to `max` Unicode scalars on a grapheme boundary, with "…".
pub fn cut_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let room = max.saturating_sub(1);
    let end = boundaries(s)
        .into_iter()
        .take_while(|&b| s[..b].chars().count() <= room)
        .last()
        .unwrap_or(0);
    format!("{}…", s[..end].trim_end())
}

/// The pre-filled summary (F19-13, PO decision): the first line of the
/// actual result (or Blocked reason), `<case id> step <n>: <actual>`; with
/// no actual result, `<case id> step <n> failed: <step text>`. Collapsed
/// and cut to 255 UTF-16 units.
pub fn summary_prefill(case_id: &str, n: usize, step_text: &str, actual: Option<&str>) -> String {
    let head = collapse_ws(case_id);
    let first = actual
        .and_then(|a| a.lines().map(collapse_ws).find(|l| !l.is_empty()))
        .unwrap_or_default();
    let step = if head.is_empty() {
        format!("Step {n}")
    } else {
        format!("{head} step {n}")
    };
    let line = if first.is_empty() {
        format!("{step} failed: {}", collapse_ws(step_text))
    } else {
        format!("{step}: {first}")
    };
    cut_utf16(line.trim(), SUMMARY_MAX)
}

/// A summary the tester typed: collapsed; empty or over 255 UTF-16 units
/// is refused, never cut (K-R1 item 13, K-R3 item 7).
pub fn check_summary(typed: &str) -> Result<String, String> {
    let s = collapse_ws(typed);
    if s.is_empty() {
        return Err(B_SUMMARY_EMPTY.into());
    }
    let n = utf16_len(&s);
    if n > SUMMARY_MAX {
        return Err(too_long("Summary", n, SUMMARY_MAX));
    }
    Ok(s)
}

/// The tester's description text: trimmed, at most 5,000 scalars, refused beyond.
pub fn check_bug_text(typed: &str) -> Result<String, String> {
    let t = typed.trim();
    let n = t.chars().count();
    if n > BUG_TEXT_MAX {
        return Err(too_long("Description", n, BUG_TEXT_MAX));
    }
    Ok(t.to_string())
}

// ---------------------------------------------------------------- JQL

/// Characters with a meaning in Jira text search (K-R1 item 15).
const SEARCH_SPECIAL: &[char] = &[
    '+', '-', '&', '|', '!', '(', ')', '{', '}', '[', ']', '^', '~', '*', '?', '\\', ':', '"',
];

/// Search text made safe: special characters become spaces, whitespace
/// collapses, and at most 200 scalars are kept (K4, K-R1 item 15).
fn search_text(raw: &str) -> String {
    let replaced: String = raw
        .chars()
        .map(|c| {
            if SEARCH_SPECIAL.contains(&c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let s = collapse_ws(&replaced);
    match s.char_indices().nth(SEARCH_MAX) {
        Some((i, _)) => s[..i].trim_end().to_string(),
        None => s,
    }
}

/// Quote a value for JQL: backslashes and double quotes escaped.
fn jql_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// `text ~ "<clean>" AND project = "<P>" ORDER BY updated DESC`; `None`
/// when nothing searchable is left.
pub fn text_search_jql(raw: &str, project: &str) -> Option<String> {
    let t = search_text(raw);
    (!t.is_empty()).then(|| {
        format!(
            "text ~ {} AND project = {} ORDER BY updated DESC",
            jql_quote(&t),
            jql_quote(project)
        )
    })
}

/// The idempotency search (K-R1 item 1).
pub fn label_jql(project: &str, uuid: Uuid) -> String {
    format!(
        "project = {} AND labels = {}",
        jql_quote(project),
        jql_quote(&bug_label(uuid))
    )
}

// ---------------------------------------------------------------- picks

/// The bug issue type (F19-9, PO decision): the one set in Settings when
/// the project has it, else "Bug", else "Defect" (case-insensitive), else
/// `None` (the tester picks, K-R3 UX 4).
pub fn pick_issue_type<'a>(types: &'a [(String, String)], configured: &str) -> Option<&'a (String, String)> {
    let named = |n: &str| types.iter().find(|(_, name)| name.eq_ignore_ascii_case(n));
    (!configured.trim().is_empty())
        .then(|| named(configured.trim()))
        .flatten()
        .or_else(|| named("Bug"))
        .or_else(|| named("Defect"))
}

/// The link type: the setting if the site has it, else "Relates", else the first.
pub fn pick_link_type<'a>(names: &'a [String], configured: &str) -> Option<&'a str> {
    let named = |n: &str| names.iter().find(|x| x.eq_ignore_ascii_case(n.trim()));
    named(configured)
        .filter(|_| !configured.trim().is_empty())
        .or_else(|| named(DEFAULT_LINK_TYPE))
        .or_else(|| names.first())
        .map(String::as_str)
}

/// True when the bug's `fields.issuelinks` already hold a link of this type
/// with the bug as the outward side and `tested` as the inward issue
/// (K-R1 item 16). From the bug's side such a link names `inwardIssue`.
pub fn link_exists(issuelinks: &Value, link_type: &str, tested: &str) -> bool {
    issuelinks.as_array().is_some_and(|links| {
        links.iter().any(|l| {
            l["type"]["name"]
                .as_str()
                .is_some_and(|t| t.eq_ignore_ascii_case(link_type))
                && l["inwardIssue"]["key"].as_str() == Some(tested)
        })
    })
}

/// The `POST /rest/api/3/issueLink` body: the bug is `outwardIssue`, the
/// tested issue `inwardIssue` (K-R1 item 16).
pub fn link_body(link_type: &str, bug: &str, tested: &str) -> Value {
    json!({
        "type": {"name": link_type},
        "outwardIssue": {"key": bug},
        "inwardIssue": {"key": tested},
    })
}

// ---------------------------------------------------------------- description

/// One step in the description.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BugStep {
    pub text: String,
    pub test_data: Option<String>,
    pub data: Vec<(String, String)>,
}

/// What the generated description holds (K4 step 2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BugDescription {
    /// Steps 1..n, the failed step last.
    pub steps: Vec<BugStep>,
    pub expected: String,
    pub actual: String,
    /// The Fail severity the tester chose (F10-16): a "Severity: Major" line
    /// under Actual.
    pub severity: Option<crate::model::Severity>,
    /// "OS: macOS 15", "App: Testmate QA Evidence 0.1.0", "Browser: …".
    pub environment: Vec<String>,
    /// First seen, UTC.
    pub first_seen: String,
    /// (failed attempts, attempts), from retries.
    pub reproduced: Option<(u32, u32)>,
    pub correlation_ids: Vec<String>,
    /// The run marker.
    pub marker: String,
}

fn step_line(s: &BugStep) -> String {
    let mut line = collapse_ws(&s.text);
    if let Some(d) = s.test_data.as_deref().map(collapse_ws).filter(|d| !d.is_empty()) {
        line.push_str(&format!(" (test data: {d})"));
    }
    let data: Vec<String> = s
        .data
        .iter()
        .filter(|(k, v)| !k.trim().is_empty() || !v.trim().is_empty())
        .map(|(k, v)| format!("{}={}", collapse_ws(k), collapse_ws(v)))
        .collect();
    if !data.is_empty() {
        line.push_str(&format!(" [{}]", data.join(", ")));
    }
    if line.is_empty() {
        "(no step text)".into()
    } else {
        line
    }
}

/// The step lines within [`STEPS_PART_MAX`], and how many steps did not fit.
fn steps_part(steps: &[BugStep]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut used = 0usize;
    for (i, s) in steps.iter().enumerate() {
        let line = step_line(s);
        let n = line.chars().count();
        if used + n > STEPS_PART_MAX {
            if out.is_empty() {
                out.push(cut_chars(&line, STEPS_PART_MAX));
                return (out, steps.len() - i - 1);
            }
            return (out, steps.len() - i);
        }
        used += n;
        out.push(line);
    }
    (out, 0)
}

fn text_node(t: &str) -> Value {
    json!({"type": "text", "text": t})
}

fn para(t: &str) -> Option<Value> {
    let t = t.trim();
    (!t.is_empty()).then(|| json!({"type": "paragraph", "content": [text_node(t)]}))
}

fn heading(t: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": 3}, "content": [text_node(t)]})
}

/// Plain text as ADF paragraphs (one per non-empty line).
fn plain_adf(text: &str) -> Value {
    let content: Vec<Value> = text.lines().filter_map(para).collect();
    json!({"type": "doc", "version": 1, "content": content})
}

impl BugDescription {
    fn more(left: usize) -> String {
        format!("… ({left} more steps in the attached report)")
    }

    /// The ADF description: the tester's `text` first, then the generated
    /// part. No empty text nodes.
    pub fn adf(&self, text: &str) -> Value {
        let mut c: Vec<Value> = text.lines().filter_map(para).collect();
        let (lines, left) = steps_part(&self.steps);
        if !lines.is_empty() {
            c.push(heading("Steps to reproduce"));
            let items: Vec<Value> = lines
                .iter()
                .map(|l| json!({"type": "listItem", "content": [{"type": "paragraph", "content": [text_node(l)]}]}))
                .collect();
            c.push(json!({"type": "orderedList", "content": items}));
            if left > 0 {
                c.extend(para(&Self::more(left)));
            }
        }
        for (h, body) in [("Expected", &self.expected), ("Actual", &self.actual)] {
            if !body.trim().is_empty() {
                c.push(heading(h));
                c.extend(body.lines().filter_map(para));
            }
        }
        if let Some(sev) = self.severity {
            c.extend(para(&format!("Severity: {}", sev.as_str())));
        }
        let mut facts: Vec<String> = self
            .environment
            .iter()
            .filter(|l| !l.trim().is_empty())
            .cloned()
            .collect();
        if !self.first_seen.is_empty() {
            facts.push(format!("First seen: {} UTC", self.first_seen));
        }
        if let Some((k, n)) = self.reproduced {
            facts.push(format!("Reproduced {k} of {n} attempts"));
        }
        if !self.correlation_ids.is_empty() {
            facts.push(format!("Correlation IDs: {}", self.correlation_ids.join(", ")));
        }
        if !facts.is_empty() {
            c.push(heading("Environment"));
            c.extend(facts.iter().filter_map(|f| para(f)));
        }
        c.extend(para(&self.marker));
        json!({"type": "doc", "version": 1, "content": c})
    }

    /// The same content as plain text, for the "What will be sent" preview.
    pub fn preview(&self, text: &str) -> String {
        let mut out: Vec<String> = Vec::new();
        if !text.trim().is_empty() {
            out.push(text.trim().to_string());
        }
        let (lines, left) = steps_part(&self.steps);
        if !lines.is_empty() {
            out.push("Steps to reproduce".into());
            out.extend(lines.iter().enumerate().map(|(i, l)| format!("{}. {l}", i + 1)));
            if left > 0 {
                out.push(Self::more(left));
            }
        }
        for (h, body) in [("Expected", &self.expected), ("Actual", &self.actual)] {
            if !body.trim().is_empty() {
                out.push(h.to_string());
                out.push(body.trim().to_string());
            }
        }
        if let Some(sev) = self.severity {
            out.push(format!("Severity: {}", sev.as_str()));
        }
        out.push("Environment".into());
        out.extend(self.environment.iter().filter(|l| !l.trim().is_empty()).cloned());
        if !self.first_seen.is_empty() {
            out.push(format!("First seen: {} UTC", self.first_seen));
        }
        if let Some((k, n)) = self.reproduced {
            out.push(format!("Reproduced {k} of {n} attempts"));
        }
        if !self.correlation_ids.is_empty() {
            out.push(format!("Correlation IDs: {}", self.correlation_ids.join(", ")));
        }
        out.push(self.marker.clone());
        out.join("\n")
    }
}

/// Correlation IDs in an attached API call's JSON (the header names the
/// masker keeps, `mask::DEFAULT_CORRELATION`), as `name: value`, at most 10.
pub fn correlation_ids(call: &Value) -> Vec<String> {
    fn is_corr(name: &str) -> bool {
        crate::mask::DEFAULT_CORRELATION
            .iter()
            .any(|c| c.eq_ignore_ascii_case(name.trim()))
    }
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if let (Some(n), Some(val)) = (
                    m.get("name").and_then(Value::as_str),
                    m.get("value").and_then(Value::as_str),
                ) {
                    if is_corr(n) {
                        out.push(format!("{}: {}", n.to_ascii_lowercase(), val.trim()));
                    }
                }
                for (k, x) in m {
                    match x {
                        Value::String(val) if is_corr(k) => {
                            out.push(format!("{}: {}", k.to_ascii_lowercase(), val.trim()))
                        }
                        _ => walk(x, out),
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(call, &mut out);
    let mut seen = Vec::new();
    for x in out {
        if !seen.contains(&x) && seen.len() < 10 {
            seen.push(x);
        }
    }
    seen
}

// ---------------------------------------------------------------- create screen

/// How a create-screen field is rendered and sent (K-R1 item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    Text,
    Textarea,
    Number,
    Select,
    Multiselect,
    Date,
    /// Anything else, including user pickers (deferred, K-R3) and cascading selects.
    Unsupported,
}

/// One option of a select field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldOption {
    pub id: String,
    pub label: String,
}

/// Jira priority names that fit a Fail severity, best first (F10-16): the
/// default scheme's name, then the same word (custom schemes such as
/// Blocker / Critical / Major / Minor / Trivial).
fn priority_names(sev: crate::model::Severity) -> [&'static str; 2] {
    use crate::model::Severity as S;
    match sev {
        S::Critical => ["Highest", "Critical"],
        S::Major => ["High", "Major"],
        S::Minor => ["Low", "Minor"],
        S::Trivial => ["Lowest", "Trivial"],
    }
}

/// The Priority option for a Fail severity, matched by **name** (priority
/// IDs differ per site), case and spaces ignored. `None` = no match: Jira
/// applies its default priority (F10-16, F19-14).
pub fn priority_for(sev: crate::model::Severity, options: &[FieldOption]) -> Option<&FieldOption> {
    priority_names(sev)
        .into_iter()
        .find_map(|name| options.iter().find(|o| o.label.trim().eq_ignore_ascii_case(name)))
}

/// One field of the create screen, from createmeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateField {
    pub id: String,
    pub name: String,
    pub required: bool,
    pub has_default: bool,
    pub kind: FieldKind,
    pub options: Vec<FieldOption>,
}

fn str_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// The kind of a createmeta field from its `schema`.
fn field_kind(schema: &Value) -> FieldKind {
    let ty = schema["type"].as_str().unwrap_or_default();
    let items = schema["items"].as_str().unwrap_or_default();
    let system = schema["system"].as_str().unwrap_or_default();
    let custom = schema["custom"].as_str().unwrap_or_default();
    match ty {
        _ if matches!(system, "description" | "environment") => FieldKind::Textarea,
        "string" if custom.ends_with(":textarea") => FieldKind::Textarea,
        "string" => FieldKind::Text,
        "number" => FieldKind::Number,
        "date" => FieldKind::Date,
        "option" | "priority" | "version" | "component" => FieldKind::Select,
        "array" if matches!(items, "option" | "version" | "component") => FieldKind::Multiselect,
        _ => FieldKind::Unsupported,
    }
}

/// Parse one entry of the createmeta `fields` list.
pub fn parse_create_field(v: &Value) -> CreateField {
    let id = [&v["fieldId"], &v["key"]]
        .into_iter()
        .map(str_of)
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    let options = v["allowedValues"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|o| FieldOption {
                    id: str_of(&o["id"]),
                    label: [&o["name"], &o["value"]]
                        .into_iter()
                        .filter_map(Value::as_str)
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                })
                .filter(|o| !o.id.is_empty())
                .collect()
        })
        .unwrap_or_default();
    CreateField {
        name: v["name"].as_str().unwrap_or(&id).to_string(),
        required: v["required"].as_bool().unwrap_or(false),
        has_default: v["hasDefaultValue"].as_bool().unwrap_or(false),
        kind: field_kind(&v["schema"]),
        options,
        id,
    }
}

/// Fields Testmate fills itself or that Jira sets on its own.
const OWN_FIELDS: &[&str] = &[
    "project",
    "issuetype",
    "summary",
    "description",
    "labels",
    "environment",
    "reporter",
    "attachment",
    "issuelinks",
];

/// What the bug form shows from the create screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenPlan {
    /// Rendered: required fields Testmate can fill, plus Priority.
    pub fields: Vec<CreateField>,
    pub has_description: bool,
    pub has_environment: bool,
}

/// Check the create screen (K-R1 items 2-3): Labels must be on it, and every
/// required field Testmate does not fill must be one it can render.
pub fn plan_screen(project: &str, fields: &[CreateField]) -> Result<ScreenPlan, String> {
    if !fields.iter().any(|f| f.id == "labels") {
        return Err(labels_missing(project));
    }
    let mut plan = ScreenPlan {
        has_description: fields.iter().any(|f| f.id == "description"),
        has_environment: fields.iter().any(|f| f.id == "environment"),
        ..ScreenPlan::default()
    };
    for f in fields {
        if OWN_FIELDS.contains(&f.id.as_str()) && f.id != "reporter" {
            continue;
        }
        let must = f.required && !f.has_default;
        if f.id == "reporter" {
            if must {
                return Err(cant_fill(project, &f.name));
            }
            continue;
        }
        let show = must || (f.id == "priority" && f.kind == FieldKind::Select);
        if !show {
            continue;
        }
        if f.kind == FieldKind::Unsupported
            || (matches!(f.kind, FieldKind::Select | FieldKind::Multiselect) && f.options.is_empty())
        {
            return Err(cant_fill(project, &f.name));
        }
        plan.fields.push(CreateField {
            required: must,
            ..f.clone()
        });
    }
    Ok(plan)
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s[r].parse::<u32>().ok();
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && (1..=days).contains(&d)
}

fn is_blank(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// The value sent for one field (K-R1 item 3), or `None` to leave it out.
/// Input values come from the bug form: strings, a number, an option id,
/// or a list of option ids.
pub fn field_value(f: &CreateField, input: Option<&Value>) -> Result<Option<Value>, String> {
    let v = input.unwrap_or(&Value::Null);
    if is_blank(v) {
        return if f.required {
            Err(format!("{} is required.", f.name))
        } else {
            Ok(None)
        };
    }
    let bad = || format!("{} has a value Jira can't take.", f.name);
    // The bug form sends `{id}` for an option (contract K, `ui/bugs.js`);
    // a bare id is taken too. The `{id}` shape was refused before F10-16.
    let option = |id: &Value| {
        let id = match id {
            Value::Object(m) => m.get("id").map(str_of).unwrap_or_default(),
            other => str_of(other),
        };
        f.options
            .iter()
            .any(|o| o.id == id)
            .then(|| json!({"id": id}))
            .ok_or_else(bad)
    };
    let out = match f.kind {
        FieldKind::Text => {
            let s = v.as_str().ok_or_else(bad)?.trim();
            let n = s.chars().count();
            if n > TEXT_FIELD_MAX {
                return Err(too_long(&f.name, n, TEXT_FIELD_MAX));
            }
            json!(s)
        }
        FieldKind::Textarea => {
            let s = v.as_str().ok_or_else(bad)?.trim();
            let n = s.chars().count();
            if n > BUG_TEXT_MAX {
                return Err(too_long(&f.name, n, BUG_TEXT_MAX));
            }
            plain_adf(s)
        }
        FieldKind::Number => {
            let n = match v {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.trim().parse::<f64>().ok(),
                _ => None,
            }
            .filter(|n| n.is_finite())
            .ok_or_else(bad)?;
            json!(n)
        }
        FieldKind::Select => option(v)?,
        FieldKind::Multiselect => {
            let ids = v.as_array().ok_or_else(bad)?;
            let mut seen = Vec::new();
            for id in ids {
                let o = option(id)?;
                if !seen.contains(&o) {
                    seen.push(o);
                }
            }
            Value::Array(seen)
        }
        FieldKind::Date => {
            let s = v.as_str().ok_or_else(bad)?.trim();
            if !valid_date(s) {
                return Err(format!("{}: use a date like 2027-06-30.", f.name));
            }
            json!(s)
        }
        FieldKind::Unsupported => return Err(bad()),
    };
    Ok(Some(out))
}

/// Everything the create POST needs, already checked.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateInput<'a> {
    pub project: &'a str,
    pub issue_type_id: &'a str,
    pub summary: &'a str,
    pub uuid: Uuid,
    pub description: Option<Value>,
    pub environment: Option<String>,
    /// Field id → already shaped value.
    pub extra: Map<String, Value>,
}

/// The `POST /rest/api/3/issue` body. `labels` is always `testmate` plus
/// the idempotency label.
pub fn create_body(c: &CreateInput<'_>) -> Value {
    let mut fields = Map::new();
    fields.insert("project".into(), json!({"key": c.project}));
    fields.insert("issuetype".into(), json!({"id": c.issue_type_id}));
    fields.insert("summary".into(), json!(c.summary));
    fields.insert("labels".into(), json!([LABEL, bug_label(c.uuid)]));
    if let Some(d) = &c.description {
        fields.insert("description".into(), d.clone());
    }
    if let Some(e) = c.environment.as_deref().filter(|e| !e.trim().is_empty()) {
        fields.insert("environment".into(), plain_adf(e));
    }
    for (k, v) in &c.extra {
        fields.entry(k.clone()).or_insert_with(|| v.clone());
    }
    json!({ "fields": fields })
}

#[cfg(test)]
#[path = "jira_bug_tests.rs"]
mod tests;
