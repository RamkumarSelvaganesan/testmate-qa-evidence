//! The `--mcp` child (spec-mcp.md L-P0 1, L-S 1): a hand-written JSON-RPC
//! 2.0 server on stdio, one JSON object per line. Stdout carries protocol
//! messages only; logs go to stderr as codes.
//!
//! - 2025-06-18 and 2025-11-25: `initialize` (an unknown version gets
//!   2025-11-25), `notifications/initialized`, `ping`, `tools/list`,
//!   `tools/call`, `prompts/list`, `prompts/get`, `notifications/cancelled`. Requests other than `ping`
//!   before `initialize` → −32600.
//! - 2026-07-28: no `initialize`; `server/discover`, and the version and
//!   client name come in each request's `_meta`. `tools/list` carries
//!   `resultType`, `cacheScope` and `ttlMs`. A closed stdin cancels
//!   everything still waiting.
//! - `tools/list` is served from the core snapshot, so it works with the
//!   app closed. Each `tools/call` opens one connection to the app.
//! - `testmate_status` never fails: when the app can't be reached it says
//!   `{connected:false}`.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{json, Value};
use testmate_core::limits::{MCP_CLIENT_NAME_MAX_BYTES, MCP_CLIENT_VERSION_MAX_BYTES, MCP_FRAME_MAX_BYTES};
use testmate_core::mcp::wire::{self, ClientId, Msg, Outcome};
use testmate_core::mcp::{
    self as core_mcp, jsonrpc, McpCode, Params, ToolError, INITIALIZE_FALLBACK, META_CLIENT_INFO, PROTOCOL_VERSIONS,
    STATELESS_VERSIONS,
};
use testmate_nm_host::{read_frame_max, write_frame_max, Dir, Signer, Verifier};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;

use super::dispatch::{parse_input, status_not_connected};

/// `_meta` key of the protocol version on stateless versions.
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
/// JSON-RPC error of 2026-07-28 for a version we don't speak.
const UNSUPPORTED_VERSION: i64 = -32022;
/// Progress notifications while the app answers `pending` (L-E3 §2).
const PROGRESS_EVERY: Duration = Duration::from_secs(10);

/// Run the child; the exit code. Never prints anything but protocol on
/// stdout.
pub(crate) fn main() -> i32 {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        eprintln!("mcp: runtime");
        return 1;
    };
    rt.block_on(serve(tokio::io::stdin(), tokio::io::stdout()))
}

/// What one child knows about its client.
#[derive(Debug, Default, Clone)]
struct Session {
    /// The version `initialize` agreed on (stateful versions).
    proto: Option<String>,
    /// Raw name and version from `initialize`, or pinned from the first
    /// stateless call's `_meta`.
    client: Option<ClientId>,
    child_id: String,
}

/// Cut `s` to `max` bytes on a character boundary.
fn cut(s: &str, max: usize) -> String {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn client_of(info: &Value) -> ClientId {
    ClientId {
        name: cut(info["name"].as_str().unwrap_or(""), MCP_CLIENT_NAME_MAX_BYTES),
        version: cut(info["version"].as_str().unwrap_or(""), MCP_CLIENT_VERSION_MAX_BYTES),
    }
}

fn ok(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn err(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

fn capabilities() -> Value {
    json!({"tools": {"listChanged": false}, "prompts": {"listChanged": false}})
}

/// Serve JSON-RPC on `input`/`output` until `input` closes.
pub(crate) async fn serve<R, W>(input: R, output: W) -> i32
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let Some(child_id) = super::random_hex(16) else {
        eprintln!("mcp: random");
        return 1;
    };
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        let mut out = output;
        while let Some(line) = rx.recv().await {
            if out.write_all(line.as_bytes()).await.is_err()
                || out.write_all(b"\n").await.is_err()
                || out.flush().await.is_err()
            {
                break;
            }
        }
    });
    let mut s = Session {
        child_id,
        ..Session::default()
    };
    let mut calls: HashMap<String, tokio::task::JoinHandle<()>> = HashMap::new();
    let mut lines = tokio::io::BufReader::new(input).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        calls.retain(|_, h| !h.is_finished());
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(&line, &mut s, &tx, &mut calls) {
            let _ = tx.send(reply);
        }
    }
    // stdin closed: cancel everything still waiting (L-P0 1).
    for (_, h) in calls.drain() {
        h.abort();
    }
    drop(tx);
    let _ = writer.await;
    0
}

/// One line in; the reply to send now, if any (tool calls reply later).
fn handle_line(
    line: &str,
    s: &mut Session,
    tx: &mpsc::UnboundedSender<String>,
    calls: &mut HashMap<String, tokio::task::JoinHandle<()>>,
) -> Option<String> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return Some(err(&Value::Null, jsonrpc::PARSE_ERROR, "Parse error"));
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str);
    let valid_id = id.as_ref().is_none_or(|i| i.is_string() || i.is_i64() || i.is_u64());
    if !msg.is_object() || msg["jsonrpc"] != "2.0" || !valid_id {
        return Some(err(
            &id.unwrap_or(Value::Null),
            jsonrpc::INVALID_REQUEST,
            "Invalid Request",
        ));
    }
    let Some(method) = method else {
        // A response: we send no requests, so there is nothing to match.
        return None;
    };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let Some(id) = id else {
        if method == "notifications/cancelled" {
            if let Some(h) = params.get("requestId").and_then(|r| calls.remove(&r.to_string())) {
                h.abort();
            }
        }
        return None;
    };
    if !params.is_null() && !params.is_object() {
        return Some(err(&id, jsonrpc::INVALID_REQUEST, "Invalid Request"));
    }
    let meta = &params["_meta"];
    // The version of this request: `_meta` (stateless) or `initialize`.
    let version = match meta.get(META_VERSION).map(|v| v.as_str().unwrap_or("")) {
        Some(v) if STATELESS_VERSIONS.contains(&v) => Some(v.to_string()),
        Some(v) if !PROTOCOL_VERSIONS.contains(&v) && method != "initialize" => {
            return Some(
                json!({"jsonrpc": "2.0", "id": id, "error": {
                    "code": UNSUPPORTED_VERSION,
                    "message": "Unsupported protocol version",
                    "data": {"requested": v, "supported": PROTOCOL_VERSIONS},
                }})
                .to_string(),
            );
        }
        _ => s.proto.clone(),
    };
    let stateless = version.as_deref().is_some_and(|v| STATELESS_VERSIONS.contains(&v));
    match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or("");
            let v = if PROTOCOL_VERSIONS.contains(&asked) && !STATELESS_VERSIONS.contains(&asked) {
                asked
            } else {
                INITIALIZE_FALLBACK
            };
            s.proto = Some(v.to_string());
            s.client = Some(client_of(&params["clientInfo"]));
            Some(ok(
                &id,
                json!({
                    "protocolVersion": v,
                    "capabilities": capabilities(),
                    "serverInfo": {
                        "name": core_mcp::SERVER_NAME,
                        "title": core_mcp::SERVER_TITLE,
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                    "instructions": core_mcp::SERVER_INSTRUCTIONS,
                }),
            ))
        }
        "server/discover" => Some(ok(
            &id,
            json!({
                "supportedVersions": PROTOCOL_VERSIONS,
                "capabilities": capabilities(),
                "instructions": core_mcp::SERVER_INSTRUCTIONS,
                "resultType": "complete",
                "cacheScope": "public",
                "ttlMs": core_mcp::TOOLS_LIST_TTL_MS,
            }),
        )),
        "ping" => Some(ok(&id, json!({}))),
        _ if version.is_none() => Some(err(&id, jsonrpc::INVALID_REQUEST, "Not initialized")),
        "tools/list" => {
            let v = version.unwrap_or_default();
            let cursor = match params.get("cursor") {
                None | Some(Value::Null) => None,
                Some(c) => Some(c.as_str().unwrap_or("?")),
            };
            Some(match core_mcp::list_tools_result(&v, cursor) {
                Ok(r) => ok(&id, r),
                Err(code) => err(&id, code, "Invalid params"),
            })
        }
        // P6: the two prompts are static, like the tool list.
        "prompts/list" => {
            let v = version.unwrap_or_default();
            let cursor = match params.get("cursor") {
                None | Some(Value::Null) => None,
                Some(c) => Some(c.as_str().unwrap_or("?")),
            };
            Some(match super::prompts::list_result(&v, cursor) {
                Ok(r) => ok(&id, r),
                Err(code) => err(&id, code, "Invalid params"),
            })
        }
        "prompts/get" => Some(
            match super::prompts::get_result(&version.unwrap_or_default(), &params) {
                Ok(r) => ok(&id, r),
                Err(code) => err(&id, code, "Invalid params"),
            },
        ),
        "tools/call" => {
            let v = version.unwrap_or_default();
            let name = params["name"].as_str().unwrap_or("").to_string();
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            if !core_mcp::TOOLS.iter().any(|t| t.name == name) {
                return Some(err(&id, jsonrpc::INVALID_PARAMS, "Unknown tool"));
            }
            if !(args.is_null() || args.is_object()) {
                return Some(err(&id, jsonrpc::INVALID_PARAMS, "Invalid arguments"));
            }
            let args = if args.is_null() { json!({}) } else { args };
            // QA P7 F1, MCP 2025-11-25: arguments that don't fit the schema
            // are a tool error naming the field, so the model can fix them.
            let Some(input) = parse_input(&name, args.clone()) else {
                let e = super::dispatch::bad_input_error(super::dispatch::bad_input_detail(&name, &args));
                return Some(ok(&id, core_mcp::call_tool_result(&Outcome::Err(e), &v)));
            };
            let request_id = input.request_id().map(str::to_string);
            // The client's name: from `initialize`, or pinned from the
            // first stateless call; a changed name is `failed` (L-E3 §2).
            let named = if stateless {
                client_of(&meta[META_CLIENT_INFO])
            } else {
                client_of(&Value::Null)
            };
            let client = match (&s.client, stateless) {
                (Some(c), true) if c.name != named.name => None,
                (Some(c), _) => Some(c.clone()),
                (None, true) => {
                    s.client = Some(named.clone());
                    Some(named)
                }
                (None, false) => Some(client_of(&Value::Null)),
            };
            let progress = meta.get("progressToken").cloned();
            let (tx, sid, child_id) = (tx.clone(), id.clone(), s.child_id.clone());
            let task = tokio::spawn(async move {
                let outcome = match client {
                    None => Outcome::Err(ToolError::new(McpCode::Failed, &Params::default())),
                    Some(c) => {
                        let hello = Hello {
                            child_id,
                            client: c,
                            proto: v.clone(),
                        };
                        call_tool(&hello, &name, args, request_id, progress, &tx).await
                    }
                };
                let mut result = core_mcp::call_tool_result(&outcome, &v);
                if result.to_string().len() > testmate_core::limits::MCP_RESPONSE_MAX_BYTES {
                    result = core_mcp::call_tool_result(
                        &Outcome::Err(ToolError::new(McpCode::Failed, &Params::default())),
                        &v,
                    );
                }
                let _ = tx.send(ok(&sid, result));
            });
            calls.insert(id.to_string(), task);
            None
        }
        _ => Some(err(&id, jsonrpc::METHOD_NOT_FOUND, "Method not found")),
    }
}

/// What the child tells the app about itself.
struct Hello {
    child_id: String,
    client: ClientId,
    proto: String,
}

/// Why the app gave no result.
#[derive(Debug, PartialEq, Eq)]
enum Fail {
    /// No secret, no socket, not our app, or the handshake failed.
    NotConnected,
    /// Connected, then timed out or broke.
    Failed,
}

/// One tool call through the app, as a tool outcome.
async fn call_tool(
    h: &Hello,
    tool: &str,
    args: Value,
    request_id: Option<String>,
    progress: Option<Value>,
    out: &mpsc::UnboundedSender<String>,
) -> Outcome {
    let status = tool == "testmate_status";
    match call_app(h, tool, args, request_id, progress, out).await {
        Ok(o) => o,
        Err(Fail::NotConnected) if status => Outcome::Ok(status_not_connected()),
        Err(Fail::NotConnected) => Outcome::Err(ToolError::new(McpCode::NotConnected, &Params::default())),
        Err(Fail::Failed) => Outcome::Err(ToolError::new(McpCode::Failed, &Params::default())),
    }
}

async fn call_app(
    h: &Hello,
    tool: &str,
    args: Value,
    request_id: Option<String>,
    progress: Option<Value>,
    out: &mpsc::UnboundedSender<String>,
) -> Result<Outcome, Fail> {
    let app_data = super::app_data().ok_or(Fail::NotConnected)?;
    let key = super::read_secret(&super::mcp_dir_of(&app_data)).ok_or(Fail::NotConnected)?;
    let connect = Duration::from_millis(wire::CONNECT_MS);
    #[cfg(unix)]
    let stream = {
        let sock = testmate_nm_host::mcp_socket_path(&app_data);
        testmate_nm_host::check_socket_dir(&sock, &app_data).map_err(|_| Fail::NotConnected)?;
        let s = tokio::time::timeout(connect, tokio::net::UnixStream::connect(&sock))
            .await
            .map_err(|_| Fail::NotConnected)?
            .map_err(|_| Fail::NotConnected)?;
        if !super::peer::server_is_us(&s) {
            eprintln!("mcp: peer_mismatch");
            return Err(Fail::NotConnected);
        }
        s
    };
    #[cfg(windows)]
    let stream = {
        let name = super::pipe_name(&key);
        let s = open_pipe(&name, connect).await?;
        if !super::peer::server_is_us(&s) {
            eprintln!("mcp: peer_mismatch");
            return Err(Fail::NotConnected);
        }
        s
    };
    #[cfg(not(any(unix, windows)))]
    let stream: tokio::io::DuplexStream = {
        let _ = (connect, &key);
        return Err(Fail::NotConnected);
    };
    exchange(stream, &key, h, tool, args, request_id, progress, out).await
}

/// Open the app's pipe. Every instance busy (`ERROR_PIPE_BUSY`, another
/// call is being served and the app has not made the next instance yet)
/// is not a failure: try again every 20 ms until `limit`.
#[cfg(windows)]
async fn open_pipe(name: &str, limit: Duration) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, Fail> {
    const ERROR_PIPE_BUSY: i32 = 231;
    let until = tokio::time::Instant::now() + limit;
    loop {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(name) {
            Ok(s) => return Ok(s),
            Err(e) if pipe_busy_retry(e.raw_os_error(), ERROR_PIPE_BUSY, tokio::time::Instant::now() < until) => {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(_) => return Err(Fail::NotConnected),
        }
    }
}

/// Whether a failed pipe open is tried again: only "all instances busy",
/// and only before the connect time is up.
#[cfg_attr(not(windows), allow(dead_code))]
fn pipe_busy_retry(code: Option<i32>, busy: i32, in_time: bool) -> bool {
    in_time && code == Some(busy)
}

async fn read_env<S: AsyncRead + Unpin>(s: &mut S, ms: u64) -> Result<Option<Vec<u8>>, ()> {
    tokio::time::timeout(Duration::from_millis(ms), read_frame_max(s, MCP_FRAME_MAX_BYTES))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

/// The child's side of one connection (L-E3 §2).
#[allow(clippy::too_many_arguments)]
async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    mut s: S,
    key: &[u8],
    h: &Hello,
    tool: &str,
    args: Value,
    request_id: Option<String>,
    progress: Option<Value>,
    out: &mpsc::UnboundedSender<String>,
) -> Result<Outcome, Fail> {
    use Fail::{Failed, NotConnected};
    let raw = read_env(&mut s, wire::HANDSHAKE_MS)
        .await
        .map_err(|_| NotConnected)?
        .ok_or(NotConnected)?;
    let ch = testmate_nm_host::accept_challenge(&raw).map_err(|_| NotConnected)?;
    let s_nonce = match serde_json::from_str::<Msg>(&ch.payload) {
        Ok(Msg::Challenge { s_nonce }) if wire::is_nonce(&s_nonce) => s_nonce,
        _ => return Err(NotConnected),
    };
    let c_nonce = super::random_hex(32).ok_or(NotConnected)?;
    let mut sig = Signer::strict(key.to_vec(), Dir::ChildToApp, &s_nonce);
    let mut ver = Verifier::strict(key.to_vec(), Dir::AppToChild, &s_nonce);
    let hello = Msg::Hello {
        proto: wire::WIRE_PROTO,
        s_nonce,
        child_id: h.child_id.clone(),
        client: h.client.clone(),
        protocol_version: h.proto.clone(),
        c_nonce: c_nonce.clone(),
    };
    send(&mut s, &mut sig, &hello).await.map_err(|_| NotConnected)?;
    let reply = read_env(&mut s, wire::HANDSHAKE_MS)
        .await
        .map_err(|_| NotConnected)?
        .ok_or(NotConnected)?;
    match msg_of(&mut ver, &reply) {
        Some(Msg::Ok { c_nonce: n }) if n == c_nonce => {}
        _ => return Err(NotConnected),
    }
    let call = Msg::Call {
        request_id,
        tool: tool.to_string(),
        args,
    };
    send(&mut s, &mut sig, &call).await.map_err(|_| Failed)?;
    let mut wait = wire::READ_MS.max(wire::WRITE_MS);
    loop {
        let raw = match read_env(&mut s, wait).await {
            Ok(Some(r)) => r,
            // The app closed without a result: allow went off.
            Ok(None) => return Err(NotConnected),
            Err(()) => return Err(Failed),
        };
        match msg_of(&mut ver, &raw) {
            Some(Msg::Result { outcome }) => return Ok(outcome),
            Some(Msg::Pending { deadline_ms }) => {
                wait = deadline_ms.saturating_add(wire::PENDING_GRACE_MS);
                if let Some(token) = &progress {
                    send_progress(out, token, deadline_ms);
                }
            }
            _ => return Err(Failed),
        }
    }
}

/// `notifications/progress` while the app waits for the tester. One now,
/// then every 10 s is the rule; the pending deadline bounds the count.
fn send_progress(out: &mpsc::UnboundedSender<String>, token: &Value, deadline_ms: u64) {
    let note = |n: u64| {
        json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {
            "progressToken": token, "progress": n, "message": "Waiting for the tester in Testmate."
        }})
        .to_string()
    };
    let _ = out.send(note(0));
    let (out, total) = (out.clone(), deadline_ms / PROGRESS_EVERY.as_millis().max(1) as u64);
    let token = token.clone();
    tokio::spawn(async move {
        for n in 1..=total {
            tokio::time::sleep(PROGRESS_EVERY).await;
            let msg = json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {
                "progressToken": token, "progress": n, "message": "Waiting for the tester in Testmate."
            }});
            if out.send(msg.to_string()).is_err() {
                break;
            }
        }
    });
}

fn msg_of(ver: &mut Verifier, raw: &[u8]) -> Option<Msg> {
    let env = ver.accept(raw).ok()?;
    let m: Msg = serde_json::from_str(&env.payload).ok()?;
    (m.kind() == env.kind).then_some(m)
}

async fn send<S: AsyncWrite + Unpin>(s: &mut S, sig: &mut Signer, m: &Msg) -> Result<(), ()> {
    let payload = serde_json::to_string(m).map_err(|_| ())?;
    let env = sig.sign(m.kind(), payload, testmate_nm_host::now_ms());
    tokio::time::timeout(
        Duration::from_millis(wire::WRITE_MS),
        write_frame_max(s, &env.to_bytes(), MCP_FRAME_MAX_BYTES),
    )
    .await
    .map_err(|_| ())?
    .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn talk(lines: &[Value]) -> Vec<Value> {
        let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let (w, mut r) = tokio::io::duplex(1 << 20);
        let code = serve(input.as_bytes(), w).await;
        assert_eq!(code, 0);
        let mut out = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut r, &mut out).await.unwrap();
        out.lines()
            .map(|l| serde_json::from_str(l).expect("only JSON on stdout"))
            .collect()
    }

    #[tokio::test]
    async fn initialize_then_list_and_errors() {
        let out = talk(&[
            json!({"jsonrpc":"2.0","id":0,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01","capabilities":{},"clientInfo":{"name":"Helper","version":"1"}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"cursor":"x"}}),
            json!({"jsonrpc":"2.0","id":4,"method":"nope"}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"runs_list","arguments":{"actor":"human"}}}),
            json!({"jsonrpc":"2.0","id":7,"method":"ping"}),
        ])
        .await;
        let by = |id: i64| out.iter().find(|m| m["id"] == id).cloned().unwrap();
        assert_eq!(by(0)["error"]["code"], jsonrpc::INVALID_REQUEST);
        assert_eq!(by(1)["result"]["protocolVersion"], INITIALIZE_FALLBACK);
        assert_eq!(by(2)["result"]["tools"].as_array().unwrap().len(), 15);
        assert_eq!(by(3)["error"]["code"], jsonrpc::INVALID_PARAMS);
        assert_eq!(by(4)["error"]["code"], jsonrpc::METHOD_NOT_FOUND);
        assert_eq!(by(5)["error"]["code"], jsonrpc::INVALID_PARAMS);
        // ★ QA P7 F1: arguments that don't fit are a tool error naming
        // the rule, not a JSON-RPC error (MCP 2025-11-25).
        assert_eq!(by(6)["result"]["isError"], true);
        assert!(by(6)["result"].get("structuredContent").is_none());
        assert_eq!(
            by(6)["result"]["_meta"][testmate_core::mcp::ERROR_META_KEY]["code"],
            "bad_input"
        );
        assert_eq!(
            by(6)["result"]["content"][0]["text"],
            "bad_input: Wrong input: runs_list has an input it doesn't take; it takes only cursor, limit. Fix the input and call again."
        );
        assert_eq!(by(7)["result"], json!({}));
        assert_eq!(out.len(), 8, "no reply to the notification");
    }

    #[tokio::test]
    async fn bad_json_and_wrong_versions() {
        let input = "{nope\n[1]\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{\"_meta\":{\"io.modelcontextprotocol/protocolVersion\":\"2099-01-01\"}}}\n";
        let (w, mut r) = tokio::io::duplex(1 << 16);
        serve(input.as_bytes(), w).await;
        let mut out = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut r, &mut out).await.unwrap();
        let v: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(v[0]["error"]["code"], jsonrpc::PARSE_ERROR);
        assert_eq!(v[1]["error"]["code"], jsonrpc::INVALID_REQUEST);
        assert_eq!(v[2]["error"]["code"], UNSUPPORTED_VERSION);
        assert_eq!(v[2]["error"]["data"]["requested"], "2099-01-01");
    }

    #[test]
    fn names_are_cut_on_a_char_boundary() {
        let long = "é".repeat(200);
        let c = client_of(&json!({"name": long, "version": "v".repeat(100)}));
        assert!(c.name.len() <= 256 && c.name.chars().all(|ch| ch == 'é'));
        assert_eq!(c.version.len(), 64);
        assert_eq!(client_of(&Value::Null).name, "");
    }

    /// A busy Windows pipe (all instances serving) is tried again until the
    /// connect time is up; any other error, or time up, is not connected.
    #[test]
    fn only_a_busy_pipe_is_tried_again_and_only_in_time() {
        assert!(super::pipe_busy_retry(Some(231), 231, true));
        assert!(!super::pipe_busy_retry(Some(231), 231, false));
        assert!(!super::pipe_busy_retry(Some(2), 231, true));
        assert!(!super::pipe_busy_retry(None, 231, true));
    }
}
