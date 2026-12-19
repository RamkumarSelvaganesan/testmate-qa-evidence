//! Links, paths and diagnostics: what the app may open, and the logs zip.

use super::*;

// ------------------------------------------------ links, paths, diagnostics

const RELEASES_URL: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/releases";
const TERMS_URL: &str = "https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/blob/main/TERMS.md";

/// Open a browser's own extensions page (the OS cannot open `chrome://` links).
/// Put `text` on the system clipboard (macOS `pbcopy`, Windows `clip`).
fn copy_to_clipboard(text: &str) -> bool {
    use std::io::Write;
    let program = if cfg!(target_os = "macos") {
        "pbcopy"
    } else if cfg!(windows) {
        "clip"
    } else {
        return false;
    };
    let mut cmd = std::process::Command::new(program);
    cmd.stdin(std::process::Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let Ok(mut child) = cmd.spawn() else { return false };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Browsers refuse `chrome://` and `edge://` pages opened by another app, so
/// the address goes on the clipboard and the browser is brought forward; the
/// returned text tells the tester to paste it into a new tab.
fn open_extensions_page(edge: bool) -> AppResult<Option<String>> {
    let (name, app_name, url) = if edge {
        (
            "Edge",
            if cfg!(windows) { "msedge" } else { "Microsoft Edge" },
            "edge://extensions",
        )
    } else {
        (
            "Chrome",
            if cfg!(windows) { "chrome" } else { "Google Chrome" },
            "chrome://extensions",
        )
    };
    let copied = copy_to_clipboard(url);
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.args(["-a", app_name]);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", app_name]);
        c
    } else {
        std::process::Command::new(if edge { "microsoft-edge" } else { "google-chrome" })
    };
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let opened = cmd.status().is_ok_and(|s| s.success());
    let paste = if cfg!(target_os = "macos") {
        "⌘T, then ⌘V and Return"
    } else {
        "Ctrl+T, then Ctrl+V and Enter"
    };
    Ok(Some(match (opened, copied) {
        (true, true) => format!("{name} is open and {url} is copied. Open a new tab ({paste})."),
        (true, false) => format!("{name} is open. Open a new tab and type {url}."),
        (false, true) => format!("Could not open {name}. {url} is copied: open {name}, then a new tab ({paste})."),
        (false, false) => format!("Could not open {name}. Open it and type {url} in a new tab."),
    }))
}

/// `open_link {what, runId?, key?}`: `licences`, `releases`, `extensionHelp`,
/// `chromeExtensions`, `edgeExtensions`, `jiraIssue` (the run's last upload,
/// built from the stored site), `jiraBug` (`key`, a bug on a step: U8 rule).
/// Targets are fixed here; the UI passes only the name (and the key).
#[tauri::command]
pub(crate) fn open_link(
    app: AppHandle,
    what: String,
    run_id: Option<String>,
    key: Option<String>,
) -> AppResult<Option<String>> {
    let url = match what.as_str() {
        "jiraIssue" => jira_issue_url(&app, run_id.as_deref().unwrap_or_default())?,
        "jiraBug" => {
            let site = lock(&app.state::<AppState>()).settings().jira_site.clone();
            jira_bug_url(&site, key.as_deref().unwrap_or_default())?
        }
        "releases" => RELEASES_URL.to_string(),
        "licences" => TERMS_URL.to_string(),
        "chromeExtensions" => return open_extensions_page(false),
        "edgeExtensions" => return open_extensions_page(true),
        "extensionHelp" => {
            // The guide that comes with the installed copy, else the bundled one.
            let installed = extension_dir(&app)?.join("INSTALL.md");
            let guide = if installed.exists() {
                installed
            } else {
                bundled_extension(&app).join("INSTALL.md")
            };
            return app
                .opener()
                .open_path(guide.to_string_lossy(), None::<&str>)
                .map(|()| None)
                .map_err(|e| AppError::Other(format!("{}: {e}", guide.display())));
        }
        other => return Err(AppError::Other(format!("Unknown link {other:?}."))),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map(|()| None)
        .map_err(|e| AppError::Other(e.to_string()))
}

/// `<site>/browse/<key>` of a run's last upload, from the stored site only.
fn jira_issue_url(app: &AppHandle, run_id: &str) -> AppResult<String> {
    let state = app.state::<AppState>();
    let run = lock(&state).load_run(run_id)?;
    let key = run
        .jira_uploads
        .last()
        .map(|u| u.issue_key.clone())
        .ok_or_else(|| AppError::Other("This run has not been uploaded to Jira yet.".into()))?;
    let site = lock(&state).settings().jira_site.clone();
    let site = testmate_core::jira::clean_site(&site).map_err(AppError::Other)?;
    Ok(crate::jira::Client::issue_url(&site, &key))
}

/// `<site>/browse/<key>` for a bug key that follows the U8 rule (trimmed,
/// capitals), on the stored site only.
fn jira_bug_url(site: &str, key: &str) -> AppResult<String> {
    let key = testmate_core::model::normalize_jira_key(key).ok_or(AppError::BadJiraKey)?;
    let site = testmate_core::jira::clean_site(site).map_err(AppError::Other)?;
    Ok(crate::jira::Client::issue_url(&site, &key))
}

/// The folders `open_path` may open: the output folder, the default
/// results folder and the extension folder.
fn openable_roots(app: &AppHandle) -> Vec<PathBuf> {
    let state = app.state::<AppState>();
    let eng = lock(&state);
    let mut v = vec![eng.output_root(), eng.results_dir().to_path_buf()];
    if let Ok(d) = extension_dir(app) {
        v.push(d);
    }
    v
}

/// True when `path` is inside one of `roots` (after resolving `..` and links).
pub(crate) fn inside_roots(path: &std::path::Path, roots: &[PathBuf]) -> bool {
    let Ok(p) = path.canonicalize() else { return false };
    roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|r| p.starts_with(r))
}

/// `open_path {path}`: open a file or folder, only inside the output folder
/// (or the results or extension folder); anything else is refused.
#[tauri::command]
pub(crate) fn open_path(app: AppHandle, path: String) -> AppResult<()> {
    let p = PathBuf::from(&path);
    if !inside_roots(&p, &openable_roots(&app)) {
        return Err(AppError::Other(
            "Only files in the reports folder can be opened.".into(),
        ));
    }
    app.opener()
        .open_path(p.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Other(format!("{path}: {e}")))
}

/// `export_diagnostics`: a zip of logs only (no evidence, no step text) in
/// `<output folder>/Diagnostics`. Returns its path.
#[tauri::command]
pub(crate) async fn export_diagnostics(app: AppHandle) -> AppResult<String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || write_diagnostics(&a))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

fn write_diagnostics(app: &AppHandle) -> AppResult<String> {
    use std::io::Write;
    let state = app.state::<AppState>();
    let report = precheck_report(app);
    let (root, stamp, about, runs) = {
        let eng = lock(&state);
        let now = eng.now();
        let style = eng.style();
        let about = format!(
            "Testmate QA Evidence {}\nOS: {}\nTime: {}\n{}\n",
            env!("CARGO_PKG_VERSION"),
            os_info::get(),
            style.date_time(&now),
            style.zone_line(&now)
        );
        let runs: Vec<String> = eng
            .list_runs()
            .iter()
            .map(|r| {
                format!(
                    "{} · {} · {} steps · {} screenshots · {} reports",
                    r.run_id, r.state, r.steps, r.screenshots, r.reports
                )
            })
            .collect();
        let stamp = testmate_core::timefmt::full(&now).replace([':', ' '], "-");
        (eng.output_root(), stamp, about, runs)
    };
    let hub = app.state::<std::sync::Arc<crate::nm::Hub>>();
    let dir = root.join("Diagnostics");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Other(format!("{}: {e}", dir.display())))?;
    let path = dir.join(format!("testmate-diagnostics-{stamp}.zip"));
    let mut files: Vec<(&str, Vec<u8>)> = vec![
        ("about.txt", about.into_bytes()),
        ("precheck.json", serde_json::to_vec_pretty(&report).unwrap_or_default()),
        ("browser-connection.log", hub.log_lines().join("\n").into_bytes()),
        ("runs.txt", runs.join("\n").into_bytes()),
    ];
    if let Ok(t) = std::fs::read(state.config_dir.join(crate::settings::SETTINGS_FILE)) {
        files.push(("testmate.yml", t));
    }
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in files {
        z.start_file(name, opts).map_err(|e| AppError::Other(e.to_string()))?;
        z.write_all(&body).map_err(|e| AppError::Other(e.to_string()))?;
    }
    let bytes = z.finish().map_err(|e| AppError::Other(e.to_string()))?.into_inner();
    write_file_atomic(&path, &bytes, true)?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_path_stays_inside_the_reports_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Results");
        std::fs::create_dir_all(root.join("2026-12-18/TC-014")).unwrap();
        std::fs::write(root.join("2026-12-18/TC-014/report.pdf"), b"%PDF").unwrap();
        std::fs::write(tmp.path().join("secret.txt"), b"x").unwrap();
        let roots = vec![root.clone()];
        assert!(inside_roots(&root.join("2026-12-18/TC-014/report.pdf"), &roots));
        assert!(inside_roots(&root, &roots));
        assert!(!inside_roots(&tmp.path().join("secret.txt"), &roots));
        assert!(
            !inside_roots(&root.join("../secret.txt"), &roots),
            "no escaping with .."
        );
        assert!(
            !inside_roots(&root.join("missing.pdf"), &roots),
            "only files that exist"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path().join("secret.txt"), root.join("link.txt")).unwrap();
            assert!(
                !inside_roots(&root.join("link.txt"), &roots),
                "no escaping through links"
            );
        }
    }

    /// `open_link {what: "jiraBug", key}`: a U8 key on the stored site.
    #[test]
    fn jira_bug_links_follow_the_key_rule() {
        let site = "https://acme.atlassian.net";
        assert_eq!(
            jira_bug_url(site, " qa-12 ").unwrap(),
            "https://acme.atlassian.net/browse/QA-12"
        );
        for bad in ["", "QA-0", "QA 1", "qa-1/../x", "../QA-1"] {
            assert!(matches!(jira_bug_url(site, bad), Err(AppError::BadJiraKey)), "{bad}");
        }
        assert!(jira_bug_url("", "QA-1").is_err(), "no site");
    }
}
