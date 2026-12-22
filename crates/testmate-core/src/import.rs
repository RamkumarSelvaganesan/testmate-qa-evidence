//! Test case importers (PRD M1 and "Test case input formats").
//!
//! Excel and CSV use one row per step; plain text uses `#` headings and
//! numbered or dashed steps. Every importer returns the good cases plus the
//! bad rows with their row number and reason (AC-M01.N1).

use crate::model::{StepSpec, TestCase};

mod decode;
#[cfg(any(feature = "xlsx", test))]
mod display;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRow {
    /// 1-based row or line number in the source file.
    pub row: usize,
    pub reason: String,
}

/// Something the tester should know that did not drop any row, such as a
/// duplicate case ID that was loaded with a suffix (EC-2.05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// 1-based row or line number in the source file; 0 for the whole file
    /// (such as which sheet was read).
    pub row: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportReport {
    pub cases: Vec<TestCase>,
    pub bad_rows: Vec<BadRow>,
    pub notes: Vec<Note>,
    /// `.txt`/`.md` lines that are ordinary prose (no heading or step marker).
    /// They are skipped on purpose and not listed as bad rows.
    pub ignored_lines: usize,
}

/// Why a file could not be imported. Every message is a full sentence for the
/// tester; [`ImportError::code`] is a stable word for the UI.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// No column matches a required name. `file` is empty when the caller did
    /// not give a file name; `found` is the header row as read; `sheets` lists
    /// each visible sheet checked with its headers when a workbook has several.
    #[error("{}", missing_column_message(.file, .column, .found, .sheets))]
    MissingColumn {
        file: String,
        column: &'static str,
        found: Vec<String>,
        sheets: Vec<(String, Vec<String>)>,
    },
    /// The extension, lower case without the dot ("" when there is none).
    #[error("{}", unsupported_message(.0))]
    Unsupported(String),
    #[error(
        "This is an old .xls workbook. Open it in Excel, choose File → Save As → Excel Workbook (.xlsx), \
         and open the new file."
    )]
    LegacyXls,
    #[error("This workbook is password-protected. Save a copy without a password and import that.")]
    PasswordProtected,
    #[error(
        "This workbook could not be opened. It may be damaged or not an Excel file. \
         Open it in Excel, save it again as .xlsx, and import that."
    )]
    Damaged,
    #[error("The file could not be read: {0}.")]
    Read(String),
}

impl ImportError {
    /// Stable code: `missingColumn` (the UI can offer column mapping),
    /// `unsupported`, `legacyXls`, `passwordProtected`, `damaged`, `read`.
    pub fn code(&self) -> &'static str {
        match self {
            ImportError::MissingColumn { .. } => "missingColumn",
            ImportError::Unsupported(_) => "unsupported",
            ImportError::LegacyXls => "legacyXls",
            ImportError::PasswordProtected => "passwordProtected",
            ImportError::Damaged => "damaged",
            ImportError::Read(_) => "read",
        }
    }

    /// Facts the UI needs to help, as JSON; `null` when there are none.
    /// `missingColumn`: `{missing, required, found, sheet, sheets}` where
    /// `found` is the header row as shown (blank cells dropped, line breaks as
    /// spaces), `sheet` is the sheet it came from (`null` for CSV and text) and
    /// `sheets` lists every visible sheet checked as `{name, found}`.
    pub fn details(&self) -> serde_json::Value {
        let clean = |found: &[String]| -> Vec<String> {
            found
                .iter()
                .map(|h| clean_header(h))
                .filter(|h| !h.is_empty())
                .collect()
        };
        match self {
            ImportError::MissingColumn {
                column, found, sheets, ..
            } => serde_json::json!({
                "missing": column,
                "required": REQUIRED_COLUMNS,
                "found": clean(found),
                "sheet": sheets.first().map(|(name, _)| name),
                "sheets": sheets
                    .iter()
                    .map(|(name, found)| serde_json::json!({ "name": name, "found": clean(found) }))
                    .collect::<Vec<_>>(),
            }),
            ImportError::Unsupported(ext) => serde_json::json!({ "extension": ext }),
            _ => serde_json::Value::Null,
        }
    }
}

/// The columns every Excel or CSV file needs.
pub const REQUIRED_COLUMNS: [&str; 2] = ["Title", "Step"];

/// The headers the tester picked for Title and Step in the column-mapping
/// dialog (EC-2.04), and the sheet they are on. Names match a header the way
/// aliases do (case, spaces, a trailing `*`). Other columns keep their aliases.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct ColumnMapping {
    pub title: String,
    pub step: String,
    #[serde(default)]
    pub sheet: Option<String>,
}

/// A header as the tester sees it on one line: wrapped cells and runs of
/// spaces become one space.
fn clean_header(h: &str) -> String {
    h.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Other header names accepted for each required column (see [`map_columns`]).
fn aliases(column: &str) -> &'static str {
    match column {
        "Title" => "Test Case or Scenario",
        _ => "Steps, Action or Test Step",
    }
}

fn missing_column_message(file: &str, column: &str, found: &[String], sheets: &[(String, Vec<String>)]) -> String {
    const MAX: usize = 12;
    let list = |found: &[String]| -> String {
        // Wrapped header cells are shown on one line (P2-5).
        let names: Vec<String> = found
            .iter()
            .map(|h| clean_header(h))
            .filter(|h| !h.is_empty())
            .collect();
        match names.len() {
            0 => "no headers in the first row".to_string(),
            n if n > MAX => format!("{}, and {} more", names[..MAX].join(", "), n - MAX),
            _ => names.join(", "),
        }
    };
    let prefix = if file.is_empty() {
        String::new()
    } else {
        format!("{file}: ")
    };
    let fix = format!(
        "Rename one header to {column} (or {}) and open the file again.",
        aliases(column)
    );
    if sheets.len() > 1 {
        let checked: Vec<String> = sheets.iter().map(|(n, h)| format!("\"{n}\" ({})", list(h))).collect();
        let head = if prefix.is_empty() {
            format!("No sheet has a {column} column")
        } else {
            format!("{prefix}no sheet has a {column} column")
        };
        return format!("{head}. Sheets checked: {}. {fix}", checked.join("; "));
    }
    let head = if file.is_empty() {
        format!("No {column} column")
    } else {
        format!("{file}: no {column} column")
    };
    format!("{head}. Found: {}. {fix}", list(found))
}

fn unsupported_message(ext: &str) -> String {
    let what = if ext.is_empty() {
        "this kind of file".to_string()
    } else {
        format!(".{ext} files")
    };
    format!("Testmate can't open {what}. Save it as .xlsx, .csv, .txt or .md and open that file.")
}

/// Pick an importer from the file name.
pub fn import_bytes(file_name: &str, bytes: &[u8]) -> Result<ImportReport, ImportError> {
    import_bytes_mapped(file_name, bytes, None)
}

/// [`import_bytes`] with the tester's column mapping for Excel and CSV
/// (EC-2.04); text files have no columns and ignore it.
pub fn import_bytes_mapped(
    file_name: &str,
    bytes: &[u8],
    mapping: Option<&ColumnMapping>,
) -> Result<ImportReport, ImportError> {
    let lower = file_name.to_ascii_lowercase();
    let ext = match lower.rsplit_once('.') {
        Some((_, e)) => e,
        None => "",
    };
    let result = match ext {
        "txt" | "md" => {
            let (text, lossy) = decode::text(bytes);
            let mut report = from_text(&text);
            if lossy {
                let rows = text
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| l.contains('\u{FFFD}'))
                    .map(|(i, _)| i + 1);
                unreadable_notes(&mut report, rows);
            }
            Ok(report)
        }
        "csv" => csv_mapped(bytes, mapping),
        #[cfg(feature = "xlsx")]
        "xlsx" | "xlsm" => xlsx_mapped(bytes, mapping),
        "xls" => Err(ImportError::LegacyXls),
        other => Err(ImportError::Unsupported(other.to_string())),
    };
    result.map_err(|e| match e {
        ImportError::MissingColumn {
            column, found, sheets, ..
        } => ImportError::MissingColumn {
            file: file_name.to_string(),
            column,
            found,
            sheets,
        },
        other => other,
    })
}

/// Case IDs stay unique: a repeated ID is loaded as `TC-014 (2)`, `(3)`, …
/// with a note, never dropped (EC-2.05).
#[derive(Default)]
struct UniqueIds(std::collections::HashSet<String>);

impl UniqueIds {
    fn push(&mut self, report: &mut ImportReport, mut case: TestCase, row: usize) {
        if case.steps.is_empty() {
            return;
        }
        if !self.0.contains(&case.case_id) {
            self.0.insert(case.case_id.clone());
            report.cases.push(case);
            return;
        }
        let base = case.case_id.clone();
        let mut n = 2;
        let unique = loop {
            let candidate = format!("{base} ({n})");
            if !self.0.contains(&candidate) {
                break candidate;
            }
            n += 1;
        };
        report.notes.push(Note {
            row,
            text: format!("Case ID {base} is used more than once; this one is loaded as {unique}."),
        });
        self.0.insert(unique.clone());
        case.case_id = unique;
        report.cases.push(case);
    }
}

// ---------- plain text ----------

/// `# TC-014 Title @jira QA-1423`, then `1. step => expected` or `- step`.
///
/// Rules (P2-1, owner decision F03-18):
/// - Ordinary prose lines are skipped and counted in `ignored_lines`.
/// - A deeper heading without a case ID inside a case (`### Steps` under
///   `## TC-1 Login`) is a section label, not a new case; it is counted too.
/// - A heading with a case ID but no steps is a bad row, so no case is lost
///   silently; a heading without an ID and without steps is a section title.
pub fn from_text(text: &str) -> ImportReport {
    struct Open {
        case: TestCase,
        row: usize,
        level: usize,
        has_id: bool,
    }
    let mut report = ImportReport::default();
    let mut ids = UniqueIds::default();
    let mut current: Option<Open> = None;
    let mut auto_id = 0;
    let mut close = |report: &mut ImportReport, ids: &mut UniqueIds, open: Open| {
        let Open {
            mut case, row, has_id, ..
        } = open;
        if case.steps.is_empty() {
            if has_id {
                report.bad_rows.push(BadRow {
                    row,
                    reason: format!("Heading {} has no steps", case.case_id),
                });
            } else {
                report.ignored_lines += 1;
            }
            return;
        }
        if !has_id {
            auto_id += 1;
            case.case_id = format!("CASE-{auto_id}");
        }
        ids.push(report, case, row);
    };
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            let level = line.chars().take_while(|c| *c == '#').count();
            let head = line[level..].trim();
            let (head, jira) = split_jira(head);
            let (case_id, title) = split_case_id(&head);
            if case_id.is_none() && current.as_ref().is_some_and(|c| level > c.level) {
                report.ignored_lines += 1;
                continue;
            }
            if let Some(open) = current.take() {
                close(&mut report, &mut ids, open);
            }
            let has_id = case_id.is_some();
            let case = TestCase {
                case_id: case_id.unwrap_or_default(),
                title,
                jira_key: jira,
                ..Default::default()
            };
            current = Some(Open {
                case,
                row: i + 1,
                level,
                has_id,
            });
            continue;
        }
        let Some(step_text) = strip_list_marker(line) else {
            report.ignored_lines += 1;
            continue;
        };
        let Some(open) = current.as_mut() else {
            report.bad_rows.push(BadRow {
                row: i + 1,
                reason: "Step before any # heading".into(),
            });
            continue;
        };
        let (text, expected) = match step_text.split_once("=>") {
            Some((a, b)) => (
                a.trim().to_string(),
                Some(b.trim().to_string()).filter(|s| !s.is_empty()),
            ),
            None => (step_text.trim().to_string(), None),
        };
        if text.is_empty() {
            report.bad_rows.push(BadRow {
                row: i + 1,
                reason: "Empty step".into(),
            });
            continue;
        }
        open.case.steps.push(StepSpec {
            text,
            expected,
            test_data: None,
        });
    }
    if let Some(open) = current {
        close(&mut report, &mut ids, open);
    }
    report
}

fn split_jira(head: &str) -> (String, Option<String>) {
    match head.find("@jira") {
        Some(pos) => {
            let key = head[pos + 5..].split_whitespace().next().map(str::to_string);
            (head[..pos].trim().to_string(), key)
        }
        None => (head.to_string(), None),
    }
}

/// `TC-014 Place an order` → (Some("TC-014"), "Place an order"). An ID is a
/// first word with a letter, a dash or digits, and at least one digit.
fn split_case_id(head: &str) -> (Option<String>, String) {
    let mut parts = head.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("").trim();
    let looks_like_id = first.chars().any(|c| c.is_ascii_digit())
        && first.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if looks_like_id && !rest.is_empty() {
        (Some(first.to_string()), rest.to_string())
    } else {
        (None, head.to_string())
    }
}

/// `- step`, `* step`, `+ step`, `1. step`, `1) step`, and `1.step` typed
/// without the space (P2-1). `1.5 kg` is prose, not a step.
fn strip_list_marker(line: &str) -> Option<&str> {
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(m) {
            return Some(rest);
        }
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &line[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r);
        }
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            if r.chars()
                .next()
                .is_some_and(|c| !c.is_whitespace() && !c.is_ascii_digit())
            {
                return Some(r);
            }
        }
    }
    None
}

// ---------- cases an AI app writes (MCP `case_create_from_text`) ----------

/// The file the cases written by AI apps go to, in the app's data folder
/// (spec-mcp.md L-E3 §3).
pub const AGENT_CASES_FILE: &str = "Agent cases.md";

/// Case IDs of cases written by AI apps: `AG-1`, `AG-2`, …
pub const AGENT_CASE_PREFIX: &str = "AG-";

/// Why an AI app's text is not a test case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentCaseError {
    /// The title is empty once cleaned.
    EmptyTitle,
    /// No line holds a step.
    NoSteps,
    /// The title, a step or an expected result is over its limit.
    TooLong(crate::limits::TooLong),
}

/// The next free `AG-n` case ID in an "Agent cases.md" text.
pub fn next_agent_case_id(existing: &str) -> String {
    let n = from_text(existing)
        .cases
        .iter()
        .filter_map(|c| c.case_id.strip_prefix(AGENT_CASE_PREFIX)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{AGENT_CASE_PREFIX}{}", n.saturating_add(1))
}

/// One cleaned line: S-3 (no control, format or bidi characters, one space
/// for each run of whitespace).
fn agent_line(s: &str) -> String {
    crate::sanitize::clean_untrusted(s)
}

/// One `# AG-n Title` section for "Agent cases.md" from an AI app's title
/// and text, one step per line as in a `.txt` test case (`1. step =>
/// expected`, `- step` or a bare line). `by` is a prose line saying who
/// wrote it; the importer skips prose, so it never becomes a step.
///
/// The text can't add a second case or set a Jira key: a heading line in
/// it is a step, and `@jira` in the title is plain text. Parsing the
/// section with [`from_text`] gives exactly this one case. Returns the
/// section (ending with a blank line) and its step count.
pub fn agent_case_section(case_id: &str, title: &str, text: &str, by: &str) -> Result<(String, usize), AgentCaseError> {
    use crate::limits::{check, Field};
    let title = agent_line(title)
        .trim_start_matches('#')
        .trim()
        .replace("@jira", "jira");
    if title.is_empty() {
        return Err(AgentCaseError::EmptyTitle);
    }
    check(Field::Title, &title).map_err(AgentCaseError::TooLong)?;
    let mut steps = Vec::new();
    for raw in text.lines() {
        let line = agent_line(raw);
        let line = strip_list_marker(&line).unwrap_or(&line).trim_start_matches('#').trim();
        let (step, expected) = match line.split_once("=>") {
            Some((a, b)) if !a.trim().is_empty() => (a.trim().to_string(), b.trim().to_string()),
            Some((_, b)) => (b.trim().to_string(), String::new()),
            None => (line.to_string(), String::new()),
        };
        if step.is_empty() {
            continue;
        }
        check(Field::StepText, &step).map_err(AgentCaseError::TooLong)?;
        check(Field::Expected, &expected).map_err(AgentCaseError::TooLong)?;
        steps.push((step, expected));
    }
    if steps.is_empty() {
        return Err(AgentCaseError::NoSteps);
    }
    let mut out = format!("# {case_id} {title}\n\n{}\n\n", agent_line(by));
    for (k, (step, expected)) in steps.iter().enumerate() {
        // `=>` inside the step would split it again on import.
        let step = step.replace("=>", "->");
        if expected.is_empty() {
            out.push_str(&format!("{}. {step}\n", k + 1));
        } else {
            out.push_str(&format!("{}. {step} => {expected}\n", k + 1));
        }
    }
    out.push('\n');
    Ok((out, steps.len()))
}

// ---------- rows (CSV and Excel) ----------

#[derive(Debug, Default, Clone, Copy)]
struct Columns {
    case_id: Option<usize>,
    title: usize,
    step: usize,
    expected: Option<usize>,
    test_data: Option<usize>,
    pre: Option<usize>,
    post: Option<usize>,
    priority: Option<usize>,
    jira: Option<usize>,
}

/// Header for matching: lower case, `_` and `-` as spaces, any whitespace
/// (line breaks from wrapped cells, non-breaking spaces) folded to one space,
/// and a trailing required-field mark or colon dropped: "Title *", "Step:" (P2-5).
fn norm(h: &str) -> String {
    let lower = h.to_lowercase().replace(['_', '-'], " ");
    let folded = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    folded.trim_end_matches(['*', ':', ' ']).to_string()
}

fn find(headers: &[String], names: &[&str]) -> Option<usize> {
    headers.iter().position(|h| names.contains(&norm(h).as_str()))
}

fn map_columns(headers: &[String], mapping: Option<&ColumnMapping>) -> Result<Columns, ImportError> {
    let missing = |column| ImportError::MissingColumn {
        file: String::new(),
        column,
        found: headers.to_vec(),
        sheets: Vec::new(),
    };
    // A mapped name replaces the aliases of its column (EC-2.04).
    let picked = |name: &str| {
        let want = norm(name);
        headers.iter().position(|h| !want.is_empty() && norm(h) == want)
    };
    let title = match mapping {
        Some(m) => picked(&m.title),
        None => find(
            headers,
            &["title", "test case", "scenario", "test case title", "summary"],
        ),
    };
    let step = match mapping {
        Some(m) => picked(&m.step),
        None => find(headers, &["step", "steps", "action", "test step", "step description"]),
    };
    Ok(Columns {
        case_id: find(headers, &["case id", "test case id", "id", "tc id"]),
        title: title.ok_or_else(|| missing("Title"))?,
        step: step.ok_or_else(|| missing("Step"))?,
        expected: find(headers, &["expected", "expected result", "expected results"]),
        test_data: find(headers, &["test data", "data"]),
        pre: find(headers, &["preconditions", "precondition", "pre conditions"]),
        post: find(headers, &["postconditions", "postcondition", "post conditions"]),
        priority: find(headers, &["priority"]),
        jira: find(headers, &["jira", "jira key", "issue", "issue key"]),
    })
}

/// Formula-looking text is kept as plain text, never evaluated (PRD input rules).
fn cell(row: &[String], i: Option<usize>) -> Option<String> {
    let v = row.get(i?)?.trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

/// How many non-empty rows are searched for the header row (F03-13).
const HEADER_SCAN_ROWS: usize = 20;

/// A sheet or CSV as rows `(row number, cells)`. The header row is the first
/// of the first 20 non-empty rows that has a Title and a Step column, so a
/// title or blank rows above it are skipped (F03-13, EC-2.03). `first_line`
/// is the row a header normally sits on; a later one gets a note.
fn from_table(
    mut rows: Vec<(usize, Vec<String>)>,
    first_line: usize,
    mapping: Option<&ColumnMapping>,
) -> Result<ImportReport, ImportError> {
    let filled = |r: &[String]| r.iter().any(|c| !c.trim().is_empty());
    let candidates: Vec<usize> = (0..rows.len())
        .filter(|&i| filled(&rows[i].1))
        .take(HEADER_SCAN_ROWS)
        .collect();
    let Some(at) = candidates
        .iter()
        .copied()
        .find(|&i| map_columns(&rows[i].1, mapping).is_ok())
    else {
        // Report against the first filled row, as the tester sees it.
        let first = candidates.first().map(|&i| rows[i].1.clone()).unwrap_or_default();
        return map_columns(&first, mapping).map(|_| ImportReport::default());
    };
    let body = rows.split_off(at + 1);
    let (header_row, headers) = rows.pop().unwrap_or_default();
    let mut report = from_rows(headers, body.into_iter(), mapping)?;
    if header_row > first_line {
        report.notes.insert(
            0,
            Note {
                row: header_row,
                text: format!("Headers found on row {header_row}; the rows above it were skipped."),
            },
        );
    }
    Ok(report)
}

fn from_rows(
    headers: Vec<String>,
    rows: impl Iterator<Item = (usize, Vec<String>)>,
    mapping: Option<&ColumnMapping>,
) -> Result<ImportReport, ImportError> {
    let cols = map_columns(&headers, mapping)?;
    let mut report = ImportReport::default();
    let mut ids = UniqueIds::default();
    // The case being read, the case ID as written in the file (before any
    // duplicate suffix) and its first row.
    let mut current: Option<(TestCase, Option<String>, usize)> = None;
    for (row_no, row) in rows {
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let id = cell(&row, cols.case_id);
        let title = cell(&row, Some(cols.title));
        let starts_new = match (&current, &id, &title) {
            (None, _, _) => true,
            (Some((_, raw, _)), Some(id), _) => raw.as_ref() != Some(id),
            (Some(_), None, Some(_)) => cols.case_id.is_none(),
            _ => false,
        };
        if starts_new {
            if let Some((c, _, first)) = current.take() {
                ids.push(&mut report, c, first);
            }
            let Some(title) = title.clone().or_else(|| id.clone()) else {
                report.bad_rows.push(BadRow {
                    row: row_no,
                    reason: "No title for a new test case".into(),
                });
                continue;
            };
            let case_id = id.clone().unwrap_or_else(|| format!("CASE-{}", report.cases.len() + 1));
            let case = TestCase {
                case_id,
                title,
                preconditions: cell(&row, cols.pre),
                postconditions: cell(&row, cols.post),
                priority: cell(&row, cols.priority),
                jira_key: cell(&row, cols.jira),
                steps: Vec::new(),
            };
            current = Some((case, id.clone(), row_no));
        }
        let Some((case, _, _)) = current.as_mut() else {
            continue;
        };
        match cell(&row, Some(cols.step)) {
            Some(text) => case.steps.push(StepSpec {
                text,
                expected: cell(&row, cols.expected),
                test_data: cell(&row, cols.test_data),
            }),
            None => report.bad_rows.push(BadRow {
                row: row_no,
                reason: "No step text".into(),
            }),
        }
    }
    if let Some((c, _, first)) = current {
        ids.push(&mut report, c, first);
    }
    Ok(report)
}

/// CSV in any encoding Excel or Notepad saves (EC-2.07), with the separator
/// read from the header line.
pub fn from_csv(bytes: &[u8]) -> Result<ImportReport, ImportError> {
    csv_mapped(bytes, None)
}

fn csv_mapped(bytes: &[u8], mapping: Option<&ColumnMapping>) -> Result<ImportReport, ImportError> {
    let (text, lossy) = decode::text(bytes);
    let (sep, skip_sep_line) = decode::delimiter(&text);
    let body = if skip_sep_line {
        text.split_once('\n').map(|(_, rest)| rest).unwrap_or("")
    } else {
        &text
    };
    let first_line = if skip_sep_line { 2 } else { 1 };
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(false)
        .delimiter(sep)
        .from_reader(body.as_bytes());
    let mut rows = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| ImportError::Read(e.to_string()))?;
        rows.push((i + first_line, rec.iter().map(str::to_string).collect::<Vec<String>>()));
    }
    let bad_bytes: Vec<usize> = if lossy {
        rows.iter()
            .filter(|(_, r)| r.iter().any(|c| c.contains('\u{FFFD}')))
            .map(|(n, _)| *n)
            .collect()
    } else {
        Vec::new()
    };
    let mut report = from_table(rows, first_line, mapping)?;
    unreadable_notes(&mut report, bad_bytes.into_iter());
    Ok(report)
}

/// A UTF-8 file with a few bad bytes keeps its text; the rows with a bad
/// byte get a note and show `�` there (P2-6). At most 5 rows are named.
fn unreadable_notes(report: &mut ImportReport, rows: impl Iterator<Item = usize>) {
    let rows: Vec<usize> = rows.collect();
    for &row in rows.iter().take(5) {
        report.notes.push(Note {
            row,
            text: "This row has characters that could not be read; they show as \u{FFFD}. \
                   Save the file as UTF-8 and open it again."
                .into(),
        });
    }
    if rows.len() > 5 {
        report.notes.push(Note {
            row: rows[5],
            text: format!("{} more rows have characters that could not be read.", rows.len() - 5),
        });
    }
}

#[cfg(feature = "xlsx")]
/// Compound File (OLE) magic: an encrypted .xlsx is stored in one, as is a
/// legacy .xls renamed to .xlsx.
const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

#[cfg(feature = "xlsx")]
/// "EncryptedPackage" as a UTF-16LE directory entry name.
fn has_encrypted_package(bytes: &[u8]) -> bool {
    let needle: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
    bytes.windows(needle.len()).any(|w| w == needle.as_slice())
}

#[cfg(feature = "xlsx")]
pub fn from_xlsx(bytes: &[u8]) -> Result<ImportReport, ImportError> {
    xlsx_mapped(bytes, None)
}

#[cfg(feature = "xlsx")]
fn xlsx_mapped(bytes: &[u8], mapping: Option<&ColumnMapping>) -> Result<ImportReport, ImportError> {
    use calamine::{Reader, SheetType, SheetVisible, Xlsx};
    if bytes.starts_with(&CFB_MAGIC) {
        // Office stores a password-protected workbook as an OLE file with an
        // EncryptedPackage stream; any other OLE file is an old .xls.
        return Err(if has_encrypted_package(bytes) {
            ImportError::PasswordProtected
        } else {
            ImportError::LegacyXls
        });
    }
    let mut wb: Xlsx<_> =
        calamine::open_workbook_from_rs(std::io::Cursor::new(bytes)).map_err(|e: calamine::XlsxError| match e {
            calamine::XlsxError::Password => ImportError::PasswordProtected,
            _ => ImportError::Damaged,
        })?;
    // Hidden sheets (drop-down lists, lookups) are never test cases (P2-2).
    let all = wb.sheets_metadata().to_vec();
    let mut visible: Vec<String> = all
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet && s.visible == SheetVisible::Visible)
        .map(|s| s.name.clone())
        .collect();
    let hidden = all.len() - visible.len();
    // The mapping dialog names the sheet its headers came from.
    if let Some(sheet) = mapping.and_then(|m| m.sheet.as_ref()) {
        if visible.contains(sheet) {
            visible.retain(|n| n == sheet);
        }
    }
    if visible.is_empty() {
        return Err(ImportError::Read("the workbook has no visible sheets".into()));
    }
    let is_1904 = wb.has_1904_epoch();
    let mut checked: Vec<(String, Vec<String>)> = Vec::new();
    let mut first_error = None;
    for name in &visible {
        let grid = read_sheet(&mut wb, name, is_1904)?;
        let rows: Vec<(usize, Vec<String>)> = grid.into_iter().map(|(r, cells)| (r as usize + 1, cells)).collect();
        match from_table(rows, 1, mapping) {
            Ok(mut report) => {
                if !checked.is_empty() || (hidden > 0 && all.len() > 1) {
                    let skipped: Vec<&str> = checked.iter().map(|(n, _)| n.as_str()).collect();
                    let text = if skipped.is_empty() {
                        format!("Read sheet \"{name}\". Hidden sheets are skipped.")
                    } else {
                        format!(
                            "Read sheet \"{name}\". Skipped {}: no Title and Step columns.",
                            quote_list(&skipped)
                        )
                    };
                    report.notes.insert(0, Note { row: 0, text });
                }
                return Ok(report);
            }
            Err(ImportError::MissingColumn { column, found, .. }) => {
                checked.push((name.clone(), found.clone()));
                first_error.get_or_insert(ImportError::MissingColumn {
                    file: String::new(),
                    column,
                    found,
                    sheets: Vec::new(),
                });
            }
            Err(e) => return Err(e),
        }
    }
    match first_error {
        // Every visible sheet checked is named, so the UI knows the sheet too.
        Some(ImportError::MissingColumn { column, found, .. }) => Err(ImportError::MissingColumn {
            file: String::new(),
            column,
            found,
            sheets: checked,
        }),
        Some(e) => Err(e),
        None => Err(ImportError::Damaged),
    }
}

#[cfg(feature = "xlsx")]
fn quote_list(names: &[&str]) -> String {
    names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")
}

/// One pass over a sheet: each value with its style, so cells keep the text
/// Excel shows (AC-M01.3). Rows come back in sheet order.
#[cfg(feature = "xlsx")]
fn read_sheet<RS: std::io::Read + std::io::Seek>(
    wb: &mut calamine::Xlsx<RS>,
    name: &str,
    is_1904: bool,
) -> Result<Vec<(u32, Vec<String>)>, ImportError> {
    use calamine::{DataRef, ExcelDateTime, ExcelDateTimeType};
    let mut reader = wb.worksheet_cells_reader(name).map_err(|_| ImportError::Damaged)?;
    let mut grid: Vec<(u32, Vec<String>)> = Vec::new();
    let mut in_order = true;
    while let Some((c, style_id)) = reader.next_cell_with_style_id().map_err(|_| ImportError::Damaged)? {
        let format = reader.styles().get(style_id).and_then(|s| s.number_format.as_ref());
        // Built-in date formats 14 and 22 are locale-dependent; en-US shows these.
        let code = match format.and_then(|f| f.format_id) {
            Some(14) => "m/d/yyyy",
            Some(22) => "m/d/yyyy h:mm",
            _ => format.map(|f| f.format_code.as_str()).unwrap_or("General"),
        };
        let text = match c.get_value() {
            DataRef::Empty => continue,
            DataRef::String(s) => s.clone(),
            DataRef::SharedString(s) => (*s).to_string(),
            DataRef::Float(f) => display::number(*f, code),
            DataRef::Int(i) => display::number(*i as f64, code),
            DataRef::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            DataRef::DateTime(d) => {
                // Round to the second unless the format shows fractions, as Excel does.
                let serial = d.as_f64();
                let shown = if display::shows_fraction_of_second(code) {
                    *d
                } else {
                    let half: f64 = 0.5 / 86_400.0;
                    let kind = if d.is_duration() {
                        ExcelDateTimeType::TimeDelta
                    } else {
                        ExcelDateTimeType::DateTime
                    };
                    ExcelDateTime::new(serial + half.copysign(serial), kind, is_1904)
                };
                display::date_time(code, serial, shown.to_ymd_hms_milli())
            }
            DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => s.clone(),
            DataRef::Error(e) => e.to_string(),
        };
        let (r, col) = c.get_position();
        match grid.last() {
            Some((last, _)) if *last == r => {}
            last => {
                in_order &= last.is_none_or(|(l, _)| *l < r);
                grid.push((r, Vec::with_capacity(8)));
            }
        }
        let Some((_, row)) = grid.last_mut() else {
            continue;
        };
        let col = col as usize;
        if row.len() <= col {
            row.resize(col + 1, String::new());
        }
        row[col] = text;
    }
    if !in_order {
        // Merge cells of a row that appeared twice, keeping the later value.
        grid.sort_by_key(|(r, _)| *r);
        grid.dedup_by(|later, earlier| {
            if later.0 != earlier.0 {
                return false;
            }
            for (i, v) in std::mem::take(&mut later.1).into_iter().enumerate() {
                if earlier.1.len() <= i {
                    earlier.1.resize(i + 1, String::new());
                }
                if !v.is_empty() {
                    earlier.1[i] = v;
                }
            }
            true
        });
    }
    Ok(grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ★ = fails on the code before the F03 fixes (checked against a copy of it).

    const TXT: &str = "# TC-014 Place an order as a guest @jira QA-1423\n\
        1. Search for wireless headphones => Matching products are listed\n\
        2. Open a product and add it to the cart => Cart count shows 1\n\
        - Open the cart\n\
        \n\
        # Apply a coupon\n\
        1) Apply SAVE10 => Discount shown\n\
        stray line\n";

    #[test]
    fn text_cases_and_steps() {
        let r = from_text(TXT);
        assert_eq!(r.cases.len(), 2);
        let c = &r.cases[0];
        assert_eq!(c.case_id, "TC-014");
        assert_eq!(c.title, "Place an order as a guest");
        assert_eq!(c.jira_key.as_deref(), Some("QA-1423"));
        assert_eq!(c.steps.len(), 3);
        assert_eq!(c.steps[1].expected.as_deref(), Some("Cart count shows 1"));
        assert_eq!(r.cases[1].case_id, "CASE-1");
    }

    /// ★ F03-18 (owner decision): prose lines are ignored and counted, not bad rows.
    #[test]
    fn text_prose_lines_are_ignored_not_bad_rows() {
        let r = from_text(TXT);
        assert_eq!(r.bad_rows, vec![]);
        assert_eq!(r.ignored_lines, 1);
        let md = "# Release notes\nThis paragraph is prose.\n## TC-014 Place an order\n1. Search => Listed\n";
        let r = import_bytes("notes.md", md.as_bytes()).unwrap();
        // The prose line and the "# Release notes" heading with no steps.
        assert_eq!((r.cases.len(), r.bad_rows.len(), r.ignored_lines), (1, 0, 2));
        // A real step marker in the wrong place is still reported.
        let r = from_text("1. Orphan step\n# TC-1 Case\n1. Step\n");
        assert_eq!(
            r.bad_rows,
            vec![BadRow {
                row: 1,
                reason: "Step before any # heading".into()
            }]
        );
    }

    /// ★ EC-2.05 / basics: two headings with one ID both load, the second suffixed.
    #[test]
    fn text_duplicate_ids_get_a_suffix() {
        let r = from_text("# TC-1 First\n1. a\n# TC-1 Second\n1. b\n# TC-1 Third\n1. c\n");
        let ids: Vec<&str> = r.cases.iter().map(|c| c.case_id.as_str()).collect();
        assert_eq!(ids, ["TC-1", "TC-1 (2)", "TC-1 (3)"]);
        assert_eq!(r.notes.len(), 2);
        assert_eq!(r.notes[0].row, 3);
    }

    /// ★ P2-1: no silent loss in .txt/.md. `1.Open` is a step, a case
    /// heading without steps is a bad row, and Markdown sub-headings inside a
    /// case are section labels, not cases.
    #[test]
    fn text_rules_lose_nothing_silently() {
        let r = from_text("# TC-1 Login\n1.Open page\n2)Type user\n+ Submit\n1.5 kg is prose\n# TC-2 Empty\n");
        assert_eq!(r.cases.len(), 1);
        let steps: Vec<&str> = r.cases[0].steps.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(steps, ["Open page", "Type user", "Submit"]);
        assert_eq!(
            r.bad_rows,
            vec![BadRow {
                row: 6,
                reason: "Heading TC-2 has no steps".into()
            }]
        );
        assert_eq!(r.ignored_lines, 1);
        let md = "# Release notes\n\nSome prose.\n\n## TC-1 Login works\n\n### Steps\n\n1. Open the app\n\n\
                  ### Expected\n\n- Home page is shown\n\n## TC-2 Logout\n1. Click logout\n";
        let r = import_bytes("cases.md", md.as_bytes()).unwrap();
        let ids: Vec<&str> = r.cases.iter().map(|c| c.case_id.as_str()).collect();
        assert_eq!(ids, ["TC-1", "TC-2"]);
        assert_eq!(r.cases[0].title, "Login works");
        assert_eq!(r.cases[0].steps.len(), 2);
        assert_eq!(r.bad_rows, vec![]);
        // "# Release notes" (no ID, no steps), prose, "### Steps", "### Expected".
        assert_eq!(r.ignored_lines, 4);
    }

    /// ★ P2-6: a UTF-8 CSV with one bad byte keeps its other text and names the row.
    #[test]
    fn csv_bad_byte_is_a_note_not_mojibake() {
        let mut b = "Case ID,Title,Step\nTC-1,உள்நுழை Café,Open\nTC-2,Bad "
            .as_bytes()
            .to_vec();
        b.push(0xFF);
        b.extend(b" byte,Open\n");
        let r = import_bytes("cases.csv", &b).unwrap();
        assert_eq!(r.cases[0].title, "உள்நுழை Café");
        assert_eq!(r.cases[1].title, "Bad \u{FFFD} byte");
        assert_eq!(r.notes.len(), 1);
        assert_eq!(r.notes[0].row, 3);
    }

    /// ★ F03-13 / EC-2.03: a title row and blank rows above the header are
    /// skipped, with a note naming the header row.
    #[test]
    fn csv_header_row_is_found_below_a_title() {
        let csv = "Demo Store regression suite,,\n,,\nCase ID,Title,Step\nTC-1,Login,Open\nTC-1,,\n";
        let r = import_bytes("suite.csv", csv.as_bytes()).unwrap();
        assert_eq!(r.cases[0].case_id, "TC-1");
        assert_eq!(
            r.notes[0],
            Note {
                row: 3,
                text: "Headers found on row 3; the rows above it were skipped.".into()
            }
        );
        assert_eq!(r.bad_rows[0].row, 5, "row numbers stay the file's own");
        // Header on row 1 (or after Excel's sep= line): no note.
        assert!(from_csv(b"Title,Step\nLogin,Open\n").unwrap().notes.is_empty());
        assert!(from_csv(b"sep=;\nTitle;Step\nLogin;Open\n").unwrap().notes.is_empty());
        // Only the first 20 filled rows are searched; the error shows row 1.
        let mut far = "Intro\n".repeat(20);
        far.push_str("Title,Step\nLogin,Open\n");
        let e = import_bytes("far.csv", far.as_bytes()).unwrap_err();
        assert!(
            e.to_string().starts_with("far.csv: no Title column. Found: Intro."),
            "{e}"
        );
    }

    /// The structured error the UI gets for a missing column.
    #[test]
    fn missing_column_details_for_the_mapping_dialog() {
        let e = import_bytes("TC.csv", b"ID,Name\n,Step one\n").unwrap_err();
        assert_eq!(
            e.details(),
            serde_json::json!({
                "missing": "Title",
                "required": ["Title", "Step"],
                "found": ["ID", "Name"],
                "sheet": null,
                "sheets": [],
            })
        );
        assert_eq!(import_bytes("a.ods", b"x").unwrap_err().details()["extension"], "ods");
        assert!(import_bytes("a.xls", b"").unwrap_err().details().is_null());
    }

    /// EC-2.04: the tester's picked headers stand in for Title and Step.
    #[test]
    fn column_mapping_reads_a_file_with_other_header_names() {
        let csv = b"ID,Name,Do this,Expected\nTC-1,Login works,Open the page,Page shows\nTC-1,,Sign in,Signed in\n";
        let e = import_bytes("TC.csv", csv).unwrap_err();
        assert_eq!(e.code(), "missingColumn");
        let m = ColumnMapping {
            title: "name".into(),
            step: "Do  this *".into(),
            sheet: None,
        };
        let r = import_bytes_mapped("TC.csv", csv, Some(&m)).unwrap();
        assert_eq!(r.cases.len(), 1);
        assert_eq!(r.cases[0].case_id, "TC-1");
        assert_eq!(r.cases[0].title, "Login works");
        assert_eq!(r.cases[0].steps.len(), 2);
        assert_eq!(r.cases[0].steps[1].expected.as_deref(), Some("Signed in"));
        // A mapped name that is not a header still reports the missing column.
        let bad = ColumnMapping {
            title: "Nope".into(),
            step: "Do this".into(),
            sheet: None,
        };
        let e = import_bytes_mapped("TC.csv", csv, Some(&bad)).unwrap_err();
        assert_eq!(e.details()["missing"], "Title");
        assert_eq!(
            e.details()["found"],
            serde_json::json!(["ID", "Name", "Do this", "Expected"])
        );
        // The mapping arrives over IPC as JSON; `sheet` is optional.
        let m: ColumnMapping = serde_json::from_str(r#"{"title":"Name","step":"Do this"}"#).unwrap();
        assert_eq!(m.sheet, None);
    }

    const CSV: &str = "Case ID,Title,Step,Expected,Jira\n\
        TC-014,Place an order as a guest,Search for wireless headphones,Products listed,QA-1423\n\
        TC-014,,Open a product and add it to the cart,Cart count shows 1,\n\
        TC-014,,,,\n\
        TC-015,Apply a coupon,=SUM(1;2),Formula kept as text,\n\
        TC-015,,1-2,Leading zero 007 kept,\n";

    #[test]
    fn csv_groups_rows_and_keeps_text_as_is() {
        let r = from_csv(CSV.as_bytes()).unwrap();
        assert_eq!(r.cases.len(), 2);
        assert_eq!(r.cases[0].steps.len(), 2);
        assert_eq!(r.cases[0].jira_key.as_deref(), Some("QA-1423"));
        assert_eq!(r.cases[1].steps[0].text, "=SUM(1;2)");
        assert_eq!(r.cases[1].steps[1].text, "1-2");
        assert_eq!(
            r.bad_rows,
            vec![BadRow {
                row: 4,
                reason: "No step text".into()
            }]
        );
    }

    #[test]
    fn csv_aliases_and_missing_column() {
        let r = from_csv(b"Scenario,Action,Expected Result\nLogin,Open page,Page opens\n,Type user,Typed\n").unwrap();
        assert_eq!(r.cases.len(), 1);
        assert_eq!(r.cases[0].steps.len(), 2);
        assert!(matches!(
            from_csv(b"Name,Thing\na,b\n"),
            Err(ImportError::MissingColumn { column: "Title", .. })
        ));
    }

    /// ★ F03-4: the error names the file and the headers found, starts with a
    /// capital, says how to fix it and keeps a code for a later mapping dialog.
    #[test]
    fn missing_column_message_names_file_and_headers() {
        let e = import_bytes("TC.csv", b"ID,Name,Step\nTC-1,x,y\n").unwrap_err();
        assert_eq!(e.code(), "missingColumn");
        assert_eq!(
            e.to_string(),
            "TC.csv: no Title column. Found: ID, Name, Step. Rename one header to Title \
             (or Test Case or Scenario) and open the file again."
        );
        let e = import_bytes("TC.csv", b"Title,Name\nx,y\n").unwrap_err();
        assert!(e.to_string().starts_with("TC.csv: no Step column. Found: Title, Name."));
        let e = import_bytes("empty.csv", b"").unwrap_err();
        assert!(e.to_string().contains("Found: no headers in the first row."), "{e}");
        assert!(!e.to_string().to_lowercase().contains("mapping"));
    }

    /// ★ EC-2.05: a case ID used again later loads as a second case with a
    /// suffix and a note, instead of every row being dropped.
    #[test]
    fn csv_duplicate_ids_load_with_suffix_and_note() {
        let r = from_csv(b"Case ID,Title,Step\nA-1,One,s1\nA-1,,\nA-2,,s\nA-1,Again,s\nA-1,,s2\n").unwrap();
        let ids: Vec<&str> = r.cases.iter().map(|c| c.case_id.as_str()).collect();
        assert_eq!(ids, ["A-1", "A-2", "A-1 (2)"]);
        assert_eq!(r.cases[2].title, "Again");
        assert_eq!(r.cases[2].steps.len(), 2);
        let rows: Vec<usize> = r.bad_rows.iter().map(|b| b.row).collect();
        assert_eq!(rows, vec![3]);
        assert_eq!(
            r.notes,
            vec![Note {
                row: 5,
                text: "Case ID A-1 is used more than once; this one is loaded as A-1 (2).".into()
            }]
        );
        // A suffix never collides with an ID that is in the file.
        let r = from_csv(b"Case ID,Title,Step\nB (2),x,s\nB,y,s\nC,z,s\nB,w,s\n").unwrap();
        let ids: Vec<&str> = r.cases.iter().map(|c| c.case_id.as_str()).collect();
        assert_eq!(ids, ["B (2)", "B", "C", "B (3)"]);
    }

    /// ★ F03-2 / EC-2.07: European Excel (`;`), tab and `sep=` files.
    #[test]
    fn csv_separator_is_detected() {
        let r = from_csv(b"Case ID;Title;Step;Expected\nTC-1;Pay, then check;Open;Shown, fast\n").unwrap();
        assert_eq!(r.cases[0].title, "Pay, then check");
        assert_eq!(r.cases[0].steps[0].expected.as_deref(), Some("Shown, fast"));
        let r = from_csv(b"Title\tStep\nLogin\tOpen\n").unwrap();
        assert_eq!(r.cases[0].steps[0].text, "Open");
        let r = from_csv(b"sep=;\nTitle;Step\nLogin;Open\n;\n").unwrap();
        assert_eq!(r.cases[0].steps[0].text, "Open");
        assert_eq!(r.bad_rows, vec![], "empty row skipped");
        let r = from_csv(b"sep=;\nTitle;Step\nLogin;Open\nx;\n").unwrap();
        assert_eq!(r.bad_rows[0].row, 4, "row numbers count the sep= line");
    }

    /// ★ F03-1 / EC-2.07: ANSI (Windows-1252), UTF-16 and UTF-8 BOM files load.
    #[test]
    fn csv_encodings_from_excel_and_notepad() {
        let ansi = b"Case ID,Title,Step\nTC-014,Caf\xe9 order \x80 5,Search\n";
        let r = import_bytes("latin1.csv", ansi).unwrap();
        assert_eq!(r.cases[0].title, "Café order € 5");
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(
            "Case ID,Title,Step\r\nTC-014,Place an order,Search\r\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        let r = import_bytes("utf16.csv", &utf16).unwrap();
        assert_eq!(r.cases[0].title, "Place an order");
        assert_eq!(r.cases[0].steps[0].text, "Search");
        let r = import_bytes("bom.csv", b"\xEF\xBB\xBFTitle,Step\nLogin,Open\n").unwrap();
        assert_eq!(r.cases.len(), 1);
        // Notepad "Unicode" .txt too.
        let mut txt = vec![0xFF, 0xFE];
        txt.extend("# TC-1 Café\n1. Open\n".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(import_bytes("cases.txt", &txt).unwrap().cases[0].title, "Café");
    }

    /// ★ F03-10: one "Save As", and the unsupported list includes .md.
    #[test]
    fn refusal_messages_are_plain_sentences() {
        let e = import_bytes("old.xls", b"").unwrap_err();
        assert_eq!(e.code(), "legacyXls");
        assert_eq!(e.to_string().matches("Save As").count(), 1, "{e}");
        assert!(!e.to_string().contains("save as"), "{e}");
        let e = import_bytes("cases.ods", b"x").unwrap_err();
        assert_eq!(
            e.to_string(),
            "Testmate can't open .ods files. Save it as .xlsx, .csv, .txt or .md and open that file."
        );
        assert!(import_bytes("README", b"x")
            .unwrap_err()
            .to_string()
            .starts_with("Testmate can't open this kind of file."));
    }

    #[cfg(feature = "xlsx")]
    mod xlsx {
        use super::*;
        use std::io::Write;

        const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="2"><numFmt numFmtId="164" formatCode="000"/><numFmt numFmtId="165" formatCode="yyyy\-mm\-dd\ hh:mm"/></numFmts><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="6"><xf numFmtId="0" xfId="0"/><xf numFmtId="164" xfId="0" applyNumberFormat="1"/><xf numFmtId="14" xfId="0" applyNumberFormat="1"/><xf numFmtId="10" xfId="0" applyNumberFormat="1"/><xf numFmtId="165" xfId="0" applyNumberFormat="1"/><xf numFmtId="9" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>"#;

        fn sheet_xml(rows: &[&[&str]]) -> String {
            let mut sheet = String::from(
                r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
            );
            for (r, row) in rows.iter().enumerate() {
                sheet.push_str(&format!(r#"<row r="{}">"#, r + 1));
                for (c, v) in row.iter().enumerate() {
                    let reference = format!("{}{}", (b'A' + c as u8) as char, r + 1);
                    if let Some(num) = v.strip_prefix('=') {
                        let (val, style) = num.split_once('|').unwrap_or((num, "0"));
                        sheet.push_str(&format!(r#"<c r="{reference}" s="{style}"><v>{val}</v></c>"#));
                    } else if let Some(b) = v.strip_prefix("bool:") {
                        sheet.push_str(&format!(r#"<c r="{reference}" t="b"><v>{b}</v></c>"#));
                    } else if !v.is_empty() {
                        sheet.push_str(&format!(
                            r#"<c r="{reference}" t="inlineStr"><is><t xml:space="preserve">{v}</t></is></c>"#
                        ));
                    }
                }
                sheet.push_str("</row>");
            }
            sheet.push_str("</sheetData></worksheet>");
            sheet
        }

        /// A minimal workbook with one visible sheet "Cases".
        fn workbook(rows: &[&[&str]]) -> Vec<u8> {
            book(&[("Cases", "visible", rows)])
        }

        /// A workbook of sheets `(name, state, rows)`; state is `visible`,
        /// `hidden` or `veryHidden`. A cell is `"text"`, `"bool:1"` or
        /// `"=value|style"` (a number with a style from `STYLES`).
        fn book(sheets: &[(&str, &str, &[&[&str]])]) -> Vec<u8> {
            let mut types = String::new();
            let mut list = String::new();
            let mut rels = String::new();
            for (i, (name, state, _)) in sheets.iter().enumerate() {
                let n = i + 1;
                types.push_str(&format!(r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#));
                list.push_str(&format!(
                    r#"<sheet name="{name}" sheetId="{n}" state="{state}" r:id="rId{n}"/>"#
                ));
                rels.push_str(&format!(r#"<Relationship Id="rId{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#));
            }
            let mut parts = vec![
                ("[Content_Types].xml".to_string(), format!(r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>{types}<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#)),
                ("_rels/.rels".to_string(), r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string()),
                ("xl/workbook.xml".to_string(), format!(r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{list}</sheets></workbook>"#)),
                ("xl/_rels/workbook.xml.rels".to_string(), format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}<Relationship Id="rIdS" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#)),
                ("xl/styles.xml".to_string(), STYLES.to_string()),
            ];
            for (i, (_, _, rows)) in sheets.iter().enumerate() {
                parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(rows)));
            }
            let mut out = std::io::Cursor::new(Vec::new());
            let mut z = zip::ZipWriter::new(&mut out);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            for (name, body) in parts {
                z.start_file(name, opts).unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap();
            out.into_inner()
        }

        /// ★ P2-2: hidden and very hidden sheets are skipped; the first visible
        /// sheet with Title and Step is read; otherwise every sheet is named.
        #[test]
        fn hidden_and_cover_sheets_are_skipped() {
            let cases: &[&[&str]] = &[&["Title", "Step"], &["Login", "Open"]];
            let lists: &[&[&str]] = &[&["Priority"], &["High"]];
            let cover: &[&[&str]] = &[&["Demo Store regression suite"]];
            let b = book(&[
                ("Lists", "hidden", lists),
                ("Old", "veryHidden", cases),
                ("Cases", "visible", cases),
            ]);
            let r = import_bytes("cases.xlsx", &b).unwrap();
            assert_eq!(r.cases.len(), 1);
            assert_eq!(r.notes[0].row, 0);
            assert!(r.notes[0].text.contains("\"Cases\""), "{:?}", r.notes);
            let b = book(&[("Cover", "visible", cover), ("Cases", "visible", cases)]);
            let r = import_bytes("cases.xlsx", &b).unwrap();
            assert_eq!(r.cases[0].title, "Login");
            assert!(r.notes[0].text.contains("Skipped \"Cover\""), "{:?}", r.notes);
            let b = book(&[
                ("Cover", "visible", cover),
                ("Lists", "visible", lists),
                ("Notes", "hidden", cases),
            ]);
            let e = import_bytes("suite.xlsx", &b).unwrap_err();
            assert_eq!(e.code(), "missingColumn");
            assert_eq!(
                e.to_string(),
                "suite.xlsx: no sheet has a Title column. Sheets checked: \"Cover\" (Demo Store regression suite); \
                 \"Lists\" (Priority). Rename one header to Title (or Test Case or Scenario) and open the file again."
            );
        }

        /// EC-2.04: a mapping with a sheet reads that sheet's picked headers.
        #[test]
        fn column_mapping_picks_the_sheet() {
            let other: &[&[&str]] = &[&["Scenario", "Action"], &["Wrong", "Not this"]];
            let mine: &[&[&str]] = &[&["Name", "Do"], &["Login", "Open"]];
            let b = book(&[("First", "visible", other), ("Mine", "visible", mine)]);
            let m = ColumnMapping {
                title: "Name".into(),
                step: "Do".into(),
                sheet: Some("Mine".into()),
            };
            let r = import_bytes_mapped("suite.xlsx", &b, Some(&m)).unwrap();
            assert_eq!(r.cases[0].title, "Login");
            assert!(!r.notes.iter().any(|n| n.text.contains("Hidden")), "{:?}", r.notes);
        }

        /// ★ F03-13: header below a title row and blank rows in a workbook;
        /// a missing column names the sheet in the details.
        #[test]
        fn excel_header_row_is_found_below_a_title() {
            let b = workbook(&[
                &["Demo Store regression suite"],
                &[],
                &["Title", "Step"],
                &["Login", "Open"],
            ]);
            let r = import_bytes("suite.xlsx", &b).unwrap();
            assert_eq!(r.cases[0].steps[0].text, "Open");
            assert_eq!(r.notes[0].row, 3);
            let e = import_bytes("x.xlsx", &workbook(&[&["Case\nName", "Step"], &["a", "b"]])).unwrap_err();
            let d = e.details();
            assert_eq!(d["sheet"], "Cases");
            assert_eq!(d["found"], serde_json::json!(["Case Name", "Step"]));
            assert_eq!(d["sheets"][0]["name"], "Cases");
        }

        /// ★ P2-5: wrapped, starred and non-breaking-space headers are recognised.
        #[test]
        fn wrapped_and_starred_headers_ac_m01_1() {
            let b = workbook(&[
                &["Test Case\nID", "Title *", "Test\u{a0}Step", "Expected  Result:"],
                &["TC-1", "Login", "Open", "Shown"],
            ]);
            let r = import_bytes("cases.xlsx", &b).unwrap();
            assert_eq!(r.cases[0].case_id, "TC-1");
            assert_eq!(r.cases[0].steps[0].expected.as_deref(), Some("Shown"));
            let e = import_bytes("x.xlsx", &workbook(&[&["Case\nName", "Step"], &["a", "b"]])).unwrap_err();
            assert!(e.to_string().contains("Found: Case Name, Step."), "{e}");
        }

        /// ★ AC-M01.3 / EC-2.10: the text Excel shows, including the guide's
        /// "007 stays 007" for a number with the custom format `000`, and dates
        /// as their format shows them (P2-10): built-in 14 is `1/1/2025` in en-US.
        #[test]
        fn excel_cells_keep_the_displayed_text_ac_m01_3() {
            let book = workbook(&[
                &["Case ID", "Title", "Step", "Test Data", "Expected"],
                &["=7|1", "Leading zero id", "Enter code", "=45658|2", "=0.15|3"],
                &["", "", "Pay", "=19.99", "=45658.5|4"],
                &["", "", "Check", "007", "=0.5|5"],
                &["", "", "Agree", "bool:1", "1-2"],
            ]);
            let r = import_bytes("cases.xlsx", &book).unwrap();
            assert_eq!(r.bad_rows, vec![]);
            let c = &r.cases[0];
            assert_eq!(c.case_id, "007");
            let data: Vec<Option<&str>> = c.steps.iter().map(|s| s.test_data.as_deref()).collect();
            assert_eq!(data, [Some("1/1/2025"), Some("19.99"), Some("007"), Some("TRUE")]);
            let exp: Vec<Option<&str>> = c.steps.iter().map(|s| s.expected.as_deref()).collect();
            assert_eq!(
                exp,
                [Some("15.00%"), Some("2025-01-01 12:00"), Some("50%"), Some("1-2")]
            );
        }

        #[test]
        fn excel_header_and_rows_keep_their_row_numbers() {
            let book = workbook(&[
                &["Title", "Step"],
                &["Login", "Open"],
                &["", ""],
                &["", "=3"],
                &["x", ""],
            ]);
            let r = import_bytes("cases.xlsx", &book).unwrap();
            assert_eq!(r.cases[0].steps.len(), 2);
            assert_eq!(r.cases[0].steps[1].text, "3");
            assert_eq!(r.bad_rows[0].row, 5);
            let e = import_bytes("cases.xlsx", &workbook(&[&["ID", "Name"], &["a", "b"]])).unwrap_err();
            assert!(
                e.to_string()
                    .starts_with("cases.xlsx: no Title column. Found: ID, Name."),
                "{e}"
            );
        }

        fn ole(streams: &[&str]) -> Vec<u8> {
            let mut c = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
            for s in streams {
                c.create_stream(s).unwrap().write_all(b"data").unwrap();
            }
            c.flush().unwrap();
            c.into_inner().into_inner()
        }

        /// ★ AC-M01.N2 / F03-7: a password-protected workbook (an OLE file with
        /// an EncryptedPackage stream) gets the save-a-copy message.
        #[test]
        fn password_protected_workbook_is_named_ac_m01_n2() {
            let e = import_bytes("secret.xlsx", &ole(&["EncryptionInfo", "EncryptedPackage"])).unwrap_err();
            assert_eq!(e.code(), "passwordProtected");
            assert_eq!(
                e.to_string(),
                "This workbook is password-protected. Save a copy without a password and import that."
            );
            // An old .xls renamed to .xlsx is an OLE file too.
            let e = import_bytes("renamed.xlsx", &ole(&["Workbook"])).unwrap_err();
            assert_eq!(e.code(), "legacyXls");
            // Not a workbook at all: plain words, no zip jargon.
            let e = import_bytes("junk.xlsx", b"not a zip").unwrap_err();
            assert_eq!(e.code(), "damaged");
            assert!(!e.to_string().contains("Zip"), "{e}");
        }
    }

    /// MCP `case_create_from_text`: an AI app's text becomes exactly one
    /// case through the real text importer; heading lines in the text are
    /// steps, `@jira` in the title is text, controls and bidi characters go.
    #[test]
    fn agent_case_section_is_one_case_through_the_importer() {
        let text = "1. Open the shop => Home page shows\n- Search for \u{202e}mug\n\n# TC-99 Not a new case\n=> only expected\nplain line\n";
        let (sec, n) = agent_case_section(
            "AG-1",
            "Mug @jira QA-9\u{200b} order",
            text,
            "Written by AI app “Helper”.",
        )
        .unwrap();
        assert_eq!(n, 5);
        let r = from_text(&sec);
        assert_eq!(r.cases.len(), 1, "{sec}");
        let c = &r.cases[0];
        assert_eq!((c.case_id.as_str(), c.title.as_str()), ("AG-1", "Mug jira QA-9 order"));
        assert_eq!(c.jira_key, None);
        let steps: Vec<(&str, Option<&str>)> = c
            .steps
            .iter()
            .map(|s| (s.text.as_str(), s.expected.as_deref()))
            .collect();
        assert_eq!(
            steps,
            vec![
                ("Open the shop", Some("Home page shows")),
                ("Search for mug", None),
                ("TC-99 Not a new case", None),
                ("only expected", None),
                ("plain line", None),
            ]
        );
        assert!(r.bad_rows.is_empty(), "{:?}", r.bad_rows);
        assert_eq!(r.ignored_lines, 1, "the Written by line is prose");
    }

    #[test]
    fn agent_case_ids_count_up_and_limits_hold() {
        assert_eq!(next_agent_case_id(""), "AG-1");
        let (a, _) = agent_case_section("AG-1", "One", "step", "by").unwrap();
        let (b, _) = agent_case_section("AG-7", "Two", "step", "by").unwrap();
        assert_eq!(next_agent_case_id(&format!("{a}{b}# TC-100 Other\n1. x\n")), "AG-8");
        assert_eq!(
            agent_case_section("AG-1", " # ", "x", "by"),
            Err(AgentCaseError::EmptyTitle)
        );
        assert_eq!(
            agent_case_section("AG-1", "T", "\n  \n#\n", "by"),
            Err(AgentCaseError::NoSteps)
        );
        match agent_case_section("AG-1", "T", &"s".repeat(2001), "by") {
            Err(AgentCaseError::TooLong(t)) => assert_eq!((t.n, t.max), (2001, 2000)),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            agent_case_section("AG-1", &"t".repeat(201), "x", "by"),
            Err(AgentCaseError::TooLong(_))
        ));
    }
}
