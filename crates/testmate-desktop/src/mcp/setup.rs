//! Setup for AI apps (spec-mcp.md L-E E9, L-D3 FD-25, L-S 10a/10c; P6):
//! the text Settings → AI apps copies for each app, and the `.mcpb` file
//! for Claude Desktop.
//!
//! - Every snippet is the app's own executable, as an absolute path, plus
//!   exactly `--mcp`: no environment, no secret, no other argument (S2).
//!   Claude Code gets `--scope user` (FD-25), so one repository's config
//!   never carries it.
//! - Setup is refused while Testmate runs from a place it won't stay:
//!   App Translocation, a disk image (`/Volumes/…`) or the Downloads
//!   folder. A snippet with that path would break the next time.
//! - The `.mcpb` (MCPB manifest 0.3, the current spec) is a stored zip with
//!   one `manifest.json` that starts the installed app with `--mcp`. It
//!   ships no binary (S7). The release publishes one fixed file per
//!   platform naming the standard install path (`release.yml`). Save .mcpb
//!   in the app names the running app's own path instead (QA P7 F4), so it
//!   works for an install in `~/Applications` or any other lasting place;
//!   at the standard mac path it is byte-for-byte the release file.
//! - Known limit: the MCPB spec expects the program inside the bundle. The
//!   published validator (`@anthropic-ai/mcpb` 2.1.2, pinned in CI) accepts
//!   ours; a later one may not, and a real Claude Desktop install is a
//!   hands-on check. Copy JSON for `claude_desktop_config.json` always works.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Value};

/// `productName` / `mainBinaryName` in `tauri.conf.json` (a test checks).
pub(crate) const PRODUCT: &str = "Testmate QA Evidence";
/// The server name in every snippet and in the `.mcpb`.
pub(crate) const SERVER_KEY: &str = "testmate";

/// The text when setup is refused because of where Testmate runs
/// (`ag.copy.transloc`, shown above the list too).
pub(crate) const REFUSED_TEXT: &str =
    "Copy is off: Testmate is running from Downloads or a disk image. Move it to Applications, then open it again.";
/// `ag.mcpb.nonstd`.
pub(crate) const NONSTD_TEXT: &str = "Testmate can't make this file on this computer. Use Copy JSON.";

/// The AI apps Settings has a setup row for (ChatGPT has none in v1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum App {
    ClaudeDesktop,
    ClaudeCode,
    VsCode,
    Cursor,
    Codex,
    Gemini,
}

impl App {
    #[cfg(test)]
    pub(crate) const ALL: [App; 6] = [
        App::ClaudeDesktop,
        App::ClaudeCode,
        App::VsCode,
        App::Cursor,
        App::Codex,
        App::Gemini,
    ];

    pub(crate) fn parse(s: &str) -> Option<App> {
        Some(match s {
            "claudeDesktop" => App::ClaudeDesktop,
            "claudeCode" => App::ClaudeCode,
            "vscode" => App::VsCode,
            "cursor" => App::Cursor,
            "codex" => App::Codex,
            "gemini" => App::Gemini,
            _ => return None,
        })
    }
}

/// `agents_setup_text` result: the text to paste and where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SetupText {
    pub text: String,
    pub r#where: String,
}

/// A JSON string (also a valid TOML basic string for any path).
fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// `exe` for a POSIX shell inside double quotes (mac); Windows paths
/// can't hold `"`, and cmd and PowerShell take them as they are.
fn shell_quoted(exe: &str, windows: bool) -> String {
    if windows {
        return format!("\"{exe}\"");
    }
    let mut out = String::from("\"");
    for c in exe.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn json_servers(key: &str, exe: &str, vscode: bool) -> String {
    let mut server = json!({"command": exe, "args": [super::CHILD_ARG]});
    if vscode {
        // VS Code's portable entry: every official example lists the tools to
        // make available, `["*"]` = all of them (approvals still apply).
        server = json!({"type": "stdio", "command": exe, "args": [super::CHILD_ARG], "tools": ["*"]});
    }
    serde_json::to_string_pretty(&json!({ key: { SERVER_KEY: server } })).unwrap_or_default()
}

/// A file in the user's home folder as the tester's own system writes it:
/// `~/.cursor/mcp.json` on a Mac, `%USERPROFILE%\.cursor\mcp.json` on
/// Windows (`~` means nothing in Explorer or cmd).
pub(crate) fn home_file(rel: &str, windows: bool) -> String {
    if windows {
        format!("%USERPROFILE%\\{}", rel.replace('/', "\\"))
    } else {
        format!("~/{rel}")
    }
}

/// The setup text for `app`, starting `exe` (absolute) with `--mcp`.
pub(crate) fn setup_text(app: App, exe: &str, windows: bool) -> SetupText {
    let (text, r#where) = match app {
        App::ClaudeDesktop => (
            json_servers("mcpServers", exe, false),
            "claude_desktop_config.json".to_string(),
        ),
        App::ClaudeCode => (
            format!(
                "claude mcp add --scope user {SERVER_KEY} -- {} {}",
                shell_quoted(exe, windows),
                super::CHILD_ARG
            ),
            "a terminal".to_string(),
        ),
        // VS Code's current Copilot setup (QA P7, code.visualstudio.com
        // "MCP configuration"): `mcpServers` in the global Copilot file;
        // profile `mcp.json` with `servers` is the deprecated Local format.
        App::VsCode => (
            json_servers("mcpServers", exe, true),
            home_file(".copilot/mcp-config.json", windows),
        ),
        App::Cursor => (
            json_servers("mcpServers", exe, false),
            home_file(".cursor/mcp.json", windows),
        ),
        App::Codex => (
            format!(
                "[mcp_servers.{SERVER_KEY}]\ncommand = {}\nargs = [{}]\n",
                quoted(exe),
                quoted(super::CHILD_ARG)
            ),
            home_file(".codex/config.toml", windows),
        ),
        App::Gemini => (
            json_servers("mcpServers", exe, false),
            home_file(".gemini/settings.json", windows),
        ),
    };
    SetupText { text, r#where }
}

// ------------------------------------------------------------ install links

/// `encodeURIComponent`: every byte but `A–Z a–z 0–9 - _ . ! ~ * ' ( )`
/// as `%XX`, so a path with spaces, `&` or `#` stays one value.
fn uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The app's own MCP install link for `exe` (value review #4), or `None`
/// for an app without one. The app shows its own install screen first;
/// the config is the same as Copy JSON (`exe` + exactly `--mcp`, S2).
/// - VS Code: `vscode:mcp/install?{encodeURIComponent(JSON)}` with
///   `name` in the JSON (code.visualstudio.com, MCP developer guide).
/// - Cursor: `cursor://anysphere.cursor-deeplink/mcp/install?name=…&config=…`,
///   the config base64 JSON, URL-encoded (Cursor's "MCP install links"
///   page, now at docs.grok.com/build/agents-window/mcp/install-links).
pub(crate) fn install_link(app: App, exe: &str) -> Option<String> {
    use base64::Engine as _;
    match app {
        App::VsCode => {
            let cfg = json!({"name": SERVER_KEY, "type": "stdio", "command": exe, "args": [super::CHILD_ARG]});
            Some(format!("vscode:mcp/install?{}", uri_component(&cfg.to_string())))
        }
        App::Cursor => {
            let cfg = json!({"command": exe, "args": [super::CHILD_ARG]});
            let b64 = base64::engine::general_purpose::STANDARD.encode(cfg.to_string());
            Some(format!(
                "cursor://anysphere.cursor-deeplink/mcp/install?name={SERVER_KEY}&config={}",
                uri_component(&b64)
            ))
        }
        _ => None,
    }
}

// ------------------------------------------------------------ where it runs

/// Compare paths the way the platform does (Windows ignores case).
fn starts_with(path: &Path, prefix: &Path, windows: bool) -> bool {
    if windows {
        let p = path.to_string_lossy().replace('/', "\\").to_lowercase();
        let mut pre = prefix.to_string_lossy().replace('/', "\\").to_lowercase();
        if !pre.ends_with('\\') {
            pre.push('\\');
        }
        p.starts_with(&pre)
    } else {
        path.starts_with(prefix)
    }
}

/// Setup is refused (FD-25, `ag.copy.transloc`): Testmate runs from App
/// Translocation, a disk image (`/Volumes/…` on mac) or the Downloads
/// folder, so the path in a snippet would not last.
pub(crate) fn refused_location(exe: &Path, home: Option<&Path>, mac: bool, windows: bool) -> bool {
    let s = exe.to_string_lossy();
    if mac && (s.contains("/AppTranslocation/") || exe.starts_with("/Volumes")) {
        return true;
    }
    home.is_some_and(|h| starts_with(exe, &h.join("Downloads"), windows))
}

/// The platforms a `.mcpb` exists for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Platform {
    Mac,
    Windows,
}

impl Platform {
    #[cfg(test)]
    pub(crate) const ALL: [Platform; 2] = [Platform::Mac, Platform::Windows];

    /// The platform this build runs on, if it has a `.mcpb`.
    pub(crate) fn current() -> Option<Platform> {
        if cfg!(target_os = "macos") {
            Some(Platform::Mac)
        } else if cfg!(windows) {
            Some(Platform::Windows)
        } else {
            None
        }
    }

    /// The release asset name (`server.json` lists the same URLs).
    pub(crate) fn file_name(self) -> &'static str {
        match self {
            Platform::Mac => "testmate-qa-evidence-macos.mcpb",
            Platform::Windows => "testmate-qa-evidence-windows.mcpb",
        }
    }

    /// The installed executable as the `.mcpb` names it: the mac bundle in
    /// /Applications, or the per-user Windows install (NSIS `currentUser`:
    /// `%LOCALAPPDATA%\<productName>`). `${HOME}` is MCPB's own variable.
    #[cfg(test)]
    pub(crate) fn standard_command(self) -> String {
        match self {
            Platform::Mac => format!("/Applications/{PRODUCT}.app/Contents/MacOS/{PRODUCT}"),
            Platform::Windows => format!("${{HOME}}\\AppData\\Local\\{PRODUCT}\\{PRODUCT}.exe"),
        }
    }

    fn mcpb_platform(self) -> &'static str {
        match self {
            Platform::Mac => "darwin",
            Platform::Windows => "win32",
        }
    }
}

/// Save .mcpb is off (`nonstdPath`): no `.mcpb` for this platform, or
/// Testmate can't name its own program file. Any lasting install works,
/// because the saved file names the running app (QA P7 F4); Downloads and
/// disk images are refused before this (`refused_location`).
pub(crate) fn save_off(exe: Option<&Path>, platform: Option<Platform>) -> bool {
    platform.is_none() || exe.is_none()
}

/// The running executable, canonical (symlinks resolved; on Windows
/// without the `\\?\` prefix `canonicalize` adds).
pub(crate) fn current_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let s = exe.to_string_lossy();
    Some(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => exe,
    })
}

pub(crate) fn home() -> Option<PathBuf> {
    home_from(std::env::var_os("HOME"), std::env::var_os("USERPROFILE"), cfg!(windows))
}

/// The home folder from `HOME` and `USERPROFILE`. On Windows the profile
/// folder comes first: Git Bash and MSYS set `HOME=/c/Users/x`, which no
/// Windows path starts with, so a Downloads check against it would never match.
pub(crate) fn home_from(
    home: Option<std::ffi::OsString>,
    profile: Option<std::ffi::OsString>,
    windows: bool,
) -> Option<PathBuf> {
    let (first, second) = if windows { (profile, home) } else { (home, profile) };
    first
        .filter(|h| h.len() > 1)
        .or(second.filter(|h| h.len() > 1))
        .map(PathBuf::from)
}

/// `translocated` in the AgentsView: setup is refused where Testmate runs.
pub(crate) fn refused_here() -> bool {
    current_exe().is_some_and(|e| refused_location(&e, home().as_deref(), cfg!(target_os = "macos"), cfg!(windows)))
}

/// `nonstdPath` in the AgentsView.
pub(crate) fn nonstd_here() -> bool {
    save_off(current_exe().as_deref(), Platform::current())
}

// ------------------------------------------------------------ .mcpb

/// The release `.mcpb` manifest (MCPB manifest 0.3) for `p`: the
/// standard install path. Built by `write_release_mcpb_files` in
/// `release.yml`, so test-only in the app.
#[cfg(test)]
pub(crate) fn mcpb_manifest(p: Platform) -> Value {
    manifest_for(p, &p.standard_command())
}

/// The `.mcpb` manifest for `p` starting `cmd`.
pub(crate) fn manifest_for(p: Platform, cmd: &str) -> Value {
    let tools: Vec<Value> = testmate_core::mcp::TOOLS
        .iter()
        .map(|t| json!({"name": t.name, "description": t.description}))
        .collect();
    json!({
        "manifest_version": "0.3",
        "name": SERVER_KEY,
        "display_name": PRODUCT,
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Run manual tests with an AI app: list test cases and runs, take screenshots and mark steps. \
                        The tester allows each app and run and confirms every result.",
        "long_description": "Starts the installed Testmate QA Evidence app with --mcp; this file holds no program. \
                             Turn on Settings > AI apps > Let AI apps use Testmate first. Testmate asks you before an \
                             app may use it and before it starts or controls a run; results it sets stay \
                             \"not confirmed\" until you confirm them. Only you send anything to Jira. Text from \
                             pages, APIs or Jira can steer an AI app, and any AI-app tool can send what Testmate \
                             returns elsewhere: use it only with apps you trust.",
        "author": {"name": "RamkumarSelvaganesan", "url": "https://github.com/RamkumarSelvaganesan"},
        "homepage": "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases",
        "support": "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/issues",
        "server": {
            "type": "binary",
            "entry_point": cmd,
            "mcp_config": {"command": cmd, "args": [super::CHILD_ARG]},
        },
        "tools": tools,
        "tools_generated": false,
        "prompts": super::prompts::mcpb_prompts(),
        "prompts_generated": false,
        "keywords": ["testing", "qa", "manual testing", "test evidence", "screenshots"],
        "compatibility": {"platforms": [p.mcpb_platform()]},
    })
}

/// The release `.mcpb` bytes for `p`.
#[cfg(test)]
pub(crate) fn mcpb_bytes(p: Platform) -> Result<Vec<u8>, String> {
    bundle(&mcpb_manifest(p))
}

/// A stored zip with `manifest.json` only, fixed time (1980-01-01), Unix
/// attributes and mode 0644, so every build of one version gives the same
/// bytes on every OS.
fn bundle(manifest: &Value) -> Result<Vec<u8>, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let manifest = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    let opts = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
        .system(zip::System::Unix)
        .unix_permissions(0o644);
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    w.start_file("manifest.json", opts).map_err(|e| e.to_string())?;
    w.write_all(&manifest).map_err(|e| e.to_string())?;
    let out = w.finish().map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// A plain reason for `ag.mcpb.fail`, never an OS string.
fn save_reason(e: &crate::storage::StorageError) -> &'static str {
    use std::io::ErrorKind;
    match e {
        crate::storage::StorageError::Io { source, .. } => match source.kind() {
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "Testmate can't write to that folder",
            ErrorKind::StorageFull => "the disk is full",
            _ => "an unexpected system error",
        },
        _ => "an unexpected system error",
    }
}

/// Write a `.mcpb` for platform `p` starting `exe` to `dest` (the save
/// dialog's choice).
pub(crate) fn save_mcpb_to(dest: &Path, p: Platform, exe: &str) -> Result<(), String> {
    let bytes = bundle(&manifest_for(p, exe)).map_err(|_| "an unexpected system error".to_string())?;
    crate::storage::write_file_atomic(dest, &bytes, true).map_err(|e| save_reason(&e).to_string())
}

// ------------------------------------------------------------ commands

/// `agents_setup_text {app}` → `{text, where}` (FD-25).
#[tauri::command]
pub(crate) fn agents_setup_text(app: String) -> Result<SetupText, String> {
    let app = App::parse(&app).ok_or_else(|| format!("Unknown app: {app}"))?;
    if refused_here() {
        return Err(REFUSED_TEXT.into());
    }
    let exe = current_exe().ok_or_else(|| "Testmate couldn't find its own program file.".to_string())?;
    Ok(setup_text(app, &exe.to_string_lossy(), cfg!(windows)))
}

/// `agents_install_link {app}` (`vscode` | `cursor`): opens the app's own
/// install link for this copy of Testmate. Refused where Copy is (S2,
/// L-S 10c). A failure to open is "it may not be installed".
#[tauri::command]
pub(crate) fn agents_install_link(handle: tauri::AppHandle, app: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let which = App::parse(&app).ok_or_else(|| format!("Unknown app: {app}"))?;
    if refused_here() {
        return Err(REFUSED_TEXT.into());
    }
    let exe = current_exe().ok_or_else(|| "Testmate couldn't find its own program file.".to_string())?;
    let link = install_link(which, &exe.to_string_lossy()).ok_or_else(|| format!("No install link for {app}"))?;
    handle
        .opener()
        .open_url(link, None::<&str>)
        .map_err(|_| "it may not be installed".to_string())
}

/// `agents_save_mcpb` → `{saved}`: the save dialog, then a `.mcpb` that
/// starts this copy of Testmate. Refused where Copy is; a write failure
/// rejects with the `{reason}` of `ag.mcpb.fail`.
#[tauri::command]
pub(crate) async fn agents_save_mcpb(app: tauri::AppHandle) -> Result<Value, String> {
    use tauri_plugin_dialog::DialogExt;
    let platform = Platform::current().ok_or_else(|| NONSTD_TEXT.to_string())?;
    if refused_here() {
        return Err(REFUSED_TEXT.into());
    }
    let exe = current_exe().ok_or_else(|| NONSTD_TEXT.to_string())?;
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Save the Claude Desktop file")
            .set_file_name(platform.file_name())
            .add_filter("Claude Desktop extension", &["mcpb"])
            .blocking_save_file()
    })
    .await
    .map_err(|_| "an unexpected system error".to_string())?;
    let Some(fp) = picked else {
        return Ok(json!({"saved": false}));
    };
    let dest = fp.into_path().map_err(|_| "an unexpected system error".to_string())?;
    save_mcpb_to(&dest, platform, &exe.to_string_lossy())?;
    Ok(json!({"saved": true}))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod claims_tests;
