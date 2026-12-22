//! Native-messaging host and shared protocol for the Testmate QA Evidence
//! browser extension (spec I, `extension/PROTOCOL.md`, protocol v1).
//!
//! Chrome or Edge starts the host for the extension and talks to it over
//! stdin/stdout. The host reads the session secret the desktop app wrote,
//! hands it to the extension in `welcome`, and relays every other message
//! unchanged between the extension and the app's local socket (a Unix
//! socket, or a per-user named pipe on Windows). The app verifies and signs;
//! the host only relays.
//!
//! The framing, envelope, HMAC and replay rules live here so the app and the
//! host share one implementation.

use std::path::PathBuf;

pub mod paths;
#[cfg(any(unix, windows))]
pub mod procpath;
#[cfg(windows)]
pub mod winsec;

pub use paths::{
    app_data_dir_fixed, check_socket_dir, create_private_dir, create_private_file, mcp_dir, mcp_socket_path,
    nm_socket_path, prepare_socket_dir, MCP_DIR, MCP_DIR_ENV, MCP_SOCKET_FILE,
};

use base64::Engine as _;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Native-messaging host name (the manifest `name`).
pub const HOST_NAME: &str = "io.github.testmate.qaevidence";
/// The extension's fixed ID (from the `key` in its manifest).
pub const EXTENSION_ID: &str = "cbjepbfkmfpmphabpaohheklpgohmlfa";
/// Protocol version (`v`).
pub const PROTOCOL: u32 = 1;
/// Largest message, serialised, in both directions (1 MiB).
pub const MAX_MESSAGE: usize = 1_048_576;
/// Session secret file in the app data folder (base64, mode 0600).
pub const SECRET_FILE: &str = "nm-secret";
/// Unix socket file in the app data folder. Bind and connect through
/// [`nm_socket_path`], which moves it to a short folder when the app data
/// path is too long for a socket (macOS user names over 30 bytes).
pub const SOCKET_FILE: &str = "nm.sock";
/// Shortest secret the extension accepts, in bytes.
pub const MIN_SECRET: usize = 32;

/// Overrides the folder of the secret and socket (the selftest uses a temp folder).
pub const DIR_ENV: &str = "TESTMATE_NM_DIR";
/// Overrides the Windows pipe name (the selftest).
pub const PIPE_ENV: &str = "TESTMATE_NM_PIPE";

/// The app's per-user data folder, the same one Tauri's
/// `app_local_data_dir` gives the desktop app. Honours [`DIR_ENV`] (the
/// selftest); MCP code uses [`app_data_dir_fixed`] instead.
pub fn app_data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os(DIR_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    Some(paths::os_data_dir(&|k| std::env::var_os(k))?.join(HOST_NAME))
}

/// The Windows named pipe of the current user.
pub fn pipe_name() -> String {
    if let Ok(p) = std::env::var(PIPE_ENV) {
        if p.starts_with(r"\\.\pipe\") {
            return p;
        }
    }
    let user: String = std::env::var("USERNAME")
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    format!(r"\\.\pipe\{HOST_NAME}-{user}")
}

// ------------------------------------------------------------------ framing

/// A framing failure.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("message of {0} bytes is over the 1 MiB limit")]
    TooLarge(usize),
    /// Over the cap given to [`read_frame_max`] or [`write_frame_max`].
    #[error("message of {len} bytes is over the {limit}-byte limit")]
    OverLimit { len: usize, limit: usize },
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Read one message: a 4-byte little-endian length, then that many bytes.
/// `None` at a clean end of stream.
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Option<Vec<u8>>, FrameError> {
    let Some(n) = read_len(r).await? else {
        return Ok(None);
    };
    if n > MAX_MESSAGE {
        return Err(FrameError::TooLarge(n));
    }
    read_body(r, n).await.map(Some)
}

/// [`read_frame`] with a smaller cap (MCP uses
/// `testmate_core::limits::MCP_FRAME_MAX_BYTES`, 512 KB). A peer announcing
/// more than `limit` bytes is refused before anything is allocated or read.
/// `limit` above 1 MiB is treated as 1 MiB.
pub async fn read_frame_max<R: AsyncRead + Unpin>(r: &mut R, limit: usize) -> Result<Option<Vec<u8>>, FrameError> {
    let limit = limit.min(MAX_MESSAGE);
    let Some(n) = read_len(r).await? else {
        return Ok(None);
    };
    if n > limit {
        return Err(FrameError::OverLimit { len: n, limit });
    }
    read_body(r, n).await.map(Some)
}

async fn read_len<R: AsyncRead + Unpin>(r: &mut R) -> Result<Option<usize>, FrameError> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len).await {
        Ok(_) => Ok(Some(u32::from_le_bytes(len) as usize)),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e.into()),
    }
}

async fn read_body<R: AsyncRead + Unpin>(r: &mut R, n: usize) -> Result<Vec<u8>, FrameError> {
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await?;
    Ok(buf)
}

/// [`write_frame`] with a smaller cap, so a sender never writes a frame
/// the other side's [`read_frame_max`] would refuse.
pub async fn write_frame_max<W: AsyncWrite + Unpin>(w: &mut W, bytes: &[u8], limit: usize) -> Result<(), FrameError> {
    let limit = limit.min(MAX_MESSAGE);
    if bytes.len() > limit {
        return Err(FrameError::OverLimit {
            len: bytes.len(),
            limit,
        });
    }
    write_frame(w, bytes).await
}

/// Write one message with its length prefix.
pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, bytes: &[u8]) -> Result<(), FrameError> {
    if bytes.len() > MAX_MESSAGE {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    let len = u32::try_from(bytes.len()).map_err(|_| FrameError::TooLarge(bytes.len()))?;
    w.write_all(&len.to_le_bytes()).await?;
    w.write_all(bytes).await?;
    w.flush().await?;
    Ok(())
}

// ----------------------------------------------------------------- envelope

/// Every message in both directions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub v: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub seq: u64,
    pub ts: i64,
    /// The type's payload as a JSON string (the HMAC covers these bytes).
    pub payload: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
}

/// Types sent without a `mac`.
pub fn is_unsigned(kind: &str) -> bool {
    matches!(kind, "hello" | "welcome" | "unavailable")
}

fn mac_input(v: u32, kind: &str, seq: u64, ts: i64, payload: &str) -> String {
    format!("{v}\n{kind}\n{seq}\n{ts}\n{payload}")
}

/// HMAC-SHA256 over `prefix` then the envelope's MAC input. The browser
/// extension uses no prefix; MCP uses [`Dir::mac_prefix`].
fn hmac(key: &[u8], prefix: &[u8], data: &[u8]) -> Option<Hmac<Sha256>> {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key).ok()?;
    m.update(prefix);
    m.update(data);
    Some(m)
}

// ---------------------------------------------------------- MCP (strict)

/// Label at the start of every MCP MAC input. Equal to
/// `testmate_core::mcp::wire::MAC_LABEL` (the app checks this in a test);
/// it keeps browser-extension frames and MCP frames from ever verifying
/// as each other (spec-mcp.md L-E3 §2, BL-1).
pub const MCP_MAC_LABEL: &str = "mcp1";
/// The only MCP kind that travels without a MAC.
pub const MCP_CHALLENGE: &str = "mcp.challenge";

/// Which way an MCP frame travels. Part of every MAC input, so a frame
/// cannot be reflected back to its sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// App (server) to `--mcp` child.
    AppToChild,
    /// `--mcp` child to app (server).
    ChildToApp,
}

impl Dir {
    fn label(self) -> &'static str {
        match self {
            Dir::AppToChild => "a2c",
            Dir::ChildToApp => "c2a",
        }
    }

    /// `mcp1\n<dir>\n<sNonce>\n`: what goes before the envelope's MAC input.
    fn mac_prefix(self, s_nonce: &str) -> Vec<u8> {
        format!("{MCP_MAC_LABEL}\n{}\n{s_nonce}\n", self.label()).into_bytes()
    }
}

/// Read the first frame of an MCP connection on the child side: it must be
/// an unsigned `mcp.challenge` envelope (protocol 1). Returns the envelope;
/// its payload holds the `sNonce`, which the caller passes to
/// [`Verifier::strict`] and [`Signer::strict`]. Anything else is refused.
pub fn accept_challenge(raw: &[u8]) -> Result<Envelope, Reject> {
    let e: Envelope = serde_json::from_slice(raw).map_err(|e| Reject::Malformed(e.to_string()))?;
    if e.v != PROTOCOL {
        return Err(Reject::Version(e.v));
    }
    if e.kind != MCP_CHALLENGE || e.mac.is_some() {
        return Err(Reject::Unsigned(e.kind));
    }
    Ok(e)
}

impl Envelope {
    /// An unsigned envelope (`hello`, `welcome`, `unavailable`).
    pub fn unsigned(kind: &str, seq: u64, ts: i64, payload: String) -> Self {
        Envelope {
            v: PROTOCOL,
            kind: kind.into(),
            seq,
            ts,
            payload,
            mac: None,
        }
    }

    /// A signed envelope.
    pub fn signed(kind: &str, seq: u64, ts: i64, payload: String, key: &[u8]) -> Self {
        Envelope::signed_with(kind, seq, ts, payload, key, &[])
    }

    fn signed_with(kind: &str, seq: u64, ts: i64, payload: String, key: &[u8], prefix: &[u8]) -> Self {
        let mut e = Envelope::unsigned(kind, seq, ts, payload);
        e.mac = hmac(key, prefix, mac_input(e.v, &e.kind, e.seq, e.ts, &e.payload).as_bytes())
            .map(|m| base64::engine::general_purpose::STANDARD.encode(m.finalize().into_bytes()));
        e
    }

    /// True when `mac` is the HMAC-SHA256 of this envelope under `key`
    /// (compared in constant time).
    pub fn verify(&self, key: &[u8]) -> bool {
        self.verify_with(key, &[])
    }

    fn verify_with(&self, key: &[u8], prefix: &[u8]) -> bool {
        let Some(tag) = self
            .mac
            .as_deref()
            .and_then(|m| base64::engine::general_purpose::STANDARD.decode(m).ok())
        else {
            return false;
        };
        hmac(
            key,
            prefix,
            mac_input(self.v, &self.kind, self.seq, self.ts, &self.payload).as_bytes(),
        )
        .is_some_and(|m| m.verify_slice(&tag).is_ok())
    }

    /// Serialised bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Why a received message was dropped (EC-S7.24).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Reject {
    #[error("malformed envelope: {0}")]
    Malformed(String),
    #[error("protocol version {0} is not 1")]
    Version(u32),
    #[error("{0} has no valid HMAC")]
    BadMac(String),
    #[error("{kind} seq {seq} is not after {last}")]
    Replay { kind: String, seq: u64, last: u64 },
    /// MCP only: an unsigned envelope after the challenge, or a first
    /// frame that is not an unsigned challenge.
    #[error("{0} must be signed")]
    Unsigned(String),
    /// MCP only: `seq` is not exactly the previous one plus 1.
    #[error("{kind} seq {seq} is not {want}")]
    OutOfOrder { kind: String, seq: u64, want: u64 },
}

/// Checks incoming messages on one connection: envelope, version, HMAC,
/// and that `seq` grows (replays are refused).
///
/// [`Verifier::new`] is the browser-extension rule (EC-S7.24).
/// [`Verifier::strict`] is the MCP rule (spec-mcp.md L-E3 §2).
pub struct Verifier {
    key: Vec<u8>,
    last_seq: u64,
    /// `Some` in strict (MCP) mode: the MAC prefix.
    strict: Option<Vec<u8>>,
}

impl Verifier {
    pub fn new(key: Vec<u8>) -> Self {
        Verifier {
            key,
            last_seq: 0,
            strict: None,
        }
    }

    /// The MCP verifier for frames travelling `dir` on the connection whose
    /// challenge carried `s_nonce`:
    /// - every frame must be signed (the challenge is read before, with
    ///   [`accept_challenge`]);
    /// - the MAC input starts with `mcp1\n<dir>\n<sNonce>\n`, so frames
    ///   signed by the extension rule, for the other direction or for
    ///   another connection never verify;
    /// - `seq` must be exactly the previous `seq + 1`, starting at 1
    ///   (the count starts from 0); gaps, repeats and reordering are refused;
    /// - `ts` is covered by the MAC but not checked.
    ///
    /// The caller closes the connection on the first error.
    pub fn strict(key: Vec<u8>, dir: Dir, s_nonce: &str) -> Self {
        Verifier {
            key,
            last_seq: 0,
            strict: Some(dir.mac_prefix(s_nonce)),
        }
    }

    /// Accept or reject one raw message.
    pub fn accept(&mut self, raw: &[u8]) -> Result<Envelope, Reject> {
        let e: Envelope = serde_json::from_slice(raw).map_err(|e| Reject::Malformed(e.to_string()))?;
        if e.v != PROTOCOL {
            return Err(Reject::Version(e.v));
        }
        if let Some(prefix) = &self.strict {
            if e.mac.is_none() {
                return Err(Reject::Unsigned(e.kind));
            }
            if !e.verify_with(&self.key, prefix) {
                return Err(Reject::BadMac(e.kind));
            }
            let want = self.last_seq.saturating_add(1);
            if e.seq != want {
                return Err(Reject::OutOfOrder {
                    kind: e.kind,
                    seq: e.seq,
                    want,
                });
            }
            self.last_seq = e.seq;
            return Ok(e);
        }
        if is_unsigned(&e.kind) {
            return Ok(e);
        }
        if !e.verify(&self.key) {
            return Err(Reject::BadMac(e.kind));
        }
        if e.seq <= self.last_seq {
            return Err(Reject::Replay {
                kind: e.kind,
                seq: e.seq,
                last: self.last_seq,
            });
        }
        self.last_seq = e.seq;
        Ok(e)
    }
}

/// Signs outgoing messages on one connection with a growing `seq`.
pub struct Signer {
    key: Vec<u8>,
    seq: u64,
    prefix: Vec<u8>,
}

impl Signer {
    /// `first` is the first `seq` to use.
    pub fn new(key: Vec<u8>, first: u64) -> Self {
        Signer {
            key,
            seq: first.saturating_sub(1),
            prefix: Vec::new(),
        }
    }

    /// The MCP signer that matches [`Verifier::strict`] with the same
    /// `dir` and `s_nonce`: `seq` 1, 2, 3, … and the `mcp1` prefix.
    pub fn strict(key: Vec<u8>, dir: Dir, s_nonce: &str) -> Self {
        Signer {
            key,
            seq: 0,
            prefix: dir.mac_prefix(s_nonce),
        }
    }

    pub fn sign(&mut self, kind: &str, payload: String, ts: i64) -> Envelope {
        self.seq += 1;
        Envelope::signed_with(kind, self.seq, ts, payload, &self.key, &self.prefix)
    }
}

/// Encode a secret for the file and for `welcome`.
pub fn encode_secret(secret: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(secret)
}

/// Decode the secret file; `None` when it is not base64 of at least 32 bytes.
pub fn decode_secret(text: &str) -> Option<Vec<u8>> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).ok()?;
    (bytes.len() >= MIN_SECRET).then_some(bytes)
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

// -------------------------------------------------------------------- relay

/// Why the host could not reach the app (`unavailable.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    AppNotRunning,
    SecretMissing,
}

impl Unavailable {
    fn reason(self) -> &'static str {
        match self {
            Unavailable::AppNotRunning => "appNotRunning",
            Unavailable::SecretMissing => "secretMissing",
        }
    }
}

/// Relay between the extension (`ext_in`/`ext_out`) and the app (`app`).
///
/// Reads `hello`; answers `unavailable` and returns when `app` is an error;
/// otherwise passes `hello` on, sends `welcome` with the secret, then copies
/// messages both ways until either side closes.
pub async fn relay<I, O, A>(
    mut ext_in: I,
    mut ext_out: O,
    app: Result<(A, Vec<u8>), Unavailable>,
) -> Result<(), FrameError>
where
    I: AsyncRead + Unpin + Send + 'static,
    O: AsyncWrite + Unpin + Send + 'static,
    A: AsyncRead + AsyncWrite + Send + 'static,
{
    let Some(hello) = read_frame(&mut ext_in).await? else {
        return Ok(());
    };
    let (app, secret) = match app {
        Ok(v) => v,
        Err(why) => {
            let payload = serde_json::json!({ "reason": why.reason() }).to_string();
            write_frame(
                &mut ext_out,
                &Envelope::unsigned("unavailable", 1, now_ms(), payload).to_bytes(),
            )
            .await?;
            return Ok(());
        }
    };
    let (mut app_in, mut app_out) = tokio::io::split(app);
    write_frame(&mut app_out, &hello).await?;
    let payload = serde_json::json!({ "secret": encode_secret(&secret) }).to_string();
    write_frame(
        &mut ext_out,
        &Envelope::unsigned("welcome", 1, now_ms(), payload).to_bytes(),
    )
    .await?;

    let up = async move {
        while let Some(m) = read_frame(&mut ext_in).await? {
            write_frame(&mut app_out, &m).await?;
        }
        Ok::<(), FrameError>(())
    };
    let down = async move {
        while let Some(m) = read_frame(&mut app_in).await? {
            write_frame(&mut ext_out, &m).await?;
        }
        Ok::<(), FrameError>(())
    };
    // Whichever side closes first ends the session; the extension reconnects.
    tokio::select! {
        r = up => r,
        r = down => r,
    }
}

#[cfg(unix)]
async fn connect_app() -> std::io::Result<tokio::net::UnixStream> {
    let dir = app_data_dir().ok_or_else(|| std::io::Error::other("no home folder"))?;
    connect_app_at(&dir, &nm_socket_path(&dir)).await
}

/// Connect to the app's browser socket `sock` (from [`nm_socket_path`] for
/// the app data folder `dir`). When the socket sits in the short fallback
/// folder, that folder must be private to this user first.
#[cfg(unix)]
pub async fn connect_app_at(dir: &std::path::Path, sock: &std::path::Path) -> std::io::Result<tokio::net::UnixStream> {
    check_socket_dir(sock, dir)?;
    tokio::net::UnixStream::connect(sock).await
}

#[cfg(windows)]
async fn connect_app() -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;
    const ERROR_PIPE_BUSY: i32 = 231;
    let name = pipe_name();
    for _ in 0..20 {
        match ClientOptions::new().open(&name) {
            Ok(c) => {
                // The name is guessable: before sending anything, check that
                // the app at the other end runs as this user.
                use std::os::windows::io::AsRawHandle;
                return match winsec::server_is_current_user(c.as_raw_handle()) {
                    Ok(true) => Ok(c),
                    Ok(false) => Err(std::io::Error::other("the pipe belongs to another user")),
                    Err(e) => Err(std::io::Error::other(format!(
                        "the pipe's owner could not be checked: {e}"
                    ))),
                };
            }
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("the app's pipe stayed busy"))
}

/// Read the session secret the app wrote at start-up.
pub fn read_secret() -> Option<Vec<u8>> {
    read_secret_from(&app_data_dir()?)
}

/// Read the session secret in `dir`.
pub fn read_secret_from(dir: &std::path::Path) -> Option<Vec<u8>> {
    decode_secret(&std::fs::read_to_string(dir.join(SECRET_FILE)).ok()?)
}

/// The host process: Chrome starts it with the extension origin as an
/// argument. Returns the process exit code.
pub fn run_host() -> i32 {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(_) => return 1,
    };
    rt.block_on(async {
        let app = match read_secret() {
            None => Err(Unavailable::SecretMissing),
            Some(secret) => match connect_app().await {
                Ok(s) => Ok((s, secret)),
                Err(_) => Err(Unavailable::AppNotRunning),
            },
        };
        match relay(tokio::io::stdin(), tokio::io::stdout(), app).await {
            Ok(()) => 0,
            Err(_) => 1,
        }
    })
}

/// True when the process was started by a browser as a native-messaging
/// host (an argument is the calling extension's origin).
pub fn started_by_browser<S: AsRef<str>>(args: &[S]) -> bool {
    args.iter().any(|a| a.as_ref().starts_with("chrome-extension://"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = &[7u8; 32];

    #[tokio::test]
    async fn frames_round_trip_and_cap_at_1_mib_i5() {
        let (mut a, mut b) = tokio::io::duplex(4 * MAX_MESSAGE);
        write_frame(&mut a, b"{\"x\":1}").await.unwrap();
        write_frame(&mut a, &vec![b'a'; MAX_MESSAGE]).await.unwrap();
        assert!(matches!(
            write_frame(&mut a, &vec![b'a'; MAX_MESSAGE + 1]).await,
            Err(FrameError::TooLarge(_))
        ));
        // A peer announcing more than 1 MiB is refused before reading it.
        a.write_all(&(u32::try_from(MAX_MESSAGE).unwrap() + 1).to_le_bytes())
            .await
            .unwrap();
        drop(a);
        assert_eq!(read_frame(&mut b).await.unwrap().unwrap(), b"{\"x\":1}");
        assert_eq!(read_frame(&mut b).await.unwrap().unwrap().len(), MAX_MESSAGE);
        assert!(matches!(read_frame(&mut b).await, Err(FrameError::TooLarge(_))));
        let (a, mut b) = tokio::io::duplex(16);
        drop(a);
        assert!(read_frame(&mut b).await.unwrap().is_none(), "clean end");
    }

    #[test]
    fn hmac_and_replay_rules_ec_s7_24() {
        let mut s = Signer::new(KEY.to_vec(), 1);
        let a = s.sign("calls", "{\"calls\":[]}".into(), 5);
        let b = s.sign("status", "{}".into(), 6);
        assert_eq!((a.seq, b.seq), (1, 2));
        let mut v = Verifier::new(KEY.to_vec());
        assert!(v.accept(&a.to_bytes()).is_ok());
        assert!(matches!(v.accept(&a.to_bytes()), Err(Reject::Replay { .. })), "replay");
        let mut forged = b.clone();
        forged.payload = "{\"x\":1}".into();
        assert!(matches!(v.accept(&forged.to_bytes()), Err(Reject::BadMac(_))));
        let mut other_key = Verifier::new(vec![8u8; 32]);
        assert!(matches!(other_key.accept(&b.to_bytes()), Err(Reject::BadMac(_))));
        let mut no_mac = b.clone();
        no_mac.mac = None;
        assert!(matches!(v.accept(&no_mac.to_bytes()), Err(Reject::BadMac(_))));
        let mut v2 = b.clone();
        v2.v = 2;
        assert!(matches!(v.accept(&v2.to_bytes()), Err(Reject::Version(2))));
        assert!(matches!(v.accept(b"not json"), Err(Reject::Malformed(_))));
        assert!(v.accept(&b.to_bytes()).is_ok());
        // Unsigned types pass without a mac and do not move seq.
        let hello = Envelope::unsigned("hello", 1, 1, "{}".into());
        assert!(v.accept(&hello.to_bytes()).is_ok());
    }

    #[test]
    fn mac_matches_the_protocol_example() {
        // HMAC input is v\ntype\nseq\nts\npayload; known vector computed independently.
        let e = Envelope::signed("ping", 3, 1_766_131_925_123, "{\"nonce\":\"n\"}".into(), KEY);
        let input = "1\nping\n3\n1766131925123\n{\"nonce\":\"n\"}";
        let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(KEY).unwrap();
        m.update(input.as_bytes());
        let want = base64::engine::general_purpose::STANDARD.encode(m.finalize().into_bytes());
        assert_eq!(e.mac.as_deref(), Some(want.as_str()));
        assert!(e.verify(KEY));
    }

    #[test]
    fn secrets_are_at_least_32_bytes() {
        assert_eq!(decode_secret(&encode_secret(KEY)).unwrap(), KEY);
        assert!(decode_secret(&encode_secret(&[1u8; 16])).is_none());
        assert!(decode_secret("%%%").is_none());
    }

    #[tokio::test]
    async fn relay_says_hello_then_welcome_and_copies_both_ways() {
        let (ext, mut ext_side) = tokio::io::duplex(1 << 20);
        let (app, mut app_side) = tokio::io::duplex(1 << 20);
        let (ext_r, ext_w) = tokio::io::split(ext);
        let task = tokio::spawn(relay(ext_r, ext_w, Ok((app, KEY.to_vec()))));
        let hello = Envelope::unsigned("hello", 1, 1, "{\"browser\":\"Chrome\"}".into()).to_bytes();
        write_frame(&mut ext_side, &hello).await.unwrap();
        assert_eq!(
            read_frame(&mut app_side).await.unwrap().unwrap(),
            hello,
            "hello reaches the app"
        );
        let welcome: Envelope = serde_json::from_slice(&read_frame(&mut ext_side).await.unwrap().unwrap()).unwrap();
        assert_eq!(welcome.kind, "welcome");
        assert!(welcome.payload.contains(&encode_secret(KEY)));
        let up = Signer::new(KEY.to_vec(), 1).sign("status", "{}".into(), 2).to_bytes();
        write_frame(&mut ext_side, &up).await.unwrap();
        assert_eq!(read_frame(&mut app_side).await.unwrap().unwrap(), up);
        let down = Signer::new(KEY.to_vec(), 2)
            .sign("ping", "{\"nonce\":\"a\"}".into(), 3)
            .to_bytes();
        write_frame(&mut app_side, &down).await.unwrap();
        assert_eq!(read_frame(&mut ext_side).await.unwrap().unwrap(), down);
        drop(app_side);
        task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn relay_reports_unavailable() {
        let (ext, mut ext_side) = tokio::io::duplex(1 << 16);
        let (ext_r, ext_w) = tokio::io::split(ext);
        let task = tokio::spawn(relay::<_, _, tokio::io::DuplexStream>(
            ext_r,
            ext_w,
            Err(Unavailable::AppNotRunning),
        ));
        write_frame(
            &mut ext_side,
            &Envelope::unsigned("hello", 1, 1, "{}".into()).to_bytes(),
        )
        .await
        .unwrap();
        let e: Envelope = serde_json::from_slice(&read_frame(&mut ext_side).await.unwrap().unwrap()).unwrap();
        assert_eq!(e.kind, "unavailable");
        assert!(e.payload.contains("appNotRunning"));
        task.await.unwrap().unwrap();
    }

    #[test]
    fn browser_launch_is_detected() {
        assert!(started_by_browser(&[
            "exe",
            "chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/"
        ]));
        assert!(started_by_browser(&[
            "exe",
            "chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/",
            "--parent-window=0"
        ]));
        assert!(!started_by_browser(&["exe", "--selftest"]));
    }

    // ------------------------------------------------------ MCP (strict)

    const NONCE: &str = "4f2b7e01a9c3d5e7f9081a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f";

    fn strict_pair(dir: Dir) -> (Signer, Verifier) {
        (
            Signer::strict(KEY.to_vec(), dir, NONCE),
            Verifier::strict(KEY.to_vec(), dir, NONCE),
        )
    }

    #[test]
    fn verifier_strict_requires_exact_next_seq() {
        let (mut s, mut v) = strict_pair(Dir::ChildToApp);
        let hello = s.sign("mcp.hello", "{}".into(), 1);
        let call = s.sign("mcp.call", "{}".into(), 2);
        assert_eq!((hello.seq, call.seq), (1, 2), "seq counts 1, 2, … (last starts at 0)");
        // Skipping ahead is refused (the old rule only asked for growth).
        let mut v_gap = Verifier::strict(KEY.to_vec(), Dir::ChildToApp, NONCE);
        assert!(matches!(
            v_gap.accept(&call.to_bytes()),
            Err(Reject::OutOfOrder { want: 1, seq: 2, .. })
        ));
        assert!(v.accept(&hello.to_bytes()).is_ok());
        assert!(
            matches!(v.accept(&hello.to_bytes()), Err(Reject::OutOfOrder { .. })),
            "replay"
        );
        assert!(v.accept(&call.to_bytes()).is_ok());
        // A frame signed with seq 0 or a far jump never fits.
        let zero = Envelope::signed_with("mcp.call", 0, 3, "{}".into(), KEY, &Dir::ChildToApp.mac_prefix(NONCE));
        assert!(matches!(
            v.accept(&zero.to_bytes()),
            Err(Reject::OutOfOrder { want: 3, .. })
        ));
        // ts is not checked: any value passes when the MAC and seq are right.
        let late = s.sign("mcp.call", "{}".into(), i64::MIN);
        assert!(v.accept(&late.to_bytes()).is_ok());
        // The extension rule still takes gaps (unchanged).
        let mut old = Verifier::new(KEY.to_vec());
        assert!(old
            .accept(&Signer::new(KEY.to_vec(), 5).sign("x", "{}".into(), 0).to_bytes())
            .is_ok());
    }

    #[test]
    fn unsigned_kind_refused_by_mcp() {
        let (_, mut v) = strict_pair(Dir::ChildToApp);
        // `hello` is unsigned in the extension protocol; MCP refuses it, and
        // every other unsigned kind, including a second challenge.
        for kind in [
            "hello",
            "welcome",
            "unavailable",
            "mcp.hello",
            "mcp.call",
            MCP_CHALLENGE,
        ] {
            let e = Envelope::unsigned(kind, 1, 1, "{}".into());
            assert!(matches!(v.accept(&e.to_bytes()), Err(Reject::Unsigned(_))), "{kind}");
        }
        // The first frame on the child side: only an unsigned challenge.
        let ch = Envelope::unsigned(MCP_CHALLENGE, 0, 0, format!("{{\"sNonce\":\"{NONCE}\"}}"));
        assert_eq!(accept_challenge(&ch.to_bytes()).unwrap(), ch);
        let other = Envelope::unsigned("mcp.ok", 0, 0, "{}".into());
        assert!(matches!(accept_challenge(&other.to_bytes()), Err(Reject::Unsigned(_))));
        let signed_ch = Signer::strict(KEY.to_vec(), Dir::AppToChild, NONCE).sign(MCP_CHALLENGE, "{}".into(), 0);
        assert!(
            accept_challenge(&signed_ch.to_bytes()).is_err(),
            "a challenge carries no MAC"
        );
        let mut v2 = ch.clone();
        v2.v = 2;
        assert!(matches!(accept_challenge(&v2.to_bytes()), Err(Reject::Version(2))));
        assert!(matches!(accept_challenge(b"[]"), Err(Reject::Malformed(_))));
    }

    #[test]
    fn nm_key_hello_refused_by_mcp() {
        let (_, mut v) = strict_pair(Dir::ChildToApp);
        // Same key, extension MAC rule (no `mcp1` prefix): refused.
        let nm = Signer::new(KEY.to_vec(), 1).sign("mcp.hello", "{}".into(), 1);
        assert!(nm.verify(KEY), "valid for the extension");
        assert!(matches!(v.accept(&nm.to_bytes()), Err(Reject::BadMac(_))));
        // And the other way: an MCP frame never passes the extension verifier.
        let mcp = Signer::strict(KEY.to_vec(), Dir::ChildToApp, NONCE).sign("status", "{}".into(), 1);
        assert!(matches!(
            Verifier::new(KEY.to_vec()).accept(&mcp.to_bytes()),
            Err(Reject::BadMac(_))
        ));
    }

    #[test]
    fn strict_frames_bind_direction_connection_and_key() {
        let call = Signer::strict(KEY.to_vec(), Dir::ChildToApp, NONCE).sign("mcp.call", "{}".into(), 1);
        // Reflected back to the child: refused.
        assert!(matches!(
            Verifier::strict(KEY.to_vec(), Dir::AppToChild, NONCE).accept(&call.to_bytes()),
            Err(Reject::BadMac(_))
        ));
        // Replayed on a new connection (new sNonce): refused.
        let other_nonce = "0".repeat(64);
        assert!(matches!(
            Verifier::strict(KEY.to_vec(), Dir::ChildToApp, &other_nonce).accept(&call.to_bytes()),
            Err(Reject::BadMac(_))
        ));
        // Another key: refused. A changed payload: refused.
        assert!(Verifier::strict(vec![8u8; 32], Dir::ChildToApp, NONCE)
            .accept(&call.to_bytes())
            .is_err());
        let mut forged = call.clone();
        forged.payload = "{\"tool\":\"x\"}".into();
        assert!(matches!(
            Verifier::strict(KEY.to_vec(), Dir::ChildToApp, NONCE).accept(&forged.to_bytes()),
            Err(Reject::BadMac(_))
        ));
        // The prefix is exactly `mcp1\n<dir>\n<sNonce>\n`, then the extension input.
        let input = format!("mcp1\nc2a\n{NONCE}\n1\nmcp.call\n1\n1\n{{}}");
        let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(KEY).unwrap();
        m.update(input.as_bytes());
        let want = base64::engine::general_purpose::STANDARD.encode(m.finalize().into_bytes());
        assert_eq!(call.mac.as_deref(), Some(want.as_str()));
    }

    #[tokio::test]
    async fn read_frame_max_refuses_over_limit() {
        const LIMIT: usize = 512 * 1024;
        let (mut a, mut b) = tokio::io::duplex(4 * LIMIT);
        write_frame_max(&mut a, &vec![b'a'; LIMIT], LIMIT).await.unwrap();
        assert!(matches!(
            write_frame_max(&mut a, &vec![b'a'; LIMIT + 1], LIMIT).await,
            Err(FrameError::OverLimit { len, limit: LIMIT }) if len == LIMIT + 1
        ));
        // 512 KB + 1 announced (fine for read_frame's 1 MiB): refused before reading.
        a.write_all(&(u32::try_from(LIMIT).unwrap() + 1).to_le_bytes())
            .await
            .unwrap();
        drop(a);
        assert_eq!(read_frame_max(&mut b, LIMIT).await.unwrap().unwrap().len(), LIMIT);
        assert!(matches!(
            read_frame_max(&mut b, LIMIT).await,
            Err(FrameError::OverLimit { len, limit: LIMIT }) if len == LIMIT + 1
        ));
        // A limit above 1 MiB is still 1 MiB.
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&(u32::try_from(MAX_MESSAGE).unwrap() + 1).to_le_bytes())
            .await
            .unwrap();
        assert!(matches!(
            read_frame_max(&mut b, usize::MAX).await,
            Err(FrameError::OverLimit { limit: MAX_MESSAGE, .. })
        ));
        let (a, mut b) = tokio::io::duplex(16);
        drop(a);
        assert!(read_frame_max(&mut b, LIMIT).await.unwrap().is_none(), "clean end");
    }

    /// Seeded property test (10 000 cases, no extra crate): random bytes and
    /// single-byte mutations of valid frames never panic the strict
    /// verifier, and a mutated frame is never accepted unless it still
    /// parses to the same envelope.
    #[test]
    fn proptest_verifier_frames_parse() {
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut s = Signer::strict(KEY.to_vec(), Dir::ChildToApp, NONCE);
        let good = s.sign("mcp.call", "{\"tool\":\"testmate_status\",\"args\":{}}".into(), 7);
        let bytes = good.to_bytes();
        for i in 0..10_000u32 {
            let mut v = Verifier::strict(KEY.to_vec(), Dir::ChildToApp, NONCE);
            if i % 2 == 0 {
                let len = (next() % 300) as usize;
                let junk: Vec<u8> = (0..len).map(|_| next() as u8).collect();
                assert!(v.accept(&junk).is_err());
            } else {
                let mut m = bytes.clone();
                let at = (next() as usize) % m.len();
                m[at] ^= (next() as u8) | 1;
                if let Ok(e) = v.accept(&m) {
                    assert_eq!(e, good, "a changed frame was accepted: {}", String::from_utf8_lossy(&m));
                }
            }
        }
        assert!(Verifier::strict(KEY.to_vec(), Dir::ChildToApp, NONCE)
            .accept(&bytes)
            .is_ok());
    }
}
