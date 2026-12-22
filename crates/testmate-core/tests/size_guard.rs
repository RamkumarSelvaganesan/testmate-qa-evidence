//! Keeps the event-log reader to one event decoder. `serde_json::from_value`
//! into an event type, or `json!` values fed to one, builds a second copy of
//! the (large) derived decoder: about 170 KB in the app. Rebuild a line and use
//! the `from_str::<Event>` decoder the reader already has.
//!
//! Test-only code (`#[cfg(test)]` items and `tests` files) may use anything.

#![allow(clippy::unwrap_used)] // test code: a failed unwrap is a failed test

mod support {
    pub mod app_code;
}
use support::app_code;

use std::path::Path;

const TRAPS: [&str; 3] = ["from_value::<EventKind>", "from_value::<Event>", "json!("];

#[test]
fn shipped_event_log_code_has_one_event_decoder() {
    let files = app_code::shipped_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    let eventlog: Vec<_> = files
        .into_iter()
        .filter(|(p, _)| p.ends_with("src/eventlog.rs"))
        .collect();
    assert_eq!(eventlog.len(), 1, "src/eventlog.rs not found");
    assert!(
        eventlog[0].1.contains("fn unknown_event("),
        "the guard no longer reads unknown_event"
    );
    let hits = app_code::trap_hits(&eventlog, &TRAPS);
    assert!(
        hits.is_empty(),
        "second event decoder in shipped code:\n{}",
        hits.join("\n")
    );
}

#[test]
fn guard_reads_code_after_a_test_module_and_skips_only_test_items() {
    let src = r##"
fn a() { let s = "{ not a brace"; let c = '{'; }
#[cfg(test)]
fn only_in_tests() { from_value::<Event>(x) }
#[cfg(test)]
mod tests {
    fn t<'a, 'b>(x: &'a str) -> &'a str { let r = r#"}}"#; from_value::<Event>(r) }
}
#[cfg(test)] use foo::{a, b};
#[cfg(test)]
mod other_tests;
// from_value::<Event> in a comment is not code
fn after_tests() { from_value::<EventKind>(v) }
"##;
    let code = app_code::shipped(src);
    assert_eq!(code.lines().count(), src.lines().count(), "line numbers must stay");
    assert!(code.contains("fn a()"));
    assert!(code.contains("fn after_tests()"));
    assert!(!code.contains("only_in_tests"));
    assert!(!code.contains("mod tests"));
    assert!(!code.contains("other_tests"));
    assert!(!code.contains("use foo"));
    let files = vec![(std::path::PathBuf::from("x.rs"), code)];
    let hits = app_code::trap_hits(&files, &TRAPS);
    assert_eq!(hits, vec!["x.rs:13: from_value::<EventKind>".to_string()]);
}
