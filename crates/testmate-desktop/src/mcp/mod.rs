//! AI apps (MCP, spec-mcp.md section L): the `--mcp` child, the app's
//! private socket or pipe, and the one dispatcher every tool call goes
//! through.
//!
//! - [`child`]: the `--mcp` process an AI app starts. A hand-written
//!   JSON-RPC 2.0 stdio server (rmcp was over the size budget, L-P0 1). It
//!   serves `initialize`, `server/discover` and `tools/list` itself, so they
//!   work with the app closed, and relays each `tools/call` to the app.
//! - [`server`]: the app side. The socket (or pipe) exists only while "Let
//!   AI apps use Testmate" is on; each connection is one HMAC challenge–
//!   response handshake and one call (L-E3 §2).
//! - [`dispatch`]: `agent_dispatch`, where every rule lives, in the order
//!   generation, allow, pause, app consent, limits, input, run gates.
//! - [`limits`]: S1 (20 calls a second per child, 4 children a minute per
//!   app name). [`store`]: `<config>/agents.json`. [`peer`]: safe wrappers
//!   over the nm-host peer checks.
//! - P6: [`jira_tools`] (`jira_upload_prepare`, `bug_prepare`: they only
//!   open Testmate's own check), [`prompts`] and [`setup`] (setup text for
//!   each AI app and the `.mcpb` file).

pub(crate) mod child;
pub(crate) mod consent;
pub(crate) mod dispatch;
pub(crate) mod jira_tools;
pub(crate) mod limits;
pub(crate) mod peer;
pub(crate) mod project;
pub(crate) mod prompts;
pub(crate) mod read_tools;
pub(crate) mod run_tools;
pub(crate) mod server;
pub(crate) mod setup;
pub(crate) mod store;
pub(crate) mod write_tools;

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use testmate_core::model::Stamp;

/// The secret file in `<appdata>/mcp/` (separate from `nm-secret`): base64
/// of 32 random bytes, made at each allow-on (L-E3 §2).
pub(crate) const SECRET_FILE: &str = "secret";

/// The exact argument that starts the child (L-E3 §1).
pub(crate) const CHILD_ARG: &str = "--mcp";

/// Debug builds only: the harness's headless app (`tests/mcp_harness.rs`).
#[cfg(debug_assertions)]
pub(crate) const TEST_APP_ARG: &str = "--mcp-test-app";

/// The app data folder the app and the child share: `TESTMATE_MCP_DIR` in
/// debug builds, the OS folder in release (S2).
pub(crate) fn app_data() -> Option<PathBuf> {
    testmate_nm_host::app_data_dir_fixed()
}

/// `<app data>/mcp`.
pub(crate) fn mcp_dir_of(app_data: &Path) -> PathBuf {
    app_data.join(testmate_nm_host::MCP_DIR)
}

/// Read the secret the app wrote; `None` when there is none (allow off).
pub(crate) fn read_secret(mcp_dir: &Path) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(mcp_dir.join(SECRET_FILE)).ok()?;
    testmate_nm_host::decode_secret(&text)
}

/// The Windows pipe name for a secret:
/// `\\.\pipe\testmate-mcp-<hex(sha256("pipe" ‖ secret))[0..16]>`. Only
/// someone who can read the secret can find the pipe (L-E3 §2).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pipe_name(secret: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b"pipe");
    h.update(secret);
    format!(r"\\.\pipe\testmate-mcp-{}", &hex(&h.finalize())[..16])
}

/// Lower-case hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `n` random bytes as hex (nonces, `childId`).
pub(crate) fn random_hex(n: usize) -> Option<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).ok()?;
    Some(hex(&b))
}

/// A page cursor (L-S 6): opaque to the AI app, `o<offset>` to us. The
/// child refuses any other shape with −32602, so a cursor we never gave
/// out never reaches the app.
pub(crate) fn cursor_encode(offset: usize) -> String {
    format!("o{offset}")
}

/// The offset in a cursor from [`cursor_encode`]; `None` for anything else.
pub(crate) fn cursor_decode(c: &str) -> Option<usize> {
    let d = c.strip_prefix('o')?;
    if d.is_empty() || d.len() > 6 || !d.bytes().all(|b| b.is_ascii_digit()) || (d.len() > 1 && d.starts_with('0')) {
        return None;
    }
    d.parse().ok()
}

/// RFC 3339 with the offset the stamp was taken at: `2026-12-18T14:41:08+05:30`.
pub(crate) fn rfc3339(s: &Stamp) -> String {
    let c = testmate_core::timefmt::local(s);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}",
        c.year,
        c.month,
        c.day,
        c.hour,
        c.minute,
        c.second,
        testmate_core::timefmt::offset(s.utc_offset_min)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_round_trip_and_odd_ones_are_refused() {
        for n in [0, 1, 20, 999_999] {
            assert_eq!(cursor_decode(&cursor_encode(n)), Some(n));
        }
        for bad in ["", "o", "x1", "o-1", "o01", "o1234567", "o1 ", "O1"] {
            assert_eq!(cursor_decode(bad), None, "{bad}");
        }
    }

    #[test]
    fn rfc3339_keeps_the_offset() {
        let s = Stamp {
            utc_ms: 1_797_585_068_000,
            utc_offset_min: 330,
            monotonic_ms: 0,
        };
        let t = rfc3339(&s);
        assert!(t.ends_with("+05:30") && t.contains('T') && t.len() == 25, "{t}");
    }

    #[test]
    fn pipe_name_hides_the_secret_and_is_stable() {
        let a = pipe_name(&[1; 32]);
        assert_eq!(a, pipe_name(&[1; 32]));
        assert_ne!(a, pipe_name(&[2; 32]));
        assert!(a.starts_with(r"\\.\pipe\testmate-mcp-") && a.len() == r"\\.\pipe\testmate-mcp-".len() + 16);
    }
}
