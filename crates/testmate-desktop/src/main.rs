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
mod probes;
mod selftest;
mod session;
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
    let (summary, ok) = selftest::run(precheck);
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

fn main() {
    if std::env::args().any(|a| a == "--selftest") {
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
            let engine = Engine::new(runs, results, Box::new(clock), os_info::get().to_string());
            app.manage(AppState {
                engine: Mutex::new(engine),
                clock,
                config_dir,
            });
            if let Some(w) = app.get_webview_window("main") {
                // Belt and braces with hide-before-capture: the OS leaves this
                // window out of screen captures where it supports that (AC-M05.2).
                let _ = w.set_content_protected(true);
            }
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
        ])
        .run(context());
    if let Err(e) = result {
        eprintln!("Testmate QA Evidence could not start: {e}");
        std::process::exit(1);
    }
}
