//! Testmate QA Evidence desktop app.
//!
//! The UI (in `ui/`) calls the commands in [`commands`]; run logic lives in
//! `testmate_core` and [`session`]. `--selftest` runs the pre-check and a
//! synthetic run with no window and prints a JSON summary.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bar_window;
mod capture;
mod clock;
mod commands;
mod config;
mod export;
mod ext;
mod hotkeys;
mod jira;
mod mcp;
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

/// A second launch (F12-2): only one Testmate runs, so two engines never
/// write the same run. The open window comes forward and the new process
/// exits. Console commands (`verify`, `config check`, `--help`) and the
/// browser's host start never get here: they answer and exit before the
/// app is built, so only plain GUI launches pass their argv.
fn on_second_instance(app: &tauri::AppHandle, argv: &[String]) {
    let config = |a: &String| a == "--config" || a.starts_with("--config=");
    if argv.iter().skip(1).any(config) {
        eprintln!("Testmate is already open: the --config of the second launch was not applied. Quit Testmate first to use another settings file.");
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        bar_window::take_focus(app, &w);
    }
}

/// AI apps (section L): the shared dispatcher context and the socket
/// server. The socket exists only while allow is on.
fn start_ai_apps(
    app: &tauri::AppHandle,
    engine: std::sync::Arc<Mutex<Engine>>,
    config_dir: &std::path::Path,
) -> std::sync::Arc<mcp::dispatch::Ctx> {
    let store = mcp::store::Store::load(config_dir);
    let ctx = std::sync::Arc::new(mcp::dispatch::Ctx::new(engine, store));
    let data = mcp::app_data()
        .or_else(|| app.path().app_local_data_dir().ok())
        .unwrap_or_default();
    let server = mcp::server::Server::new(ctx.clone(), data, tauri::async_runtime::handle().inner().clone());
    let weak = std::sync::Arc::downgrade(&server);
    let emitter = app.clone();
    ctx.set_on_change(Box::new(move || {
        if let Some(s) = weak.upgrade() {
            let _ = tauri::Emitter::emit(
                &emitter,
                commands::agents::AG_STATE_EVENT,
                commands::agents::state_payload(&s),
            );
        }
    }));
    // P4: consent prompts, conflicts and Activity go to the UI; an open
    // prompt asks for the tester's attention once (FD-11).
    let em = app.clone();
    let last_prompt = std::sync::Mutex::new(String::new());
    ctx.gate
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .set_emit(std::sync::Arc::new(move |name, v| {
            if name == mcp::consent::CONSENT_EVENT && v["op"] == "open" {
                let id = v["promptId"].as_str().unwrap_or_default().to_string();
                let mut last = last_prompt.lock().unwrap_or_else(|p| p.into_inner());
                if *last != id {
                    *last = id;
                    if let Some(w) = em.get_webview_window("main") {
                        if !w.is_focused().unwrap_or(true) {
                            let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
                        }
                    }
                }
            }
            let _ = tauri::Emitter::emit(&em, name, v);
        }));
    ctx.writes.set_shutter(commands::capture::agent_shutter(app));
    server.start();
    bar_window::set_agent_row(app, ctx.store().data.allow);
    app.manage(commands::agents::Agents::new(server));
    ctx
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // An AI app starts this executable with exactly `--mcp` (L-E3 §1): a
    // JSON-RPC server on stdio, no window. Checked before anything else
    // reads the argv or the environment.
    if args.len() == 2 && args[1] == mcp::CHILD_ARG {
        std::process::exit(mcp::child::main());
    }
    #[cfg(debug_assertions)]
    if args.len() == 2 && args[1] == mcp::TEST_APP_ARG {
        std::process::exit(mcp::server::test_app_main());
    }
    // Chrome or Edge starts the registered host (this executable) with the
    // extension origin (and `--parent-window=…` on Windows): relay native
    // messages and exit, no window. Checked before the argv parser (F22 P2-9).
    if testmate_nm_host::started_by_browser(&args) {
        jira::install_tls();
        std::process::exit(testmate_nm_host::run_host());
    }
    // The whole argv (F22-1): `verify`, `config check`, `--help`, `--version`
    // and any usage error answer on the console and exit, no window, no
    // network. Only a plain start, `--config <file>` and `-psn_…` go on.
    match commands::cli::parse(&args, cfg!(windows)) {
        commands::cli::Command::Gui { .. } => {}
        commands::cli::Command::Selftest => {
            jira::install_tls();
            std::process::exit(selftest_main());
        }
        cmd => std::process::exit(commands::cli::run(&cmd)),
    }
    jira::install_tls();
    // One instance (F12-2): registered first, as the plugin asks.
    let one = tauri_plugin_single_instance::init(|app, argv, _cwd| on_second_instance(app, &argv));
    let builder = tauri::Builder::default().plugin(one);
    // The capture bar becomes a non-activating panel during a run (F06-3).
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());
    let result = builder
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
            let prefs = prefs::Prefs::load(&config_dir, &data_dir, commands::cli::config_path().as_deref());
            // A team settings file that can't be used is said on the terminal too (F22-2).
            if let Some(problem) = prefs.cli_problem() {
                commands::cli::warn(&problem);
            }
            // Live run updates for the UI, from every committed event (L-E3
            // E3). The sender never touches AppState: it runs under the
            // engine lock.
            // The AI app names, for the S-5 look-alike hash in `actor`.
            let agents: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<mcp::dispatch::Ctx>>> = Default::default();
            let names = agents.clone();
            let emitter = app.handle().clone();
            let mut engine = Engine::new(runs, results, Box::new(clock), os_info::get().to_string())
                .with_time_style(probes::system_time_style)
                .with_notify(Box::new(move |c| {
                    let others: Vec<String> = names
                        .get()
                        .map(|ctx| ctx.store().names().into_iter().map(str::to_string).collect())
                        .unwrap_or_default();
                    let others: Vec<&str> = others.iter().map(String::as_str).collect();
                    let _ = tauri::Emitter::emit(&emitter, session::RUN_CHANGED_EVENT, c.payload(&others));
                }));
            engine.set_settings(prefs.merged.settings.clone());
            let engine = std::sync::Arc::new(Mutex::new(engine));
            let _ = agents.set(start_ai_apps(app.handle(), engine.clone(), &config_dir));
            let jira =
                jira::flow::JiraService::new(Box::new(jira::token::Keychain), &data_dir.join(jira::queue::QUEUE_FILE));
            app.manage(AppState {
                engine,
                clock,
                config_dir,
                prefs: Mutex::new(prefs),
                keys: Mutex::new(prefs::Keys::default()),
                jira: std::sync::Arc::new(jira),
                region: Mutex::new(None),
                last_region: Mutex::new(None),
            });
            start_browser_connection(app.handle());
            // `api_calls_list` reads the recording run's calls from the hub.
            if let (Some(ctx), Some(hub)) = (agents.get(), app.try_state::<std::sync::Arc<nm::Hub>>()) {
                ctx.reads.set_hub(hub.inner().clone());
            }
            // Finish exports whose trash moves were cut short (E3, K-R2 item 10).
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppState>();
                commands::lock(&state).recover_exports();
            });
            prefs::start_hotkeys(app.handle());
            jira::commands::start_retry_loop(app.handle());
            // captureProtection (on by default): Testmate's windows are left
            // out of every screenshot and screen share. The main window is
            // already protected from its first paint (tauri.conf.json
            // contentProtected, F21-3); off clears it here. Off: protection is
            // used only around Testmate's own captures (hide_main).
            commands::capture::apply_effective(app.handle());
            Ok(())
        })
        // Record ends when the window loses focus (J-R1 item 9).
        .on_window_event(|w, e| {
            if matches!(e, tauri::WindowEvent::Focused(false)) && w.label() == "main" {
                prefs::resume_hotkeys(w.app_handle());
            }
            // FD-7: Allow waits 1 s after the window becomes active.
            if matches!(e, tauri::WindowEvent::Focused(true)) && w.label() == "main" {
                if let Some(a) = w.app_handle().try_state::<commands::agents::Agents>() {
                    mcp::consent::focus(&a.server.ctx);
                }
            }
            // The bar's place is remembered per monitor layout (F06-12, N4).
            if let tauri::WindowEvent::Moved(at) = e {
                if w.label() == "main" {
                    bar_window::moved(w.app_handle(), *at);
                }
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
            commands::run::run_notice_dismiss,
            commands::run::run_show_folder,
            commands::capture::run_capture,
            commands::capture::protection_override,
            commands::bar_take_focus,
            commands::run::run_set_status,
            commands::run::run_undo_mark,
            commands::run::run_override,
            commands::run::run_go,
            commands::run::run_retry,
            commands::run::run_add_step,
            commands::run::run_stop,
            commands::run::run_finish,
            commands::review::evidence_thumb,
            commands::review::evidence_preview,
            commands::review::evidence_remove,
            commands::review::export_run,
            commands::review::open_output,
            commands::review::retest_start,
            commands::review::retest_info,
            commands::window_mode,
            commands::review::go_home,
            commands::run::step_edit,
            commands::run::review_set_status,
            commands::run::run_reopen,
            commands::run::step_delete,
            commands::run::run_delete,
            commands::run::runs_all,
            commands::api::api_console,
            commands::run::run_setup_defaults,
            commands::run::limits,
            commands::run::draft_save,
            commands::review::evidence_restore,
            commands::review::step_restore,
            commands::review::export_trash_answer,
            commands::verify::verify_run,
            commands::verify::verify_cancel,
            prefs::settings_get,
            prefs::settings_set,
            prefs::settings_reset,
            prefs::project_config_trust,
            prefs::hotkey_set,
            prefs::hotkey_suspend,
            prefs::hotkey_alternatives_apply,
            prefs::hotkey_check,
            prefs::hotkey_retry,
            prefs::notice_action,
            prefs::first_key_check_done,
            prefs::bar_release_focus,
            jira::commands::jira_set_token,
            jira::commands::jira_remove,
            jira::commands::jira_test,
            jira::commands::jira_prepare,
            jira::commands::jira_upload,
            jira::commands::jira_cancel,
            jira::commands::jira_check_close,
            jira::commands::jira_queue,
            jira::commands::jira_queue_remove,
            jira::commands::jira_retry,
            jira::commands::jira_connect,
            jira::commands::jira_token_save,
            jira::commands::jira_token_forget,
            jira::commands::link_types,
            jira::commands::issue_types,
            jira::commands::jira_bug_prepare,
            jira::commands::jira_bug_create,
            jira::commands::jira_bug_search,
            jira::commands::jira_bug_link,
            jira::commands::jira_bug_unlink,
            jira::commands::verify_against_jira,
            commands::settings::pick_folder,
            commands::region::region_info,
            commands::region::region_select,
            commands::region::region_cancel,
            commands::region::region_frame,
            commands::region::region_ready,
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
            commands::agents::agents_get,
            commands::agents::agents_set_allow,
            commands::agents::agents_pause,
            commands::agents::agents_resume,
            commands::agents::agents_app_remove,
            commands::agents::agents_app_undo,
            commands::agents::agents_app_allow,
            commands::agents::agents_ask_again,
            commands::agents::ui_editing,
            commands::agents::ag_consent_answer,
            mcp::jira_tools::ag_jira_opened,
            mcp::setup::agents_setup_text,
            mcp::setup::agents_install_link,
            mcp::setup::agents_save_mcpb,
            commands::review::review_confirm,
            commands::review::review_reject,
            commands::review::review_unreject,
            commands::review::review_confirm_all,
        ])
        .run(context());
    if let Err(e) = result {
        eprintln!("Testmate QA Evidence could not start: {e}");
        std::process::exit(1);
    }
}
