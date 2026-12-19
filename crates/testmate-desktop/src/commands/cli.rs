//! The command line (F22): one parser for the whole argv, run before any
//! window opens. Only a plain start (no arguments, or `--config <file>`)
//! and macOS's own `-psn_…` open the app; every other argument is a
//! command that answers on the console, or a usage error (exit 3). The
//! browser host start (`chrome-extension://…`) is checked before this, in
//! `main`.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;
use testmate_core::verify::{escaped, SEPARATOR};

use crate::config::{self, Level};

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// Open the app, with an absolute `--config` path when one is given.
    Gui {
        config: Option<PathBuf>,
    },
    Selftest,
    Help,
    Version,
    /// `verify <folder>` / `--verify <folder>`.
    Verify(String),
    /// `verify --help`.
    VerifyHelp,
    /// `config check <file>` (absolute).
    ConfigCheck(PathBuf),
    /// `config --help`, `config check --help`.
    ConfigHelp,
    /// Exit 3: the message, then the usage of `topic` on stderr.
    Usage {
        error: String,
        topic: Topic,
    },
}

/// Which usage a usage error prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Topic {
    All,
    Verify,
    Config,
}

/// Exit code of a usage error.
pub(crate) const USAGE_EXIT: i32 = 3;

/// The longest part of an argument echoed back in an error.
const ECHO_MAX: usize = 60;

fn is_help(a: &str, windows: bool) -> bool {
    matches!(a, "--help" | "-h" | "help") || (windows && a == "/?")
}

fn is_version(a: &str) -> bool {
    matches!(a, "--version" | "-V")
}

/// An argument as it may be echoed: control, bidi and zero-width
/// characters escaped (F22 P2-7, the same rule as Verify's file names),
/// and cut at [`ECHO_MAX`] characters.
pub(crate) fn shown(arg: &str) -> String {
    let e = escaped(arg);
    if e.chars().count() > ECHO_MAX {
        format!("{}…", e.chars().take(ECHO_MAX).collect::<String>())
    } else {
        e
    }
}

/// The error for an argument that has no place where it stands.
fn unexpected(a: &str, windows: bool) -> String {
    if a.is_empty() {
        return "Empty argument (is a variable unset?).".into();
    }
    if is_help(a, windows) || is_version(a) || a == "--selftest" {
        return format!("{} must be used on its own.", shown(a));
    }
    if matches!(a, "verify" | "--verify" | "config") {
        return format!("{} must come first.", shown(a));
    }
    if a.starts_with('-') {
        return format!("Unknown option: {}", shown(a));
    }
    if a.contains(['/', '\\', '.']) {
        return format!(
            "Testmate can't open a file from the command line: {}. Open the app and choose Open test cases; for a team settings file use --config <file>.",
            shown(a)
        );
    }
    format!("Unknown command: {}", shown(a))
}

fn usage_err(error: String, topic: Topic) -> Command {
    Command::Usage { error, topic }
}

fn absolute(p: &str) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| PathBuf::from(p))
}

/// A value that can't be a file path: empty, or an option.
fn no_value(v: &str) -> bool {
    v.trim().is_empty() || v.starts_with('-')
}

/// Parse the whole argv (F22-1, F22-3, P2-1, P2-2). `windows` adds `/?`.
pub(crate) fn parse(args: &[String], windows: bool) -> Command {
    // macOS adds `-psn_<n>` when the app is started from Finder on old systems.
    let rest: Vec<&str> = args
        .iter()
        .skip(1)
        .map(String::as_str)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();
    match rest.as_slice() {
        [] => Command::Gui { config: None },
        [a] if is_help(a, windows) => Command::Help,
        [a] if is_version(a) => Command::Version,
        ["--selftest"] => Command::Selftest,
        [c, more @ ..] if *c == "verify" || *c == "--verify" => verify_args(more, windows),
        ["config", more @ ..] => config_args(more, windows),
        _ => gui_args(&rest, windows),
    }
}

fn verify_args(more: &[&str], windows: bool) -> Command {
    match more {
        [] => usage_err("verify needs a run folder.".into(), Topic::Verify),
        [a] if is_help(a, windows) => Command::VerifyHelp,
        [a] if is_version(a) => Command::Version,
        [a] if a.is_empty() => usage_err(unexpected(a, windows), Topic::Verify),
        [a] if a.starts_with('-') => usage_err(unexpected(a, windows), Topic::Verify),
        [a] => Command::Verify((*a).to_string()),
        [_, extra, ..] => usage_err(
            format!(
                "Unexpected argument: {}. verify takes one folder: put quotes around a name with spaces.",
                shown(extra)
            ),
            Topic::Verify,
        ),
    }
}

fn config_args(more: &[&str], windows: bool) -> Command {
    match more {
        [a] if is_help(a, windows) => Command::ConfigHelp,
        ["check", a] if is_help(a, windows) => Command::ConfigHelp,
        ["check"] => usage_err("config check needs a file.".into(), Topic::Config),
        ["check", a] if no_value(a) => usage_err(unexpected(a, windows), Topic::Config),
        ["check", a] => Command::ConfigCheck(absolute(a)),
        ["check", _, extra, ..] => usage_err(
            format!(
                "Unexpected argument: {}. config check takes one file: put quotes around a name with spaces.",
                shown(extra)
            ),
            Topic::Config,
        ),
        [] => usage_err("config needs a command: config check <file>.".into(), Topic::Config),
        [other, ..] => usage_err(format!("Unknown config command: {}", shown(other)), Topic::Config),
    }
}

/// A plain start: only `--config <file>` / `--config=<file>`, once.
fn gui_args(rest: &[&str], windows: bool) -> Command {
    let mut config: Option<&str> = None;
    let mut i = 0;
    while i < rest.len() {
        let a = rest[i];
        let value = if a == "--config" {
            i += 1;
            rest.get(i).copied().filter(|v| !no_value(v))
        } else if let Some(v) = a.strip_prefix("--config=") {
            Some(v).filter(|v| !no_value(v))
        } else {
            return usage_err(unexpected(a, windows), Topic::All);
        };
        let Some(v) = value else {
            return usage_err("--config needs a file path.".into(), Topic::All);
        };
        if config.is_some() {
            return usage_err(
                "--config is given twice: use one team settings file.".into(),
                Topic::All,
            );
        }
        config = Some(v);
        i += 1;
    }
    Command::Gui {
        config: config.map(absolute),
    }
}

/// The `--config` file of a plain start, for `Prefs::load`.
pub(crate) fn config_path() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    match parse(&args, cfg!(windows)) {
        Command::Gui { config } => config,
        _ => None,
    }
}

// ---------------------------------------------------------------- names and usage

/// The running program's name as a user types it: the executable's file
/// name ("Testmate QA Evidence" in the Mac app, "Testmate QA Evidence.exe"
/// on Windows, `testmate-desktop` in a dev build), quoted when it has spaces.
pub(crate) fn program_name() -> String {
    let name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "testmate-desktop".into());
    quoted(&name)
}

pub(crate) fn quoted(name: &str) -> String {
    if name.contains(' ') {
        format!("\"{name}\"")
    } else {
        name.to_string()
    }
}

/// A path a shell takes as one word when pasted (F22 P2-6): POSIX single
/// quotes with `'` as `'\''`; Windows double quotes (a Windows path can't
/// hold `"`). Hidden characters are escaped, so the line can't be forged.
pub(crate) fn shell_quoted(path: &str, windows: bool) -> String {
    let p = escaped(path);
    if windows {
        // `escaped` doubles `\`; Windows paths keep theirs.
        format!("\"{}\"", p.replace("\\\\", "\\"))
    } else {
        format!("'{}'", p.replace('\'', r"'\''"))
    }
}

/// The "Full path:" line(s) for this program (F22-5, P2-6): one shell-safe
/// line, the Verify wrapper's path on Windows, and a hint when macOS runs
/// the app from a random App Translocation folder.
pub(crate) fn full_path_lines(exe: &Path, windows: bool) -> String {
    let mut out = format!("Full path: {}\n", shell_quoted(&exe.display().to_string(), windows));
    if windows {
        // By string: the Windows layout is tested on every OS.
        let exe = exe.display().to_string();
        let cmd = match exe.rsplit_once(['\\', '/']) {
            Some((dir, _)) => format!("{dir}\\testmate-verify.cmd"),
            None => "testmate-verify.cmd".into(),
        };
        out.push_str(&format!("testmate-verify: {}\n", shell_quoted(&cmd, true)));
    }
    if exe.to_string_lossy().contains("/AppTranslocation/") {
        out.push_str("This path changes at every start: move Testmate QA Evidence to Applications first.\n");
    }
    out
}

fn this_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("testmate-desktop"))
}

/// How to start Verify: Windows has the `testmate-verify` wrapper (it
/// adds `verify`); elsewhere `<program> verify`.
pub(crate) fn verify_command(program: &str, windows: bool) -> String {
    if windows {
        "testmate-verify".into()
    } else {
        format!("{program} verify")
    }
}

const VERIFY_EXITS: &str = "verify exit codes: 0 unchanged, 1 changed, 2 missing or unfinished, 3 usage.";
const CONFIG_EXITS: &str = "config check exit codes: 0 no problems, 1 problems found, 3 usage.";

/// Short usage for `--help` and a usage error.
pub(crate) fn usage() -> String {
    usage_for(&program_name(), &this_exe(), cfg!(windows))
}

pub(crate) fn usage_for(program: &str, exe: &Path, windows: bool) -> String {
    let rows = [
        (program.to_string(), "Open the app"),
        (format!("{program} --config <file>"), "Open the app with team settings"),
        (
            format!("{} <folder>", verify_command(program, windows)),
            "Check an exported run folder",
        ),
        (format!("{program} config check <file>"), "Check a team settings file"),
        (format!("{program} --selftest"), "Self test (prints JSON)"),
        (format!("{program} --help | --version"), ""),
    ];
    let width = rows.iter().map(|(c, _)| c.chars().count()).max().unwrap_or(0) + 3;
    let mut out = format!("Testmate QA Evidence {}\n\nUsage:\n", env!("CARGO_PKG_VERSION"));
    for (cmd, what) in rows {
        let line = if what.is_empty() {
            format!("  {cmd}")
        } else {
            format!("  {cmd:<width$}{what}")
        };
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out.push_str(&format!("\n{VERIFY_EXITS}\n{CONFIG_EXITS}\n"));
    if windows {
        out.push_str("Run config check with the app itself, not testmate-verify.\n");
    }
    out.push('\n');
    out.push_str(&full_path_lines(exe, windows));
    out
}

pub(crate) fn verify_usage_for(program: &str, exe: &Path, windows: bool) -> String {
    format!(
        "Usage: {} <run folder>\n{VERIFY_EXITS}\n{}",
        verify_command(program, windows),
        full_path_lines(exe, windows)
    )
}

pub(crate) fn config_usage_for(program: &str, exe: &Path, windows: bool) -> String {
    format!(
        "Usage: {program} config check <file>\nChecks a team settings file (--config) the way the app reads it.\n{CONFIG_EXITS}\n{}",
        full_path_lines(exe, windows)
    )
}

fn topic_usage(topic: Topic) -> String {
    let (p, exe, w) = (program_name(), this_exe(), cfg!(windows));
    match topic {
        Topic::All => usage_for(&p, &exe, w),
        Topic::Verify => verify_usage_for(&p, &exe, w),
        Topic::Config => config_usage_for(&p, &exe, w),
    }
}

// ---------------------------------------------------------------- running

/// Answer a console command (not `Gui` / `Selftest`) on the process's
/// console and return the exit code.
pub(crate) fn run(cmd: &Command) -> i32 {
    console::attach();
    run_with(cmd, &mut std::io::stdout().lock(), &mut std::io::stderr().lock())
}

/// [`run`] with its streams, for tests.
pub(crate) fn run_with(cmd: &Command, out: &mut impl Write, err: &mut impl Write) -> i32 {
    let code = match cmd {
        Command::Help => {
            let _ = write!(out, "{}", usage());
            0
        }
        Command::Version => {
            let _ = writeln!(out, "Testmate QA Evidence {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Command::VerifyHelp => {
            let _ = write!(out, "{}", topic_usage(Topic::Verify));
            0
        }
        Command::ConfigHelp => {
            let _ = write!(out, "{}", topic_usage(Topic::Config));
            0
        }
        Command::Verify(folder) => super::verify::cli_main(Path::new(folder), out, err),
        Command::ConfigCheck(path) => config_check(path, out, err),
        Command::Usage { error, topic } => {
            let _ = write!(err, "{error}\n\n{}", topic_usage(*topic));
            USAGE_EXIT
        }
        Command::Gui { .. } | Command::Selftest => 0,
    };
    let _ = out.flush();
    let _ = err.flush();
    code
}

/// Print a start-up problem with the team settings file on stderr (F22-2).
pub(crate) fn warn(text: &str) {
    console::attach();
    let _ = writeln!(std::io::stderr().lock(), "{}", escaped(text));
}

// ---------------------------------------------------------------- config check

/// One finding of `config check`.
struct Row {
    state: &'static str,
    line: Option<usize>,
    text: String,
}

fn line_of(f: &config::LevelFile, key: &str) -> Option<usize> {
    match key.split_once('.') {
        Some((parent, k)) if parent == "hotkeys" || parent == config::RUN_KEY => {
            crate::settings::line_of(&f.text, Some(parent), k)
        }
        _ => crate::settings::line_of(&f.text, None, key),
    }
}

fn raw_value<'a>(f: &'a config::LevelFile, key: &str) -> Option<&'a Value> {
    match key.split_once('.') {
        Some((parent, k)) if parent == "hotkeys" || parent == config::RUN_KEY => f.values.get(parent)?.get(k),
        _ => f.values.get(key),
    }
}

fn value_text(v: Option<&Value>) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    shown(&s)
}

/// `config check <file>` (F22-8, P2-3, P2-5): read the file with the app's
/// own reader and merge it with the app's own rules over the default
/// settings, then list every value: used, personal (user-only), unknown or
/// invalid. Rows, a separator, the verdict last. Exit 0 no problems, 1
/// problems (including a file that can't be read).
pub(crate) fn config_check(path: &Path, out: &mut impl Write, err: &mut impl Write) -> i32 {
    let shown_path = shell_quoted(&path.display().to_string(), cfg!(windows));
    let Some(f) = config::read_level(Level::Cli, path) else {
        let _ = writeln!(err, "No file at {shown_path}.");
        return 1;
    };
    let _ = writeln!(out, "Team settings file: {shown_path}\n");
    let mut problems: Vec<Row> = Vec::new();
    let mut used: Vec<Row> = Vec::new();
    let mut notes: Vec<Row> = Vec::new();
    if let Some(e) = &f.error {
        problems.push(Row {
            state: "Error",
            line: None,
            text: escaped(e),
        });
    } else if f.values.is_empty() {
        problems.push(Row {
            state: "Empty",
            line: None,
            text: "The file has no settings.".into(),
        });
    } else {
        let merged = config::merge(&crate::settings::Settings::default(), &[&f]);
        let none = Vec::new();
        let unknown = merged.unknown.get(&f.path).unwrap_or(&none);
        for k in merged.ignored.get(&f.path).unwrap_or(&none) {
            let line = line_of(&f, k);
            if unknown.contains(k) {
                problems.push(Row {
                    state: "Unknown",
                    line,
                    text: format!("{}: not a Testmate setting (check the spelling)", shown(k)),
                });
            } else {
                problems.push(Row {
                    state: "Personal",
                    line,
                    text: format!(
                        "{}: only each tester can change this; the tester's own value is used",
                        config::label(k)
                    ),
                });
            }
        }
        for d in &merged.dropped {
            let why = d.reason.as_deref().unwrap_or("the value isn't valid");
            problems.push(Row {
                state: "Invalid",
                line: d.line,
                text: format!(
                    "{}: {}: {why}",
                    config::label(&d.key),
                    value_text(raw_value(&f, &d.key))
                ),
            });
        }
        let settings = serde_json::to_value(&merged.settings).unwrap_or(Value::Null);
        for k in merged.sources.keys() {
            let mut text = format!("{}: {}", config::label(k), value_text(raw_value(&f, k)));
            if k == "outputDir" {
                if let Some(abs) = settings.get("outputDir").and_then(Value::as_str) {
                    text.push_str(&format!(" (here: {})", shown(abs)));
                }
            }
            used.push(Row {
                state: "OK",
                line: line_of(&f, k),
                text,
            });
        }
        if let Some(Value::Object(run)) = f.values.get(config::RUN_KEY) {
            for k in run.keys().filter(|k| config::RUN_KEYS.contains(&k.as_str())) {
                let key = format!("{}.{k}", config::RUN_KEY);
                if merged.dropped.iter().any(|d| d.key == key) {
                    continue;
                }
                used.push(Row {
                    state: "OK",
                    line: line_of(&f, &key),
                    text: format!("{}: {}", config::label(&key), value_text(raw_value(&f, &key))),
                });
            }
        }
        for (a, kept, key) in &merged.hk_dups {
            notes.push(Row {
                state: "Note",
                line: line_of(&f, &format!("hotkeys.{a}")),
                text: format!(
                    "{} and {} have the same key ({}): {} keeps it",
                    crate::hotkeys::label(a),
                    crate::hotkeys::label(kept),
                    shown(key),
                    crate::hotkeys::label(kept)
                ),
            });
        }
    }
    for rows in [&mut problems, &mut used, &mut notes] {
        rows.sort_by_key(|r| r.line.unwrap_or(usize::MAX));
    }
    for r in problems.iter().chain(&used).chain(&notes) {
        let at = r.line.map(|n| format!("line {n}")).unwrap_or_default();
        let _ = writeln!(out, "  {:<10}{at:<10}{}", r.state, r.text);
    }
    let _ = writeln!(out, "{SEPARATOR}");
    let n = problems.len();
    let settings = |k: usize| if k == 1 { "setting" } else { "settings" };
    let verdict = if n == 0 {
        format!(
            "No problems: Testmate uses all {} {} from this file.",
            used.len(),
            settings(used.len())
        )
    } else if f.error.is_some() || f.values.is_empty() {
        "1 problem: Testmate uses no settings from this file.".to_string()
    } else {
        format!(
            "{n} {}: Testmate uses {} {} from this file and ignores the rest.",
            if n == 1 { "problem" } else { "problems" },
            used.len(),
            settings(used.len())
        )
    };
    let _ = writeln!(out, "{verdict}");
    i32::from(n > 0)
}

/// Windows GUI-subsystem builds have no console: attach to the parent's,
/// but only when stdout has no handle, so redirects and pipes keep working
/// (K-R1 item 4). Declared with `extern "system"`: no new crate.
pub(crate) mod console {
    #[cfg(target_os = "windows")]
    #[allow(unsafe_code)]
    pub(crate) fn attach() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn AttachConsole(pid: u32) -> i32;
        }
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        // SAFETY: plain Win32 calls with constant arguments.
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == -1 {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn attach() {}
}

#[cfg(test)]
mod tests;
