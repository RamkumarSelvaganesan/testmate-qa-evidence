use super::*;

fn args(v: &[&str]) -> Vec<String> {
    std::iter::once("app")
        .chain(v.iter().copied())
        .map(str::to_string)
        .collect()
}

fn mac(v: &[&str]) -> Command {
    parse(&args(v), false)
}

fn usage_error(v: &[&str]) -> String {
    match mac(v) {
        Command::Usage { error, .. } => error,
        other => panic!("{v:?}: expected a usage error, got {other:?}"),
    }
}

/// A `--config` / `config check` path as the parser keeps it: made
/// absolute. `/t/team.yml` stays as it is on Unix; on Windows it is rooted
/// but has no drive, so it gets the current drive (`D:\t\team.yml`).
fn abs(p: &str) -> PathBuf {
    std::path::absolute(p).unwrap()
}

fn answer(cmd: &Command) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with(cmd, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// ★ F22-1, P2-2, P2-9: every argument that opened the app on the old
/// code (an unknown flag, a case variant, an empty word, a file name, a
/// non-ASCII word) is now a usage error with exit 3. Only `-psn_…` and
/// `--config` still open the app.
#[test]
fn unknown_flags_words_and_files_are_usage_errors_f22_1() {
    for (a, want) in [
        ("-v", "Unknown option: -v"),
        ("--verbose", "Unknown option: --verbose"),
        ("--Version", "Unknown option: --Version"),
        ("--HELP", "Unknown option: --HELP"),
        ("-help", "Unknown option: -help"),
        ("--some-tauri-flag", "Unknown option: --some-tauri-flag"),
        (
            "-NSDocumentRevisionsDebugMode",
            "Unknown option: -NSDocumentRevisionsDebugMode",
        ),
        ("", "Empty argument (is a variable unset?)."),
        ("vérifier", "Unknown command: vérifier"),
        ("சரிபார்", "Unknown command: சரிபார்"),
        ("verfy", "Unknown command: verfy"),
        ("Help", "Unknown command: Help"),
        ("/?", "Testmate can't open a file from the command line: /?."),
        ("verify --help", "Unknown command: verify --help"),
    ] {
        let e = usage_error(&[a]);
        assert!(e.starts_with(want), "{a:?}: {e}");
    }
    for f in ["team.yml", "/Users/demo/cases.csv", r"C:\cases\TC.csv"] {
        let e = usage_error(&[f]);
        assert!(
            e.starts_with("Testmate can't open a file from the command line: "),
            "{e}"
        );
        assert!(e.contains("--config <file>"), "{e}");
    }
    // A plain start, Finder's -psn_ and --config still open the app.
    assert_eq!(mac(&[]), Command::Gui { config: None });
    assert_eq!(mac(&["-psn_0_12345"]), Command::Gui { config: None });
    assert_eq!(mac(&["--selftest"]), Command::Selftest);
}

/// ★ P2-1: every argument is checked, not only the first.
#[test]
fn every_argument_is_checked_p2_1() {
    assert_eq!(usage_error(&["--config", "/t/team.yml", "-v"]), "Unknown option: -v");
    assert_eq!(usage_error(&["--help", "extra"]), "--help must be used on its own.");
    assert_eq!(usage_error(&["-h", "verify"]), "-h must be used on its own.");
    assert_eq!(
        usage_error(&["--version", "--json"]),
        "--version must be used on its own."
    );
    assert_eq!(
        usage_error(&["--config", "/t/team.yml", "verify", "x"]),
        "verify must come first."
    );
    assert_eq!(usage_error(&["--selftest", "x"]), "--selftest must be used on its own.");
    assert_eq!(
        mac(&["-psn_0_1", "--config", "/t/team.yml"]),
        Command::Gui {
            config: Some(abs("/t/team.yml"))
        }
    );
}

/// ★ F22-3: `--config FILE` and `--config=FILE` both work; a missing value
/// or a second `--config` is a usage error; a relative path is made
/// absolute (F22-11).
#[test]
fn config_flag_forms_f22_3() {
    let want = Command::Gui {
        config: Some(abs("/t/team.yml")),
    };
    assert_eq!(mac(&["--config", "/t/team.yml"]), want);
    assert_eq!(mac(&["--config=/t/team.yml"]), want);
    for v in [
        &["--config"][..],
        &["--config="],
        &["--config", ""],
        &["--config", "-v"],
        &["--config", "--config=/t/a.yml"],
    ] {
        assert_eq!(usage_error(v), "--config needs a file path.", "{v:?}");
    }
    for v in [
        &["--config", "/t/a.yml", "--config", "/t/b.yml"][..],
        &["--config=/t/a.yml", "--config=/t/b.yml"],
    ] {
        assert!(usage_error(v).starts_with("--config is given twice"), "{v:?}");
    }
    let Command::Gui { config: Some(p) } = mac(&["--config", "team.yml"]) else {
        panic!("a plain start")
    };
    assert!(p.is_absolute() && p.ends_with("team.yml"), "{}", p.display());
    assert_eq!(p, std::env::current_dir().unwrap().join("team.yml"));
}

/// ★ F22-4, P2-10: `verify --help`, `verify --version` and `verify ""`
/// are no longer read as a folder (exit 2 "not a run folder").
#[test]
fn verify_help_version_and_empty_f22_4() {
    assert_eq!(mac(&["verify", "--help"]), Command::VerifyHelp);
    assert_eq!(mac(&["verify", "-h"]), Command::VerifyHelp);
    assert_eq!(mac(&["--verify", "help"]), Command::VerifyHelp);
    assert_eq!(mac(&["verify", "--version"]), Command::Version);
    assert_eq!(usage_error(&["verify", ""]), "Empty argument (is a variable unset?).");
    assert_eq!(usage_error(&["verify", "--json"]), "Unknown option: --json");
    assert_eq!(usage_error(&["verify"]), "verify needs a run folder.");
    assert!(usage_error(&["verify", "a", "b"]).starts_with("Unexpected argument: b."));
    assert_eq!(
        mac(&["verify", "Résultats/TC 1"]),
        Command::Verify("Résultats/TC 1".into())
    );
    assert_eq!(mac(&["--verify", "x"]), Command::Verify("x".into()));
    let (code, out, err) = answer(&Command::VerifyHelp);
    assert_eq!(code, 0);
    // Windows shows the `testmate-verify` wrapper, elsewhere `<program> verify`.
    let verify = verify_command(&program_name(), cfg!(windows));
    assert!(out.starts_with(&format!("Usage: {verify} <run folder>\n")), "{out}");
    assert!(err.is_empty());
    let (code, out, err) = answer(&mac(&["verify"]));
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(err.starts_with("verify needs a run folder.\n\nUsage: "), "{err}");
}

/// ★ P2-8: `/?` is help on Windows (and in the wrapper's pass list).
#[test]
fn slash_question_is_help_on_windows_p2_8() {
    assert_eq!(parse(&args(&["/?"]), true), Command::Help);
    assert_eq!(parse(&args(&["verify", "/?"]), true), Command::VerifyHelp);
    assert!(matches!(parse(&args(&["/?"]), false), Command::Usage { .. }));
    let cmd = include_str!("../../../testmate-verify.cmd");
    assert!(cmd.contains("if \"%first%\"==\"/?\" goto pass\r\n"), "{cmd}");
}

/// The Windows wrapper passes help and version through and adds
/// `verify` otherwise, keeping the exit code.
#[test]
fn the_windows_wrapper_passes_help_and_version_through() {
    let cmd = include_str!("../../../testmate-verify.cmd");
    for a in ["--help", "-h", "help", "--version", "-V", "/?"] {
        assert!(cmd.contains(&format!("\"{a}\" goto pass")), "{a}");
    }
    assert!(cmd.contains("\"%~dp0Testmate QA Evidence.exe\" verify %*"));
    assert!(cmd.contains(":pass\r\nstart \"\" /wait /b \"%~dp0Testmate QA Evidence.exe\" %*"));
    assert_eq!(cmd.matches("exit /b %errorlevel%").count(), 2);
    assert!(
        cmd.starts_with("@echo off\r\nsetlocal\r\n"),
        "CRLF kept, no variable leaks"
    );
}

/// ★ P2-7: an echoed argument can't add a line, move the cursor or
/// reorder letters, and is cut at 60 characters.
#[test]
fn echoed_arguments_are_escaped_p2_7() {
    let e = usage_error(&["x\nAll 6 files are unchanged\u{1b}[2K\u{202e}"]);
    assert!(
        !e.contains('\n') && !e.contains('\u{1b}') && !e.contains('\u{202e}'),
        "{e:?}"
    );
    assert!(e.contains("\\u{a}") && e.contains("\\u{202e}"), "{e}");
    let (_, _, err) = answer(&mac(&["-\r-fake"]));
    assert!(err.starts_with("Unknown option: -\\u{d}-fake\n"), "{err:?}");
    let long = usage_error(&[&"w".repeat(500)]);
    assert!(long.ends_with('…') && long.chars().count() < 100, "{long}");
}

/// ★ F22-5, P2-6: rows use the short program name and fit 80 columns on the
/// Mac; one shell-safe "Full path:" line follows; a translocated app gets
/// the move hint; Windows shows the wrapper's full path.
#[test]
fn usage_has_a_shell_safe_full_path_f22_5() {
    let exe = Path::new("/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence");
    let u = usage_for(&quoted("Testmate QA Evidence"), exe, false);
    assert!(
        u.starts_with("Testmate QA Evidence ") && u.contains("\nUsage:\n"),
        "{u}"
    );
    assert!(u.contains("\n  \"Testmate QA Evidence\" --config <file>"), "{u}");
    assert!(u.contains("\n  \"Testmate QA Evidence\" verify <folder>"), "{u}");
    assert!(u.contains("\n  \"Testmate QA Evidence\" config check <file>"), "{u}");
    assert!(u.ends_with("\nFull path: '/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence'\n"));
    assert!(!u.contains("testmate-desktop"));
    for l in u.lines() {
        assert!(
            l.chars().count() <= 80 || l.starts_with("Full path: "),
            "{l:?} is wider than 80"
        );
    }
    // A quote, `$` and a backtick stay literal inside single quotes.
    assert_eq!(shell_quoted("/A/it's $HOME `x`", false), r"'/A/it'\''s $HOME `x`'");
    let t = full_path_lines(
        Path::new("/private/var/folders/x/T/AppTranslocation/1A/d/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence"),
        false,
    );
    assert!(t.contains("move Testmate QA Evidence to Applications first"), "{t}");
    let w = usage_for(
        &quoted("Testmate QA Evidence.exe"),
        Path::new(r"C:\Users\d\AppData\Local\Testmate QA Evidence\Testmate QA Evidence.exe"),
        true,
    );
    assert!(w.contains("\n  testmate-verify <folder>"), "{w}");
    assert!(
        w.contains(r#"Full path: "C:\Users\d\AppData\Local\Testmate QA Evidence\Testmate QA Evidence.exe""#),
        "{w}"
    );
    assert!(
        w.contains(r#"testmate-verify: "C:\Users\d\AppData\Local\Testmate QA Evidence\testmate-verify.cmd""#),
        "{w}"
    );
    // This (test) program: its own file name.
    let me = std::env::current_exe().unwrap();
    assert!(usage().contains(me.file_name().unwrap().to_str().unwrap()));
}

#[test]
fn help_and_version_answer_on_stdout() {
    for h in ["--help", "-h", "help"] {
        let (code, out, err) = answer(&mac(&[h]));
        assert_eq!(code, 0);
        assert!(out.contains("verify <folder>") && out.contains("--config <file>") && out.contains("--selftest"));
        assert!(out.contains("config check <file>"));
        // CI gate 2 (ci.yml "Confirm --help lists --mcp"): the AI apps entry.
        assert!(
            out.contains(" --mcp ") && out.contains("MCP server for AI apps"),
            "{out}"
        );
        assert!(err.is_empty());
    }
    for v in ["--version", "-V"] {
        let (code, out, _) = answer(&mac(&[v]));
        assert_eq!(code, 0);
        assert_eq!(
            out.trim(),
            format!("Testmate QA Evidence {}", env!("CARGO_PKG_VERSION"))
        );
    }
    let (code, out, err) = answer(&mac(&["verfy", "/x"]));
    assert_eq!(code, 3);
    assert!(out.is_empty());
    assert!(
        err.starts_with("Unknown command: verfy\n\n") && err.contains("Usage:"),
        "{err}"
    );
}

/// ★ F22-8: `config` command forms.
#[test]
fn config_check_forms_f22_8() {
    assert_eq!(
        mac(&["config", "check", "/t/team.yml"]),
        Command::ConfigCheck(abs("/t/team.yml"))
    );
    assert_eq!(mac(&["config", "--help"]), Command::ConfigHelp);
    assert_eq!(mac(&["config", "check", "-h"]), Command::ConfigHelp);
    assert_eq!(usage_error(&["config"]), "config needs a command: config check <file>.");
    assert_eq!(usage_error(&["config", "check"]), "config check needs a file.");
    assert_eq!(
        usage_error(&["config", "check", ""]),
        "Empty argument (is a variable unset?)."
    );
    assert_eq!(usage_error(&["config", "lint", "x"]), "Unknown config command: lint");
    assert!(usage_error(&["config", "check", "a", "b"]).starts_with("Unexpected argument: b."));
    let Command::ConfigCheck(p) = mac(&["config", "check", "team.yml"]) else {
        panic!()
    };
    assert!(p.is_absolute());
    let (code, out, err) = answer(&mac(&["config"]));
    assert_eq!((code, out.as_str()), (3, ""));
    assert!(
        err.contains("Usage: ") && err.contains(" config check <file>\n"),
        "{err}"
    );
}

fn check_file(text: &str) -> (i32, String, String, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("team.yml");
    std::fs::write(&f, text).unwrap();
    let (code, out, err) = answer(&Command::ConfigCheck(f));
    (code, out, err, dir)
}

/// ★ F22-8, P2-5: a clean team file passes; every kind of problem is
/// listed with its line, the verdict is last, exit 1.
#[test]
fn config_check_reports_every_problem_f22_8() {
    let (code, out, err, _d) = check_file("stamp: true\nformatPdf: false\nrun:\n  baseUrl: https://test.example\n");
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("OK        line 1    Date and time stamp on report images: true"),
        "{out}"
    );
    assert!(out.contains("Run setup: Base URL: https://test.example"), "{out}");
    let last = out.lines().last().unwrap();
    assert_eq!(last, "No problems: Testmate uses all 3 settings from this file.");
    assert_eq!(out.lines().rev().nth(1), Some(SEPARATOR));

    let (code, out, _, _d) = check_file(
        "stamp: true\ncaptureProtection: false\nformatPfd: true\noutputDir: /tmp/evidence\nrun:\n  baseURL: x\n  browser: Chrome\n  environment: 5\nhotkeys:\n  capture: CommandOrControl+Shift+F7\n  nope: F9\n",
    );
    assert_eq!(code, 1, "{out}");
    for want in [
        "Personal  line 2    Hide Testmate from screenshots and screen sharing: only each tester can change this",
        "Unknown   line 3    formatPfd: not a Testmate setting",
        "Invalid   line 4    Save reports to: /tmp/evidence: a full path isn't allowed",
        "Unknown   line 6    run.baseURL: not a Testmate setting",
        "Invalid   line 8    Run setup: Environment: 5: it isn't text",
        "Unknown   line 11   hotkeys.nope: not a Testmate setting",
        "OK        line 1    Date and time stamp on report images: true",
        "OK        line 7    Run setup: Browser: Chrome",
        "OK        line 10   Hotkey: ",
    ] {
        assert!(out.contains(want), "missing {want:?} in\n{out}");
    }
    assert!(
        out.find("Personal").unwrap() < out.find("OK ").unwrap(),
        "problems first"
    );
    assert_eq!(
        out.lines().last(),
        Some("6 problems: Testmate uses 3 settings from this file and ignores the rest.")
    );
}

/// ★ F22-8, P2-3: a missing file, YAML errors, a folder, an empty file and
/// a FIFO all exit 1 with a plain message, and never hang.
#[test]
fn config_check_file_problems_f22_8() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope.yml");
    let (code, out, err) = answer(&Command::ConfigCheck(missing.clone()));
    assert_eq!((code, out.as_str()), (1, ""));
    // Quoted to paste into the platform's shell: '...' on Unix, "..." on Windows.
    let quoted = if cfg!(windows) {
        format!("\"{}\"", missing.display())
    } else {
        format!("'{}'", missing.display())
    };
    assert_eq!(err, format!("No file at {quoted}.\n"));

    let (code, out, _, _d) = check_file("stamp: true\nstamp: false\n");
    assert_eq!(code, 1);
    assert!(out.contains("Error") && out.contains("set twice"), "{out}");
    assert!(
        out.ends_with("1 problem: Testmate uses no settings from this file.\n"),
        "{out}"
    );

    let (code, out, _, _d) = check_file("stamp: true\n\tformatPdf: false\n");
    assert_eq!(code, 1);
    assert!(out.contains("line "), "{out}");

    let (code, out, _, _d) = check_file("# only a comment\n");
    assert_eq!(code, 1);
    assert!(out.contains("the file is not a list of settings."), "{out}");

    let (code, out, _, _d) = check_file("  \n");
    assert_eq!(code, 1);
    assert!(out.contains("The file has no settings."), "{out}");

    let (code, out, _) = answer(&Command::ConfigCheck(dir.path().to_path_buf()));
    assert_eq!(code, 1);
    assert!(out.contains("is not a regular file"), "{out}");

    #[cfg(unix)]
    {
        let fifo = dir.path().join("fifo.yml");
        let ok = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(answer(&Command::ConfigCheck(fifo)));
        });
        let (code, out, _) = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("config check on a FIFO must not hang");
        assert_eq!(code, 1);
        assert!(out.contains("is not a regular file"), "{out}");
    }
}
