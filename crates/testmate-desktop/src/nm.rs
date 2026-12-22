//! Browser connection (spec I2–I4): the local socket the native-messaging
//! host connects to, the session secret, connected browsers, and the
//! per-run buffers of API calls and console entries.
//!
//! Security: the socket is in the per-user app data folder (mode 0600) and
//! only accepts the same OS user; every message after `hello` must carry a
//! valid HMAC with a growing `seq`, or it is dropped and logged (EC-S7.24).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use testmate_core::api::{self, CallRecord, ConsoleRecord, Ring};
use testmate_nm_host::{now_ms, read_frame, write_frame, Envelope, Signer, Verifier, EXTENSION_ID, SECRET_FILE};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};

/// Lines kept in the connection log (diagnostics).
const LOG_LINES: usize = 300;
/// How long [Test] waits for `pong`.
const PING_TIMEOUT: Duration = Duration::from_secs(3);

/// A message for one browser.
#[derive(Debug)]
enum Outgoing {
    Msg { kind: &'static str, payload: String },
    Close,
}

#[derive(Debug)]
struct Conn {
    no: u64,
    tx: mpsc::UnboundedSender<Outgoing>,
}

/// `hello` payload.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    #[serde(default)]
    extension_id: String,
    #[serde(default)]
    extension_version: String,
    #[serde(default)]
    browser: String,
}

/// The last `status` a browser sent.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StatusPayload {
    state: String,
    run_id: Option<String>,
    reason: Option<String>,
    error: Option<String>,
    since: Option<i64>,
    tabs: Vec<TabInfo>,
    calls: u64,
    console: u64,
    /// The run is open but this browser stopped recording it (0.1.2, F11-2).
    stopped: bool,
    stopped_at: Option<i64>,
    last_tabs: Vec<TabInfo>,
    tab_chosen_by: Option<String>,
}

/// A recorded tab (URL masked by the extension).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct TabInfo {
    id: i64,
    title: String,
    url: String,
}

#[derive(Debug)]
struct Browser {
    name: String,
    version: String,
    conn: Option<Conn>,
    status: Option<StatusPayload>,
    /// App clock − browser clock, from the latest message.
    offset_ms: i64,
}

/// What is recorded for the open run.
struct RunBuffers {
    run_id: String,
    /// The browser told about this run (`runStarted` sent).
    browser: Option<String>,
    calls: Ring<CallRecord>,
    console: Ring<ConsoleRecord>,
}

impl RunBuffers {
    fn new(run_id: String) -> Self {
        RunBuffers {
            run_id,
            browser: None,
            calls: Ring::new(api::MAX_CALLS, api::MAX_CALL_BYTES),
            console: Ring::new(api::MAX_CONSOLE, api::MAX_CONSOLE_BYTES),
        }
    }
}

#[derive(Default)]
struct State {
    browsers: BTreeMap<String, Browser>,
    /// Disconnected in Settings: refused until the app restarts.
    refused: HashSet<String>,
    /// The browser that sent the last message (the default for a run).
    last_active: Option<String>,
    run: Option<RunBuffers>,
    pings: HashMap<String, oneshot::Sender<()>>,
    log: VecDeque<String>,
    rejected: u64,
    next_conn: u64,
}

/// The browser connection hub, shared by the socket server and commands.
pub(crate) struct Hub {
    secret: Vec<u8>,
    state: Mutex<State>,
}

/// Stable browser ID from the `hello` browser name.
fn browser_id(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "edge" => "edge".into(),
        "chromium" => "chromium".into(),
        _ => "chrome".into(),
    }
}

fn display_name(id: &str) -> &'static str {
    match id {
        "edge" => "Edge",
        "chromium" => "Chromium",
        _ => "Chrome",
    }
}

impl Hub {
    /// A hub with a new random session secret.
    pub(crate) fn new() -> Result<Self, String> {
        let mut secret = vec![0u8; 32];
        getrandom::fill(&mut secret).map_err(|e| format!("no random source: {e}"))?;
        Ok(Hub::with_secret(secret))
    }

    pub(crate) fn with_secret(secret: Vec<u8>) -> Self {
        Hub {
            secret,
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Note a connection event for diagnostics (no evidence, no secrets).
    fn log(&self, msg: impl Into<String>) {
        let mut st = self.lock();
        let line = format!("{} {}", now_ms(), msg.into());
        if st.log.len() >= LOG_LINES {
            st.log.pop_front();
        }
        st.log.push_back(line);
    }

    /// The connection log, oldest first.
    pub(crate) fn log_lines(&self) -> Vec<String> {
        let st = self.lock();
        let mut v: Vec<String> = st.log.iter().cloned().collect();
        v.push(format!("rejected messages: {}", st.rejected));
        v
    }

    /// Write the secret for the host: `<dir>/nm-secret`, readable by this user only.
    pub(crate) fn write_secret(&self, dir: &Path) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(SECRET_FILE);
        let tmp = dir.join(format!(".{SECRET_FILE}.tmp"));
        let _ = std::fs::remove_file(&tmp);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        {
            let mut f = o.open(&tmp)?;
            std::io::Write::write_all(&mut f, testmate_nm_host::encode_secret(&self.secret).as_bytes())?;
            f.sync_all()?;
        }
        // The app data folder is per-user on Windows (%LOCALAPPDATA%), so the
        // file inherits an ACL that only this user (and admins) can read.
        std::fs::rename(&tmp, &path)?;
        Ok(path)
    }

    /// Serve one connection from the host (already checked to be this user).
    pub(crate) async fn serve<S>(self: Arc<Self>, stream: S)
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let (mut rd, mut wr) = tokio::io::split(stream);
        let hello = match read_frame(&mut rd).await {
            Ok(Some(f)) => f,
            _ => return,
        };
        let hello: Hello = match serde_json::from_slice::<Envelope>(&hello) {
            Ok(e) if e.kind == "hello" && e.v == testmate_nm_host::PROTOCOL => match serde_json::from_str(&e.payload) {
                Ok(h) => h,
                Err(e) => return self.log(format!("hello payload unreadable: {e}")),
            },
            _ => return self.log("first message was not hello; closed"),
        };
        if hello.extension_id != EXTENSION_ID {
            return self.log(format!("hello from unknown extension {:?}; closed", hello.extension_id));
        }
        let id = browser_id(&hello.browser);
        let mut signer = Signer::new(self.secret.clone(), 2);
        if self.lock().refused.contains(&id) {
            self.log(format!("{id}: refused (disconnected in Settings)"));
            let e = signer.sign("disconnect", "{}".into(), now_ms());
            let _ = write_frame(&mut wr, &e.to_bytes()).await;
            return;
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        let no = {
            let mut st = self.lock();
            st.next_conn += 1;
            let no = st.next_conn;
            let b = st.browsers.entry(id.clone()).or_insert_with(|| Browser {
                name: display_name(&id).into(),
                version: String::new(),
                conn: None,
                status: None,
                offset_ms: 0,
            });
            if let Some(old) = b.conn.replace(Conn { no, tx: tx.clone() }) {
                let _ = old.tx.send(Outgoing::Close);
            }
            b.version = hello.extension_version.clone();
            b.status = None;
            st.last_active = Some(id.clone());
            if let Some(r) = st.run.as_mut() {
                if r.browser.as_deref() == Some(id.as_str()) {
                    r.browser = None; // a new connection needs runStarted again
                }
            }
            no
        };
        self.log(format!("{id}: connected, extension {}", hello.extension_version));
        // Tell it about the open run, if any.
        self.offer_run();

        let writer = tokio::spawn(async move {
            while let Some(out) = rx.recv().await {
                match out {
                    Outgoing::Msg { kind, payload } => {
                        let e = signer.sign(kind, payload, now_ms());
                        if write_frame(&mut wr, &e.to_bytes()).await.is_err() {
                            break;
                        }
                    }
                    Outgoing::Close => break,
                }
            }
        });
        let mut verifier = Verifier::new(self.secret.clone());
        loop {
            let frame = match read_frame(&mut rd).await {
                Ok(Some(f)) => f,
                Ok(None) => break,
                Err(e) => {
                    self.log(format!("{id}: read failed: {e}"));
                    break;
                }
            };
            match verifier.accept(&frame) {
                Ok(env) => self.handle(&id, env),
                Err(why) => {
                    self.lock().rejected += 1;
                    self.log(format!("{id}: dropped: {why}"));
                }
            }
        }
        writer.abort();
        {
            let mut st = self.lock();
            if let Some(b) = st.browsers.get_mut(&id) {
                if b.conn.as_ref().is_some_and(|c| c.no == no) {
                    b.conn = None;
                }
            }
            if let Some(r) = st.run.as_mut() {
                if r.browser.as_deref() == Some(id.as_str()) {
                    r.browser = None;
                }
            }
        }
        self.log(format!("{id}: disconnected"));
    }

    fn handle(&self, id: &str, env: Envelope) {
        let offset = now_ms() - env.ts;
        let mut st = self.lock();
        st.last_active = Some(id.to_string());
        if let Some(b) = st.browsers.get_mut(id) {
            b.offset_ms = offset;
        }
        let payload: serde_json::Value = serde_json::from_str(&env.payload).unwrap_or_default();
        match env.kind.as_str() {
            "status" => {
                let s: StatusPayload = serde_json::from_value(payload).unwrap_or_default();
                if let Some(b) = st.browsers.get_mut(id) {
                    b.status = Some(s);
                }
            }
            "calls" | "console" => {
                let run_id = payload.get("runId").and_then(|v| v.as_str()).unwrap_or_default();
                let Some(r) = st.run.as_mut().filter(|r| r.run_id == run_id) else {
                    drop(st);
                    return self.log(format!("{id}: {} for another run ignored", env.kind));
                };
                if env.kind == "calls" {
                    for c in payload.get("calls").and_then(|v| v.as_array()).into_iter().flatten() {
                        if let Some(rec) = CallRecord::parse(c, offset) {
                            let size = rec.json.len();
                            r.calls.push(rec, size);
                        }
                    }
                } else {
                    for c in payload.get("entries").and_then(|v| v.as_array()).into_iter().flatten() {
                        if let Some(rec) = ConsoleRecord::parse(c, offset) {
                            let size = rec.size();
                            r.console.push(rec, size);
                        }
                    }
                }
            }
            "pong" => {
                let nonce = payload
                    .get("nonce")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                if let Some(tx) = st.pings.remove(&nonce) {
                    let _ = tx.send(());
                }
            }
            other => {
                let other = other.to_string();
                drop(st);
                self.log(format!("{id}: unknown type {other:?} dropped"));
            }
        }
    }

    fn send(st: &State, id: &str, kind: &'static str, payload: String) -> bool {
        st.browsers
            .get(id)
            .and_then(|b| b.conn.as_ref())
            .is_some_and(|c| c.tx.send(Outgoing::Msg { kind, payload }).is_ok())
    }

    /// Send `runStarted` to the default browser if the open run has none yet.
    fn offer_run(&self) {
        let mut st = self.lock();
        let Some(run_id) = st
            .run
            .as_ref()
            .filter(|r| r.browser.is_none())
            .map(|r| r.run_id.clone())
        else {
            return;
        };
        let target = st
            .last_active
            .clone()
            .filter(|b| st.browsers.get(b).is_some_and(|b| b.conn.is_some()))
            .or_else(|| {
                st.browsers
                    .iter()
                    .find(|(_, b)| b.conn.is_some())
                    .map(|(k, _)| k.clone())
            });
        let Some(target) = target else { return };
        let payload = serde_json::json!({ "runId": run_id }).to_string();
        if Hub::send(&st, &target, "runStarted", payload) {
            if let Some(r) = st.run.as_mut() {
                r.browser = Some(target.clone());
            }
            drop(st);
            self.log(format!("{target}: runStarted"));
        }
    }

    /// Follow the app's open run: a new active run starts recording in the
    /// default browser; an ended or closed run stops it and clears the
    /// buffers (I3: memory only, cleared at run end).
    pub(crate) fn sync_run(&self, active: Option<String>) {
        {
            let mut st = self.lock();
            let current = st.run.as_ref().map(|r| r.run_id.clone());
            if current == active {
                drop(st);
                return self.offer_run();
            }
            if let Some(old) = st.run.take() {
                if let Some(b) = &old.browser {
                    let payload = serde_json::json!({ "runId": old.run_id }).to_string();
                    Hub::send(&st, b, "runEnded", payload);
                }
            }
            st.run = active.map(RunBuffers::new);
        }
        self.offer_run();
    }

    // ------------------------------------------------------------ views

    /// `api_status`.
    pub(crate) fn status(&self, style: &testmate_core::timefmt::TimeStyle, offset_min: i16) -> ApiStatus {
        let st = self.lock();
        let connected: Vec<&Browser> = st.browsers.values().filter(|b| b.conn.is_some()).collect();
        let run = st.run.as_ref();
        let rec_browser = run.and_then(|r| r.browser.as_ref()).and_then(|b| st.browsers.get(b));
        let status = rec_browser.and_then(|b| b.status.as_ref());
        let recording =
            status.is_some_and(|s| s.state == "recording" && s.run_id.as_deref() == run.map(|r| r.run_id.as_str()));
        ApiStatus {
            connected: !connected.is_empty(),
            browser: rec_browser.or(connected.first().copied()).map(|b| b.name.clone()),
            recording,
            run_id: run.map(|r| r.run_id.clone()),
            since: status
                .filter(|_| recording)
                .and_then(|s| s.since)
                .map(|ms| style.time_s(&stamp(ms + rec_browser.map_or(0, |b| b.offset_ms), offset_min))),
            tabs: status.map(|s| s.tabs.clone()).unwrap_or_default(),
            calls: run.map_or(0, |r| r.calls.len()),
            console: run.map_or(0, |r| r.console.len()),
            dropped: run.map_or(0, |r| r.calls.dropped() + r.console.dropped()),
            reason: status.and_then(|s| s.reason.clone()),
            error: status.and_then(|s| s.error.clone()),
            stopped: status.is_some_and(|s| s.stopped),
            stopped_at: status
                .filter(|s| s.stopped)
                .and_then(|s| s.stopped_at)
                .map(|ms| style.time_s(&stamp(ms + rec_browser.map_or(0, |b| b.offset_ms), offset_min))),
            last_tabs: status.map(|s| s.last_tabs.clone()).unwrap_or_default(),
            tab_chosen_by: status.and_then(|s| s.tab_chosen_by.clone()),
        }
    }

    /// `api_console`: the open run's console entries, newest first, for the
    /// tester's include choice in the Fail panel (F11-7).
    pub(crate) fn console_list(&self, style: &testmate_core::timefmt::TimeStyle, offset_min: i16) -> Vec<ConsoleView> {
        let st = self.lock();
        let Some(r) = st.run.as_ref() else { return Vec::new() };
        let mut out: Vec<ConsoleView> = r
            .console
            .iter()
            .filter_map(|c| {
                Some(ConsoleView {
                    id: c.entry.id.clone()?,
                    level: c.entry.level.clone(),
                    source: c.entry.source.clone(),
                    text: c.entry.text.chars().take(CONSOLE_PREVIEW).collect(),
                    time: style.time_s(&stamp(c.at_ms, offset_min)),
                    suggested: c.entry.suggested.unwrap_or(c.entry.level == "error"),
                })
            })
            .collect();
        out.reverse();
        out
    }

    /// `api_calls {query}`.
    pub(crate) fn calls(
        &self,
        query: &str,
        style: &testmate_core::timefmt::TimeStyle,
        offset_min: i16,
    ) -> Vec<CallView> {
        let st = self.lock();
        let Some(r) = st.run.as_ref() else { return Vec::new() };
        let picked = api::select(&r.calls, query, now_ms());
        // Calls polling the same path (method + path) share a group count.
        let mut groups: HashMap<(String, String), usize> = HashMap::new();
        for c in r.calls.iter() {
            *groups.entry((c.head.method.clone(), c.path().to_string())).or_default() += 1;
        }
        picked
            .into_iter()
            .map(|c| CallView {
                id: c.head.id.clone(),
                method: c.head.method.clone(),
                url: c.head.url.clone(),
                path: c.path().to_string(),
                status: c.head.status,
                error: c.head.error.clone(),
                failed: c.failed(),
                time: style.time_s(&stamp(c.at_ms, offset_min)),
                duration_ms: c.head.duration_ms,
                group: groups
                    .get(&(c.head.method.clone(), c.path().to_string()))
                    .copied()
                    .unwrap_or(1),
            })
            .collect()
    }

    /// The recording run's ID and every buffered call head, oldest first
    /// (MCP `api_calls_list`, read only). `None` while no run records.
    pub(crate) fn run_calls(&self) -> Option<(String, Vec<api::CallHead>)> {
        let st = self.lock();
        let r = st.run.as_ref()?;
        Some((r.run_id.clone(), r.calls.iter().map(|c| c.head.clone()).collect()))
    }

    /// Debug builds: put calls in the open run's buffer as if the
    /// extension sent them (the MCP harness's headless app).
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn push_calls_for_test(&self, calls: &[serde_json::Value]) {
        let mut st = self.lock();
        if let Some(r) = st.run.as_mut() {
            for c in calls {
                if let Some(rec) = CallRecord::parse(c, 0) {
                    let size = rec.json.len();
                    r.calls.push(rec, size);
                }
            }
        }
    }

    /// `api_call {id}`: the masked call as sent.
    pub(crate) fn call(&self, id: &str) -> Option<serde_json::Value> {
        let st = self.lock();
        let c = st.run.as_ref()?.calls.iter().find(|c| c.head.id == id)?;
        serde_json::from_str(&c.json).ok()
    }

    /// The chosen calls and a copy of the console buffer, for `api_attach`.
    pub(crate) fn take_for_attach(&self, ids: &[String]) -> (Vec<CallRecord>, Ring<ConsoleRecord>) {
        let st = self.lock();
        let Some(r) = st.run.as_ref() else {
            return (Vec::new(), Ring::new(1, 1));
        };
        let calls = ids
            .iter()
            .filter_map(|id| r.calls.iter().find(|c| &c.head.id == id).cloned())
            .collect();
        (calls, r.console.clone())
    }

    /// `browsers_list`.
    pub(crate) fn browsers(&self, extension_installed: bool) -> Vec<BrowserView> {
        let st = self.lock();
        let mut ids: Vec<String> = vec!["chrome".into(), "edge".into()];
        for k in st.browsers.keys() {
            if !ids.contains(k) {
                ids.push(k.clone());
            }
        }
        ids.into_iter()
            .map(|id| {
                let b = st.browsers.get(&id);
                let (state, detail) = match b {
                    Some(b) if b.conn.is_some() => {
                        let rec = b.status.as_ref().filter(|s| s.state == "recording");
                        let detail = match rec {
                            Some(s) => format!("Extension {} · recording {} tab(s)", b.version, s.tabs.len()),
                            None => format!("Extension {} · idle", b.version),
                        };
                        ("connected", Some(detail))
                    }
                    _ if st.refused.contains(&id) => (
                        "notConnected",
                        Some("Disconnected. Restart the app to connect it again.".to_string()),
                    ),
                    Some(_) => (
                        "notConnected",
                        Some("The extension is not connected. Open the browser, or click Try again in the extension.".into()),
                    ),
                    None if extension_installed => (
                        "notConnected",
                        Some("Load the extension in this browser: Developer mode → Load unpacked → the extension folder.".into()),
                    ),
                    None => ("notInstalled", None),
                };
                BrowserView {
                    name: display_name(&id).to_string(),
                    id,
                    state,
                    detail,
                }
            })
            .collect()
    }

    /// `browser_test {id}`: ping and wait for pong.
    pub(crate) async fn test(&self, id: &str) -> Result<String, String> {
        let nonce = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        {
            let mut st = self.lock();
            st.pings.insert(nonce.clone(), tx);
            let payload = serde_json::json!({ "nonce": nonce }).to_string();
            if !Hub::send(&st, id, "ping", payload) {
                st.pings.remove(&nonce);
                return Err(format!("{} is not connected.", display_name(id)));
            }
        }
        let start = Instant::now();
        match tokio::time::timeout(PING_TIMEOUT, rx).await {
            Ok(Ok(())) => Ok(format!(
                "{} answered in {} ms.",
                display_name(id),
                start.elapsed().as_millis()
            )),
            _ => {
                self.lock().pings.remove(&nonce);
                Err(format!("{} did not answer within 3 seconds.", display_name(id)))
            }
        }
    }

    /// `browser_disconnect {id}`: stop recording, close, and refuse it until
    /// the app restarts (the extension may reconnect on its own).
    pub(crate) fn disconnect(&self, id: &str) {
        let mut st = self.lock();
        st.refused.insert(id.to_string());
        Hub::send(&st, id, "disconnect", "{}".into());
        if let Some(c) = st.browsers.get_mut(id).and_then(|b| b.conn.take()) {
            let _ = c.tx.send(Outgoing::Close);
        }
        if let Some(r) = st.run.as_mut() {
            if r.browser.as_deref() == Some(id) {
                r.browser = None;
            }
        }
        drop(st);
        self.log(format!("{id}: disconnected in Settings"));
    }

    /// Some browser is connected now (pre-check).
    pub(crate) fn connected_browsers(&self) -> Vec<String> {
        self.lock()
            .browsers
            .values()
            .filter(|b| b.conn.is_some())
            .map(|b| format!("{} (extension {})", b.name, b.version))
            .collect()
    }
}

fn stamp(utc_ms: i64, offset_min: i16) -> testmate_core::model::Stamp {
    testmate_core::model::Stamp {
        utc_ms,
        utc_offset_min: offset_min,
        monotonic_ms: 0,
    }
}

/// `api_status` answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiStatus {
    /// Some browser is connected.
    pub connected: bool,
    /// The recording browser, else the first connected one.
    pub browser: Option<String>,
    /// The extension reports it is recording the open run.
    pub recording: bool,
    pub run_id: Option<String>,
    /// "Recording since" in the computer's time format.
    pub since: Option<String>,
    pub tabs: Vec<TabInfo>,
    pub calls: usize,
    pub console: usize,
    /// Items dropped from the buffers (oldest first).
    pub dropped: usize,
    /// Why recording changed (`attachFailed`, `stoppedByUser`, …).
    pub reason: Option<String>,
    /// The attach error, for example DevTools blocked by policy.
    pub error: Option<String>,
    /// The run is open but the browser stopped recording it (F11-2).
    pub stopped: bool,
    /// When it stopped, in the computer's time format.
    pub stopped_at: Option<String>,
    /// With `stopped`: the tabs that were recorded (masked).
    pub last_tabs: Vec<TabInfo>,
    /// `app`, `active` or `tester` (Record this tab).
    pub tab_chosen_by: Option<String>,
}

/// Characters of console text shown in the include list (the file keeps all).
const CONSOLE_PREVIEW: usize = 300;

/// One console entry in the Fail panel's include list (F11-7).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConsoleView {
    pub id: String,
    pub level: String,
    pub source: String,
    pub text: String,
    pub time: String,
    /// Pre-ticked: errors yes, warnings no.
    pub suggested: bool,
}

/// One call in the API tab list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallView {
    pub id: String,
    pub method: String,
    pub url: String,
    /// URL without the query, for grouping polls.
    pub path: String,
    pub status: u16,
    pub error: Option<String>,
    /// Status ≥ 400 or a network error.
    pub failed: bool,
    /// Start time in the computer's format.
    pub time: String,
    pub duration_ms: Option<f64>,
    /// Calls in the buffer with the same method and path (shown as "×14").
    pub group: usize,
}

/// One row of Settings → API evidence.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrowserView {
    pub id: String,
    pub name: String,
    /// `connected`, `notConnected` or `notInstalled`.
    pub state: &'static str,
    pub detail: Option<String>,
}

// ------------------------------------------------------------------ server

/// Rotate the secret, then serve the local socket for the host. Runs for
/// the life of the app.
pub(crate) fn start(hub: Arc<Hub>, dir: PathBuf) {
    match hub.write_secret(&dir) {
        Ok(_) => hub.log("session secret rotated"),
        Err(e) => hub.log(format!("could not write the session secret: {e}")),
    }
    tauri::async_runtime::spawn(async move {
        if let Err(e) = listen(hub.clone(), &dir, &testmate_nm_host::pipe_name()).await {
            hub.log(format!("browser connection server stopped: {e}"));
        }
    });
}

/// Accept host connections on `<dir>/nm.sock` (Unix) or the pipe `pipe`
/// (Windows) and serve each one.
#[cfg(unix)]
pub(crate) async fn listen(hub: Arc<Hub>, dir: &Path, _pipe: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    // `<dir>/nm.sock`, or a short path in the per-user temp folder when
    // that is too long for `sun_path` (mac user names over 30 bytes).
    let path = testmate_nm_host::nm_socket_path(dir);
    testmate_nm_host::prepare_socket_dir(&path, dir)?;
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    // The data folder was made by this process, so its owner is this user.
    let me = std::fs::metadata(dir)?.uid();
    loop {
        let (stream, _) = listener.accept().await?;
        match stream.peer_cred() {
            Ok(c) if c.uid() == me => {
                tokio::spawn(hub.clone().serve(stream));
            }
            Ok(c) => hub.log(format!("connection from another user (uid {}) refused", c.uid())),
            Err(e) => hub.log(format!("connection without peer credentials refused: {e}")),
        }
    }
}

#[cfg(windows)]
pub async fn listen(hub: Arc<Hub>, _dir: &Path, pipe: &str) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use testmate_nm_host::winsec;
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = pipe.to_string();
    // The pipe name holds the user name, so it can be guessed. Every
    // instance is created with a DACL for this user only (and the first one
    // fails if someone else already holds the name); remote clients are
    // refused; each client process must run as this user; and the HMAC with
    // the per-user secret file is still required for every message.
    let mut server = winsec::create_server(
        ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true),
        &name,
    )?;
    loop {
        server.connect().await?;
        let client = server;
        server = winsec::create_server(ServerOptions::new().reject_remote_clients(true), &name)?;
        match winsec::client_is_current_user(client.as_raw_handle()) {
            Ok(true) => {
                tokio::spawn(hub.clone().serve(client));
            }
            Ok(false) => hub.log("connection from another user refused"),
            Err(e) => hub.log(format!("connection refused: its user could not be checked ({e})")),
        }
    }
}

#[cfg(not(any(unix, windows)))]
pub async fn listen(_hub: Arc<Hub>, _dir: &Path, _pipe: &str) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use testmate_nm_host::Signer;

    const KEY: [u8; 32] = [3u8; 32];

    async fn frame(s: &mut (impl AsyncRead + Unpin)) -> Envelope {
        let f = read_frame(s).await.unwrap().unwrap();
        serde_json::from_slice(&f).unwrap()
    }

    fn hello(browser: &str) -> Vec<u8> {
        let p = serde_json::json!({ "protocol": 1, "extensionId": EXTENSION_ID, "extensionVersion": "0.1.0",
                                    "browser": browser, "userAgent": "test" });
        Envelope::unsigned("hello", 1, now_ms(), p.to_string()).to_bytes()
    }

    async fn settle() {
        tokio::time::sleep(Duration::from_millis(30)).await;
    }

    #[tokio::test]
    async fn signed_messages_fill_the_run_buffer_and_bad_ones_are_dropped_ec_s7_24() {
        let hub = Arc::new(Hub::with_secret(KEY.to_vec()));
        hub.sync_run(Some("run-1".into()));
        let (app, mut host) = tokio::io::duplex(1 << 20);
        let task = tokio::spawn(hub.clone().serve(app));
        write_frame(&mut host, &hello("Chrome")).await.unwrap();
        // The open run is offered at once, signed, after the host's welcome (seq 1).
        let started = frame(&mut host).await;
        assert_eq!(started.kind, "runStarted");
        assert_eq!(started.seq, 2);
        assert!(started.verify(&KEY));
        assert!(started.payload.contains("run-1"));

        let mut s = Signer::new(KEY.to_vec(), 1);
        let now = now_ms();
        let calls = serde_json::json!({ "runId": "run-1", "calls": [
            { "id": "1//a", "method": "GET", "url": "https://shop.test/api/ok", "status": 200, "startedAt": now },
            { "id": "1//b", "method": "POST", "url": "https://shop.test/api/fail", "status": 500, "startedAt": now,
              "response": { "body": "{\"error\":\"declined\"}" } } ] });
        let status = serde_json::json!({ "state": "recording", "runId": "run-1", "since": now,
                                         "tabs": [{ "id": 4, "title": "Shop", "url": "https://shop.test/" }] });
        write_frame(&mut host, &s.sign("status", status.to_string(), now).to_bytes())
            .await
            .unwrap();
        let good = s.sign("calls", calls.to_string(), now);
        write_frame(&mut host, &good.to_bytes()).await.unwrap();
        // Replay, forged and unsigned copies are dropped.
        write_frame(&mut host, &good.to_bytes()).await.unwrap();
        let mut forged = s.sign("calls", calls.to_string(), now);
        forged.payload = forged.payload.replace("500", "200");
        write_frame(&mut host, &forged.to_bytes()).await.unwrap();
        let mut unsigned = s.sign("console", "{}".into(), now);
        unsigned.mac = None;
        write_frame(&mut host, &unsigned.to_bytes()).await.unwrap();
        let console = serde_json::json!({ "runId": "run-1", "entries": [
            { "tabId": 4, "level": "error", "source": "console", "text": "pay failed", "at": now,
              "id": "run-1/console/1", "suggested": true } ] });
        write_frame(&mut host, &s.sign("console", console.to_string(), now).to_bytes())
            .await
            .unwrap();
        settle().await;

        let style = testmate_core::timefmt::TimeStyle::default();
        let st = hub.status(&style, 0);
        assert!(st.connected && st.recording);
        assert_eq!((st.calls, st.console), (2, 1));
        assert_eq!(st.browser.as_deref(), Some("Chrome"));
        assert!(!st.stopped && st.last_tabs.is_empty());
        // F11-7: console entries reach the include list with their id and pre-tick.
        let con = hub.console_list(&style, 0);
        assert_eq!(
            (con.len(), con[0].id.as_str(), con[0].suggested),
            (1, "run-1/console/1", true)
        );
        let list = hub.calls("", &style, 0);
        assert_eq!(list[0].id, "1//b", "the failure first");
        assert!(list[0].failed);
        assert_eq!(hub.calls("500", &style, 0).len(), 1);
        assert!(hub.call("1//b").unwrap()["response"]["body"]
            .as_str()
            .unwrap()
            .contains("declined"));
        assert!(
            hub.log_lines().iter().any(|l| l == "rejected messages: 3"),
            "{:?}",
            hub.log_lines()
        );

        // F11-2: a stopped recording keeps the run open; the new fields pass through.
        let stopped = serde_json::json!({ "state": "idle", "runId": "run-1", "reason": "stoppedByUser",
            "stopped": true, "stoppedAt": now, "tabChosenBy": "tester",
            "lastTabs": [{ "id": 4, "title": "Shop", "url": "https://shop.test/" }] });
        write_frame(&mut host, &s.sign("status", stopped.to_string(), now_ms()).to_bytes())
            .await
            .unwrap();
        settle().await;
        let st = hub.status(&style, 0);
        assert!(st.stopped && !st.recording);
        assert!(st.stopped_at.is_some());
        assert_eq!(st.last_tabs[0].title, "Shop");
        assert_eq!(st.tab_chosen_by.as_deref(), Some("tester"));
        assert_eq!(st.reason.as_deref(), Some("stoppedByUser"));

        // Ping → pong.
        let h2 = hub.clone();
        let test = tokio::spawn(async move { h2.test("chrome").await });
        let ping = frame(&mut host).await;
        assert_eq!(ping.kind, "ping");
        let nonce: serde_json::Value = serde_json::from_str(&ping.payload).unwrap();
        let pong = serde_json::json!({ "nonce": nonce["nonce"] }).to_string();
        write_frame(&mut host, &s.sign("pong", pong, now_ms()).to_bytes())
            .await
            .unwrap();
        assert!(test.await.unwrap().unwrap().starts_with("Chrome answered"));

        // Run end: runEnded and the buffers are cleared.
        hub.sync_run(None);
        let ended = frame(&mut host).await;
        assert_eq!(ended.kind, "runEnded");
        assert_eq!(hub.status(&style, 0).calls, 0);

        drop(host);
        task.await.unwrap();
        assert!(!hub.status(&style, 0).connected);
    }

    #[tokio::test]
    async fn calls_for_another_run_and_unknown_extensions_are_ignored() {
        let hub = Arc::new(Hub::with_secret(KEY.to_vec()));
        hub.sync_run(Some("run-2".into()));
        let (app, mut host) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(hub.clone().serve(app));
        write_frame(&mut host, &hello("Edge")).await.unwrap();
        let _ = frame(&mut host).await; // runStarted
        let mut s = Signer::new(KEY.to_vec(), 1);
        let calls = serde_json::json!({ "runId": "old", "calls": [
            { "id": "x", "method": "GET", "url": "https://a.test/", "status": 200, "startedAt": 1 } ] });
        write_frame(&mut host, &s.sign("calls", calls.to_string(), 1).to_bytes())
            .await
            .unwrap();
        settle().await;
        let style = testmate_core::timefmt::TimeStyle::default();
        assert_eq!(hub.status(&style, 0).calls, 0);
        let rows = hub.browsers(false);
        assert_eq!(rows.iter().find(|b| b.id == "edge").unwrap().state, "connected");
        assert_eq!(rows.iter().find(|b| b.id == "chrome").unwrap().state, "notInstalled");
        drop(host);
        task.await.unwrap();

        let (app, mut host) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(hub.clone().serve(app));
        let p = serde_json::json!({ "extensionId": "someone-else", "browser": "Chrome" }).to_string();
        write_frame(&mut host, &Envelope::unsigned("hello", 1, 1, p).to_bytes())
            .await
            .unwrap();
        task.await.unwrap();
        assert!(read_frame(&mut host).await.unwrap().is_none(), "closed without a reply");
    }

    #[tokio::test]
    async fn a_disconnected_browser_is_refused_until_restart() {
        let hub = Arc::new(Hub::with_secret(KEY.to_vec()));
        let (app, mut host) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(hub.clone().serve(app));
        write_frame(&mut host, &hello("Chrome")).await.unwrap();
        settle().await;
        hub.disconnect("chrome");
        assert_eq!(frame(&mut host).await.kind, "disconnect");
        drop(host);
        task.await.unwrap();
        let (app, mut host) = tokio::io::duplex(1 << 16);
        let task = tokio::spawn(hub.clone().serve(app));
        write_frame(&mut host, &hello("Chrome")).await.unwrap();
        let e = frame(&mut host).await;
        assert_eq!(e.kind, "disconnect");
        assert!(e.verify(&KEY));
        task.await.unwrap();
        assert_eq!(hub.browsers(true)[0].state, "notConnected");
    }

    /// The socket is private (0600) and a client of the same user is served
    /// (the peer uid check lets it through).
    #[cfg(unix)]
    #[tokio::test]
    async fn the_socket_is_private_and_serves_this_user() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let hub = Arc::new(Hub::with_secret(KEY.to_vec()));
        hub.sync_run(Some("run-1".into()));
        let (h, d) = (hub.clone(), dir.path().to_path_buf());
        let server = tokio::spawn(async move { listen(h, &d, "").await });
        let sock = testmate_nm_host::nm_socket_path(dir.path());
        for _ in 0..100 {
            if sock.exists() {
                break;
            }
            settle().await;
        }
        assert_eq!(std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777, 0o600);
        let mut host = tokio::net::UnixStream::connect(&sock).await.unwrap();
        write_frame(&mut host, &hello("Chrome")).await.unwrap();
        assert_eq!(frame(&mut host).await.kind, "runStarted");
        server.abort();
    }

    #[cfg(unix)]
    #[test]
    fn the_secret_file_is_private_and_rotates() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let a = Hub::new().unwrap();
        let p = a.write_secret(dir.path()).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let first = std::fs::read_to_string(&p).unwrap();
        assert_eq!(testmate_nm_host::decode_secret(&first).unwrap(), a.secret);
        Hub::new().unwrap().write_secret(dir.path()).unwrap();
        assert_ne!(std::fs::read_to_string(&p).unwrap(), first, "rotated at each start");
    }
}
