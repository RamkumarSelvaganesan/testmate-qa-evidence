//! Testmate QA Evidence desktop app.
//!
//! The UI (in `ui/`) calls the commands in [`commands`]; run logic lives in
//! `testmate_core` and [`session`]. `--selftest` runs the pre-check and a
//! synthetic run with no window and prints a JSON summary.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod clock;
mod commands;
mod config;
mod export;
mod ext;
mod hotkeys;
mod jira;
mod nm;
mod prefs;
mod probes;
mod selftest;
mod session;
mod settings;
mod storage;

use std::sync::Mutex;

use tauri::Manager;

use crate::clock::SystemClock;
use crate::commands::AppState;
use crate::session::Engine;

fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

/// `--selftest`: build the app without windows (the pre-check needs an app
/// handle), print the probes and the synthetic run, exit 0 or 1.
fn selftest_main() -> i32 {
    let mut ctx = context();
    ctx.config_mut().app.windows.clear();
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .build(ctx);
    let precheck = match built {
        Ok(app) => {
            #[cfg(target_os = "macos")]
            let app = {
                let mut app = app;
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                app
            };
            let report = commands::precheck_report(app.handle());
            serde_json::to_value(&report).ok()
        }
        Err(e) => {
            eprintln!("pre-check skipped: {e}");
            None
        }
    };
    let (summary, ok) = selftest::run(precheck, std::env::current_exe().ok());
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    );
    if ok {
        0
    } else {
        1
    }
}

/// Browser connection (spec I): rotate the secret, serve the host socket,
/// follow the open run, register the host and refresh an older extension copy.
fn start_browser_connection(app: &tauri::AppHandle) {
    let secret_hub = nm::Hub::new().unwrap_or_else(|e| {
        eprintln!("browser connection: {e}");
        let mut s = uuid::Uuid::new_v4().as_bytes().to_vec();
        s.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
        nm::Hub::with_secret(s)
    });
    let hub = std::sync::Arc::new(secret_hub);
    app.manage(hub.clone());
    let data = testmate_nm_host::app_data_dir()
        .or_else(|| app.path().app_local_data_dir().ok())
        .unwrap_or_default();
    nm::start(hub.clone(), data.clone());
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let run = {
                let state = handle.state::<AppState>();
                let eng = state.engine.lock().unwrap_or_else(|p| p.into_inner());
                eng.recording_run()
            };
            hub.sync_run(run);
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        let Ok(home) = handle.path().home_dir() else { return };
        if let Ok(exe) = std::env::current_exe() {
            if let Err(e) = ext::register_host(&home, &data, &exe) {
                eprintln!("browser connection not registered: {e}");
            }
        }
        ext::refresh_at_start(&commands::bundled_extension(&handle), &ext::install_dir(&home));
    });
}

/// `--config <path>`: the highest config level (spec J5).
fn cli_config() -> Option<std::path::PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    let i = args.iter().position(|a| a == "--config")?;
    args.get(i + 1).map(std::path::PathBuf::from)
}

fn main() {
    jira::install_tls();
    let args: Vec<String> = std::env::args().collect();
    // Chrome or Edge starts the registered host (this executable) with the
    // extension origin: relay native messages and exit, no window.
    if testmate_nm_host::started_by_browser(&args) {
        std::process::exit(testmate_nm_host::run_host());
    }
    if args.iter().any(|a| a == "--selftest") {
        std::process::exit(selftest_main());
    }
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| commands::on_shortcut(app, shortcut, event.state()))
                .build(),
        )
        .setup(|app| {
            let paths = app.path();
            let runs = paths.app_local_data_dir()?.join("runs");
            let results = paths.home_dir()?.join("Testmate QA Evidence Results");
            let config_dir = paths.app_config_dir()?;
            let clock = SystemClock::new();
            let data_dir = paths.app_local_data_dir()?;
            let prefs = prefs::Prefs::load(&config_dir, &data_dir, cli_config().as_deref());
            let mut engine = Engine::new(runs, results, Box::new(clock), os_info::get().to_string())
                .with_time_style(probes::system_time_style);
            engine.set_settings(prefs.merged.settings.clone());
            let jira =
                jira::flow::JiraService::new(Box::new(jira::token::Keychain), &data_dir.join(jira::queue::QUEUE_FILE));
            app.manage(AppState {
                engine: Mutex::new(engine),
                clock,
                config_dir,
                prefs: Mutex::new(prefs),
                keys: Mutex::new(prefs::Keys::default()),
                jira: std::sync::Arc::new(jira),
                region: Mutex::new(None),
                last_region: Mutex::new(None),
            });
            start_browser_connection(app.handle());
            prefs::start_hotkeys(app.handle());
            jira::commands::start_retry_loop(app.handle());
            // No content protection at start: testers must be able to take
            // their own screenshots of Testmate and share their screen. It is
            // switched on only around Testmate's own captures (hide_main).
            Ok(())
        })
        // Record ends when the window loses focus (J-R1 item 9).
        .on_window_event(|w, e| {
            if matches!(e, tauri::WindowEvent::Focused(false)) && w.label() == "main" {
                prefs::resume_hotkeys(w.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::precheck_run,
            commands::precheck_fix,
            commands::precheck_passed,
            commands::run::import_open,
            commands::run::samples_open,
            commands::run::run_start,
            commands::run::run_resume,
            commands::run::run_view,
            commands::capture::run_capture,
            commands::run::run_set_status,
            commands::run::run_go,
            commands::run::run_retry,
            commands::run::run_add_step,
            commands::run::run_stop,
            commands::run::run_finish,
            commands::review::evidence_thumb,
            commands::review::evidence_remove,
            commands::review::export_run,
            commands::review::open_output,
            commands::review::retest_start,
            commands::window_mode,
            commands::review::go_home,
            commands::run::step_edit,
            commands::run::review_set_status,
            commands::run::run_reopen,
            commands::run::step_delete,
            commands::run::run_delete,
            prefs::settings_get,
            prefs::settings_set,
            prefs::settings_reset,
            prefs::project_config_trust,
            prefs::hotkey_set,
            prefs::hotkey_suspend,
            prefs::hotkey_alternatives_apply,
            prefs::first_key_check_done,
            prefs::bar_release_focus,
            jira::commands::jira_set_token,
            jira::commands::jira_remove,
            jira::commands::jira_test,
            jira::commands::jira_prepare,
            jira::commands::jira_upload,
            jira::commands::jira_cancel,
            jira::commands::jira_queue,
            jira::commands::jira_queue_remove,
            jira::commands::jira_retry,
            commands::settings::pick_folder,
            commands::region::region_info,
            commands::region::region_select,
            commands::region::region_cancel,
            commands::api::api_status,
            commands::api::api_calls,
            commands::api::api_call,
            commands::api::api_attach,
            commands::api::browsers_list,
            commands::api::browser_test,
            commands::api::browser_disconnect,
            commands::api::extension_install,
            commands::api::extension_status,
            commands::links::open_link,
            commands::links::open_path,
            commands::links::export_diagnostics,
        ])
        .run(context());
    if let Err(e) = result {
        eprintln!("Testmate QA Evidence could not start: {e}");
        std::process::exit(1);
    }
}
