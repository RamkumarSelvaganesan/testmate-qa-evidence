//! P6 setup tests (spec-mcp.md L-E3 §5 `mcp::setup::tests`, FD-25, E9,
//! L-S 10a/10c). ★ tests check both halves and fail with their named guard
//! removed (proof in `docs/dev/test-plan.md` "Section L").

use std::io::Read;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::*;

const MAC_EXE: &str = "/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence";
const WIN_EXE: &str = r"C:\Users\Jordan Lee\AppData\Local\Testmate QA Evidence\Testmate QA Evidence.exe";

/// The pinned SHA-256 of each `.mcpb` for this version. A version bump or a
/// manifest change moves them on purpose: update them here and in the
/// release notes. The release publishes these exact bytes.
const MCPB_SHA256: [(Platform, &str); 2] = [
    (
        Platform::Mac,
        "a55530b88221fe4707a51cb09440ab5bda8c3db26085bddd6a9abcbf6334d2e4",
    ),
    (
        Platform::Windows,
        "027efc7d2f58b60457987ed556249dfb8fd77c06059ca239a58826eccf3b2c48",
    ),
];

fn sha(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// The command and arguments a snippet starts, read back from its format.
fn launched(app: App, text: &str) -> (String, Vec<String>, Value) {
    let server = |v: &Value, key: &str| v[key][SERVER_KEY].clone();
    match app {
        App::ClaudeCode => {
            // claude mcp add --scope user testmate -- "<exe>" --mcp
            let rest = text
                .strip_prefix("claude mcp add --scope user testmate -- \"")
                .expect(text);
            let (exe, tail) = rest.rsplit_once("\" ").expect(text);
            let exe = exe
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
                .replace("\\$", "$")
                .replace("\\`", "`");
            (exe, tail.split(' ').map(str::to_string).collect(), Value::Null)
        }
        App::Codex => {
            let mut lines = text.lines();
            assert_eq!(lines.next(), Some("[mcp_servers.testmate]"));
            let cmd = lines.next().unwrap().strip_prefix("command = ").unwrap();
            let args = lines.next().unwrap().strip_prefix("args = ").unwrap();
            assert_eq!(lines.next(), None, "{text}");
            let cmd: String = serde_json::from_str(cmd).unwrap();
            let args: Vec<String> = serde_json::from_str(args).unwrap();
            (cmd, args, Value::Null)
        }
        _ => {
            let v: Value = serde_json::from_str(text).unwrap();
            let s = server(&v, "mcpServers");
            let args = s["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string())
                .collect();
            (s["command"].as_str().unwrap().to_string(), args, s)
        }
    }
}

/// FD-25, S2: every snippet starts the absolute exe with exactly `--mcp`,
/// with no `env`, no secret and nothing else; Claude Code is user scope.
#[test]
fn snippet_is_abs_path_and_mcp_no_env() {
    let odd = "/Applications/Odd \"$HOME\" `x` \\ dir/Testmate QA Evidence";
    for (exe, windows) in [(MAC_EXE, false), (WIN_EXE, true), (odd, false)] {
        for app in App::ALL {
            let s = setup_text(app, exe, windows);
            let (cmd, args, server) = launched(app, &s.text);
            assert_eq!(cmd, exe, "{app:?}: {}", s.text);
            assert_eq!(args, vec!["--mcp".to_string()], "{app:?}");
            for banned in ["env", "TESTMATE", "secret", "${"] {
                assert!(!s.text.contains(banned), "{app:?} has {banned}: {}", s.text);
            }
            if let Some(o) = server.as_object() {
                let mut keys: Vec<&str> = o.keys().map(String::as_str).collect();
                keys.sort_unstable();
                let want: &[&str] = if app == App::VsCode {
                    &["args", "command", "tools", "type"]
                } else {
                    &["args", "command"]
                };
                assert_eq!(keys, want, "{app:?}");
                if app == App::VsCode {
                    // QA P7 Q2-2: VS Code's portable entry lists the tools to offer.
                    assert_eq!(o["tools"], serde_json::json!(["*"]));
                }
            }
            assert!(!s.r#where.is_empty());
        }
    }
    assert!(setup_text(App::ClaudeCode, MAC_EXE, false)
        .text
        .contains("--scope user"));
    assert_eq!(
        setup_text(App::VsCode, MAC_EXE, false)
            .text
            .matches("\"stdio\"")
            .count(),
        1
    );
    assert_eq!(App::parse("chatgpt"), None);
    assert!(App::ALL.iter().all(|a| {
        let id = match a {
            App::ClaudeDesktop => "claudeDesktop",
            App::ClaudeCode => "claudeCode",
            App::VsCode => "vscode",
            App::Cursor => "cursor",
            App::Codex => "codex",
            App::Gemini => "gemini",
        };
        App::parse(id) == Some(*a)
    }));
}

/// ★ QA P7 Q2-7: the file each app reads is named the way the tester's own
/// system writes it: `~/…` on a Mac, `%USERPROFILE%\…` with backslashes on
/// Windows (`~` means nothing in Explorer or cmd). (Guard: `home_file`.)
#[test]
fn where_names_the_file_in_the_platform_s_own_form() {
    for app in [App::VsCode, App::Cursor, App::Codex, App::Gemini] {
        let mac = setup_text(app, MAC_EXE, false).r#where;
        let win = setup_text(app, WIN_EXE, true).r#where;
        assert!(mac.starts_with("~/") && !mac.contains('\\'), "{app:?}: {mac}");
        assert!(
            win.starts_with("%USERPROFILE%\\.") && !win.contains(['~', '/']),
            "{app:?}: {win}"
        );
        assert_eq!(win.replace("%USERPROFILE%\\", "~/").replace('\\', "/"), mac, "{app:?}");
    }
    assert_eq!(
        setup_text(App::VsCode, WIN_EXE, true).r#where,
        r"%USERPROFILE%\.copilot\mcp-config.json"
    );
    for app in [App::ClaudeDesktop, App::ClaudeCode] {
        assert_eq!(
            setup_text(app, WIN_EXE, true).r#where,
            setup_text(app, MAC_EXE, false).r#where
        );
    }
}

/// ★ QA P7 Q2-8: on Windows the profile folder comes before `HOME`, so a
/// Git Bash `HOME=/c/Users/x` doesn't hide a Downloads launch; on a Mac
/// `HOME` comes first. Empty or one-character values are skipped. (Guard:
/// the Windows order in `home_from`.)
#[test]
fn home_on_windows_is_the_profile_folder_even_with_a_git_bash_home() {
    use std::ffi::OsString;
    let git_bash = Some(OsString::from("/c/Users/Jordan Lee"));
    let profile = Some(OsString::from(r"C:\Users\Jordan Lee"));
    let home = home_from(git_bash.clone(), profile.clone(), true).unwrap();
    assert_eq!(home, Path::new(r"C:\Users\Jordan Lee"));
    let exe = Path::new(r"C:\Users\Jordan Lee\Downloads\Testmate QA Evidence.exe");
    assert!(refused_location(exe, Some(&home), false, true));
    assert_eq!(
        home_from(Some(OsString::from("/Users/jordan")), profile.clone(), false).unwrap(),
        Path::new("/Users/jordan")
    );
    assert_eq!(
        home_from(git_bash.clone(), Some(OsString::from("")), true).unwrap(),
        Path::new("/c/Users/Jordan Lee")
    );
    assert_eq!(home_from(Some(OsString::from("/")), None, false), None);
}

/// ★ FD-25: setup is refused while Testmate runs from App Translocation, a
/// disk image or Downloads. Positive half: the usual installs (and a
/// folder whose name only starts like Downloads) are not refused, and the
/// command gives the text from where the tests run. (Guard: the checks in
/// `refused_location`.)
#[test]
fn setup_refused_from_downloads_or_a_disk_image() {
    let mac_home = Path::new("/Users/jordan");
    let win_home = Path::new(r"C:\Users\Jordan Lee");
    for exe in [
        "/private/var/folders/x1/T/AppTranslocation/5B1C/d/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
        "/Volumes/Testmate QA Evidence/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
        "/Users/jordan/Downloads/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
    ] {
        assert!(refused_location(Path::new(exe), Some(mac_home), true, false), "{exe}");
    }
    for exe in [
        r"C:\Users\Jordan Lee\Downloads\Testmate QA Evidence.exe",
        r"c:\users\jordan lee\downloads\x\Testmate QA Evidence.exe",
    ] {
        assert!(refused_location(Path::new(exe), Some(win_home), false, true), "{exe}");
    }
    for exe in [
        MAC_EXE,
        "/Users/jordan/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
    ] {
        assert!(!refused_location(Path::new(exe), Some(mac_home), true, false), "{exe}");
    }
    for exe in [
        WIN_EXE,
        r"C:\Program Files\Testmate QA Evidence\Testmate QA Evidence.exe",
        r"C:\Users\Jordan Lee\DownloadsArchive\Testmate QA Evidence.exe",
    ] {
        assert!(!refused_location(Path::new(exe), Some(win_home), false, true), "{exe}");
    }
    // Where the tests run is not refused: the command answers with text.
    let out = agents_setup_text("claudeCode".into()).unwrap();
    assert!(out.text.starts_with("claude mcp add --scope user testmate -- \"") && out.text.ends_with(" --mcp"));
    assert_eq!(agents_setup_text("chatgpt".into()).unwrap_err(), "Unknown app: chatgpt");
}

/// ★ QA P7 F4: Save .mcpb works for any lasting install (the owner's
/// `~/Applications`, Program Files): the saved file starts the running
/// app, is a valid MCPB 0.3 bundle, and at the standard mac path is the
/// release file byte for byte. It is off only with no `.mcpb` platform or
/// no program path.
#[test]
fn save_mcpb_names_the_running_app() {
    let mac = Some(Platform::Mac);
    let user_apps = "/Users/jordan/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence";
    for exe in [MAC_EXE, user_apps] {
        assert!(!save_off(Some(Path::new(exe)), mac), "{exe}");
    }
    assert!(!save_off(
        Some(Path::new(
            r"C:\Program Files\Testmate QA Evidence\Testmate QA Evidence.exe"
        )),
        Some(Platform::Windows)
    ));
    assert!(save_off(None, mac));
    assert!(save_off(Some(Path::new("/opt/testmate")), None));
    let (schemas, idx) = manifest_schema();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("Testmate.mcpb");
    save_mcpb_to(&dest, Platform::Mac, user_apps).unwrap();
    let (names, m, _) = unzip(&std::fs::read(&dest).unwrap());
    assert_eq!(names, vec!["manifest.json".to_string()]);
    schemas.validate(&m, idx).unwrap_or_else(|e| panic!("{e:#}"));
    assert_eq!(m["server"]["mcp_config"]["command"], user_apps);
    assert_eq!(m["server"]["entry_point"], user_apps);
    assert_eq!(m["server"]["mcp_config"]["args"], serde_json::json!(["--mcp"]));
    save_mcpb_to(&dest, Platform::Mac, MAC_EXE).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), mcpb_bytes(Platform::Mac).unwrap());
}

/// The names the `.mcpb` paths are built from are the bundle's.
#[test]
fn product_names_match_tauri_conf() {
    let conf: Value = serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
    assert_eq!(conf["productName"], PRODUCT);
    assert_eq!(conf["mainBinaryName"], PRODUCT);
    assert_eq!(conf["bundle"]["windows"]["nsis"]["installMode"], "currentUser");
    assert_eq!(Platform::Mac.standard_command(), MAC_EXE);
}

fn manifest_schema() -> (boon::Schemas, boon::SchemaIndex) {
    let path = format!(
        "{}/../../testdata/mcpb-schema/mcpb-manifest-v0.3.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut c = boon::Compiler::new();
    let mut s = boon::Schemas::new();
    c.add_resource("urn:mcpb:manifest", doc).unwrap();
    let i = c.compile("urn:mcpb:manifest", &mut s).unwrap();
    (s, i)
}

/// The one file in a `.mcpb`, and its compression.
fn unzip(bytes: &[u8]) -> (Vec<String>, Value, zip::CompressionMethod) {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    let mut f = z.by_name("manifest.json").unwrap();
    let method = f.compression();
    let mut text = String::new();
    f.read_to_string(&mut text).unwrap();
    (names, serde_json::from_str(&text).unwrap(), method)
}

/// L-S 10a: each `.mcpb` is a valid bundle by the current MCPB manifest
/// schema (0.3), holds only `manifest.json` (no program, S7), starts the
/// standard install path with exactly `--mcp` and no env, and lists the
/// same tools and prompts as the server. The schema really checks.
#[test]
fn mcpb_matches_the_official_manifest_schema() {
    let (schemas, idx) = manifest_schema();
    for p in Platform::ALL {
        let bytes = mcpb_bytes(p).unwrap();
        let (names, m, method) = unzip(&bytes);
        assert_eq!(names, vec!["manifest.json".to_string()], "{p:?}");
        assert_eq!(method, zip::CompressionMethod::Stored);
        assert_eq!(m, mcpb_manifest(p));
        schemas.validate(&m, idx).unwrap_or_else(|e| panic!("{p:?}: {e:#}"));
        let cfg = &m["server"]["mcp_config"];
        assert_eq!(cfg["command"], p.standard_command());
        assert_eq!(cfg["args"], serde_json::json!(["--mcp"]));
        assert!(cfg.get("env").is_none() && cfg.get("platform_overrides").is_none());
        assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
        let tools: Vec<&str> = m["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        let want: Vec<&str> = testmate_core::mcp::TOOLS.iter().map(|t| t.name).collect();
        assert_eq!(tools, want);
        assert_eq!(m["prompts"].as_array().unwrap().len(), 2);
        let text = m.to_string();
        for banned in ["secret", "TESTMATE_", "/Users/", "jordan"] {
            assert!(!text.contains(banned), "{banned}");
        }
    }
    let mut bad = mcpb_manifest(Platform::Mac);
    bad["server"]["type"] = "exe".into();
    assert!(schemas.validate(&bad, idx).is_err());
    let mut bad = mcpb_manifest(Platform::Mac);
    bad.as_object_mut().unwrap().remove("author");
    assert!(schemas.validate(&bad, idx).is_err());
}

/// E9: the same bytes every time (fixed time, order and attributes), and
/// the pinned SHA-256 the release publishes.
#[test]
fn mcpb_is_deterministic() {
    for (p, want) in MCPB_SHA256 {
        let a = mcpb_bytes(p).unwrap();
        assert_eq!(a, mcpb_bytes(p).unwrap(), "{p:?}");
        assert_eq!(
            sha(&a),
            want,
            "{p:?} .mcpb for version {} changed: if on purpose, pin the new SHA-256",
            env!("CARGO_PKG_VERSION")
        );
    }
    assert_ne!(
        mcpb_bytes(Platform::Mac).unwrap(),
        mcpb_bytes(Platform::Windows).unwrap()
    );
}

/// Saving at the standard path writes exactly the pinned file; a folder it can't write to gives
/// a plain reason, never an OS string or a path.
#[test]
fn save_writes_the_fixed_file_and_plain_reasons() {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("Testmate.mcpb");
    std::fs::write(&dest, b"old").unwrap();
    save_mcpb_to(&dest, Platform::Mac, MAC_EXE).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), mcpb_bytes(Platform::Mac).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ro = dir.path().join("ro");
        std::fs::create_dir(&ro).unwrap();
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
        let e = save_mcpb_to(&ro.join("x.mcpb"), Platform::Mac, MAC_EXE).unwrap_err();
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(e, "Testmate can't write to that folder");
    }
}

/// Release only (`release.yml`): write both `.mcpb` files to
/// `$TESTMATE_MCPB_OUT`. `cargo test -p testmate-desktop --release
/// write_release_mcpb_files -- --ignored`.
#[test]
#[ignore = "release.yml writes the .mcpb assets with it"]
fn write_release_mcpb_files() {
    let out = std::env::var_os("TESTMATE_MCPB_OUT").expect("TESTMATE_MCPB_OUT");
    let out = Path::new(&out);
    std::fs::create_dir_all(out).unwrap();
    for (p, want) in MCPB_SHA256 {
        let bytes = mcpb_bytes(p).unwrap();
        assert_eq!(sha(&bytes), want, "{p:?}: pin first (mcpb_is_deterministic)");
        std::fs::write(out.join(p.file_name()), bytes).unwrap();
    }
}

/// Percent-decoding, the way the app reading the link does.
fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// ★ Value review #4: the VS Code and Cursor install links carry exactly
/// the Copy JSON server (the absolute path + `--mcp`, no env, S2), and a
/// path with spaces, `&`, `#`, `%`, `+`, quotes or non-ASCII letters stays
/// one value. Negative halves: no raw separator in the value, and no link
/// for an app without one. (Guard: `uri_component`; with the JSON put in
/// as it is, the path's `&`/`#` split the link and the check fails.)
#[test]
fn install_links_carry_the_copy_json_server_and_nothing_else() {
    use base64::Engine as _;
    let odd = "/Users/Jo Lee & Co #2/100% done+ \"q\" é/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence";
    for exe in [MAC_EXE, WIN_EXE, odd] {
        let vs = install_link(App::VsCode, exe).unwrap();
        let q = vs.strip_prefix("vscode:mcp/install?").unwrap();
        assert!(!q.contains(['&', '#', ' ', '"', '+']), "{vs}");
        let v: Value = serde_json::from_str(&pct_decode(q)).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"name": "testmate", "type": "stdio", "command": exe, "args": ["--mcp"]})
        );

        let cu = install_link(App::Cursor, exe).unwrap();
        let q = cu
            .strip_prefix("cursor://anysphere.cursor-deeplink/mcp/install?")
            .unwrap();
        let parts: Vec<&str> = q.split('&').collect();
        assert_eq!(parts.len(), 2, "{cu}");
        assert_eq!(parts[0], "name=testmate");
        let cfg = parts[1].strip_prefix("config=").unwrap();
        assert!(!cfg.contains(['+', '/', '=']), "{cu}");
        let json = base64::engine::general_purpose::STANDARD
            .decode(pct_decode(cfg))
            .unwrap();
        let v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v, serde_json::json!({"command": exe, "args": ["--mcp"]}));
        // The same server Copy JSON gives for Cursor.
        let copy: Value = serde_json::from_str(&setup_text(App::Cursor, exe, false).text).unwrap();
        assert_eq!(copy["mcpServers"]["testmate"], v);
    }
    for app in [App::ClaudeDesktop, App::ClaudeCode, App::Codex, App::Gemini] {
        assert_eq!(install_link(app, MAC_EXE), None);
    }
}
