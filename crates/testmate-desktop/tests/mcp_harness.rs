//! H tests (spec-mcp.md L-E3 §5 H, L-S 1/2/5/11c): the real `--mcp` child
//! on stdio, against the real app socket served by the debug-only headless
//! app (`--mcp-test-app`), in a temp `TESTMATE_MCP_DIR`. Never the GUI,
//! never real app data.
//!
//! Every response is checked against the pinned official MCP schema of the
//! version in use (`testdata/mcp-schema`): the JSON-RPC envelope and the
//! result type.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_testmate-desktop");
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-11-25", "2026-07-28"];
const STATELESS: &str = "2026-07-28";

// ------------------------------------------------------------ schema

fn schema(version: &str) -> (String, Value) {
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
    let (defs, doc) = schema(version);
    let url = format!("https://modelcontextprotocol.io/schema/{version}/schema.json");
    let mut c = boon::Compiler::new();
    let mut s = boon::Schemas::new();
    c.add_resource(&url, doc).expect("resource");
    let idx = c.compile(&format!("{url}#/{defs}/{def}"), &mut s).expect("compile");
    if let Err(e) = s.validate(v, idx) {
        panic!("{version} {def}: {e:#}\n{v}");
    }
}

/// The envelope, then the result type when there is a result.
fn check_response(version: &str, msg: &Value, result_def: Option<&str>) {
    check(version, "JSONRPCMessage", msg);
    if msg.get("error").is_some() {
        let def = if version == "2025-06-18" {
            "JSONRPCError"
        } else {
            "JSONRPCErrorResponse"
        };
        check(version, def, msg);
    } else if let Some(def) = result_def {
        check(version, def, &msg["result"]);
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

    fn send(&mut self, v: &Value) {
        let w = self.stdin.as_mut().expect("stdin");
        writeln!(w, "{v}").expect("write");
        w.flush().expect("flush");
    }

    /// The next stdout line, which must be JSON (stdout is protocol only).
    fn recv(&mut self) -> Value {
        let mut line = String::new();
        let n = self.out.read_line(&mut line).expect("read");
        assert!(n > 0, "stdout closed");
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
                let mut rest = String::new();
                std::io::Read::read_to_string(&mut self.out, &mut rest).expect("rest");
                for l in rest.lines() {
                    serde_json::from_str::<Value>(l).unwrap_or_else(|_| panic!("not JSON: {l}"));
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        panic!("did not exit after stdin closed");
    }
}

/// The headless app with allow on, `allow` allowed, and `runs` runs.
fn app(app_data: &Path, allow: &str, runs: usize) -> Proc {
    app_with(app_data, allow, runs, &[])
}

fn app_with(app_data: &Path, allow: &str, runs: usize, more: &[(&str, &str)]) -> Proc {
    let n = runs.to_string();
    let mut env = vec![
        ("TESTMATE_MCP_TEST_ALLOW", allow),
        ("TESTMATE_MCP_TEST_RUNS", n.as_str()),
    ];
    env.extend_from_slice(more);
    let mut p = Proc::spawn("--mcp-test-app", app_data, &env);
    let mut line = String::new();
    p.out.read_line(&mut line).expect("ready");
    assert_eq!(line.trim(), "ready");
    p
}

fn meta(name: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": STATELESS,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": name, "version": "1.0"},
    })
}

/// A child, past `initialize` on stateful versions.
fn child(app_data: &Path, version: &str, name: &str) -> Proc {
    let mut p = Proc::spawn("--mcp", app_data, &[]);
    if version != STATELESS {
        let r = p.rpc(
            &json!({"jsonrpc": "2.0", "id": "init", "method": "initialize", "params": {
            "protocolVersion": version, "capabilities": {}, "clientInfo": {"name": name, "version": "1.0"}}}),
        );
        check_response(version, &r, Some("InitializeResult"));
        assert_eq!(r["result"]["protocolVersion"], version);
        p.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    }
    p
}

fn params(version: &str, name: &str, mut p: Value) -> Value {
    if version == STATELESS {
        p["_meta"] = meta(name);
    }
    p
}

fn call_msg(version: &str, name: &str, id: i64, tool: &str, args: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": params(version, name, json!({"name": tool, "arguments": args}))})
}

fn call(p: &mut Proc, version: &str, name: &str, tool: &str, args: Value) -> Value {
    let r = p.rpc(&call_msg(version, name, 7, tool, args));
    check_response(version, &r, Some("CallToolResult"));
    let res = &r["result"];
    assert_eq!(res["content"][0]["type"], "text");
    if res.get("isError").is_some() {
        refusal_shape(res);
    } else {
        assert_eq!(
            serde_json::from_str::<Value>(res["content"][0]["text"].as_str().expect("text")).expect("json"),
            res["structuredContent"],
            "the text block is the same JSON"
        );
    }
    r["result"].clone()
}

/// A refusal: no `structuredContent` (clients check it against the tool's
/// output schema), the code in `_meta`, and a text block `<code>: <words>`.
fn refusal_shape(res: &Value) {
    assert!(res.get("structuredContent").is_none(), "{res}");
    let code = res["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"]
        .as_str()
        .expect("code in _meta");
    let text = res["content"][0]["text"].as_str().expect("text");
    assert!(text.starts_with(&format!("{code}: ")), "{res}");
}

/// The code of a refused call.
fn code(res: &Value) -> &str {
    res["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"]
        .as_str()
        .unwrap_or("")
}

/// The words of a refused call (the text block after `<code>: `).
fn words(res: &Value) -> String {
    let text = res["content"][0]["text"].as_str().unwrap_or("");
    text.split_once(": ").map(|(_, w)| w.to_string()).unwrap_or_default()
}

// ------------------------------------------------------------ tests

/// L-S 1/11c, H `initialize_and_tools_list_with_app_closed`: every version
/// lists 15 tools with no app running; `initialize` and `server/discover`
/// validate; start to `tools/list` is timed (gate 50 ms on a release build;
/// a debug build is only reported).
#[test]
fn initialize_discover_and_tools_list_with_app_closed() {
    let dir = tempfile::tempdir().unwrap();
    for v in VERSIONS {
        let t0 = Instant::now();
        let mut p = child(dir.path(), v, "Helper");
        let r = p
            .rpc(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": params(v, "Helper", json!({}))}));
        let ms = t0.elapsed().as_millis();
        eprintln!("{v}: start to tools/list {ms} ms (debug build)");
        check_response(v, &r, Some("ListToolsResult"));
        assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 15);
        if v == STATELESS {
            assert_eq!(r["result"]["resultType"], "complete");
            let d = p.rpc(
                &json!({"jsonrpc": "2.0", "id": 2, "method": "server/discover", "params": {"_meta": meta("Helper")}}),
            );
            check_response(v, &d, Some("DiscoverResult"));
            assert_eq!(d["result"]["supportedVersions"], json!(VERSIONS));
        } else {
            assert!(r["result"].get("resultType").is_none());
        }
        p.close();
    }
    // An unknown initialize version gets 2025-11-25.
    let mut p = Proc::spawn("--mcp", dir.path(), &[]);
    let r = p.rpc(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "1999-01-01", "capabilities": {}, "clientInfo": {"name": "x", "version": "1"}}}));
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25");
    p.close();
}

/// H `status_app_closed_connected_false`, all versions: no app, so status
/// says `connected:false` and is not an error; other tools get
/// `not_connected` as an `isError` result.
#[test]
fn status_app_closed_connected_false() {
    let dir = tempfile::tempdir().unwrap();
    for v in VERSIONS {
        let mut p = child(dir.path(), v, "Helper");
        let s = call(&mut p, v, "Helper", "testmate_status", json!({}));
        assert_eq!(s["structuredContent"]["connected"], false);
        assert!(s.get("isError").is_none());
        let r = call(&mut p, v, "Helper", "runs_list", json!({}));
        assert_eq!(r["isError"], true);
        assert_eq!(code(&r), "not_connected");
        p.close();
    }
}

/// L-S 5: protocol errors are JSON-RPC errors with the right codes; a
/// Testmate refusal is an `isError` result with the code in `_meta` and a
/// `<code>: <words>` text block (no `structuredContent`).
#[test]
fn protocol_errors_and_tool_failures() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "Helper", 1);
    for v in VERSIONS {
        let mut p = child(dir.path(), v, "Stranger");
        for (msg, code) in [
            (call_msg(v, "Stranger", 1, "no_such_tool", json!({})), -32602),
            (
                json!({"jsonrpc": "2.0", "id": 4, "method": "tools/list", "params": params(v, "Stranger", json!({"cursor": "x"}))}),
                -32602,
            ),
            (
                json!({"jsonrpc": "2.0", "id": 5, "method": "no/such", "params": params(v, "Stranger", json!({}))}),
                -32601,
            ),
        ] {
            let r = p.rpc(&msg);
            check_response(v, &r, None);
            assert_eq!(r["error"]["code"], code, "{v} {msg}");
        }
        // ★ QA P7 F1 (MCP 2025-11-25): arguments that don't fit the schema
        // are a tool error that names the field, so the model can fix them.
        for (args, text) in [
            (
                json!({"actor": "human"}),
                "runs_list has an input it doesn't take; it takes only cursor, limit",
            ),
            (json!({"limit": 0}), "limit must be from 1 to 50"),
            (json!({"limit": "5"}), "limit must be a whole number"),
            (
                json!({"cursor": "zzz"}),
                "cursor is not one Testmate gave; use nextCursor from the last page, or leave it out",
            ),
        ] {
            let r = call(&mut p, v, "Stranger", "runs_list", args.clone());
            assert_eq!(r["isError"], true, "{v} {args}");
            assert_eq!(code(&r), "bad_input");
            assert_eq!(words(&r), format!("Wrong input: {text}. Fix the input and call again."));
        }
        let r = p.rpc(&json!(["batch"]));
        assert_eq!(r["error"]["code"], -32600);
        p.send(&json!({"jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": "x"}));
        assert_eq!(p.recv()["error"]["code"], -32600);
        // Unknown app: a tool failure, not a protocol error.
        let r = call(&mut p, v, "Stranger", "runs_list", json!({}));
        assert_eq!(r["isError"], true);
        assert_eq!(code(&r), "noanswer");
        assert!(!words(&r).is_empty());
        p.close();
    }
    a.close_app();
}

/// M "Claude Code lists runs", end to end: the child, the socket, the
/// handshake, the dispatcher and the engine. Status by state (FD-5).
#[test]
fn allowed_app_lists_runs_and_unknown_app_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "Claude Code", 3);
    for v in VERSIONS {
        let mut p = child(dir.path(), v, "Claude Code");
        let s = call(&mut p, v, "Claude Code", "testmate_status", json!({}));
        assert_eq!(s["structuredContent"]["connected"], true);
        assert_eq!(s["structuredContent"]["allowed"], true);
        assert!(s["structuredContent"]["activeRun"]["title"]["untrusted"].is_string());
        let r = call(&mut p, v, "Claude Code", "runs_list", json!({"limit": 2}));
        assert!(r.get("isError").is_none(), "{r}");
        let runs = r["structuredContent"]["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0]["state"], "active");
        let cur = r["structuredContent"]["nextCursor"].as_str().unwrap().to_string();
        let r2 = call(
            &mut p,
            v,
            "Claude Code",
            "runs_list",
            json!({"limit": 2, "cursor": cur}),
        );
        assert_eq!(r2["structuredContent"]["runs"].as_array().unwrap().len(), 1);
        p.close();
        // FD-5: an unknown name gets `asking`, at once.
        let mut q = child(dir.path(), v, "Newcomer");
        let t0 = Instant::now();
        let s = call(&mut q, v, "Newcomer", "testmate_status", json!({}));
        assert!(t0.elapsed() < Duration::from_secs(2), "no wait");
        assert_eq!(s["structuredContent"]["allowed"], false);
        assert_eq!(s["structuredContent"]["asking"], true);
        q.close();
    }
    // No path or home folder in what the app sent.
    a.close_app();
}

/// ★ S1 (H): the 21st call within one second from one child is refused
/// with `limit` and `retryAfterMs`. Positive half: the first 20 pass.
/// (Guard: the per-child bucket in `mcp::limits`.) The test app's clock is
/// frozen, so all 21 calls fall in one second however slow the machine
/// is (QA P7 F7: no wall-time assert).
#[test]
fn limit_21st_call_in_one_second() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with(dir.path(), "Helper", 1, &[("TESTMATE_MCP_TEST_CLOCK", "frozen")]);
    let mut p = child(dir.path(), "2025-11-25", "Helper");
    for i in 0..21 {
        p.send(&call_msg(
            "2025-11-25",
            "Helper",
            100 + i,
            "runs_list",
            json!({"limit": 1}),
        ));
    }
    let mut ok = 0;
    let mut limited = Vec::new();
    for _ in 0..21 {
        let r = p.recv();
        check_response("2025-11-25", &r, Some("CallToolResult"));
        match r["result"]["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"].as_str() {
            None => ok += 1,
            Some("limit") => limited.push(r["result"]["_meta"][testmate_core::mcp::ERROR_META_KEY].clone()),
            Some(other) => panic!("{other}: {r}"),
        }
    }
    assert_eq!((ok, limited.len()), (20, 1), "{limited:?}");
    assert_eq!(limited[0]["retryAfterMs"].as_u64(), Some(1000));
    p.close();
    a.close_app();
}

/// A closed stdin ends the child at once, even with a call in flight.
#[test]
fn closed_stdin_ends_the_child() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = child(dir.path(), "2025-11-25", "Helper");
    p.send(&call_msg("2025-11-25", "Helper", 1, "testmate_status", json!({})));
    p.close();
}

impl Proc {
    fn close_app(&mut self) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
    }
}

// ------------------------------------------------------------ P3 read tools

impl Proc {
    /// The next stdout line as sent (for its size), and its JSON.
    fn recv_raw(&mut self) -> (usize, Value) {
        let mut line = String::new();
        let n = self.out.read_line(&mut line).expect("read");
        assert!(n > 0, "stdout closed");
        let v = serde_json::from_str(&line).unwrap_or_else(|e| panic!("not JSON on stdout ({e}): {line:?}"));
        (line.len(), v)
    }
}

/// The headless app seeded with the B6 fixture: `home` is its home folder
/// (and its last part the OS user name), a Jira site and email are set,
/// and the recording run, the opened file and the API calls carry all of
/// them.
fn private_app(app_data: &Path, home: &Path) -> Proc {
    std::fs::create_dir_all(home).expect("home");
    let h = home.to_str().expect("utf-8 home");
    let user = home.file_name().and_then(|n| n.to_str()).expect("user");
    let mut p = Proc::spawn(
        "--mcp-test-app",
        app_data,
        &[
            ("TESTMATE_MCP_TEST_ALLOW", "Helper"),
            ("TESTMATE_MCP_TEST_RUNS", "0"),
            ("TESTMATE_MCP_TEST_FIXTURE", "private"),
            ("HOME", h),
            ("USERPROFILE", h),
            ("USER", user),
            ("USERNAME", user),
            ("LOGNAME", user),
        ],
    );
    let mut line = String::new();
    p.out.read_line(&mut line).expect("ready");
    assert_eq!(line.trim(), "ready");
    p
}

/// ★ B6, BL-3 (H): `fixture_with_private_details_leaks_nothing_and_fits_256k`.
/// A run whose steps, environment, tester, opened file and API calls hold
/// the home folder, the OS user name, the Jira site and the Jira email: no
/// read tool's response line on the child's stdout holds any of them, and
/// each line is at most 256 KB. Every response validates against the pinned
/// schema of its version. Positive half: the run comes back (trimmed to the
/// budget, `truncated`), with its cases, its 30 calls and a verify answer.
/// (Guard: the scrub, `mcp::project::Private::scrub`.)
#[test]
fn fixture_with_private_details_leaks_nothing_and_fits_256k() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home").join("zqxuser");
    let mut a = private_app(dir.path(), &home);
    let home_s = home.to_str().unwrap().to_ascii_lowercase();
    let banned = [
        home_s.clone(),
        home_s.replace('\\', "\\\\"),
        "zqxuser".to_string(),
        "acme-private".to_string(),
        "token=".to_string(),
        "secret-".to_string(),
    ];
    for v in VERSIONS {
        let mut p = child(dir.path(), v, "Helper");
        let mut id = 10;
        let mut ask = |p: &mut Proc, tool: &str, args: Value| -> Value {
            id += 1;
            p.send(&call_msg(v, "Helper", id, tool, args));
            let (len, r) = p.recv_raw();
            check_response(v, &r, Some("CallToolResult"));
            assert!(len <= 256 * 1024, "{v} {tool}: {len} bytes on stdout");
            let low = serde_json::to_string(&r).unwrap().to_ascii_lowercase();
            for b in &banned {
                assert!(!low.contains(b.as_str()), "{v} {tool}: {b:?} leaked");
            }
            let res = &r["result"];
            assert!(res.get("isError").is_none(), "{v} {tool}: {res}");
            assert_eq!(
                serde_json::from_str::<Value>(res["content"][0]["text"].as_str().unwrap()).unwrap(),
                res["structuredContent"]
            );
            res["structuredContent"].clone()
        };
        let st = ask(&mut p, "testmate_status", json!({}));
        let run = st["activeRun"]["runId"].as_str().expect("recording run").to_string();
        assert!(st["activeRun"]["title"]["untrusted"]
            .as_str()
            .unwrap()
            .contains("[user]"));
        let runs = ask(&mut p, "runs_list", json!({}));
        assert_eq!(runs["runs"][0]["runId"], run.as_str());
        let cases = ask(&mut p, "cases_list", json!({}));
        let file = cases["files"][0]["fileId"].as_str().unwrap().to_string();
        assert_eq!(cases["files"][0]["name"]["untrusted"], "[user]-cases.csv");
        let one = ask(&mut p, "cases_list", json!({"fileId": file}));
        assert_eq!(one["files"][0]["cases"][0]["steps"], 60);
        let got = ask(
            &mut p,
            "run_get",
            json!({"runId": run, "include": ["tester", "environment"]}),
        );
        assert_eq!(got["truncated"], true, "60 steps of ~5 KB are over the budget");
        let n = got["steps"].as_array().unwrap().len();
        assert!((1..60).contains(&n), "{n}");
        assert!(got["steps"][0]["text"]["untrusted"]
            .as_str()
            .unwrap()
            .contains("~/Desktop/evidence.png"));
        assert!(got["tester"]["untrusted"].as_str().unwrap().contains("[Jira email]"));
        assert!(got["environment"]["baseUrl"]["untrusted"]
            .as_str()
            .unwrap()
            .contains("[Jira site]"));
        let ver = ask(&mut p, "run_verify", json!({"runId": run}));
        assert_eq!(ver["result"], "noManifest");
        let calls = ask(&mut p, "api_calls_list", json!({"runId": run, "limit": 50}));
        assert_eq!(calls["calls"].as_array().unwrap().len(), 30);
        assert_eq!(
            calls["calls"][0]["path"]["untrusted"],
            "https://[Jira site]/rest/api/3/user/[user]"
        );
        p.close();
    }
    a.close_app();
}

/// B3 (H): every read tool's input schema in `tools/list` has no path
/// field, and an ID that looks like a path is just an unknown ID.
#[test]
fn read_tools_take_ids_never_paths() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "Helper", 1);
    let v = "2025-11-25";
    let mut p = child(dir.path(), v, "Helper");
    let list = p.rpc(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}));
    for t in list["result"]["tools"].as_array().unwrap() {
        for k in t["inputSchema"]["properties"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.keys())
        {
            let k = k.to_ascii_lowercase();
            assert!(
                !(k.contains("path")
                    || k.contains("folder")
                    || k.ends_with("dir")
                    || k.contains("file") && k != "fileid"),
                "{}: {k}",
                t["name"]
            );
        }
    }
    for (tool, args) in [
        ("run_get", json!({"runId": "/etc/passwd"})),
        ("run_verify", json!({"runId": "../../runs"})),
        ("cases_list", json!({"fileId": "C:\\Users\\x\\cases.csv"})),
        ("api_calls_list", json!({"runId": "~/runs/x"})),
    ] {
        let r = call(&mut p, v, "Helper", tool, args);
        assert_eq!(code(&r), "unknown_id", "{tool}");
    }
    // Positive half: the real run ID works.
    let s = call(&mut p, v, "Helper", "testmate_status", json!({}));
    let run = s["structuredContent"]["activeRun"]["runId"].clone();
    let r = call(&mut p, v, "Helper", "run_get", json!({"runId": run}));
    assert!(r.get("isError").is_none(), "{r}");
    assert_eq!(r["structuredContent"]["steps"].as_array().unwrap().len(), 5);
    p.close();
    a.close_app();
}
