//! What leaves the app in a tool result (spec-mcp.md L-E3 §1 "project.rs",
//! L-P2 B3 and B6, L-E2 BL-3):
//!
//! - [`Private`]: the B6 scrub. This computer's home folder (every slash
//!   form, any case), the OS user name (whole word), the Jira site and the
//!   Jira email never reach an AI app. Untrusted text is scrubbed as it is
//!   wrapped ([`Private::untrusted`]), and [`finish`] scrubs every string of
//!   every result again before it leaves, so a field a tool forgot is caught.
//! - [`fit`]: lists and run steps are trimmed to the 112 KB budget and get
//!   `truncated:true` (L-E3 §8 item 2).
//! - [`finish`]: the last cap. The child sends a result twice
//!   (`structuredContent` and the text block), so half of 256 KB.
//! - [`run`]: a run as `run_get` returns it.

use serde::Serialize;
use serde_json::Value;
use testmate_core::limits::{MCP_PROJECT_BUDGET_BYTES, MCP_RESPONSE_MAX_BYTES};
use testmate_core::mcp::tools::{
    AgentMark, EnvironmentOut, FigureOut, RunGetOut, RunPart, RunState, StepOut, StepState,
};
use testmate_core::mcp::{McpCode, Params, ToolError};
use testmate_core::model::{is_jira_key, StepStatus};
use testmate_core::sanitize::{client_display, untrusted_for_agent, Untrusted};
use testmate_core::Run;

use super::dispatch::{Ctx, Refusal};

/// What replaces each private value.
const HOME_MARK: &str = "~";
const USER_MARK: &str = "[user]";
const SITE_MARK: &str = "[Jira site]";
const EMAIL_MARK: &str = "[Jira email]";

/// A user name shorter than this is not scrubbed as a word (it would eat
/// ordinary words such as "a" or "QA"); it is still scrubbed inside the home
/// folder.
const USER_MIN_CHARS: usize = 3;

/// The private values of this computer and tester (B6).
#[derive(Debug, Clone, Default)]
pub(crate) struct Private {
    /// Exact texts and their marks, longest first, matched ignoring ASCII case.
    plain: Vec<(String, &'static str)>,
    /// OS user names, matched as whole words ignoring ASCII case.
    users: Vec<String>,
}

impl Private {
    /// From the home folder, the OS user names, and the Jira site and email
    /// in Settings. Empty values are skipped.
    pub(crate) fn new(home: Option<&str>, users: &[&str], jira_site: &str, jira_email: &str) -> Private {
        let mut plain: Vec<(String, &'static str)> = Vec::new();
        let mut users: Vec<String> = users.iter().map(|u| u.trim().to_string()).collect();
        if let Some(h) = home.map(|h| h.trim_end_matches(['/', '\\'])).filter(|h| h.len() > 1) {
            for form in [h.to_string(), h.replace('\\', "/"), h.replace('/', "\\")] {
                plain.push((form, HOME_MARK));
            }
            if let Some(base) = h.rsplit(['/', '\\']).next() {
                users.push(base.to_string());
            }
        }
        if let Some(host) = site_host(jira_site) {
            plain.push((host, SITE_MARK));
        }
        if jira_email.trim().len() > 2 {
            plain.push((jira_email.trim().to_string(), EMAIL_MARK));
        }
        // URLs carry the same values percent-encoded (`%2FUsers%2Fpat`,
        // `pat%40acme.example`): match those forms too.
        let encoded: Vec<(String, &'static str)> = plain
            .iter()
            .map(|(t, m)| (percent_encoded(t), *m))
            .filter(|(e, _)| e.contains('%'))
            .collect();
        plain.extend(encoded);
        plain.retain(|(t, _)| !t.is_empty());
        plain.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        plain.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        users.retain(|u| u.chars().count() >= USER_MIN_CHARS);
        users.sort();
        users.dedup();
        Private { plain, users }
    }

    /// This app's values: the dispatcher's home folder, the OS user name,
    /// and the Jira site and email in the engine's Settings.
    pub(crate) fn of(ctx: &Ctx) -> Private {
        let (site, email) = {
            let eng = ctx.engine.lock().unwrap_or_else(|p| p.into_inner());
            let s = eng.settings();
            (s.jira_site.clone(), s.jira_email.clone())
        };
        let env_users: Vec<String> = ["USER", "USERNAME", "LOGNAME"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .collect();
        let users: Vec<&str> = env_users.iter().map(String::as_str).collect();
        Private::new(ctx.home.as_deref(), &users, &site, &email)
    }

    /// `s` with every private value replaced by its mark.
    pub(crate) fn scrub(&self, s: &str) -> String {
        let mut out = s.to_string();
        for (text, mark) in &self.plain {
            out = replace_ignoring_case(&out, text, mark, false);
        }
        for u in &self.users {
            out = replace_ignoring_case(&out, u, USER_MARK, true);
        }
        out
    }

    /// Outside text for a result: scrubbed, then S-3 and the 4 KB cut (S-10).
    pub(crate) fn untrusted(&self, s: &str) -> Untrusted {
        untrusted_for_agent(&self.scrub(s))
    }

    /// Scrub every string in `v`, in place. An `untrusted` value is cut to
    /// 4 KB again, because a mark can be longer than what it replaced.
    pub(crate) fn scrub_value(&self, v: &mut Value) {
        match v {
            Value::String(s) => {
                let clean = self.scrub(s);
                if clean != *s {
                    *s = clean;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|i| self.scrub_value(i)),
            Value::Object(map) => {
                for (k, val) in map.iter_mut() {
                    match val {
                        Value::String(s) if k == "untrusted" => {
                            let clean = self.scrub(s);
                            if clean != *s {
                                *s = untrusted_for_agent(&clean).as_str().to_string();
                            }
                        }
                        _ => self.scrub_value(val),
                    }
                }
            }
            _ => {}
        }
    }
}

/// `https://acme.atlassian.net/` → `acme.atlassian.net`; `None` when empty.
fn site_host(site: &str) -> Option<String> {
    let s = site.trim();
    let s = s.split_once("://").map_or(s, |(_, rest)| rest);
    let host = s.split(['/', '?', '#']).next().unwrap_or("").trim();
    (host.len() > 2).then(|| host.to_string())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `t` as `encodeURIComponent` writes it (upper-case hex): every byte but
/// ASCII letters, digits and `-_.!~*'()` becomes `%XX`.
fn percent_encoded(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `before` ends with a `%XX` escape, so what follows starts a new word
/// (`%2Fpat`: the `F` is part of the escape, not of the word).
fn ends_with_escape(before: &str) -> bool {
    let b = before.as_bytes();
    b.len() >= 3 && b[b.len() - 3] == b'%' && b[b.len() - 2..].iter().all(u8::is_ascii_hexdigit)
}

/// Replace each `needle` in `hay` (ASCII case ignored) by `with`; with
/// `whole_word`, only where no letter, digit or `_` touches it.
fn replace_ignoring_case(hay: &str, needle: &str, with: &str, whole_word: bool) -> String {
    if needle.is_empty() || hay.len() < needle.len() {
        return hay.to_string();
    }
    // ASCII lower-casing keeps every byte offset, so offsets in `low` are
    // offsets in `hay`.
    let low = hay.to_ascii_lowercase();
    let pat = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(hay.len());
    let mut from = 0;
    let mut search = 0;
    while let Some(i) = low[search..].find(&pat).map(|i| i + search) {
        let end = i + pat.len();
        let ok = !whole_word
            || ((ends_with_escape(&hay[..i]) || !hay[..i].chars().next_back().is_some_and(is_word_char))
                && !hay[end..].chars().next().is_some_and(is_word_char));
        if ok {
            out.push_str(&hay[from..i]);
            out.push_str(with);
            from = end;
            search = end;
        } else {
            search = i + hay[i..].chars().next().map_or(1, char::len_utf8);
        }
        if search >= low.len() {
            break;
        }
    }
    out.push_str(&hay[from..]);
    out
}

fn failed() -> Refusal {
    Refusal::Code(ToolError::new(McpCode::Failed, &Params::default()))
}

fn size_of<T: Serialize>(v: &T) -> usize {
    serde_json::to_string(v).map_or(usize::MAX, |s| s.len())
}

/// The largest `k ≤ n` whose result fits the 112 KB budget. `make(k,
/// truncated)` builds the result with the first `k` items. All `n` when they
/// fit; else the largest `k` (found by halving) with `truncated` set; at
/// least one item when there is one, so a page never comes back empty
/// because of one large item ([`finish`] still caps it).
pub(crate) fn fit<T: Serialize>(n: usize, make: impl Fn(usize, bool) -> T) -> T {
    let all = make(n, false);
    if size_of(&all) <= MCP_PROJECT_BUDGET_BYTES || n == 0 {
        return all;
    }
    let (mut lo, mut hi) = (0usize, n - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if size_of(&make(mid, true)) <= MCP_PROJECT_BUDGET_BYTES {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    make(lo.max(1), true)
}

/// The last step for every result: scrub every string (B6), then refuse
/// anything over half of 256 KB (BL-3), since the child sends it twice.
pub(crate) fn finish(ctx: &Ctx, out: Value) -> Result<Value, Refusal> {
    finish_with(&Private::of(ctx), out)
}

pub(crate) fn finish_with(private: &Private, mut out: Value) -> Result<Value, Refusal> {
    private.scrub_value(&mut out);
    if size_of(&out) > MCP_RESPONSE_MAX_BYTES / 2 {
        return Err(failed());
    }
    Ok(out)
}

// ---------------------------------------------------------------- run_get

fn step_state(s: StepStatus) -> StepState {
    match s {
        StepStatus::Pass => StepState::Pass,
        StepStatus::Fail => StepState::Fail,
        StepStatus::Blocked => StepState::Blocked,
        StepStatus::Skipped => StepState::Skipped,
        StepStatus::NotRun => StepState::NotRun,
    }
}

/// The run's state as `runs_list` and `run_get` name it.
pub(crate) fn run_state(run: &Run) -> RunState {
    if run.last_export.is_some() {
        RunState::Exported
    } else if run.is_active() {
        RunState::Active
    } else {
        RunState::Ended
    }
}

/// A run as `run_get` returns it: no paths (B3), no tester or environment
/// unless `include` asks (B6), every outside text untrusted and scrubbed,
/// steps trimmed to the budget. `others` are the AI app names on the list
/// (S-5 look-alike hash).
pub(crate) fn run(run: &Run, include: &[RunPart], others: &[&str], p: &Private) -> RunGetOut {
    let name = |raw: &str| client_display(raw, others).full;
    let steps: Vec<StepOut> = run
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut bug_keys: Vec<String> = s
                .bugs
                .iter()
                .map(|b| b.key.clone())
                .chain(s.defect_keys.iter().cloned())
                .filter(|k| is_jira_key(k))
                .collect();
            bug_keys.dedup();
            StepOut {
                step_id: s.step_id.to_string(),
                n: u32::try_from(i + 1).unwrap_or(u32::MAX),
                text: p.untrusted(&s.text),
                expected: p.untrusted(s.expected.as_deref().unwrap_or("")),
                status: step_state(s.status()),
                actual: p.untrusted(s.current_attempt().and_then(|a| a.actual.as_deref()).unwrap_or("")),
                note: p.untrusted(&s.note),
                agent: s
                    .agent_result
                    .as_deref()
                    .filter(|a| a.rejected_at.is_none())
                    .map(|a| AgentMark {
                        client: name(&a.client),
                        confirmed: a.confirmed_by.is_some(),
                    }),
                added_by: s.added_by.as_deref().map(name),
                figures: run
                    .images_of(s.step_id)
                    .filter_map(|e| {
                        let (n, k) = run.figure_of(e.id)?;
                        Some(FigureOut {
                            fig_id: e.id.to_string(),
                            label: format!("Figure {n}.{k}"),
                            by_agent: e.by_agent.is_some(),
                        })
                    })
                    .collect(),
                bug_keys,
            }
        })
        .collect();
    let tester = include
        .contains(&RunPart::Tester)
        .then(|| p.untrusted(&run.header.tester));
    let environment = include.contains(&RunPart::Environment).then(|| {
        let e = &run.header.environment;
        let u = |v: &Option<String>| p.untrusted(v.as_deref().unwrap_or(""));
        EnvironmentOut {
            base_url: u(&e.base_url),
            build: u(&e.build),
            browser: u(&e.browser),
            test_account: u(&e.test_account),
        }
    });
    let current_step_id = run
        .is_active()
        .then(|| run.steps.get(run.cursor).map(|s| s.step_id.to_string()))
        .flatten();
    fit(steps.len(), |k, truncated| RunGetOut {
        run_id: run.header.id.to_string(),
        rev: run.rev,
        state: run_state(run),
        current_step_id: current_step_id.clone(),
        steps: steps[..k].to_vec(),
        tester: tester.clone(),
        environment: environment.clone(),
        truncated: truncated.then_some(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn private() -> Private {
        Private::new(
            Some("/Users/zqxuser"),
            &["zqxuser"],
            "https://acme-private.atlassian.net",
            "pat@acme-private.example",
        )
    }

    #[test]
    fn scrub_replaces_home_user_site_and_email_in_any_case() {
        let p = private();
        let s = p.scrub(
            "Saved to /users/ZQXUSER/Desktop/a.png by zqxuser; see https://ACME-private.atlassian.net/browse/QA-1 (pat@acme-private.example)",
        );
        for bad in ["zqxuser", "acme-private", "pat@"] {
            assert!(!s.to_ascii_lowercase().contains(bad), "{bad}: {s}");
        }
        assert!(
            s.contains("~/Desktop/a.png") && s.contains("by [user];") && s.contains("https://[Jira site]/browse/QA-1")
        );
        // Whole words only, and Windows forms.
        assert_eq!(p.scrub("zqxusers and xzqxuser"), "zqxusers and xzqxuser");
        let w = Private::new(Some(r"C:\Users\pat"), &[], "", "");
        assert_eq!(w.scrub(r"C:\Users\pat\x and c:/users/PAT/y"), r"~\x and ~/y");
        assert_eq!(w.scrub("pat said"), "[user] said");
        // Short user names are left in ordinary text.
        let short = Private::new(Some("/home/qa"), &["qa"], "", "");
        assert_eq!(short.scrub("/home/qa/x QA team"), "~/x QA team");
        // Nothing private: unchanged.
        assert_eq!(Private::default().scrub("/Users/zqxuser"), "/Users/zqxuser");
    }

    /// ★ Percent-encoded private values in URLs are scrubbed too: the home
    /// folder, a user name right after an escape, and the Jira email.
    /// Cases come from testdata/sanitize-vectors.json "privateScrub".
    /// (Guard: the encoded forms and the escape word boundary.)
    #[test]
    fn scrub_catches_percent_encoded_private_values() {
        let v: Value =
            serde_json::from_str(include_str!("../../../../testdata/sanitize-vectors.json")).expect("vectors parse");
        let set = &v["privateScrub"];
        let p = Private::new(
            set["home"].as_str(),
            &[set["user"].as_str().unwrap()],
            set["jiraSite"].as_str().unwrap(),
            set["jiraEmail"].as_str().unwrap(),
        );
        let cases = set["cases"].as_array().unwrap();
        assert!(cases.len() >= 4);
        for c in cases {
            let (input, want) = (c["in"].as_str().unwrap(), c["out"].as_str().unwrap());
            assert_eq!(p.scrub(input), want, "{input}");
        }
    }

    #[test]
    fn scrub_value_reaches_every_string_and_recuts_untrusted() {
        let p = private();
        let big = format!("{} zqxuser", "é".repeat(2046));
        let mut v = json!({"a": ["/Users/zqxuser/x"], "b": {"untrusted": big}, "n": 1});
        p.scrub_value(&mut v);
        assert_eq!(v["a"][0], "~/x");
        let u = v["b"]["untrusted"].as_str().unwrap();
        assert!(u.len() <= testmate_core::limits::MCP_UNTRUSTED_MAX_BYTES && !u.contains("zqxuser"));
    }

    /// `mcp::project::tests::project_trims_to_112k_budget` (L-E3 §5): a
    /// result over the budget keeps as many items as fit and says
    /// `truncated`; one that fits is whole; the cap refuses what is left.
    #[test]
    fn project_trims_to_112k_budget() {
        #[derive(Serialize)]
        struct Page {
            items: Vec<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            truncated: Option<bool>,
        }
        let items: Vec<String> = (0..200).map(|i| format!("{i:04}{}", "x".repeat(1996))).collect();
        let make = |k: usize, t: bool| Page {
            items: items[..k].to_vec(),
            truncated: t.then_some(true),
        };
        let out = fit(items.len(), make);
        let size = size_of(&out);
        assert!(size <= MCP_PROJECT_BUDGET_BYTES, "{size}");
        assert_eq!(out.truncated, Some(true));
        assert!(
            size + 2010 > MCP_PROJECT_BUDGET_BYTES,
            "as many as fit: {}",
            out.items.len()
        );
        assert_eq!(out.items[0], items[0]);
        let small = fit(10, make);
        assert_eq!((small.items.len(), small.truncated), (10, None));
        let none = fit(0, make);
        assert!(none.items.is_empty());
        // One item over the budget still comes back alone; finish refuses
        // anything over 128 KB.
        let huge = ["y".repeat(MCP_PROJECT_BUDGET_BYTES + 10)];
        let one = fit(1, |k, t| Page {
            items: huge[..k].to_vec(),
            truncated: t.then_some(true),
        });
        assert_eq!(one.items.len(), 1);
        let too_big = json!({"s": "z".repeat(MCP_RESPONSE_MAX_BYTES / 2)});
        assert!(finish_with(&Private::default(), too_big).is_err());
        assert!(finish_with(&Private::default(), json!({"s": "ok"})).is_ok());
    }
}
