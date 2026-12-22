//! The app side of AI apps (spec-mcp.md L-E3 §2): the private socket (Unix)
//! or pipe (Windows) the `--mcp` child connects to, which exists only while
//! "Let AI apps use Testmate" is on (B1).
//!
//! - On: `<appdata>/mcp/` private (0700 / user-only DACL), a new
//!   `mcp/secret`, then bind. The generation goes up.
//! - Off: the generation goes up (in-flight calls get `not_connected`),
//!   every connection is cancelled, the socket and the secret are deleted.
//! - At start: a socket or secret left by a crash is deleted first.
//!
//! One connection = one call: unsigned `mcp.challenge {sNonce}` → signed
//! `mcp.hello` → `mcp.ok` → `mcp.call` → `mcp.result`, close. Every MAC
//! input carries the direction and this connection's `sNonce`
//! (`Verifier::strict`), so a frame from another connection never verifies
//! (BL-1). Logs carry codes and `childId[0..8]` only.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use testmate_core::limits::MCP_FRAME_MAX_BYTES;
use testmate_core::mcp::wire::{self, Msg, Outcome};
use testmate_nm_host::{read_frame_max, write_frame_max, Dir, Envelope, Signer, Verifier, MCP_CHALLENGE};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{watch, Semaphore};

use super::dispatch::{agent_dispatch, Conn, Ctx};

/// Why the socket couldn't open (FD-26). The UI maps it to its own text,
/// never an OS string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SockErr {
    /// Another copy of Testmate serves it.
    InUse,
    /// The data folder can't be written.
    NoWrite,
    Other,
}

impl SockErr {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SockErr::InUse => "inUse",
            SockErr::NoWrite => "noWrite",
            SockErr::Other => "other",
        }
    }

    /// FD-26: the reason map.
    pub(crate) fn of(e: &std::io::Error) -> SockErr {
        use std::io::ErrorKind as K;
        match e.kind() {
            K::AddrInUse => SockErr::InUse,
            K::PermissionDenied | K::ReadOnlyFilesystem | K::StorageFull | K::QuotaExceeded => SockErr::NoWrite,
            _ => SockErr::Other,
        }
    }
}

#[derive(Default)]
struct Open {
    task: Option<tokio::task::JoinHandle<()>>,
    /// Sends `ag-state` when an app stops counting as connected (PO 5).
    ticker: Option<tokio::task::JoinHandle<()>>,
    cancel: Option<watch::Sender<bool>>,
}

/// The server. One per app.
pub(crate) struct Server {
    pub(crate) ctx: Arc<Ctx>,
    app_data: PathBuf,
    rt: tokio::runtime::Handle,
    open: Mutex<Open>,
    sock_err: Mutex<Option<SockErr>>,
}

impl Server {
    pub(crate) fn new(ctx: Arc<Ctx>, app_data: PathBuf, rt: tokio::runtime::Handle) -> Arc<Server> {
        Arc::new(Server {
            ctx,
            app_data,
            rt,
            open: Mutex::new(Open::default()),
            sock_err: Mutex::new(None),
        })
    }

    pub(crate) fn mcp_dir(&self) -> PathBuf {
        super::mcp_dir_of(&self.app_data)
    }

    /// The socket path (Unix); the pipe has no file.
    #[cfg(unix)]
    pub(crate) fn sock_path(&self) -> PathBuf {
        testmate_nm_host::mcp_socket_path(&self.app_data)
    }

    pub(crate) fn sock_err(&self) -> Option<SockErr> {
        *self.sock_err.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// At app start: delete what a crash left, then open when allow is on.
    pub(crate) fn start(self: &Arc<Self>) {
        self.remove_files();
        if self.ctx.store().data.allow {
            let r = self.open();
            self.set_err(r.err());
        }
    }

    fn set_err(&self, e: Option<SockErr>) {
        *self.sock_err.lock().unwrap_or_else(|p| p.into_inner()) = e;
    }

    /// Turn "Let AI apps use Testmate" on or off, save it, and open or
    /// close the socket. Off always succeeds.
    pub(crate) fn set_allow(self: &Arc<Self>, on: bool) -> std::io::Result<()> {
        if !on {
            // Off closes first: the socket and the secret must be gone even
            // when agents.json cannot be written; the save error is reported
            // after.
            self.ctx.store().data.allow = false;
            self.close();
            self.set_err(None);
            self.ctx.changed();
            return self.ctx.store().save();
        }
        {
            let mut s = self.ctx.store();
            s.data.allow = true;
            if let Err(e) = s.save() {
                s.data.allow = false;
                return Err(e);
            }
        }
        self.close();
        let r = self.open();
        self.set_err(r.err());
        self.ctx.changed();
        Ok(())
    }

    /// Delete the socket and the secret (crash leftovers, or allow off).
    fn remove_files(&self) {
        #[cfg(unix)]
        {
            let sock = self.sock_path();
            if std::fs::symlink_metadata(&sock).is_ok() && std::os::unix::net::UnixStream::connect(&sock).is_err() {
                let _ = std::fs::remove_file(&sock);
            }
        }
        let _ = std::fs::remove_file(self.mcp_dir().join(super::SECRET_FILE));
    }

    /// Close every connection, delete the socket and the secret.
    pub(crate) fn close(&self) {
        self.ctx.gen.fetch_add(1, Ordering::SeqCst);
        // An open prompt closes as `cancelled`; run control ends (B1).
        super::consent::cancel_all(&self.ctx);
        let mut open = self.open.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(c) = open.cancel.take() {
            let _ = c.send(true);
        }
        let was_open = open.task.is_some();
        if let Some(t) = open.task.take() {
            t.abort();
        }
        if let Some(t) = open.ticker.take() {
            t.abort();
        }
        drop(open);
        if was_open {
            #[cfg(unix)]
            let _ = std::fs::remove_file(self.sock_path());
        }
        let _ = std::fs::remove_file(self.mcp_dir().join(super::SECRET_FILE));
    }

    /// Make the folder and the secret, then bind and serve.
    fn open(self: &Arc<Self>) -> Result<(), SockErr> {
        let dir = self.mcp_dir();
        testmate_nm_host::create_private_dir(&dir).map_err(|e| SockErr::of(&e))?;
        let mut key = vec![0u8; 32];
        getrandom::fill(&mut key).map_err(|_| SockErr::Other)?;
        let gen = self.ctx.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = watch::channel(false);
        let listener = self.bind(&key)?;
        write_secret(&dir, &key).map_err(|e| SockErr::of(&e))?;
        let ctx = self.ctx.clone();
        let task = self
            .rt
            .spawn(accept_loop(listener, ctx.clone(), Arc::new(key), gen, rx));
        let ticker = self.rt.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if ctx.connected_changed() {
                    ctx.changed();
                }
                // Time out prompts nobody waits on (FD-5 new-app prompts).
                let c = ctx.clone();
                let _ = tokio::task::spawn_blocking(move || super::consent::settle(&c)).await;
            }
        });
        let mut open = self.open.lock().unwrap_or_else(|p| p.into_inner());
        open.task = Some(task);
        open.ticker = Some(ticker);
        open.cancel = Some(tx);
        Ok(())
    }

    #[cfg(unix)]
    fn bind(&self, _key: &[u8]) -> Result<Listener, SockErr> {
        use std::os::unix::fs::PermissionsExt;
        let sock = self.sock_path();
        testmate_nm_host::prepare_socket_dir(&sock, &self.app_data).map_err(|e| SockErr::of(&e))?;
        if std::fs::symlink_metadata(&sock).is_ok() {
            // A live socket is another copy of Testmate; a dead one is left over.
            if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
                return Err(SockErr::InUse);
            }
            let _ = std::fs::remove_file(&sock);
        }
        let l = std::os::unix::net::UnixListener::bind(&sock).map_err(|e| SockErr::of(&e))?;
        std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600)).map_err(|e| SockErr::of(&e))?;
        l.set_nonblocking(true).map_err(|e| SockErr::of(&e))?;
        Ok(Listener(l))
    }

    #[cfg(windows)]
    fn bind(&self, key: &[u8]) -> Result<Listener, SockErr> {
        use tokio::net::windows::named_pipe::ServerOptions;
        let name = super::pipe_name(key);
        let _g = self.rt.enter();
        let first = testmate_nm_host::winsec::create_server(
            ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true),
            &name,
        )
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                SockErr::InUse
            } else {
                SockErr::of(&e)
            }
        })?;
        Ok(Listener { name, first })
    }

    #[cfg(not(any(unix, windows)))]
    fn bind(&self, _key: &[u8]) -> Result<Listener, SockErr> {
        Err(SockErr::Other)
    }
}

/// The new secret: base64 in `mcp/secret`, private, through a temp file.
fn write_secret(dir: &Path, key: &[u8]) -> std::io::Result<()> {
    let tmp = dir.join(format!(".{}.tmp", super::SECRET_FILE));
    let _ = std::fs::remove_file(&tmp);
    {
        let mut f = testmate_nm_host::create_private_file(&tmp)?;
        std::io::Write::write_all(&mut f, testmate_nm_host::encode_secret(key).as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, dir.join(super::SECRET_FILE))
}

#[cfg(unix)]
struct Listener(std::os::unix::net::UnixListener);

#[cfg(windows)]
struct Listener {
    name: String,
    first: tokio::net::windows::named_pipe::NamedPipeServer,
}

#[cfg(not(any(unix, windows)))]
struct Listener;

#[cfg(unix)]
async fn accept_loop(l: Listener, ctx: Arc<Ctx>, key: Arc<Vec<u8>>, gen: u64, cancel: watch::Receiver<bool>) {
    let Ok(listener) = tokio::net::UnixListener::from_std(l.0) else {
        eprintln!("mcp: listen_failed");
        return;
    };
    let slots = Arc::new(Semaphore::new(wire::MAX_OPEN_SOCKETS));
    loop {
        // At most 16 open sockets: the next one waits in the backlog (its
        // child times out after 2 s if the app stays full).
        let Ok(slot) = slots.clone().acquire_owned().await else {
            return;
        };
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        if !super::peer::client_is_same_user(&stream) {
            eprintln!("mcp: other_user");
            continue;
        }
        let (ctx, key, cancel) = (ctx.clone(), key.clone(), cancel.clone());
        tokio::spawn(async move {
            serve_conn(ctx, key, gen, stream, cancel).await;
            drop(slot);
        });
    }
}

#[cfg(windows)]
async fn accept_loop(l: Listener, ctx: Arc<Ctx>, key: Arc<Vec<u8>>, gen: u64, cancel: watch::Receiver<bool>) {
    use tokio::net::windows::named_pipe::ServerOptions;
    let slots = Arc::new(Semaphore::new(wire::MAX_OPEN_SOCKETS));
    // A fresh pipe instance; retried with a short pause, so one failure
    // (out of handles, a client that left early) never ends the loop.
    let next = |cancel: &watch::Receiver<bool>| {
        let (name, mut cancel) = (l.name.clone(), cancel.clone());
        async move {
            loop {
                match testmate_nm_host::winsec::create_server(ServerOptions::new().reject_remote_clients(true), &name) {
                    Ok(s) => return Some(s),
                    Err(_) => eprintln!("mcp: listen_failed"),
                }
                if *cancel.borrow() || !wait_or_cancel(&mut cancel, PIPE_RETRY).await {
                    return None;
                }
            }
        }
    };
    let mut server = l.first;
    loop {
        let Ok(slot) = slots.clone().acquire_owned().await else {
            return;
        };
        if server.connect().await.is_err() {
            // A client that opened this instance and closed it before the
            // app answered (ERROR_NO_DATA), or any other broken instance:
            // drop it and listen on a new one.
            drop(slot);
            eprintln!("mcp: pipe_dropped");
            let mut c = cancel.clone();
            if !wait_or_cancel(&mut c, PIPE_RETRY).await {
                return;
            }
            match next(&cancel).await {
                Some(s) => server = s,
                None => return,
            }
            continue;
        }
        let client = server;
        server = match next(&cancel).await {
            Some(s) => s,
            None => return,
        };
        if !super::peer::client_is_same_user(&client) {
            eprintln!("mcp: other_user");
            continue;
        }
        let (ctx, key, cancel) = (ctx.clone(), key.clone(), cancel.clone());
        tokio::spawn(async move {
            serve_conn(ctx, key, gen, client, cancel).await;
            drop(slot);
        });
    }
}

/// Pause before a new pipe instance after a failed one.
#[cfg(windows)]
const PIPE_RETRY: std::time::Duration = std::time::Duration::from_millis(50);

/// Waits `d`; false when the server is being shut down first.
#[cfg(windows)]
async fn wait_or_cancel(cancel: &mut watch::Receiver<bool>, d: std::time::Duration) -> bool {
    if *cancel.borrow() {
        return false;
    }
    tokio::select! {
        _ = tokio::time::sleep(d) => !*cancel.borrow(),
        _ = cancel.changed() => false,
    }
}

#[cfg(not(any(unix, windows)))]
async fn accept_loop(_l: Listener, _ctx: Arc<Ctx>, _key: Arc<Vec<u8>>, _gen: u64, _c: watch::Receiver<bool>) {}

/// Serve one connection until its result is sent, the socket closes, or
/// allow goes off.
pub(crate) async fn serve_conn<S>(
    ctx: Arc<Ctx>,
    key: Arc<Vec<u8>>,
    gen: u64,
    stream: S,
    mut cancel: watch::Receiver<bool>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    tokio::select! {
        r = handle(ctx, key, gen, stream) => {
            if let Err(code) = r {
                eprintln!("mcp: {code}");
            }
        }
        _ = cancel.wait_for(|c| *c) => {}
    }
}

fn now() -> i64 {
    testmate_nm_host::now_ms()
}

async fn read_msg<S: AsyncRead + Unpin>(s: &mut S, v: &mut Verifier, ms: u64) -> Result<(String, Msg), &'static str> {
    let raw = tokio::time::timeout(Duration::from_millis(ms), read_frame_max(s, MCP_FRAME_MAX_BYTES))
        .await
        .map_err(|_| "timeout")?
        .map_err(|_| "frame")?
        .ok_or("closed")?;
    let env = v.accept(&raw).map_err(|_| "bad_mac")?;
    let msg: Msg = serde_json::from_str(&env.payload).map_err(|_| "bad_msg")?;
    if msg.kind() != env.kind {
        return Err("bad_msg");
    }
    Ok((env.kind, msg))
}

async fn send<S: AsyncWrite + Unpin>(s: &mut S, sig: &mut Signer, m: &Msg) -> Result<(), &'static str> {
    let env = sig.sign(m.kind(), serde_json::to_string(m).map_err(|_| "encode")?, now());
    tokio::time::timeout(
        Duration::from_millis(wire::WRITE_MS),
        write_frame_max(s, &env.to_bytes(), MCP_FRAME_MAX_BYTES),
    )
    .await
    .map_err(|_| "timeout")?
    .map_err(|_| "write")
}

async fn handle<S>(ctx: Arc<Ctx>, key: Arc<Vec<u8>>, gen: u64, mut s: S) -> Result<(), &'static str>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let s_nonce = super::random_hex(32).ok_or("random")?;
    let ch = Msg::Challenge {
        s_nonce: s_nonce.clone(),
    };
    let env = Envelope::unsigned(
        MCP_CHALLENGE,
        0,
        now(),
        serde_json::to_string(&ch).map_err(|_| "encode")?,
    );
    write_frame_max(&mut s, &env.to_bytes(), MCP_FRAME_MAX_BYTES)
        .await
        .map_err(|_| "write")?;
    let mut ver = Verifier::strict(key.to_vec(), Dir::ChildToApp, &s_nonce);
    let mut sig = Signer::strict(key.to_vec(), Dir::AppToChild, &s_nonce);
    let (_, hello) = read_msg(&mut s, &mut ver, wire::HANDSHAKE_MS).await?;
    let (child_id, client, c_nonce) = match &hello {
        Msg::Hello {
            s_nonce: n,
            child_id,
            client,
            c_nonce,
            ..
        } if wire::hello_shape_ok(&hello) && *n == s_nonce => (child_id.clone(), client.name.clone(), c_nonce.clone()),
        _ => return Err("bad_hello"),
    };
    send(&mut s, &mut sig, &Msg::Ok { c_nonce }).await?;
    let conn = Conn {
        raw: client,
        child_id,
        gen,
    };
    let (_, call) = read_msg(&mut s, &mut ver, wire::READ_MS).await?;
    let Msg::Call { request_id, tool, args } = call else {
        return Err("bad_call");
    };
    ctx.dispatched.fetch_add(1, Ordering::SeqCst);
    let c = conn.clone();
    // A consent wait (P4) sends `mcp.pending` through `ptx`, and stops when
    // the child closes the connection (`gone`).
    let (ptx, mut prx) = tokio::sync::mpsc::unbounded_channel::<u64>();
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let _gone_on_drop = GoneOnDrop(gone.clone());
    let call = super::consent::CallCtx {
        pending: Box::new(move |ms| {
            let _ = ptx.send(ms);
        }),
        gone: gone.clone(),
    };
    let mut job = tokio::task::spawn_blocking(move || {
        super::consent::with_call(call, || agent_dispatch(&ctx, &c, &tool, args, request_id.as_deref()))
    });
    let (mut rd, mut wr) = tokio::io::split(s);
    let mut probe = [0u8; 1];
    let mut reading = true;
    let out = loop {
        tokio::select! {
            r = &mut job => break r.map_err(|_| "dispatch_panic")?,
            Some(ms) = prx.recv() => send(&mut wr, &mut sig, &Msg::Pending { deadline_ms: ms }).await?,
            r = tokio::io::AsyncReadExt::read(&mut rd, &mut probe), if reading => {
                // The child sends nothing after its call: any end is it leaving.
                reading = false;
                if !matches!(r, Ok(n) if n > 0) {
                    gone.store(true, Ordering::SeqCst);
                }
            }
        }
    };
    let outcome = match out {
        Ok(v) => Outcome::Ok(v),
        Err(r) => Outcome::Err(r.into_error()),
    };
    send(&mut wr, &mut sig, &Msg::Result { outcome }).await
}

/// Marks the call's connection gone when `handle` ends early (allow off,
/// a write error), so a consent wait stops.
struct GoneOnDrop(Arc<std::sync::atomic::AtomicBool>);

impl Drop for GoneOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

// ------------------------------------------------------- harness app

/// Debug builds only: a headless app for `tests/mcp_harness.rs`. It serves
/// the real socket under `TESTMATE_MCP_DIR` with allow on, the apps named
/// in `TESTMATE_MCP_TEST_ALLOW` (comma-separated) allowed, and
/// `TESTMATE_MCP_TEST_RUNS` sample runs. It prints `ready` and runs until
/// stdin closes. Release builds don't have it (S2).
#[cfg(debug_assertions)]
pub(crate) fn test_app_main() -> i32 {
    use crate::mcp::store::{AppChoice, Store};
    let Some(app_data) = super::app_data().filter(|_| std::env::var_os(testmate_nm_host::MCP_DIR_ENV).is_some()) else {
        eprintln!("mcp: test app needs {}", testmate_nm_host::MCP_DIR_ENV);
        return 2;
    };
    let root = app_data.join("test-app");
    let mut eng = crate::session::Engine::new(
        root.join("runs"),
        root.join("results"),
        Box::new(crate::clock::SystemClock::new()),
        "test".into(),
    );
    let runs: usize = std::env::var("TESTMATE_MCP_TEST_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    for i in 0..runs {
        let ok = eng
            .import_bytes("TC-014.csv", crate::selftest::SAMPLE_CSV.as_bytes())
            .and_then(|_| {
                eng.start(crate::session::StartRequest {
                    case_id: Some("TC-014".into()),
                    tester: "Jordan".into(),
                    ..Default::default()
                })
            });
        if ok.is_err() {
            eprintln!("mcp: seed_failed");
            return 2;
        }
        if i + 1 < runs {
            eng.close();
        }
    }
    // P5: the sample file opened (Open test cases) without a run.
    if std::env::var("TESTMATE_MCP_TEST_CASES").is_ok_and(|v| v == "1")
        && eng
            .import_bytes("TC-014.csv", crate::selftest::SAMPLE_CSV.as_bytes())
            .is_err()
    {
        eprintln!("mcp: seed_failed");
        return 2;
    }
    let mut store = Store::load(&root.join("config"));
    store.data.allow = true;
    for name in std::env::var("TESTMATE_MCP_TEST_ALLOW").unwrap_or_default().split(',') {
        if !name.is_empty() {
            store.set_choice(name, AppChoice::Allowed, 0);
        }
    }
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().enable_all().build() else {
        return 2;
    };
    // P3: the B6 fixture (private details everywhere) and the browser hub.
    let hub = Arc::new(crate::nm::Hub::with_secret(vec![7; 32]));
    if std::env::var("TESTMATE_MCP_TEST_FIXTURE").is_ok_and(|v| v == "private")
        && super::read_tools::seed_private_fixture(&mut eng, &hub).is_err()
    {
        eprintln!("mcp: seed_failed");
        return 2;
    }
    #[allow(unused_mut)]
    let mut ctx = Ctx::new(Arc::new(Mutex::new(eng)), store);
    // QA P7 F7: a frozen clock, so the limit test never depends on how
    // fast a loaded CI machine answers (debug builds only).
    #[cfg(debug_assertions)]
    if std::env::var("TESTMATE_MCP_TEST_CLOCK").is_ok_and(|v| v == "frozen") {
        let t0 = std::time::Instant::now();
        ctx.now = Box::new(move || t0);
    }
    let ctx = Arc::new(ctx);
    ctx.reads.set_hub(hub);
    let server = Server::new(ctx.clone(), app_data, rt.handle().clone());
    server.start();
    if let Some(e) = server.sock_err() {
        eprintln!("mcp: sock_err {}", e.as_str());
        return 2;
    }
    println!("ready");
    // P5: stdin lines stand in for the tester's window (debug only).
    let mut line = String::new();
    while std::io::stdin().read_line(&mut line).is_ok_and(|n| n > 0) {
        let answer = test_app_tester(&ctx, line.trim());
        line.clear();
        if let Some(a) = answer {
            println!("{a}");
        }
    }
    server.close();
    0
}

/// One tester action for the harness: `allow` answers the next prompt with
/// Allow after the 1 s delay (FD-7); `confirm-all` confirms every open AI
/// result of the open run in Review. Each prints one line.
#[cfg(debug_assertions)]
fn test_app_tester(ctx: &Ctx, cmd: &str) -> Option<String> {
    use super::consent::{self, Answer, Answered};
    match cmd {
        "allow" => {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::time::Instant::now() < until {
                let id = ctx.gate.lock().unwrap_or_else(|p| p.into_inner()).open_prompt_id();
                if let Some(id) = id {
                    std::thread::sleep(consent::ALLOW_DELAY + std::time::Duration::from_millis(100));
                    return Some(match consent::answer(ctx, &id, Answer::Allow) {
                        Ok(Answered::Ok) => "allowed".into(),
                        Ok(Answered::Wait) => "wait".into(),
                        Err(_) => "gone".into(),
                    });
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Some("none".into())
        }
        "confirm-all" => {
            let mut eng = ctx.engine.lock().unwrap_or_else(|p| p.into_inner());
            let ids: Vec<String> = eng
                .open_run()
                .map(|r| {
                    r.steps
                        .iter()
                        .filter(|s| s.agent_result.as_deref().is_some_and(|a| a.unconfirmed()))
                        .map(|s| s.step_id.to_string())
                        .collect()
                })
                .unwrap_or_default();
            if ids.is_empty() {
                return Some("confirmed 0".into());
            }
            let human = crate::commands::review::HumanOnly::for_test_app();
            Some(match eng.confirm_all(&ids, &human) {
                Ok(_) => format!("confirmed {}", ids.len()),
                Err(e) => format!("error {e}"),
            })
        }
        "" => None,
        _ => Some("unknown".into()),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::mcp::dispatch::tests::ctx_in;
    use serde_json::json;
    use testmate_core::mcp::wire::ClientId;

    fn server(dir: &Path) -> Arc<Server> {
        let ctx = Arc::new(ctx_in(dir));
        Server::new(ctx, dir.join("appdata"), tokio::runtime::Handle::current())
    }

    /// The child's side of one connection, frame by frame, recording what
    /// it sent. Returns the result, or `None` when the app closed early.
    async fn call(sock: &Path, key: &[u8], tool: &str, sent: &mut Vec<Vec<u8>>) -> Option<Outcome> {
        let mut s = tokio::net::UnixStream::connect(sock).await.ok()?;
        let raw = read_frame_max(&mut s, MCP_FRAME_MAX_BYTES).await.ok()??;
        let ch = testmate_nm_host::accept_challenge(&raw).ok()?;
        let Ok(Msg::Challenge { s_nonce }) = serde_json::from_str(&ch.payload) else {
            return None;
        };
        let mut sig = Signer::strict(key.to_vec(), Dir::ChildToApp, &s_nonce);
        let mut ver = Verifier::strict(key.to_vec(), Dir::AppToChild, &s_nonce);
        let hello = Msg::Hello {
            proto: wire::WIRE_PROTO,
            s_nonce: s_nonce.clone(),
            child_id: "0123456789abcdef0123456789abcdef".into(),
            client: ClientId {
                name: "Helper".into(),
                version: "1".into(),
            },
            protocol_version: "2025-11-25".into(),
            c_nonce: "c".repeat(64),
        };
        let call = Msg::Call {
            request_id: None,
            tool: tool.into(),
            args: json!({}),
        };
        for m in [&hello, &call] {
            let b = sig
                .sign(m.kind(), serde_json::to_string(m).expect("json"), 0)
                .to_bytes();
            sent.push(b.clone());
            write_frame_max(&mut s, &b, MCP_FRAME_MAX_BYTES).await.ok()?;
            if matches!(m, Msg::Hello { .. }) {
                let raw = read_frame_max(&mut s, MCP_FRAME_MAX_BYTES).await.ok()??;
                let env = ver.accept(&raw).ok()?;
                assert_eq!(env.kind, "mcp.ok");
            }
        }
        let raw = read_frame_max(&mut s, MCP_FRAME_MAX_BYTES).await.ok()??;
        match serde_json::from_str::<Msg>(&ver.accept(&raw).ok()?.payload).ok()? {
            Msg::Result { outcome } => Some(outcome),
            _ => None,
        }
    }

    /// ★ B1: no socket and no secret while allow is off. Allow on first
    /// (positive half: the socket exists and serves a call), then off: both
    /// are gone and a connect fails. (Guard: the delete on off.)
    #[tokio::test(flavor = "multi_thread")]
    async fn no_mcp_socket_while_allow_off() {
        let dir = tempfile::tempdir().unwrap();
        let srv = server(dir.path());
        srv.ctx.store().data.allow = false;
        srv.start();
        let (sock, secret) = (srv.sock_path(), srv.mcp_dir().join(crate::mcp::SECRET_FILE));
        assert!(!sock.exists() && !secret.exists(), "off at start");
        srv.set_allow(true).unwrap();
        assert!(sock.exists() && secret.exists(), "on: socket and secret");
        let key = crate::mcp::read_secret(&srv.mcp_dir()).unwrap();
        let r = call(&sock, &key, "runs_list", &mut Vec::new()).await;
        assert!(matches!(r, Some(Outcome::Ok(_))), "{r:?}");
        srv.set_allow(false).unwrap();
        assert!(!sock.exists(), "off: socket deleted");
        assert!(!secret.exists(), "off: secret deleted");
        assert!(tokio::net::UnixStream::connect(&sock).await.is_err());
        assert!(!srv.ctx.store().data.allow);
    }

    /// ★ Off closes even when agents.json cannot be written: the socket and
    /// the secret are gone, and the save error is still reported. (Guard:
    /// close before save on off.)
    #[tokio::test(flavor = "multi_thread")]
    async fn off_closes_even_when_the_save_fails() {
        let dir = tempfile::tempdir().unwrap();
        let srv = server(dir.path());
        srv.ctx.store().data.allow = false;
        srv.start();
        srv.set_allow(true).unwrap();
        let (sock, secret) = (srv.sock_path(), srv.mcp_dir().join(crate::mcp::SECRET_FILE));
        assert!(sock.exists() && secret.exists());
        // A file where agents.json's folder should be: every save fails.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        srv.ctx.store().path = blocker.join("agents.json");
        assert!(srv.set_allow(false).is_err(), "the save error is reported");
        assert!(!sock.exists(), "off: socket deleted although the save failed");
        assert!(!secret.exists(), "off: secret deleted although the save failed");
        assert!(!srv.ctx.store().data.allow);
    }

    /// ★ A socket and a secret left by a crash are deleted at start, with
    /// allow off. Positive half: with allow on, start serves a fresh socket.
    /// (Guard: the start cleanup.)
    #[tokio::test(flavor = "multi_thread")]
    async fn stale_socket_removed_at_start() {
        let dir = tempfile::tempdir().unwrap();
        let srv = server(dir.path());
        srv.ctx.store().data.allow = false;
        let sock = srv.sock_path();
        testmate_nm_host::prepare_socket_dir(&sock, &dir.path().join("appdata")).unwrap();
        testmate_nm_host::create_private_dir(&srv.mcp_dir()).unwrap();
        // A dead socket: bound, then its listener dropped.
        drop(std::os::unix::net::UnixListener::bind(&sock).unwrap());
        write_secret(&srv.mcp_dir(), &[7; 32]).unwrap();
        assert!(sock.exists());
        srv.start();
        assert!(!sock.exists(), "stale socket removed");
        assert!(
            !srv.mcp_dir().join(crate::mcp::SECRET_FILE).exists(),
            "stale secret removed"
        );
        // Positive half.
        drop(std::os::unix::net::UnixListener::bind(&sock).unwrap());
        srv.ctx.store().data.allow = true;
        srv.start();
        assert_eq!(srv.sock_err(), None);
        let key = crate::mcp::read_secret(&srv.mcp_dir()).unwrap();
        assert_ne!(key, vec![7; 32], "a new secret");
        assert!(call(&sock, &key, "testmate_status", &mut Vec::new()).await.is_some());
        srv.close();
    }

    /// ★ BL-1: frames recorded on one connection and replayed on a new one
    /// are refused: the new connection has a new `sNonce`, so the hello's
    /// MAC fails, the app closes without `mcp.ok` and dispatches nothing.
    /// Positive half: the recorded connection itself was served. (Guard:
    /// the `sNonce` prefix in `Verifier::strict`, plus the hello's sNonce
    /// check.)
    #[tokio::test(flavor = "multi_thread")]
    async fn replayed_call_on_new_connection_refused() {
        let dir = tempfile::tempdir().unwrap();
        let srv = server(dir.path());
        srv.set_allow(true).unwrap();
        let sock = srv.sock_path();
        let key = crate::mcp::read_secret(&srv.mcp_dir()).unwrap();
        let mut sent = Vec::new();
        assert!(matches!(
            call(&sock, &key, "runs_list", &mut sent).await,
            Some(Outcome::Ok(_))
        ));
        assert_eq!(srv.ctx.dispatched.load(Ordering::SeqCst), 1);
        let mut s = tokio::net::UnixStream::connect(&sock).await.unwrap();
        let first = read_frame_max(&mut s, MCP_FRAME_MAX_BYTES).await.unwrap().unwrap();
        assert!(testmate_nm_host::accept_challenge(&first).is_ok());
        for f in &sent {
            let _ = write_frame_max(&mut s, f, MCP_FRAME_MAX_BYTES).await;
        }
        let next = tokio::time::timeout(Duration::from_secs(3), read_frame_max(&mut s, MCP_FRAME_MAX_BYTES)).await;
        assert!(
            matches!(next, Ok(Ok(None)) | Ok(Err(_))),
            "closed without mcp.ok: {next:?}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(srv.ctx.dispatched.load(Ordering::SeqCst), 1, "nothing dispatched");
        srv.close();
    }

    /// A wrong key never gets `mcp.ok`.
    #[tokio::test(flavor = "multi_thread")]
    async fn wrong_key_refused() {
        let dir = tempfile::tempdir().unwrap();
        let srv = server(dir.path());
        srv.set_allow(true).unwrap();
        assert!(call(&srv.sock_path(), &[9; 32], "runs_list", &mut Vec::new())
            .await
            .is_none());
        assert_eq!(srv.ctx.dispatched.load(Ordering::SeqCst), 0);
        srv.close();
    }

    #[test]
    fn socket_error_reason_map() {
        use std::io::{Error, ErrorKind as K};
        assert_eq!(SockErr::of(&Error::from(K::AddrInUse)), SockErr::InUse);
        assert_eq!(SockErr::of(&Error::from(K::PermissionDenied)), SockErr::NoWrite);
        assert_eq!(SockErr::of(&Error::from(K::ReadOnlyFilesystem)), SockErr::NoWrite);
        assert_eq!(SockErr::of(&Error::from(K::InvalidInput)), SockErr::Other);
        assert_eq!(
            [SockErr::InUse, SockErr::NoWrite, SockErr::Other].map(SockErr::as_str),
            ["inUse", "noWrite", "other"]
        );
    }

    #[test]
    fn mac_labels_agree() {
        assert_eq!(
            testmate_nm_host::MCP_MAC_LABEL.as_bytes(),
            testmate_core::mcp::wire::MAC_LABEL
        );
    }
}
