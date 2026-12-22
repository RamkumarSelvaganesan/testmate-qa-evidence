//! App ↔ `--mcp` child messages (spec-mcp.md L-E3 §2). These are the bodies
//! inside the nm-host envelope (4-byte LE length, `seq`, HMAC-SHA256 through
//! `Verifier::strict`); framing and MACs live in `testmate-nm-host` (P2).
//!
//! Order on one connection, one call per connection:
//! 1. app → child `mcp.challenge` (unsigned, the only unsigned kind);
//! 2. child → app `mcp.hello`;
//! 3. app → child `mcp.ok` or `mcp.err`;
//! 4. child → app `mcp.call`;
//! 5. app → child zero or more `mcp.pending`, then `mcp.result`; close.

use serde::{Deserialize, Serialize};

use super::codes::{McpCode, ToolError};

/// Version of these messages (`mcp.hello.proto`).
pub const WIRE_PROTO: u32 = 1;
/// Every MAC input starts with this label, so MCP and browser-extension keys
/// can never verify each other's frames (BL-1).
pub const MAC_LABEL: &[u8] = b"mcp1";

/// Connect, handshake, read, write/capture timeouts (ms). After `pending`,
/// the child waits `deadlineMs + PENDING_GRACE_MS`.
pub const CONNECT_MS: u64 = 1_000;
pub const HANDSHAKE_MS: u64 = 2_000;
pub const READ_MS: u64 = 10_000;
pub const WRITE_MS: u64 = 15_000;
pub const PENDING_GRACE_MS: u64 = 5_000;
/// Open sockets the app serves at once.
pub const MAX_OPEN_SOCKETS: usize = 16;

/// One message. Serialises as `{"kind": "mcp.…", …fields}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Msg {
    #[serde(rename = "mcp.challenge", rename_all = "camelCase")]
    Challenge { s_nonce: String },
    #[serde(rename = "mcp.hello", rename_all = "camelCase")]
    Hello {
        proto: u32,
        s_nonce: String,
        child_id: String,
        client: ClientId,
        protocol_version: String,
        c_nonce: String,
    },
    #[serde(rename = "mcp.ok", rename_all = "camelCase")]
    Ok { c_nonce: String },
    #[serde(rename = "mcp.err", rename_all = "camelCase")]
    Err { code: McpCode },
    #[serde(rename = "mcp.call", rename_all = "camelCase")]
    Call {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        request_id: Option<String>,
        tool: String,
        args: serde_json::Value,
    },
    #[serde(rename = "mcp.pending", rename_all = "camelCase")]
    Pending { deadline_ms: u64 },
    #[serde(rename = "mcp.result", rename_all = "camelCase")]
    Result { outcome: Outcome },
}

impl Msg {
    pub fn kind(&self) -> &'static str {
        match self {
            Msg::Challenge { .. } => "mcp.challenge",
            Msg::Hello { .. } => "mcp.hello",
            Msg::Ok { .. } => "mcp.ok",
            Msg::Err { .. } => "mcp.err",
            Msg::Call { .. } => "mcp.call",
            Msg::Pending { .. } => "mcp.pending",
            Msg::Result { .. } => "mcp.result",
        }
    }

    /// Only the challenge travels without a MAC (`Verifier::strict`).
    pub fn may_be_unsigned(&self) -> bool {
        matches!(self, Msg::Challenge { .. })
    }
}

/// The app as `clientInfo` named it: raw, capped, never trusted (S-1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ClientId {
    /// At most 256 bytes; "" when the client sent none.
    pub name: String,
    /// At most 64 bytes.
    pub version: String,
}

/// `{"ok": …}` or `{"err": {code, text, retryAfterMs?}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Outcome {
    Ok(serde_json::Value),
    Err(ToolError),
}

/// `childId` is 16 random bytes as 32 lower-case hex digits (FD-3).
pub fn is_child_id(s: &str) -> bool {
    is_hex(s, 32)
}

/// Nonces are 32 random bytes as 64 lower-case hex digits.
pub fn is_nonce(s: &str) -> bool {
    is_hex(s, 64)
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A `mcp.hello` whose fields have the right shape and sizes. The MAC and
/// the nonce match are checked by the verifier, not here.
pub fn hello_shape_ok(m: &Msg) -> bool {
    match m {
        Msg::Hello {
            proto,
            s_nonce,
            child_id,
            client,
            protocol_version,
            c_nonce,
        } => {
            *proto == WIRE_PROTO
                && is_nonce(s_nonce)
                && is_nonce(c_nonce)
                && is_child_id(child_id)
                && client.name.len() <= crate::limits::MCP_CLIENT_NAME_MAX_BYTES
                && client.version.len() <= crate::limits::MCP_CLIENT_VERSION_MAX_BYTES
                && super::PROTOCOL_VERSIONS.contains(&protocol_version.as_str())
        }
        _ => false,
    }
}

/// A result for an error code with no values (`failed`, `not_connected`).
pub fn plain_err(code: McpCode) -> Msg {
    Msg::Result {
        outcome: Outcome::Err(ToolError::new(code, &Default::default())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn messages_have_the_spec_shape() {
        let hello = Msg::Hello {
            proto: 1,
            s_nonce: "a".repeat(64),
            child_id: "0123456789abcdef0123456789abcdef".into(),
            client: ClientId {
                name: "Helper".into(),
                version: "1.0".into(),
            },
            protocol_version: "2025-11-25".into(),
            c_nonce: "b".repeat(64),
        };
        let j = serde_json::to_value(&hello).expect("ser");
        assert_eq!(j["kind"], "mcp.hello");
        assert_eq!(j["childId"], "0123456789abcdef0123456789abcdef");
        assert_eq!(j["client"]["name"], "Helper");
        assert!(hello_shape_ok(&hello));
        assert_eq!(serde_json::from_value::<Msg>(j).expect("de"), hello);

        let r = plain_err(McpCode::Failed);
        assert_eq!(
            serde_json::to_value(&r).expect("ser"),
            json!({"kind":"mcp.result","outcome":{"err":{"code":"failed","text":"Testmate hit an error. Try again."}}})
        );
        let ok = Msg::Result {
            outcome: Outcome::Ok(json!({"rev": 3})),
        };
        assert_eq!(
            serde_json::to_value(&ok).expect("ser")["outcome"],
            json!({"ok": {"rev": 3}})
        );
        assert!(Msg::Challenge { s_nonce: "x".into() }.may_be_unsigned());
        assert!(!ok.may_be_unsigned());
    }

    #[test]
    fn unknown_fields_and_kinds_are_refused() {
        for bad in [
            json!({"kind":"mcp.call","tool":"runs_list","args":{},"actor":"human"}),
            json!({"kind":"mcp.ok","cNonce":"00","extra":1}),
            json!({"kind":"mcp.hello2"}),
            json!({"kind":"mcp.hello","proto":1,"sNonce":"","childId":"","client":{"name":"a","version":"b","title":"x"},"protocolVersion":"2025-11-25","cNonce":""}),
            json!({"kind":"mcp.result","outcome":{"ok":1,"err":{"code":"failed","text":"t"}}}),
        ] {
            assert!(serde_json::from_value::<Msg>(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn hello_shape_checks_ids_sizes_and_version() {
        let mk = |child: &str, name: usize, ver: &str| Msg::Hello {
            proto: 1,
            s_nonce: "a".repeat(64),
            child_id: child.into(),
            client: ClientId {
                name: "n".repeat(name),
                version: String::new(),
            },
            protocol_version: ver.into(),
            c_nonce: "b".repeat(64),
        };
        let id = "0123456789abcdef0123456789abcdef";
        assert!(hello_shape_ok(&mk(id, 256, "2026-07-28")));
        assert!(!hello_shape_ok(&mk(id, 257, "2026-07-28")), "name over 256 B");
        assert!(
            !hello_shape_ok(&mk(&id.to_uppercase(), 1, "2025-11-25")),
            "lower-case hex only"
        );
        assert!(!hello_shape_ok(&mk(&id[1..], 1, "2025-11-25")), "32 digits");
        assert!(!hello_shape_ok(&mk(id, 1, "2024-11-05")), "unsupported version");
    }
}
