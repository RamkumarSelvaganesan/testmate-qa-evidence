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

#[cfg(windows)]
pub mod winsec;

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
/// Unix socket file in the app data folder.
pub const SOCKET_FILE: &str = "nm.sock";
/// Shortest secret the extension accepts, in bytes.
pub const MIN_SECRET: usize = 32;

/// Overrides the folder of the secret and socket (the selftest uses a temp folder).
pub const DIR_ENV: &str = "TESTMATE_NM_DIR";
/// Overrides the Windows pipe name (the selftest).
pub const PIPE_ENV: &str = "TESTMATE_NM_PIPE";

/// The app's per-user data folder, the same one Tauri's
/// `app_local_data_dir` gives the desktop app.
pub fn app_data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os(DIR_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        match std::env::var_os("XDG_DATA_HOME") {
            Some(d) if !d.is_empty() => PathBuf::from(d),
            _ => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
        }
    };
    Some(base.join(HOST_NAME))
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
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Read one message: a 4-byte little-endian length, then that many bytes.
/// `None` at a clean end of stream.
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Option<Vec<u8>>, FrameError> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let n = u32::from_le_bytes(len) as usize;
    if n > MAX_MESSAGE {
        return Err(FrameError::TooLarge(n));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await?;
    Ok(Some(buf))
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

fn hmac(key: &[u8], data: &[u8]) -> Option<Hmac<Sha256>> {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key).ok()?;
    m.update(data);
    Some(m)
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
        let mut e = Envelope::unsigned(kind, seq, ts, payload);
        e.mac = hmac(key, mac_input(e.v, &e.kind, e.seq, e.ts, &e.payload).as_bytes())
            .map(|m| base64::engine::general_purpose::STANDARD.encode(m.finalize().into_bytes()));
        e
    }

    /// True when `mac` is the HMAC-SHA256 of this envelope under `key`
    /// (compared in constant time).
    pub fn verify(&self, key: &[u8]) -> bool {
        let Some(tag) = self
            .mac
            .as_deref()
            .and_then(|m| base64::engine::general_purpose::STANDARD.decode(m).ok())
        else {
            return false;
        };
        hmac(
            key,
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
}

/// Checks incoming messages on one connection: envelope, version, HMAC,
/// and that `seq` grows (replays are refused).
pub struct Verifier {
    key: Vec<u8>,
    last_seq: u64,
}

impl Verifier {
    pub fn new(key: Vec<u8>) -> Self {
        Verifier { key, last_seq: 0 }
    }

    /// Accept or reject one raw message.
    pub fn accept(&mut self, raw: &[u8]) -> Result<Envelope, Reject> {
        let e: Envelope = serde_json::from_slice(raw).map_err(|e| Reject::Malformed(e.to_string()))?;
        if e.v != PROTOCOL {
            return Err(Reject::Version(e.v));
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
}

impl Signer {
    /// `first` is the first `seq` to use.
    pub fn new(key: Vec<u8>, first: u64) -> Self {
        Signer {
            key,
            seq: first.saturating_sub(1),
        }
    }

    pub fn sign(&mut self, kind: &str, payload: String, ts: i64) -> Envelope {
        self.seq += 1;
        Envelope::signed(kind, self.seq, ts, payload, &self.key)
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
    tokio::net::UnixStream::connect(dir.join(SOCKET_FILE)).await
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
}
