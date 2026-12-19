//! The command line on the built binary (F22): exit code, stdout, stderr,
//! and no window. A case that would open the app instead of answering runs
//! into the timeout, is killed, and fails. Every run uses a throwaway HOME,
//! so even a wrong start never touches the tester's own settings.

#![allow(clippy::unwrap_used)] // test code: a failed unwrap is a failed test

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_testmate-desktop");

/// Run the app with `args`; (exit code, stdout, stderr). Panics when the
/// process is still running after 10 s: that means a window opened.
fn run(args: &[&str]) -> (i32, String, String) {
    let home = tempfile::tempdir().unwrap();
    let mut child = Command::new(BIN)
        .args(args)
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{args:?} did not exit: the app opened a window");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (mut out, mut err) = (String::new(), String::new());
    child.stdout.take().unwrap().read_to_string(&mut out).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    (status.code().unwrap_or(-1), out, err)
}

/// ★ F22-1, P2-1, P2-2, F22-3, P2-9: these all opened the app (and never
/// returned in a script) on the old code; now exit 3, usage on stderr.
#[test]
fn unknown_arguments_exit_3_without_a_window() {
    for (args, first) in [
        (&["-v"][..], "Unknown option: -v"),
        (&["--verbose"], "Unknown option: --verbose"),
        (&["--HELP"], "Unknown option: --HELP"),
        (&["--some-tauri-flag"], "Unknown option: --some-tauri-flag"),
        (&[""], "Empty argument (is a variable unset?)."),
        (&["vérifier"], "Unknown command: vérifier"),
        (
            &["team.yml"],
            "Testmate can't open a file from the command line: team.yml.",
        ),
        (
            &["/Users/demo/cases.csv"],
            "Testmate can't open a file from the command line",
        ),
        (&["--config"], "--config needs a file path."),
        (&["--config="], "--config needs a file path."),
        (&["--config", "a.yml", "--config", "b.yml"], "--config is given twice"),
        (&["--config", "team.yml", "-v"], "Unknown option: -v"),
        (&["--config=team.yml", "verify", "x"], "verify must come first."),
        (&["--help", "extra"], "--help must be used on its own."),
        (&["--version", "--json"], "--version must be used on its own."),
        (&["verfy", "/x"], "Unknown command: verfy"),
    ] {
        let (code, out, err) = run(args);
        assert_eq!(code, 3, "{args:?}: {err}");
        assert!(out.is_empty(), "{args:?}: {out}");
        assert!(err.starts_with(first), "{args:?}: {err}");
        assert!(
            err.contains("\nUsage:\n") && err.contains("\nFull path: "),
            "{args:?}: {err}"
        );
    }
}

/// ★ P2-7: an echoed argument can't forge a line on the terminal.
#[test]
fn echoed_argument_is_escaped() {
    let (code, _, err) = run(&["x\nAll 6 files are unchanged\u{1b}[1A"]);
    assert_eq!(code, 3);
    let first = err.lines().next().unwrap();
    assert_eq!(first, "Unknown command: x\\u{a}All 6 files are unchanged\\u{1b}[1A");
    assert!(!err.contains('\u{1b}'));
}

#[test]
fn help_and_version_on_stdout() {
    for h in ["--help", "-h", "help"] {
        let (code, out, err) = run(&[h]);
        assert_eq!((code, err.as_str()), (0, ""), "{h}");
        assert!(
            // Windows lists the wrapper `testmate-verify <folder>` (F22 decision).
            out.contains(if cfg!(windows) {
                "\n  testmate-verify <folder>"
            } else {
                " verify <folder>"
            }) && out.contains(" config check <file>"),
            "{out}"
        );
        assert!(out.contains("\nFull path: '") || cfg!(windows), "{out}");
    }
    let (code, out, _) = run(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("Testmate QA Evidence {}\n", env!("CARGO_PKG_VERSION")));
}

/// ★ F22-4, P2-10: `verify --help` / `--version` / `""` were read as a
/// folder (exit 2 "not a run folder").
#[test]
fn verify_help_version_and_empty() {
    let (code, out, err) = run(&["verify", "--help"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        if cfg!(windows) {
            // Windows names the wrapper (F22 decision).
            out.starts_with("Usage: testmate-verify <run folder>\n")
        } else {
            out.starts_with("Usage: ") && out.contains(" verify <run folder>\n")
        },
        "{out}"
    );
    let (code, out, _) = run(&["verify", "--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Testmate QA Evidence "), "{out}");
    let (code, out, err) = run(&["verify", ""]);
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(err.starts_with("Empty argument"), "{err}");
    let (code, _, err) = run(&["verify"]);
    assert_eq!(code, 3);
    assert!(err.starts_with("verify needs a run folder.\n\nUsage: "), "{err}");
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = run(&["verify", dir.path().to_str().unwrap()]);
    assert_eq!(code, 2, "{err}");
    assert!(err.starts_with("No manifest.json in "), "{err}");
}

/// ★ F22-8: `config check <file>` exits 0 / 1 / 3 without a window.
#[test]
fn config_check_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.yml");
    std::fs::write(&good, "stamp: true\nformatPdf: false\n").unwrap();
    let bad = dir.path().join("bad.yml");
    std::fs::write(&bad, "stamp: true\ncaptureProtection: false\nformatPfd: true\n").unwrap();

    let (code, out, err) = run(&["config", "check", good.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.ends_with("No problems: Testmate uses all 2 settings from this file.\n"),
        "{out}"
    );

    let (code, out, _) = run(&["config", "check", bad.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("Hide Testmate from screenshots and screen sharing") && out.contains("formatPfd"),
        "{out}"
    );
    assert!(
        out.ends_with("2 problems: Testmate uses 1 setting from this file and ignores the rest.\n"),
        "{out}"
    );

    let missing = dir.path().join("nope.yml");
    let (code, out, err) = run(&["config", "check", missing.to_str().unwrap()]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("No file at "), "{err}");

    for args in [&["config"][..], &["config", "check"], &["config", "check", "a", "b"]] {
        let (code, out, err) = run(args);
        assert_eq!((code, out.as_str()), (3, ""), "{args:?}");
        assert!(err.contains(" config check <file>\n"), "{err}");
    }
}
