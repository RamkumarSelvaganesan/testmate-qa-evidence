//! Testmate QA Evidence desktop app.
//!
//! The UI (in `ui/`) calls the commands in [`commands`]; run logic lives in
//! `testmate_core` and [`session`]. `--selftest` runs the pre-check and a
//! synthetic run with no window and prints a JSON summary.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod clock;
mod commands;
mod export;
mod ext;
mod nm;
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

fn main() {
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
            let (prefs, settings_error) = settings::load(&config_dir.join(settings::SETTINGS_FILE));
            let mut engine = Engine::new(runs, results, Box::new(clock), os_info::get().to_string())
                .with_time_style(probes::system_time_style);
            engine.set_settings(prefs);
            app.manage(AppState {
                engine: Mutex::new(engine),
                clock,
                config_dir,
                settings_error: Mutex::new(settings_error),
                region: Mutex::new(None),
                last_region: Mutex::new(None),
            });
            start_browser_connection(app.handle());
            // No content protection at start: testers must be able to take
            // their own screenshots of Testmate and share their screen. It is
            // switched on only around Testmate's own captures (hide_main).
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::precheck_run,
            commands::precheck_fix,
            commands::precheck_passed,
            commands::import_open,
            commands::samples_open,
            commands::run_start,
            commands::run_resume,
            commands::run_view,
            commands::run_capture,
            commands::run_set_status,
            commands::run_go,
            commands::run_retry,
            commands::run_add_step,
            commands::run_stop,
            commands::run_finish,
            commands::evidence_thumb,
            commands::evidence_remove,
            commands::export_run,
            commands::open_output,
            commands::retest_start,
            commands::window_mode,
            commands::go_home,
            commands::step_edit,
            commands::review_set_status,
            commands::run_reopen,
            commands::step_delete,
            commands::run_delete,
            commands::settings_get,
            commands::settings_set,
            commands::settings_reset,
            commands::pick_folder,
            commands::region_info,
            commands::region_select,
            commands::region_cancel,
            commands::api_status,
            commands::api_calls,
            commands::api_call,
            commands::api_attach,
            commands::browsers_list,
            commands::browser_test,
            commands::browser_disconnect,
            commands::extension_install,
            commands::extension_status,
            commands::open_link,
            commands::open_path,
            commands::export_diagnostics,
        ])
        .run(context());
    if let Err(e) = result {
        eprintln!("Testmate QA Evidence could not start: {e}");
        std::process::exit(1);
    }
}
