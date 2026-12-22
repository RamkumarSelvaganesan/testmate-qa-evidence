//! Result codes an AI app gets from Testmate (spec-mcp.md L-E3 §4). The
//! agent text is fixed Testmate text; the only outside value in it is the
//! app name, always sanitised and quoted (FD-2). `docs/dev/mcp-codes.json`
//! is written from this table by a test, and the UI copy test reads it.

use serde::{Deserialize, Serialize};

/// One code. Serialises as its snake_case name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum McpCode {
    NotConnected,
    Denied,
    Noanswer,
    Waiting,
    Paused,
    NoRun,
    RunOpen,
    RunFinished,
    OtherAgent,
    NoControl,
    Editing,
    Busy,
    Stale,
    Limit,
    CapLimit,
    Disk,
    Unconfirmed,
    Notrun,
    UnknownId,
    TooLong,
    CheckOpened,
    Failed,
    Asking,
    BadInput,
    CaptureBlocked,
    NoRegion,
    RegionOffScreen,
    CasesFull,
}

/// The values an agent text may need. Missing values print as "?" (never a
/// panic): the app fills what the code needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params {
    /// The quoted, sanitised name (`ClientDisplay::quoted`).
    pub client: Option<String>,
    /// Seconds until a retry (`limit`).
    pub seconds: Option<u64>,
    /// A count (`unconfirmed`, `notrun`, `too_long`).
    pub n: Option<usize>,
    /// The limit (`too_long`).
    pub max: Option<usize>,
    /// What was not found (`unknown_id`): run, step, file, test case, call.
    pub kind: Option<&'static str>,
    /// The field label (`too_long`), from `limits::Field::label`.
    pub field: Option<&'static str>,
    /// What is wrong with the input (`bad_input`), from
    /// [`super::input::input_problem`]: Testmate text, never the app's.
    pub detail: Option<String>,
}

impl McpCode {
    pub const ALL: [McpCode; 28] = [
        McpCode::NotConnected,
        McpCode::Denied,
        McpCode::Noanswer,
        McpCode::Waiting,
        McpCode::Paused,
        McpCode::NoRun,
        McpCode::RunOpen,
        McpCode::RunFinished,
        McpCode::OtherAgent,
        McpCode::NoControl,
        McpCode::Editing,
        McpCode::Busy,
        McpCode::Stale,
        McpCode::Limit,
        McpCode::CapLimit,
        McpCode::Disk,
        McpCode::Unconfirmed,
        McpCode::Notrun,
        McpCode::UnknownId,
        McpCode::TooLong,
        McpCode::CheckOpened,
        McpCode::Failed,
        McpCode::Asking,
        McpCode::BadInput,
        McpCode::CaptureBlocked,
        McpCode::NoRegion,
        McpCode::RegionOffScreen,
        McpCode::CasesFull,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            McpCode::NotConnected => "not_connected",
            McpCode::Denied => "denied",
            McpCode::Noanswer => "noanswer",
            McpCode::Waiting => "waiting",
            McpCode::Paused => "paused",
            McpCode::NoRun => "no_run",
            McpCode::RunOpen => "run_open",
            McpCode::RunFinished => "run_finished",
            McpCode::OtherAgent => "other_agent",
            McpCode::NoControl => "no_control",
            McpCode::Editing => "editing",
            McpCode::Busy => "busy",
            McpCode::Stale => "stale",
            McpCode::Limit => "limit",
            McpCode::CapLimit => "cap_limit",
            McpCode::Disk => "disk",
            McpCode::Unconfirmed => "unconfirmed",
            McpCode::Notrun => "notrun",
            McpCode::UnknownId => "unknown_id",
            McpCode::TooLong => "too_long",
            McpCode::CheckOpened => "check_opened",
            McpCode::Failed => "failed",
            McpCode::Asking => "asking",
            McpCode::BadInput => "bad_input",
            McpCode::CaptureBlocked => "capture_blocked",
            McpCode::NoRegion => "no_region",
            McpCode::RegionOffScreen => "region_off_screen",
            McpCode::CasesFull => "cases_full",
        }
    }

    /// The agent text with `{client}`, `{s}`, `{n}`, `{max}`, `{kind}` and
    /// `{Field}` placeholders, as written to `mcp-codes.json`.
    pub fn template(self) -> &'static str {
        match self {
            McpCode::NotConnected => "Open Testmate and turn on Settings → AI apps.",
            McpCode::Denied => "The tester said no to {client}. They can allow it in Settings → AI apps.",
            McpCode::Noanswer => {
                "No answer from the tester. Ask them to watch for the Testmate prompt, then try again."
            }
            McpCode::Waiting => "Another request is waiting for the tester. Try again in a moment.",
            McpCode::Paused => "Paused by the tester. Wait until they resume AI apps.",
            McpCode::NoRun => "No run is open. Start one with run_start, or ask the tester to start one.",
            McpCode::RunOpen => "A run is already open. Finish it in Testmate first.",
            McpCode::RunFinished => "This run is finished. AI apps can't change it.",
            McpCode::OtherAgent => "Another AI app is controlling this run.",
            McpCode::NoControl => "The tester said no to controlling this run.",
            McpCode::Editing => "The tester is editing this step. Try again after they close it.",
            McpCode::Busy => "Testmate is busy with this run. Try again in a moment.",
            McpCode::Stale => "Run changed; read it again.",
            McpCode::Limit => "Too many requests. Try again in {s} s.",
            McpCode::CapLimit => "This run has 300 screenshots from AI apps, the most allowed.",
            McpCode::Disk => "Less than 1 GB free. AI apps can't take screenshots until space is freed.",
            McpCode::Unconfirmed => "{n} AI app {results} not confirmed; the tester confirms in Testmate.",
            McpCode::Notrun => "{n} {steps} Not run. The tester decides in Testmate.",
            McpCode::UnknownId => "No {kind} with that ID. List them again.",
            McpCode::TooLong => "{Field} is too long ({n} / {max}).",
            McpCode::CheckOpened => {
                "Testmate opened its privacy check. Nothing is sent until the tester confirms there."
            }
            McpCode::Failed => "Testmate hit an error. Try again.",
            McpCode::Asking => "Waiting for the tester to allow this app in Testmate.",
            McpCode::BadInput => "Wrong input: {detail}. Fix the input and call again.",
            McpCode::CaptureBlocked => {
                "Testmate can't take screenshots on this computer. Ask the tester to open Testmate's pre-check \
                 and allow screen recording, then try again."
            }
            McpCode::NoRegion => {
                "The tester has no saved region. Use mode \"full\", or ask the tester to set a region in Testmate."
            }
            McpCode::RegionOffScreen => {
                "The tester's saved region no longer fits any screen. Use mode \"full\", or ask the tester to draw \
                 the region again in Testmate."
            }
            McpCode::CasesFull => {
                "Testmate's file of cases written by AI apps is full. Use the cases already there, or ask the \
                 tester to tidy that file."
            }
        }
    }

    /// The agent text with the values filled in.
    pub fn agent_text(self, p: &Params) -> String {
        let q = |v: Option<String>| v.unwrap_or_else(|| "?".to_string());
        self.template()
            .replace("{client}", &q(p.client.clone()))
            .replace("{s}", &q(p.seconds.map(|s| s.to_string())))
            .replace("{results}", if p.n == Some(1) { "result is" } else { "results are" })
            .replace("{steps}", if p.n == Some(1) { "step is" } else { "steps are" })
            .replace("{n}", &q(p.n.map(|n| n.to_string())))
            .replace("{max}", &q(p.max.map(|n| n.to_string())))
            .replace("{kind}", p.kind.unwrap_or("item"))
            .replace("{Field}", p.field.unwrap_or("Text"))
            .replace(
                "{detail}",
                p.detail.as_deref().unwrap_or("the input does not fit this tool"),
            )
    }

    /// The UI copy id where the UI shows this state; `None` = agent-only.
    pub fn ui_id(self) -> Option<&'static str> {
        match self {
            McpCode::Denied => Some("ag.e.denied"),
            McpCode::Noanswer => Some("ag.c.timeout"),
            McpCode::Paused => Some("ag.paused.banner"),
            McpCode::NoRun => Some("ag.e.no_run"),
            McpCode::Editing => Some("ag.bar.conflict"),
            McpCode::CapLimit => Some("ag.e.cap_limit"),
            McpCode::Disk => Some("ag.e.disk"),
            McpCode::Unconfirmed => Some("ag.rv.export"),
            McpCode::TooLong => Some("len"),
            _ => None,
        }
    }

    /// Codes that are not errors: `check_opened` is a normal result and
    /// `asking` is a status hint.
    pub fn is_error(self) -> bool {
        !matches!(self, McpCode::CheckOpened | McpCode::Asking)
    }
}

/// A refused tool call. On the wire (`mcp::call_tool_result`) it is
/// `isError: true`, `content[0].text` = `<code>: <text>`, and
/// `_meta["io.github.RamkumarSelvaganesan/testmate"]` = `{code, retryAfterMs?}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ToolError {
    pub code: McpCode,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

impl ToolError {
    pub fn new(code: McpCode, p: &Params) -> Self {
        ToolError {
            code,
            text: code.agent_text(p),
            retry_after_ms: (code == McpCode::Limit).then(|| p.seconds.unwrap_or(1).saturating_mul(1000)),
        }
    }
}

/// The `mcp-codes.json` rows: `[{code, uiId|null, agentText}]`.
pub fn codes_json() -> serde_json::Value {
    serde_json::Value::Array(
        McpCode::ALL
            .iter()
            .map(|c| serde_json::json!({"code": c.as_str(), "uiId": c.ui_id(), "agentText": c.template()}))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for c in McpCode::ALL {
            let j = serde_json::to_value(c).expect("ser");
            assert_eq!(j, c.as_str(), "serde name = as_str");
            assert_eq!(serde_json::from_value::<McpCode>(j).expect("de"), c);
            assert!(seen.insert(c.as_str()));
        }
    }

    #[test]
    fn texts_fill_values_and_never_quote_the_os() {
        let p = Params {
            client: Some("“Helper”".into()),
            ..Params::default()
        };
        assert_eq!(
            McpCode::Denied.agent_text(&p),
            "The tester said no to “Helper”. They can allow it in Settings → AI apps."
        );
        let e = ToolError::new(
            McpCode::Limit,
            &Params {
                seconds: Some(3),
                ..Params::default()
            },
        );
        assert_eq!(e.text, "Too many requests. Try again in 3 s.");
        assert_eq!(e.retry_after_ms, Some(3000));
        let t = ToolError::new(
            McpCode::TooLong,
            &Params {
                field: Some("Step"),
                n: Some(2001),
                max: Some(2000),
                ..Params::default()
            },
        );
        assert_eq!(t.text, crate::limits::too_long("Step", 2001, 2000), "K-R3 len copy");
        for c in McpCode::ALL {
            let text = c.agent_text(&Params::default());
            assert!(!text.contains('{'), "{c:?} left a placeholder");
            assert!(!text.contains("MCP") && !text.contains("client"), "{c:?}: FD-1 words");
        }
        assert!(!McpCode::CheckOpened.is_error() && McpCode::Failed.is_error());
    }

    /// Writes `docs/dev/mcp-codes.json`; fails when the file is out of date
    /// (run with `UPDATE_SCHEMAS=1` to rewrite it).
    #[test]
    fn mcp_codes_snapshot() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/dev/mcp-codes.json");
        let want = format!("{}\n", serde_json::to_string_pretty(&codes_json()).expect("json"));
        crate::mcp::snapshot_check(path, &want);
    }
}
