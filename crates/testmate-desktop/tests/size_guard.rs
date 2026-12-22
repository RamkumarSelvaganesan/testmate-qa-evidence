//! Keeps known binary-size traps out of the app's shipped code. Each one
//! links a second large copy of code the app already has:
//! - `with_guessed_format`, `load_from_memory` and `image::open` link every
//!   image decoder (JPEG alone is about 330 KB); the app only reads PNGs it
//!   wrote, through `export::png_dimensions` and the PNG decoder.
//! - decoding an `Event` in this crate (`from_str::<Event>`, a typed
//!   `serde_json::from_str`, or `from_value`) builds another copy of the event
//!   decoder (about 230 KB); call `testmate_core::eventlog::parse_event`.
//!
//! Test-only code (`#[cfg(test)]` items and `tests` files) may use anything.

#![allow(clippy::unwrap_used)] // test code: a failed unwrap is a failed test

#[path = "../../testmate-core/tests/support/app_code.rs"]
mod app_code;

use std::path::Path;

const TRAPS: [&str; 8] = [
    "with_guessed_format",
    "load_from_memory",
    "image::open(",
    "from_str::<Event>",
    "eventlog::Event>(",
    "eventlog::Event = serde_json::from_",
    "from_value::<Event>",
    "from_value::<EventKind>",
];

#[test]
fn shipped_app_code_avoids_the_known_binary_size_traps() {
    let files = app_code::shipped_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(files.len() > 40, "found too few source files: {}", files.len());
    // The cut sites must be inside what the guard reads, not cut out as test code.
    let session = files.iter().find(|(p, _)| p.ends_with("src/session.rs")).unwrap();
    for site in ["fn preview_of(", "eventlog::parse_event(", "export::png_dimensions("] {
        assert!(
            session.1.contains(site),
            "the guard no longer reads `{site}` in session.rs"
        );
    }
    let hits = app_code::trap_hits(&files, &TRAPS);
    assert!(
        hits.is_empty(),
        "binary-size traps in shipped code:\n{}",
        hits.join("\n")
    );
}
