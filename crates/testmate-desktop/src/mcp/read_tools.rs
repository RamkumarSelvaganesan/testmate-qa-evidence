//! The read tools of section L (spec-mcp.md L-E3 §3, P3): `cases_list`,
//! `run_get`, `run_verify` and `api_calls_list`. (`testmate_status` and
//! `runs_list` came with P2 in `dispatch.rs`.)
//!
//! Each one runs after every dispatcher gate (generation, allow, pause, app
//! consent, limits, input) and its result then goes through
//! [`super::project::finish`]: the B6 scrub and the 256 KB cap. Rules here:
//!
//! - B3: no tool takes or returns a file system path. Test case files are
//!   [`OpenedFiles`] entries with an app-issued `fileId` and `caseId`
//!   (UUIDs), runs are run IDs, figures are evidence IDs.
//! - Text from a file, a page or an API is `{"untrusted": …}`, scrubbed and
//!   cut to 4 KB ([`Private::untrusted`]).
//! - Lists are paged with an opaque `nextCursor` and trimmed to the 112 KB
//!   budget (`truncated:true`).
//! - The engine lock is never held while a folder is verified.

use std::sync::{Arc, OnceLock};

use serde_json::Value;
use testmate_core::import::ImportReport;
use testmate_core::limits::{MCP_PAGE_DEFAULT, MCP_PAGE_MAX};
use testmate_core::mcp::tools::{
    self as t, ApiCallOut, ApiCallsListOut, CaseFile, CaseSummary, CasesListOut, RunVerifyOut, VerifyResult,
};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::verify::{Report, RowState, VerifyError};
use uuid::Uuid;

use super::dispatch::{Ctx, Refusal};
use super::project::{self, fit, Private};
use crate::session::AppError;

// ---------------------------------------------------------------- state

/// Read-tool state the dispatcher's [`Ctx`] holds: the browser hub, set
/// once by the app (`main.rs`) or the harness's headless app.
#[derive(Default)]
pub(crate) struct Reads {
    hub: OnceLock<Arc<crate::nm::Hub>>,
}

impl Reads {
    pub(crate) fn set_hub(&self, hub: Arc<crate::nm::Hub>) {
        let _ = self.hub.set(hub);
    }

    fn hub(&self) -> Option<&crate::nm::Hub> {
        self.hub.get().map(Arc::as_ref)
    }
}

/// Test case files the tester opened, by app-issued ID (L-E3 E3 "the new
/// `OpenedFiles` registry"). Filled by `Engine::set_import` (Open test
/// cases, samples, and later `case_create_from_text`). Holds the file name
/// only, never its folder (B3). Newest last; at most [`OPENED_MAX`].
#[derive(Debug, Default)]
pub(crate) struct OpenedFiles {
    files: Vec<OpenedFile>,
}

/// One opened file: its ID, its name, the parsed cases and one ID per case.
#[derive(Debug, Clone)]
pub(crate) struct OpenedFile {
    pub file_id: Uuid,
    pub name: String,
    pub report: Arc<ImportReport>,
    /// `case_ids[i]` is the ID of `report.cases[i]`.
    pub case_ids: Vec<Uuid>,
}

/// Files kept in [`OpenedFiles`]; the oldest goes first.
pub(crate) const OPENED_MAX: usize = 32;

impl OpenedFiles {
    /// Note a file the tester opened. Opening a file with the same name again
    /// keeps its `fileId`, and each case keeps its `caseId` when its case ID
    /// text is unchanged, so an AI app's IDs stay good after a re-open.
    pub(crate) fn register(&mut self, name: &str, report: &ImportReport) -> Uuid {
        let old = self
            .files
            .iter()
            .position(|f| f.name == name)
            .map(|i| self.files.remove(i));
        let mut used: Vec<(String, Uuid)> = old
            .as_ref()
            .map(|o| {
                o.report
                    .cases
                    .iter()
                    .zip(&o.case_ids)
                    .map(|(c, id)| (c.case_id.clone(), *id))
                    .collect()
            })
            .unwrap_or_default();
        let case_ids = report
            .cases
            .iter()
            .map(|c| match used.iter().position(|(k, _)| *k == c.case_id) {
                Some(i) => used.remove(i).1,
                None => Uuid::new_v4(),
            })
            .collect();
        let file_id = old.map_or_else(Uuid::new_v4, |o| o.file_id);
        self.files.push(OpenedFile {
            file_id,
            name: name.to_string(),
            report: Arc::new(report.clone()),
            case_ids,
        });
        if self.files.len() > OPENED_MAX {
            self.files.remove(0);
        }
        file_id
    }

    /// The file with this ID.
    pub(crate) fn get(&self, file_id: &str) -> Option<&OpenedFile> {
        let id = Uuid::parse_str(file_id).ok()?;
        self.files.iter().find(|f| f.file_id == id)
    }

    /// Newest first.
    pub(crate) fn newest_first(&self) -> impl Iterator<Item = &OpenedFile> {
        self.files.iter().rev()
    }
}

// ---------------------------------------------------------------- helpers

fn lock_engine(ctx: &Ctx) -> std::sync::MutexGuard<'_, crate::session::Engine> {
    ctx.engine.lock().unwrap_or_else(|p| p.into_inner())
}

fn refuse(code: McpCode) -> Refusal {
    Refusal::Code(ToolError::new(code, &Params::default()))
}

fn unknown(kind: &'static str) -> Refusal {
    Refusal::Code(ToolError::new(
        McpCode::UnknownId,
        &Params {
            kind: Some(kind),
            ..Params::default()
        },
    ))
}

/// A run ID the app issued: a UUID, written the way the app writes it.
fn run_uuid(s: &str) -> Result<String, Refusal> {
    Uuid::parse_str(s).map(|u| u.to_string()).map_err(|_| unknown("run"))
}

fn offset_of(cursor: &Option<String>) -> Result<usize, Refusal> {
    match cursor {
        Some(c) => super::cursor_decode(c).ok_or(Refusal::bad(super::dispatch::BAD_CURSOR)),
        None => Ok(0),
    }
}

fn to_value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// The AI app names on the list, for the S-5 look-alike hash.
fn others(ctx: &Ctx) -> Vec<String> {
    ctx.store().names().into_iter().map(str::to_string).collect()
}

// ---------------------------------------------------------------- cases_list

/// No file opened yet: fixed Testmate text.
pub(crate) const NO_FILES_HINT: &str =
    "No test case files are open. The tester opens one in Testmate (Open test cases).";

/// Cases per page.
const CASES_PAGE: usize = MCP_PAGE_MAX as usize;

/// `cases_list {fileId?, cursor?}`: the files the tester opened, newest
/// first, and their cases, paged by case (a file with no cases takes one
/// slot so it is still listed).
pub(crate) fn cases_list(ctx: &Ctx, i: &t::CasesListIn) -> Result<Value, Refusal> {
    let p = Private::of(ctx);
    let offset = offset_of(&i.cursor)?;
    let files: Vec<OpenedFile> = {
        let eng = lock_engine(ctx);
        let reg = eng.opened_files();
        match &i.file_id {
            Some(id) => vec![reg.get(id).ok_or_else(|| unknown("file"))?.clone()],
            None => reg.newest_first().cloned().collect(),
        }
    };
    // One slot per case, or one for a file with none.
    let slots: Vec<(usize, Option<usize>)> = files
        .iter()
        .enumerate()
        .flat_map(|(fi, f)| {
            let n = f.report.cases.len();
            let cases: Vec<(usize, Option<usize>)> = if n == 0 {
                vec![(fi, None)]
            } else {
                (0..n).map(|ci| (fi, Some(ci))).collect()
            };
            cases
        })
        .collect();
    let page: Vec<(usize, Option<usize>)> = slots.iter().skip(offset).take(CASES_PAGE).copied().collect();
    let build = |k: usize, truncated: bool| {
        let mut out: Vec<CaseFile> = Vec::new();
        for &(fi, ci) in &page[..k] {
            let f = &files[fi];
            let fid = f.file_id.to_string();
            if out.last().is_none_or(|l| l.file_id != fid) {
                out.push(CaseFile {
                    file_id: fid,
                    name: p.untrusted(&f.name),
                    cases: Vec::new(),
                });
            }
            if let (Some(ci), Some(last)) = (ci, out.last_mut()) {
                let c = &f.report.cases[ci];
                last.cases.push(CaseSummary {
                    case_id: f.case_ids[ci].to_string(),
                    title: p.untrusted(&c.title),
                    steps: u32::try_from(c.steps.len()).unwrap_or(u32::MAX),
                });
            }
        }
        let end = offset + k;
        CasesListOut {
            files: out,
            hint: files.is_empty().then(|| NO_FILES_HINT.to_string()),
            next_cursor: (end < slots.len()).then(|| super::cursor_encode(end)),
            truncated: truncated.then_some(true),
        }
    };
    Ok(to_value(&fit(page.len(), build)))
}

// ---------------------------------------------------------------- run_get

/// `run_get {runId, include?}`: the run's steps, results and figures (no
/// tester or environment unless asked, B6).
pub(crate) fn run_get(ctx: &Ctx, i: &t::RunGetIn) -> Result<Value, Refusal> {
    let id = run_uuid(&i.run_id)?;
    let p = Private::of(ctx);
    let names = others(ctx);
    let run = lock_engine(ctx).load_run(&id).map_err(|e| match e {
        AppError::UnknownRun => unknown("run"),
        _ => refuse(McpCode::Failed),
    })?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let include = i.include.clone().unwrap_or_default();
    Ok(to_value(&project::run(&run, &include, &names, &p)))
}

// ---------------------------------------------------------------- run_verify

/// The counts an AI app gets from a folder check: `changed` = every file
/// that differs from the manifest (changed, extra, not checked, …),
/// `missing` = files that are gone or can't be read.
pub(crate) fn verify_counts(r: &Report) -> RunVerifyOut {
    let mut changed = 0u32;
    let mut missing = 0u32;
    for row in &r.rows {
        match row.state {
            RowState::Missing | RowState::Unreadable => missing += 1,
            s if s.exit_code() != 0 => changed += 1,
            _ => {}
        }
    }
    RunVerifyOut {
        result: if changed + missing == 0 {
            VerifyResult::Intact
        } else {
            VerifyResult::Changed
        },
        changed,
        missing,
    }
}

const NO_MANIFEST: RunVerifyOut = RunVerifyOut {
    result: VerifyResult::NoManifest,
    changed: 0,
    missing: 0,
};

/// `run_verify {runId}`: check the run's export folder against its manifest
/// (`commands::verify::verify_dir`), counts only (no names, no paths). A run
/// never exported, or a folder with no manifest, is `noManifest`. While the
/// run exports or uploads: `busy`.
pub(crate) fn run_verify(ctx: &Ctx, i: &t::RunIdIn) -> Result<Value, Refusal> {
    let id = run_uuid(&i.run_id)?;
    let folder = {
        let eng = lock_engine(ctx);
        if eng.busy().is_busy(&id) {
            return Err(refuse(McpCode::Busy));
        }
        match eng.output_of(&id) {
            Ok((folder, _)) => Some(folder),
            Err(AppError::NotExported) => None,
            Err(AppError::UnknownRun) => return Err(unknown("run")),
            Err(_) => return Err(refuse(McpCode::Failed)),
        }
    };
    // The engine lock is released: a large folder takes a while.
    let out = match folder {
        None => NO_MANIFEST,
        Some(f) => match crate::commands::verify::verify_dir(&f) {
            Ok(r) => verify_counts(&r),
            Err(VerifyError::NotARun(_) | VerifyError::NoFolder(_) | VerifyError::Unfinished) => NO_MANIFEST,
            // A manifest that can't be read is a changed folder.
            Err(VerifyError::BadManifest(_)) => RunVerifyOut {
                result: VerifyResult::Changed,
                changed: 1,
                missing: 0,
            },
            Err(_) => return Err(refuse(McpCode::Failed)),
        },
    };
    Ok(to_value(&out))
}

// ---------------------------------------------------------------- api_calls_list

/// The run is recording but the buffer is empty (L-E3 §8 item 6).
pub(crate) const NO_CALLS_HINT: &str = "No API calls in this run. The browser extension may be off.";
/// Calls are kept in memory for the recording run only (I3).
pub(crate) const NOT_RECORDING_HINT: &str =
    "API calls are kept only while a run is recording, and this run is not recording.";

/// The extension's call ID when it is plain ASCII, else one made from its
/// place in the buffer.
fn call_id(raw: &str, index: usize) -> String {
    let ok = (1..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'));
    if ok {
        raw.to_string()
    } else {
        format!("c{index}")
    }
}

/// An HTTP method as the extension saw it; anything odd is "?".
fn method(raw: &str) -> String {
    if (1..=16).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        raw.to_ascii_uppercase()
    } else {
        "?".into()
    }
}

/// The URL masked as the extension masks it, then cut before the query and
/// the fragment (L-D2 7).
pub(crate) fn masked_path(url: &str) -> String {
    let (masked, _) = testmate_core::mask::Masker::default().mask_url(url);
    let end = masked.find(['?', '#']).unwrap_or(masked.len());
    masked[..end].to_string()
}

/// `api_calls_list {runId, limit?, cursor?}`: the recording run's API calls,
/// newest first. Any other run: `[]` and a hint (L-E1 9).
pub(crate) fn api_calls_list(ctx: &Ctx, i: &t::ApiCallsListIn) -> Result<Value, Refusal> {
    let id = run_uuid(&i.run_id)?;
    let offset = offset_of(&i.cursor)?;
    let limit = i.limit.unwrap_or(MCP_PAGE_DEFAULT) as usize;
    let recording = {
        let eng = lock_engine(ctx);
        eng.run_folder(&id).map_err(|_| unknown("run"))?;
        eng.recording_run()
    };
    let empty = |hint: &str| ApiCallsListOut {
        calls: Vec::new(),
        hint: Some(hint.to_string()),
        next_cursor: None,
        truncated: None,
    };
    if recording.as_deref() != Some(id.as_str()) {
        return Ok(to_value(&empty(NOT_RECORDING_HINT)));
    }
    let heads = match ctx.reads.hub().and_then(|h| h.run_calls()) {
        Some((run, heads)) if run == id => heads,
        _ => Vec::new(),
    };
    if heads.is_empty() {
        return Ok(to_value(&empty(NO_CALLS_HINT)));
    }
    let p = Private::of(ctx);
    let total = heads.len();
    let page: Vec<ApiCallOut> = heads
        .iter()
        .enumerate()
        .rev()
        .skip(offset)
        .take(limit)
        .map(|(n, h)| ApiCallOut {
            call_id: call_id(&h.id, n),
            method: method(&h.method),
            path: p.untrusted(&masked_path(&h.url)),
            status: h.status,
            ms: h
                .duration_ms
                .filter(|d| d.is_finite() && *d >= 0.0)
                .map_or(0, |d| d.round() as u64),
        })
        .collect();
    let out = fit(page.len(), |k, truncated| {
        let end = offset + k;
        ApiCallsListOut {
            calls: page[..k].to_vec(),
            hint: None,
            next_cursor: (end < total).then(|| super::cursor_encode(end)),
            truncated: truncated.then_some(true),
        }
    });
    Ok(to_value(&out))
}

// ---------------------------------------------------------------- harness fixture

/// Debug builds: the harness's private-details fixture (B6 ★), with the
/// fake home folder the harness gives the headless app in `HOME`
/// (`USERPROFILE` on Windows).
#[cfg(debug_assertions)]
pub(crate) fn seed_private_fixture(eng: &mut crate::session::Engine, hub: &crate::nm::Hub) -> Result<(), String> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "no HOME".to_string())?;
    seed_fixture(eng, hub, &home)
}

/// A recording run, an opened file and API calls that all carry `home`, the
/// user name (its last part), a Jira site and a Jira email, which are also
/// set in Settings; 60 steps of about 5 KB each, so `run_get` must trim.
#[cfg(any(test, debug_assertions))]
pub(crate) fn seed_fixture(eng: &mut crate::session::Engine, hub: &crate::nm::Hub, home: &str) -> Result<(), String> {
    use crate::session::StartRequest;
    let user = home.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    let site = "acme-private.atlassian.net";
    let email = format!("{user}@acme-private.example");
    let mut s = eng.settings().clone();
    s.jira_site = format!("https://{site}");
    s.jira_email = email.clone();
    eng.set_settings(s);
    let leak = format!("{home}/Desktop/evidence.png {user} https://{site}/browse/QA-1 {email}");
    let mut csv = String::from("Case ID,Title,Step,Expected\n");
    for n in 1..=60 {
        let long = format!("{leak} {}", "detail ".repeat(700));
        csv.push_str(&format!(
            "TC-P1,\"Login as {user} on {site}\",\"Step {n}: open {leak} {long}\",\"Expected {n}: {leak} {long}\"\n"
        ));
    }
    let file = format!("{user}-cases.csv");
    eng.import_bytes(&file, csv.as_bytes()).map_err(|e| e.to_string())?;
    let mut env = crate::session::StartRequest::default().env;
    env.base_url = format!("https://{site}/{user}");
    env.test_account = email.clone();
    env.build = format!("{home}/build");
    env.browser = format!("Chrome {user}");
    let v = eng
        .start(StartRequest {
            case_id: Some("TC-P1".into()),
            tester: format!("{user} ({email})"),
            env,
            ..Default::default()
        })
        .map_err(|e| e.to_string())?;
    let run_id = v.run_id.to_string();
    hub.sync_run(Some(run_id));
    let calls: Vec<Value> = (0..30)
        .map(|n| {
            serde_json::json!({
                "id": format!("call-{n}"), "method": "GET", "status": 200, "startedAt": n,
                "durationMs": 12.4,
                "url": format!("https://{site}/rest/api/3/user/{user}?token=secret-{n}&email={email}#{home}"),
            })
        })
        .collect();
    hub.push_calls_for_test(&calls);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::dispatch::tests::{ctx_in, start_run};
    use crate::mcp::dispatch::{agent_dispatch, Conn};
    use serde_json::json;

    fn helper() -> Conn {
        Conn {
            raw: "Helper".into(),
            child_id: "0123456789abcdef0123456789abcdef".into(),
            gen: 0,
        }
    }

    fn call(ctx: &Ctx, tool: &str, args: Value) -> Result<Value, Refusal> {
        agent_dispatch(ctx, &helper(), tool, args, None)
    }

    fn code(r: Result<Value, Refusal>) -> McpCode {
        match r {
            Err(Refusal::Code(e)) => e.code,
            other => panic!("{other:?}"),
        }
    }

    fn engine(ctx: &Ctx) -> std::sync::MutexGuard<'_, crate::session::Engine> {
        lock_engine(ctx)
    }

    #[test]
    fn opened_files_keep_ids_on_reopen_and_drop_the_oldest() {
        let mut reg = OpenedFiles::default();
        let rep = testmate_core::import::import_bytes("a.csv", crate::selftest::SAMPLE_CSV.as_bytes()).unwrap();
        let a = reg.register("a.csv", &rep);
        let case = reg.get(&a.to_string()).unwrap().case_ids[0];
        assert_eq!(reg.register("a.csv", &rep), a, "same name, same fileId");
        assert_eq!(
            reg.get(&a.to_string()).unwrap().case_ids[0],
            case,
            "same case, same caseId"
        );
        assert!(reg.get("not-a-uuid").is_none() && reg.get(&Uuid::new_v4().to_string()).is_none());
        for n in 0..OPENED_MAX {
            reg.register(&format!("f{n}.csv"), &rep);
        }
        assert!(reg.get(&a.to_string()).is_none(), "oldest dropped");
        assert_eq!(
            reg.newest_first().next().unwrap().name,
            format!("f{}.csv", OPENED_MAX - 1)
        );
    }

    #[test]
    fn cases_list_by_file_id_pages_and_never_names_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        assert_eq!(
            call(&ctx, "cases_list", json!({})).unwrap(),
            json!({"files": [], "hint": NO_FILES_HINT})
        );
        let mut csv = String::from("Case ID,Title,Step\n");
        for n in 0..60 {
            csv.push_str(&format!("TC-{n},Case {n},Do {n}\n"));
        }
        engine(&ctx).import_bytes("many.csv", csv.as_bytes()).unwrap();
        engine(&ctx)
            .import_bytes("TC-014.csv", crate::selftest::SAMPLE_CSV.as_bytes())
            .unwrap();
        let p1 = call(&ctx, "cases_list", json!({})).unwrap();
        let files = p1["files"].as_array().unwrap();
        assert_eq!(files[0]["name"]["untrusted"], "TC-014.csv", "newest first");
        assert_eq!(files[0]["cases"][0]["steps"], 5);
        let total: usize = files.iter().map(|f| f["cases"].as_array().unwrap().len()).sum();
        assert_eq!(total, CASES_PAGE);
        let cur = p1["nextCursor"].as_str().unwrap();
        let p2 = call(&ctx, "cases_list", json!({"cursor": cur})).unwrap();
        let rest: usize = p2["files"][0]["cases"].as_array().unwrap().len();
        assert_eq!(total + rest, 61);
        assert!(p2.get("nextCursor").is_none());
        // One file by ID; IDs are UUIDs; an unknown or odd ID is unknown_id.
        let fid = files[1]["fileId"].as_str().unwrap();
        assert!(Uuid::parse_str(fid).is_ok());
        let one = call(&ctx, "cases_list", json!({"fileId": fid})).unwrap();
        assert_eq!(one["files"].as_array().unwrap().len(), 1);
        assert_eq!(one["files"][0]["name"]["untrusted"], "many.csv");
        assert!(Uuid::parse_str(one["files"][0]["cases"][0]["caseId"].as_str().unwrap()).is_ok());
        for bad in [Uuid::new_v4().to_string(), "../etc".to_string()] {
            assert_eq!(
                code(call(&ctx, "cases_list", json!({"fileId": bad}))),
                McpCode::UnknownId
            );
        }
    }

    #[test]
    fn run_get_projects_steps_and_hides_tester_unless_asked() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let run = start_run(&ctx);
        let v = call(&ctx, "run_get", json!({"runId": run})).unwrap();
        assert_eq!(v["runId"], run.as_str());
        assert_eq!(v["state"], "active");
        let steps = v["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0]["n"], 1);
        assert_eq!(steps[0]["status"], "notRun");
        assert!(steps[0]["text"]["untrusted"].as_str().unwrap().len() > 3);
        assert_eq!(v["currentStepId"], steps[0]["stepId"]);
        assert!(
            v.get("tester").is_none() && v.get("environment").is_none(),
            "B6: not unless asked"
        );
        let w = call(
            &ctx,
            "run_get",
            json!({"runId": run, "include": ["tester", "environment"]}),
        )
        .unwrap();
        assert_eq!(w["tester"]["untrusted"], "Jordan");
        assert!(w["environment"]["baseUrl"]["untrusted"].is_string());
        // A capture shows as a figure, never as a file.
        assert_eq!(
            code(call(&ctx, "run_get", json!({"runId": "nope"}))),
            McpCode::UnknownId
        );
        assert_eq!(
            code(call(&ctx, "run_get", json!({"runId": Uuid::new_v4().to_string()}))),
            McpCode::UnknownId
        );
    }

    #[test]
    fn run_verify_counts_and_no_manifest_and_busy() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let run = start_run(&ctx);
        let v = call(&ctx, "run_verify", json!({"runId": run})).unwrap();
        assert_eq!(v, json!({"result": "noManifest", "changed": 0, "missing": 0}));
        let guard = engine(&ctx).busy_guard(&run).unwrap();
        assert_eq!(code(call(&ctx, "run_verify", json!({"runId": run}))), McpCode::Busy);
        drop(guard);
        assert_eq!(
            code(call(&ctx, "run_verify", json!({"runId": Uuid::new_v4().to_string()}))),
            McpCode::UnknownId
        );
        // An exported run: intact, then one file changed and one missing.
        {
            let mut eng = engine(&ctx);
            eng.finish().unwrap();
            eng.export(true).unwrap();
        }
        let v = call(&ctx, "run_verify", json!({"runId": run})).unwrap();
        assert_eq!(v, json!({"result": "intact", "changed": 0, "missing": 0}));
        let folder = engine(&ctx).output_of(&run).unwrap().0;
        let mut reports: Vec<std::path::PathBuf> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "pdf" || x == "docx"))
            .collect();
        reports.sort();
        assert!(reports.len() >= 2, "{reports:?}");
        std::fs::write(&reports[0], b"edited").unwrap();
        std::fs::remove_file(&reports[1]).unwrap();
        let v = call(&ctx, "run_verify", json!({"runId": run})).unwrap();
        assert_eq!(v, json!({"result": "changed", "changed": 1, "missing": 1}));
        let text = v.to_string();
        assert!(!text.contains(&folder.display().to_string()) && !text.contains(".pdf"));
    }

    #[test]
    fn api_calls_list_recording_run_only_masked_and_paged() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_in(dir.path());
        let run = start_run(&ctx);
        // No hub yet: the recording run has no calls.
        let v = call(&ctx, "api_calls_list", json!({"runId": run})).unwrap();
        assert_eq!(v, json!({"calls": [], "hint": NO_CALLS_HINT}));
        let hub = Arc::new(crate::nm::Hub::with_secret(vec![7; 32]));
        ctx.reads.set_hub(hub.clone());
        hub.sync_run(Some(run.clone()));
        let calls: Vec<Value> = (0..25)
            .map(|n| {
                json!({"id": format!("c-{n}"), "method": "post", "status": 201, "startedAt": n,
                    "durationMs": 9.6, "url": format!("https://shop.example/api/{n}?pin=1234&token=abc#frag")})
            })
            .collect();
        hub.push_calls_for_test(&calls);
        hub.push_calls_for_test(&[json!({"id": "bad id\u{202e}", "method": "G\u{0}T", "status": 500,
            "startedAt": 99, "url": "https://shop.example/x"})]);
        let p1 = call(&ctx, "api_calls_list", json!({"runId": run, "limit": 10})).unwrap();
        let c = p1["calls"].as_array().unwrap();
        assert_eq!(c.len(), 10);
        assert_eq!(c[0]["callId"], "c25", "odd ID replaced; newest first");
        assert_eq!(c[0]["method"], "?");
        assert_eq!(c[1]["callId"], "c-24");
        assert_eq!(c[1]["method"], "POST");
        assert_eq!(
            c[1]["path"]["untrusted"], "https://shop.example/api/24",
            "query and fragment cut"
        );
        assert_eq!((c[1]["status"].clone(), c[1]["ms"].clone()), (json!(201), json!(10)));
        let all = p1.to_string();
        assert!(!all.contains("pin=") && !all.contains("token") && !all.contains("frag"));
        let mut seen = c.len();
        let mut cur = p1["nextCursor"].as_str().map(str::to_string);
        while let Some(k) = cur {
            let p = call(&ctx, "api_calls_list", json!({"runId": run, "limit": 10, "cursor": k})).unwrap();
            seen += p["calls"].as_array().unwrap().len();
            cur = p["nextCursor"].as_str().map(str::to_string);
        }
        assert_eq!(seen, 26);
        // Another (ended) run: [] and the hint; an unknown run: unknown_id.
        engine(&ctx).close();
        let other = start_run(&ctx);
        hub.sync_run(Some(other));
        let v = call(&ctx, "api_calls_list", json!({"runId": run})).unwrap();
        assert_eq!(v, json!({"calls": [], "hint": NOT_RECORDING_HINT}));
        assert_eq!(
            code(call(
                &ctx,
                "api_calls_list",
                json!({"runId": Uuid::new_v4().to_string()})
            )),
            McpCode::UnknownId
        );
    }

    /// Every string of every read tool's result, for the leak checks.
    fn all_reads(ctx: &Ctx, run: &str) -> Vec<Value> {
        let file = call(ctx, "cases_list", json!({})).unwrap()["files"][0]["fileId"].clone();
        let mut out = Vec::new();
        for (tool, args) in [
            ("testmate_status", json!({})),
            ("runs_list", json!({})),
            ("cases_list", json!({})),
            ("cases_list", json!({"fileId": file})),
            ("run_get", json!({"runId": run, "include": ["tester", "environment"]})),
            ("run_verify", json!({"runId": run})),
            ("api_calls_list", json!({"runId": run, "limit": 50})),
        ] {
            let v = call(ctx, tool, args).unwrap_or_else(|e| panic!("{tool}: {e:?}"));
            assert!(
                v.to_string().len() <= testmate_core::limits::MCP_RESPONSE_MAX_BYTES / 2,
                "{tool} over the cap"
            );
            out.push(v);
        }
        out
    }

    /// ★ B3 (results half; the inputs half is core
    /// `tool_schemas_have_no_path_fields`): no read tool result holds a file
    /// system path: not the runs or results folder, not the export folder,
    /// not an image file name, not the opened file's folder, not a path the
    /// tester pasted into a step. Positive half: every tool answers with the
    /// run's real content (step text, figures, cases, calls). (Guard: the
    /// scrub in `project::Private::scrub`; the projection never copies
    /// `Evidence.file`, `ExportInfo.folder` or `source_file`.)
    #[test]
    fn read_results_carry_no_paths() {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = ctx_in(dir.path());
        let home = dir.path().display().to_string();
        ctx.home = Some(home.clone());
        let run = start_run(&ctx);
        let hub = Arc::new(crate::nm::Hub::with_secret(vec![7; 32]));
        ctx.reads.set_hub(hub.clone());
        hub.sync_run(Some(run.clone()));
        hub.push_calls_for_test(&[json!({"id": "c1", "method": "GET", "status": 200, "startedAt": 1,
            "url": format!("https://shop.example/files{home}/x?f={home}")})]);
        let pasted = format!("Saved {home}/Desktop/proof.jpg");
        {
            let mut eng = engine(&ctx);
            let clock = super::super::dispatch::tests::TickClock(std::sync::atomic::AtomicI64::new(100));
            eng.capture(&mut crate::capture::FakeCapturer::new(&clock)).unwrap();
            let step = eng.recording_summary().unwrap().2.unwrap();
            eng.set_status(
                &step,
                testmate_core::model::StepStatus::Fail,
                testmate_core::run::ResultInput {
                    actual: Some(pasted.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let reads = all_reads(&ctx, &run);
        let text: String = reads.iter().map(Value::to_string).collect();
        for bad in [
            home.clone(),
            home.replace('\\', "\\\\"),
            "images/".into(),
            "step-".into(),
            ".png".into(),
        ] {
            assert!(!text.contains(&bad), "path part {bad:?} in a result");
        }
        // Positive half.
        let got = &reads[4];
        let fail = got["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["status"] == "fail")
            .unwrap();
        assert!(
            fail["actual"]["untrusted"].as_str().unwrap().starts_with("Saved ~"),
            "{fail}"
        );
        assert_eq!(got["steps"][0]["figures"][0]["label"], "Figure 1.1");
        assert!(reads[2]["files"][0]["cases"][0]["title"]["untrusted"].is_string());
        assert_eq!(
            reads[6]["calls"][0]["path"]["untrusted"],
            "https://shop.example/files~/x"
        );
    }

    /// ★ B6 (R twin of the harness test): a run full of private details —
    /// home folder, OS user name, Jira site and email, in steps, file names,
    /// the environment, the tester name and API URLs — leaks none of them in
    /// any read tool's result, and every result is under the cap. Positive
    /// half: the results still carry the run (60 steps trimmed to the
    /// budget, `truncated`), the cases and the calls. (Guard: the scrub.)
    #[test]
    fn private_details_leak_from_no_read_tool() {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = ctx_in(dir.path());
        let home = format!("{}/zqxuser", dir.path().display());
        ctx.home = Some(home.clone());
        let hub = Arc::new(crate::nm::Hub::with_secret(vec![7; 32]));
        ctx.reads.set_hub(hub.clone());
        seed_fixture(&mut engine(&ctx), &hub, &home).unwrap();
        let run = engine(&ctx).recording_run().unwrap();
        let reads = all_reads(&ctx, &run);
        let text = reads
            .iter()
            .map(Value::to_string)
            .collect::<String>()
            .to_ascii_lowercase();
        for bad in [
            "zqxuser",
            "acme-private",
            &home.to_ascii_lowercase(),
            "token=",
            "secret-",
        ] {
            assert!(!text.contains(bad), "{bad} leaked");
        }
        let got = &reads[4];
        assert_eq!(got["truncated"], true);
        let n = got["steps"].as_array().unwrap().len();
        assert!((1..60).contains(&n), "{n} steps");
        assert!(got["steps"][0]["text"]["untrusted"]
            .as_str()
            .unwrap()
            .contains("[user]"));
        assert!(got["environment"]["baseUrl"]["untrusted"]
            .as_str()
            .unwrap()
            .contains("[Jira site]"));
        assert_eq!(reads[6]["calls"].as_array().unwrap().len(), 30);
        assert!(!reads[3]["files"][0]["cases"].as_array().unwrap().is_empty());
    }
}
