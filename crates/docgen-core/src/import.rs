//! Test case importers (PRD M1 and "Test case input formats").
//!
//! Excel and CSV use one row per step; plain text uses `#` headings and
//! numbered or dashed steps. Every importer returns the good cases plus the
//! bad rows with their row number and reason (AC-M01.N1).

use crate::model::{StepSpec, TestCase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRow {
    /// 1-based row or line number in the source file.
    pub row: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportReport {
    pub cases: Vec<TestCase>,
    pub bad_rows: Vec<BadRow>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("required column not found: {0}. Map it once in the column mapping dialog.")]
    MissingColumn(&'static str),
    #[error("this file type is not supported: {0}. Save it as .xlsx, .csv or .txt.")]
    Unsupported(String),
    #[error("the file could not be read: {0}")]
    Read(String),
}

/// Pick an importer from the file name.
pub fn import_bytes(file_name: &str, bytes: &[u8]) -> Result<ImportReport, ImportError> {
    let lower = file_name.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "txt" | "md" => Ok(from_text(&String::from_utf8_lossy(bytes))),
        "csv" => from_csv(bytes),
        #[cfg(feature = "xlsx")]
        "xlsx" | "xlsm" => from_xlsx(bytes),
        "xls" => Err(ImportError::Unsupported(
            "legacy .xls (open it in Excel and choose File → Save As → .xlsx)".into(),
        )),
        other => Err(ImportError::Unsupported(format!(".{other}"))),
    }
}

// ---------- plain text ----------

/// `# TC-014 Title @jira QA-1423`, then `1. step => expected` or `- step`.
pub fn from_text(text: &str) -> ImportReport {
    let mut report = ImportReport::default();
    let mut current: Option<TestCase> = None;
    let mut auto_id = 0;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(head) = line.strip_prefix('#') {
            if let Some(c) = current.take() {
                push_case(&mut report, c);
            }
            let head = head.trim_start_matches('#').trim();
            let (head, jira) = split_jira(head);
            let (case_id, title) = split_case_id(&head);
            let case_id = case_id.unwrap_or_else(|| {
                auto_id += 1;
                format!("CASE-{auto_id}")
            });
            current = Some(TestCase {
                case_id,
                title,
                jira_key: jira,
                ..Default::default()
            });
            continue;
        }
        let Some(step_text) = strip_list_marker(line) else {
            report.bad_rows.push(BadRow {
                row: i + 1,
                reason: "not a heading or a numbered/dashed step".into(),
            });
            continue;
        };
        let Some(case) = current.as_mut() else {
            report.bad_rows.push(BadRow {
                row: i + 1,
                reason: "step before any # heading".into(),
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
                reason: "empty step".into(),
            });
            continue;
        }
        case.steps.push(StepSpec {
            text,
            expected,
            test_data: None,
        });
    }
    if let Some(c) = current {
        push_case(&mut report, c);
    }
    report
}

fn push_case(report: &mut ImportReport, case: TestCase) {
    if !case.steps.is_empty() {
        report.cases.push(case);
    }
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

fn strip_list_marker(line: &str) -> Option<&str> {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some(rest);
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &line[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r);
        }
    }
    None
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

fn norm(h: &str) -> String {
    h.trim().to_ascii_lowercase().replace(['_', '-'], " ")
}

fn find(headers: &[String], names: &[&str]) -> Option<usize> {
    headers.iter().position(|h| names.contains(&norm(h).as_str()))
}

fn map_columns(headers: &[String]) -> Result<Columns, ImportError> {
    Ok(Columns {
        case_id: find(headers, &["case id", "test case id", "id", "tc id"]),
        title: find(
            headers,
            &["title", "test case", "scenario", "test case title", "summary"],
        )
        .ok_or(ImportError::MissingColumn("Title"))?,
        step: find(headers, &["step", "steps", "action", "test step", "step description"])
            .ok_or(ImportError::MissingColumn("Step"))?,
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

fn from_rows(
    headers: Vec<String>,
    rows: impl Iterator<Item = (usize, Vec<String>)>,
) -> Result<ImportReport, ImportError> {
    let cols = map_columns(&headers)?;
    let mut report = ImportReport::default();
    let mut current: Option<TestCase> = None;
    let mut seen_ids = std::collections::HashSet::new();
    for (row_no, row) in rows {
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let id = cell(&row, cols.case_id);
        let title = cell(&row, Some(cols.title));
        let starts_new = match (&current, &id, &title) {
            (None, _, _) => true,
            (Some(c), Some(id), _) => *id != c.case_id,
            (Some(_), None, Some(_)) => cols.case_id.is_none(),
            _ => false,
        };
        if starts_new {
            if let Some(c) = current.take() {
                push_case(&mut report, c);
            }
            let Some(title) = title.clone().or_else(|| id.clone()) else {
                report.bad_rows.push(BadRow {
                    row: row_no,
                    reason: "no title for a new test case".into(),
                });
                continue;
            };
            let case_id = id.clone().unwrap_or_else(|| format!("CASE-{}", report.cases.len() + 1));
            if !seen_ids.insert(case_id.clone()) {
                report.bad_rows.push(BadRow {
                    row: row_no,
                    reason: format!("duplicate case ID {case_id}"),
                });
                continue;
            }
            current = Some(TestCase {
                case_id,
                title,
                preconditions: cell(&row, cols.pre),
                postconditions: cell(&row, cols.post),
                priority: cell(&row, cols.priority),
                jira_key: cell(&row, cols.jira),
                steps: Vec::new(),
            });
        }
        let Some(case) = current.as_mut() else {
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
                reason: "no step text".into(),
            }),
        }
    }
    if let Some(c) = current {
        push_case(&mut report, c);
    }
    Ok(report)
}

pub fn from_csv(bytes: &[u8]) -> Result<ImportReport, ImportError> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(bytes);
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| ImportError::Read(e.to_string()))?
        .iter()
        .map(str::to_string)
        .collect();
    let mut rows = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| ImportError::Read(e.to_string()))?;
        rows.push((i + 2, rec.iter().map(str::to_string).collect()));
    }
    from_rows(headers, rows.into_iter())
}

#[cfg(feature = "xlsx")]
pub fn from_xlsx(bytes: &[u8]) -> Result<ImportReport, ImportError> {
    use calamine::{Data, Reader, Xlsx};
    let mut wb: Xlsx<_> =
        calamine::open_workbook_from_rs(std::io::Cursor::new(bytes.to_vec())).map_err(|e: calamine::XlsxError| {
            let msg = e.to_string();
            if msg.to_ascii_lowercase().contains("password") || msg.to_ascii_lowercase().contains("encrypt") {
                ImportError::Unsupported("password-protected workbook (remove the password and save again)".into())
            } else {
                ImportError::Read(msg)
            }
        })?;
    let sheet = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| ImportError::Read("the workbook has no sheets".into()))?;
    let range = wb
        .worksheet_range(&sheet)
        .map_err(|e| ImportError::Read(e.to_string()))?;
    let text = |c: &Data| -> String {
        match c {
            Data::Empty => String::new(),
            Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
            other => other.to_string(),
        }
    };
    let mut rows = range.rows();
    let headers: Vec<String> = rows.next().map(|r| r.iter().map(text).collect()).unwrap_or_default();
    let start = range.start().map(|(r, _)| r as usize).unwrap_or(0);
    let body: Vec<(usize, Vec<String>)> = rows
        .enumerate()
        .map(|(i, r)| (start + i + 2, r.iter().map(text).collect()))
        .collect();
    from_rows(headers, body.into_iter())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TXT: &str = "# TC-014 Place an order as a guest @jira QA-1423\n\
        1. Search for wireless headphones => Matching products are listed\n\
        2. Open a product and add it to the cart => Cart count shows 1\n\
        - Open the cart\n\
        \n\
        # Apply a coupon\n\
        1) Apply SAVE10 => Discount shown\n\
        stray line\n";

    #[test]
    fn text_cases_steps_and_bad_lines() {
        let r = from_text(TXT);
        assert_eq!(r.cases.len(), 2);
        let c = &r.cases[0];
        assert_eq!(c.case_id, "TC-014");
        assert_eq!(c.title, "Place an order as a guest");
        assert_eq!(c.jira_key.as_deref(), Some("QA-1423"));
        assert_eq!(c.steps.len(), 3);
        assert_eq!(c.steps[1].expected.as_deref(), Some("Cart count shows 1"));
        assert_eq!(r.cases[1].case_id, "CASE-1");
        assert_eq!(
            r.bad_rows,
            vec![BadRow {
                row: 8,
                reason: "not a heading or a numbered/dashed step".into()
            }]
        );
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
                reason: "no step text".into()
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
            Err(ImportError::MissingColumn("Title"))
        ));
    }

    #[test]
    fn csv_bad_rows_are_listed_and_good_rows_load() {
        let r = from_csv(b"Case ID,Title,Step\nA-1,One,s1\nA-1,,\nA-2,,s\nA-1,Again,s\n").unwrap();
        assert_eq!(r.cases.len(), 2);
        let rows: Vec<usize> = r.bad_rows.iter().map(|b| b.row).collect();
        assert_eq!(rows, vec![3, 5]);
    }

    #[test]
    fn legacy_xls_is_refused() {
        assert!(matches!(import_bytes("old.xls", b""), Err(ImportError::Unsupported(_))));
    }
}
