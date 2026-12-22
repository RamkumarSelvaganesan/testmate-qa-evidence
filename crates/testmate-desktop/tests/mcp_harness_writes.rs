//! H tests for the write tools (spec-mcp.md L-E3 §5 H, P4 and P5): the
//! real `--mcp` child on stdio, against the real app socket served by the
//! debug-only headless app (`--mcp-test-app`) in a temp `TESTMATE_MCP_DIR`.
//! Never the GUI, never real app data. The headless app's stdin stands in
//! for the tester: `allow` answers the next prompt with Allow after the
//! 1 s delay, `confirm-all` confirms the open AI results in Review.
//!
//! Every response is checked against the pinned official MCP schema of the
//! version in use (`testdata/mcp-schema`), and every tool result against
//! that tool's `outputSchema` from `tools/list` (or the error shape).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_testmate-desktop");
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-11-25", "2026-07-28"];
const STATELESS: &str = "2026-07-28";
const APP: &str = "Helper";

// ------------------------------------------------------------ schemas

fn official(version: &str) -> (String, Value) {
    let path = format!(
        "{}/../../testdata/mcp-schema/{version}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("pinned schema")).expect("json");
    let defs = if doc.get("$defs").is_some() {
        "$defs"
    } else {
        "definitions"
    };
    (defs.to_string(), doc)
}

fn check(version: &str, def: &str, v: &Value) {
    let (defs, doc) = official(version);
    let url = format!("https://modelcontextprotocol.io/schema/{version}/schema.json");
    let mut c = boon::Compiler::new();
    let mut s = boon::Schemas::new();
    c.add_resource(&url, doc).expect("resource");
    let idx = c.compile(&format!("{url}#/{defs}/{def}"), &mut s).expect("compile");
    if let Err(e) = s.validate(v, idx) {
        panic!("{version} {def}: {e:#}\n{v}");
    }
}

/// A tool's own `outputSchema` (JSON Schema 2020-12, inline).
fn check_output(schema: &Value, tool: &str, v: &Value) {
    let url = format!("urn:testmate:{tool}");
    let mut c = boon::Compiler::new();
    let mut s = boon::Schemas::new();
    c.add_resource(&url, schema.clone()).expect("resource");
    let idx = c.compile(&url, &mut s).expect("compile");
    if let Err(e) = s.validate(v, idx) {
        panic!("{tool} output: {e:#}\n{v}");
    }
}

// ------------------------------------------------------------ processes

struct Proc {
    child: Child,
    stdin: Option<ChildStdin>,
    out: BufReader<ChildStdout>,
}

impl Proc {
    fn spawn(arg: &str, app_data: &Path, env: &[(&str, &str)]) -> Proc {
        let mut cmd = Command::new(BIN);
        cmd.arg(arg)
            .env("TESTMATE_MCP_DIR", app_data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("spawn");
        let stdin = child.stdin.take();
        let out = BufReader::new(child.stdout.take().expect("stdout"));
        Proc { child, stdin, out }
    }

    fn line(&mut self, s: &str) {
        let w = self.stdin.as_mut().expect("stdin");
        writeln!(w, "{s}").expect("write");
        w.flush().expect("flush");
    }

    fn read_line(&mut self) -> String {
        let mut line = String::new();
        let n = self.out.read_line(&mut line).expect("read");
        assert!(n > 0, "stdout closed");
        line.trim().to_string()
    }

    fn send(&mut self, v: &Value) {
        self.line(&v.to_string());
    }

    /// The next stdout line, which must be JSON (stdout is protocol only).
    fn recv(&mut self) -> Value {
        let line = self.read_line();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("not JSON on stdout ({e}): {line:?}"))
    }

    fn rpc(&mut self, v: &Value) -> Value {
        self.send(v);
        self.recv()
    }

    fn close(mut self) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(Some(st)) = self.child.try_wait() {
                assert!(st.success(), "exit {st:?}");
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        panic!("did not exit after stdin closed");
    }
}

/// The headless app: allow on, "Helper" allowed, `runs` sample runs (the
/// last one recording) and, with `cases`, the sample file opened.
fn app(app_data: &Path, runs: usize, cases: bool) -> Proc {
    let n = runs.to_string();
    let mut p = Proc::spawn(
        "--mcp-test-app",
        app_data,
        &[
            ("TESTMATE_MCP_TEST_ALLOW", APP),
            ("TESTMATE_MCP_TEST_RUNS", &n),
            ("TESTMATE_MCP_TEST_CASES", if cases { "1" } else { "0" }),
        ],
    );
    assert_eq!(p.read_line(), "ready");
    p
}

fn meta(name: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": STATELESS,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": name, "version": "1.0"},
    })
}

fn params(version: &str, mut p: Value) -> Value {
    if version == STATELESS {
        p["_meta"] = meta(APP);
    }
    p
}

/// A child past `initialize` (stateful versions) with the tools' output
/// schemas from its `tools/list`.
struct Agent {
    p: Proc,
    version: &'static str,
    outputs: HashMap<String, Value>,
    next: i64,
}

impl Agent {
    fn new(app_data: &Path, version: &'static str) -> Agent {
        let mut p = Proc::spawn("--mcp", app_data, &[]);
        if version != STATELESS {
            let r = p.rpc(
                &json!({"jsonrpc": "2.0", "id": "init", "method": "initialize", "params": {
                "protocolVersion": version, "capabilities": {}, "clientInfo": {"name": APP, "version": "1.0"}}}),
            );
            check(version, "JSONRPCMessage", &r);
            check(version, "InitializeResult", &r["result"]);
            p.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        }
        let r = p.rpc(
            &json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list", "params": params(version, json!({}))}),
        );
        check(version, "ListToolsResult", &r["result"]);
        let outputs = r["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .map(|t| (t["name"].as_str().expect("name").to_string(), t["outputSchema"].clone()))
            .collect();
        Agent {
            p,
            version,
            outputs,
            next: 1,
        }
    }

    fn send_call(&mut self, tool: &str, args: &Value) -> i64 {
        self.next += 1;
        let id = self.next;
        self.p.send(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": params(self.version, json!({"name": tool, "arguments": args}))}));
        id
    }

    /// The call's final response (progress notifications skipped), checked
    /// against the official schema and the tool's output schema.
    fn result(&mut self, id: i64, tool: &str) -> Value {
        let r = loop {
            let m = self.p.recv();
            check(self.version, "JSONRPCMessage", &m);
            if m.get("id") == Some(&json!(id)) {
                break m;
            }
        };
        check(self.version, "CallToolResult", &r["result"]);
        let res = &r["result"];
        if res.get("isError").is_some() {
            // A refusal: no structuredContent (clients check it against the
            // output schema), the code in _meta, text `<code>: <words>`.
            assert!(res.get("structuredContent").is_none(), "{r}");
            let code = res["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"]
                .as_str()
                .expect("code");
            assert!(
                res["content"][0]["text"]
                    .as_str()
                    .expect("text")
                    .starts_with(&format!("{code}: ")),
                "{r}"
            );
        } else {
            let structured = &res["structuredContent"];
            assert_eq!(
                serde_json::from_str::<Value>(res["content"][0]["text"].as_str().expect("text")).expect("json"),
                *structured,
                "the text block is the same JSON"
            );
            check_output(&self.outputs[tool], tool, structured);
        }
        res.clone()
    }

    fn call(&mut self, tool: &str, args: Value) -> Value {
        let id = self.send_call(tool, &args);
        self.result(id, tool)
    }

    /// A call that must succeed: its `structuredContent`.
    fn ok(&mut self, tool: &str, args: Value) -> Value {
        let r = self.call(tool, args);
        assert!(r.get("isError").is_none(), "{tool}: {r}");
        r["structuredContent"].clone()
    }

    /// A call that must be refused: its code.
    fn refused(&mut self, tool: &str, args: Value) -> (String, String) {
        let r = self.call(tool, args);
        assert_eq!(r["isError"], true, "{tool}: {r}");
        let code = r["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"]
            .as_str()
            .expect("code")
            .to_string();
        let text = r["content"][0]["text"].as_str().expect("text");
        let words = text
            .strip_prefix(&format!("{code}: "))
            .expect("text starts with the code")
            .to_string();
        (code, words)
    }
}

fn log_lines(app_data: &Path, run: &str) -> usize {
    let p: PathBuf = app_data
        .join("test-app")
        .join("runs")
        .join(run)
        .join(testmate_core::eventlog::LOG_FILE);
    std::fs::read_to_string(p).expect("log").lines().count()
}

fn steps(a: &mut Agent, run: &str) -> (u64, Vec<String>) {
    let v = a.ok("run_get", json!({ "runId": run }));
    let ids = v["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .map(|s| s["stepId"].as_str().expect("id").to_string())
        .collect();
    (v["rev"].as_u64().expect("rev"), ids)
}

// ------------------------------------------------------------ tests

/// H (P4): a status write on the tester's run, after the tester allows
/// control; the same `requestId` again answers the same and writes nothing;
/// a stale `expectedRev` is `stale` and writes nothing. Every protocol
/// version writes once the app controls the run.
#[test]
fn status_write_repeat_request_id_and_stale() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), 1, false);
    let mut a = Agent::new(dir.path(), "2025-11-25");
    let runs = a.ok("runs_list", json!({}));
    let run = runs["runs"][0]["runId"].as_str().unwrap().to_string();
    let (rev0, ids) = steps(&mut a, &run);
    // Nobody controls the tester's run: the control prompt; the tester allows.
    app.line("allow");
    let args = json!({"runId": run, "stepId": ids[0], "expectedRev": rev0, "status": "fail",
        "actual": "Coupon refused", "requestId": "w-1"});
    let first = a.ok("step_set_status", args.clone());
    assert_eq!(app.read_line(), "allowed");
    let rev1 = first["rev"].as_u64().unwrap();
    assert!(rev1 > rev0);
    let lines = log_lines(dir.path(), &run);
    // The same requestId: the same answer, nothing written.
    assert_eq!(a.ok("step_set_status", args), first);
    assert_eq!(log_lines(dir.path(), &run), lines);
    // Stale: the old rev, another step.
    let (code, text) = a.refused(
        "step_set_status",
        json!({"runId": run, "stepId": ids[1], "expectedRev": rev0, "status": "pass"}),
    );
    assert_eq!((code.as_str(), text.as_str()), ("stale", "Run changed; read it again."));
    // The refusal is an Activity row (FD-23), not a change of the step.
    assert!(log_lines(dir.path(), &run) <= lines + 1);
    let v = a.ok("run_get", json!({ "runId": run }));
    assert_eq!(v["steps"][1]["status"], "notRun");
    assert_eq!(v["steps"][0]["status"], "fail");
    assert_eq!(v["steps"][0]["agent"]["confirmed"], false);
    a.p.close();
    // Every version writes; the app controls the run now (no prompt).
    for (i, v) in VERSIONS.into_iter().enumerate() {
        let mut a = Agent::new(dir.path(), v);
        let (rev, ids) = steps(&mut a, &run);
        let out = a.ok(
            "step_set_status",
            json!({"runId": run, "stepId": ids[i + 1], "expectedRev": rev, "status": "pass"}),
        );
        assert!(out["rev"].as_u64().unwrap() > rev, "{v}");
        a.p.close();
    }
    app.close();
}

/// H (P5, FD-6, FD-24): start → mark → finish → export with the real
/// child. `run_start` waits for the tester's Allow and starts the case by
/// ID; the marks are the app's; `run_finish` is `unconfirmed` until the
/// tester confirms in Testmate, then it finishes; `run_export` writes both
/// reports and returns names only.
#[test]
fn start_mark_finish_export() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), 0, true);
    let mut a = Agent::new(dir.path(), "2025-11-25");
    let cases = a.ok("cases_list", json!({}));
    let file = cases["files"][0]["fileId"].as_str().unwrap().to_string();
    let case = cases["files"][0]["cases"][0]["caseId"].as_str().unwrap().to_string();
    app.line("allow");
    let started = a.ok("run_start", json!({"fileId": file, "caseId": case, "requestId": "s-1"}));
    assert_eq!(app.read_line(), "allowed");
    let run = started["runId"].as_str().unwrap().to_string();
    // Repeat: the same run, no second prompt (the app would answer "none").
    assert_eq!(
        a.ok("run_start", json!({"fileId": file, "caseId": case, "requestId": "s-1"})),
        started
    );
    let (mut rev, ids) = steps(&mut a, &run);
    assert_eq!(ids.len(), 5);
    for s in &ids {
        let out = a.ok(
            "step_set_status",
            json!({"runId": run, "stepId": s, "expectedRev": rev, "status": "pass"}),
        );
        rev = out["rev"].as_u64().unwrap();
    }
    let (code, text) = a.refused("run_finish", json!({"runId": run, "expectedRev": rev}));
    assert_eq!(
        (code.as_str(), text.as_str()),
        (
            "unconfirmed",
            "5 AI app results are not confirmed; the tester confirms in Testmate."
        )
    );
    let (code, _) = a.refused("run_export", json!({ "runId": run }));
    assert_eq!(code, "run_open", "finish first");
    // The tester confirms in Review.
    app.line("confirm-all");
    assert_eq!(app.read_line(), "confirmed 5");
    let (rev, _) = steps(&mut a, &run);
    let fin = a.ok("run_finish", json!({"runId": run, "expectedRev": rev}));
    assert_eq!(fin["overall"], "passed");
    let out = a.ok("run_export", json!({"runId": run, "requestId": "e-1"}));
    let names: Vec<String> = out["reportNames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_string())
        .collect();
    assert_eq!(names.len(), 2, "{out}");
    for n in &names {
        assert!(!n.contains('/') && !n.contains('\\'), "a name, not a path: {n}");
        let found = walk(&dir.path().join("test-app").join("results"))
            .into_iter()
            .any(|p| p.file_name().is_some_and(|f| f.to_string_lossy() == *n));
        assert!(found, "{n} written");
    }
    // Nothing a tool returned holds the app data folder.
    let home = dir.path().to_string_lossy().to_string();
    for v in [&started, &fin, &out] {
        assert!(!v.to_string().contains(&home));
    }
    a.p.close();
    app.close();
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// H (P5): `case_create_from_text` through the real child: IDs only, the
/// case can be listed, and a too-long step is `too_long`.
#[test]
fn case_create_from_text_by_the_child() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(dir.path(), 0, false);
    for v in VERSIONS {
        let mut a = Agent::new(dir.path(), v);
        let out = a.ok(
            "case_create_from_text",
            json!({"title": format!("Login {v}"), "text": "1. Open => Home\n2. Sign in"}),
        );
        assert_eq!(out["steps"], 2);
        let list = a.ok("cases_list", json!({ "fileId": out["fileId"] }));
        assert_eq!(list["files"][0]["name"]["untrusted"], "Agent cases.md");
        let (code, _) = a.refused("case_create_from_text", json!({"title": "T", "text": "x".repeat(2001)}));
        assert_eq!(code, "too_long");
        a.p.close();
    }
    let md = std::fs::read_to_string(dir.path().join("test-app").join("Agent cases.md")).unwrap();
    assert_eq!(md.matches("# AG-").count(), 3);
    app.close();
}
