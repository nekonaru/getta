//! Getta library entry point.
//!
//! Getta is an original implementation. Nothing in this crate is derived
//! from any other downloader project.

mod analyze;
mod api_server;
mod automation;
mod batch;
mod commands;
mod cookies;
mod direct;
mod features;
mod follows;
mod history;
mod maintenance;
mod models;
mod platform;
mod process;
mod queue;
mod recovery;
mod settings;
mod storage;
mod tools;
mod tray;
mod ytdlp;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

pub struct AppState {
    pub data_dir: PathBuf,
    pub settings: Mutex<settings::AppSettings>,
    pub queue: queue::QueueManager,
    /// Links forwarded by a second instance before the UI mounted.
    pub pending_links: Mutex<Vec<String>>,
    /// Paths already added to the asset scope. Avoids repeating the IPC call
    /// on every history list fetch.
    pub allowed_assets: Mutex<std::collections::HashSet<String>>,
    /// History rows removed during this session, keyed by id. Undo restores
    /// from here so the webview cannot inject an arbitrary path.
    pub removed_history: Mutex<std::collections::HashMap<String, models::HistoryEntry>>,
    /// Serializes read-modify-write cycles on `settings` so a background
    /// automation save cannot overwrite a newer change from the UI.
    pub settings_write: tokio::sync::Mutex<()>,
}

/// Run yt-dlp (required) and FFmpeg (optional). Called once at launch; the
/// UI shows a banner only when yt-dlp is broken.
fn engine_ok(app: &tauri::AppHandle) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return true;
    };
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let data_dir = state.data_dir.clone();

    let check = |path: &std::path::Path, arg: &str| -> bool {
        let mut command = std::process::Command::new(path);
        command
            .arg(arg)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        ytdlp::hide_console_std(&mut command);
        command.status().map(|s| s.success()).unwrap_or(false)
    };

    let ytdlp_ok = ytdlp::locate_ytdlp(settings.ytdlp_path.as_deref(), &data_dir)
        .map(|p| check(&p, "--version"))
        .unwrap_or(false);
    let ffmpeg_ok = ytdlp::locate_ffmpeg(settings.ffmpeg_path.as_deref(), &data_dir)
        .map(|p| check(&p, "-version"))
        .unwrap_or(false);
    if !ffmpeg_ok {
        tracing::warn!("FFmpeg unavailable; yt-dlp progressive formats still work");
    }
    ytdlp_ok
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            // Forward every link from a second instance. Buffer them as well:
            // the UI listener may not be mounted yet, and an emitted event is
            // lost when nobody is listening.
            let urls: Vec<String> = argv
                .iter()
                .filter(|arg| {
                    arg.starts_with("http://")
                        || arg.starts_with("https://")
                        || arg.starts_with("magnet:")
                        || arg.starts_with("p2p:")
                        || arg.starts_with("getta://")
                })
                .cloned()
                .collect();
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut pending) = state.pending_links.lock() {
                    pending.extend(urls.iter().cloned());
                }
            }
            use tauri::Emitter;
            for url in urls {
                let _ = app.emit("deep-link-request", url);
            }
            // Simple CLI verbs from a second instance. `getta <url>` and
            // `getta add <url>` are handled by the URL forwarding above.
            if argv.iter().any(|arg| arg.eq_ignore_ascii_case("pause")) {
                let _ = app.emit("cli-pause", ());
            }
            if argv.iter().any(|arg| arg.eq_ignore_ascii_case("resume")) {
                let _ = app.emit("cli-resume", ());
            }
        }))
                .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    use tauri_plugin_global_shortcut::ShortcutState;
                    if event.state() == ShortcutState::Pressed {
                        use tauri::Emitter;
                        let _ = app.emit("global-download-requested", ());
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![])))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .on_window_event(|window, event| {
            // Optional behavior: hide to tray instead of quitting on X.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let close_to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|state| state.settings.lock().ok().map(|s| s.close_to_tray))
                    .unwrap_or(false);
                if close_to_tray {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .setup(|app| {
            let data_dir = storage::data_dir();
            std::fs::create_dir_all(&data_dir).ok();
            std::fs::create_dir_all(data_dir.join("bin")).ok();
            let settings = settings::load(&data_dir);
            app.manage(AppState {
                data_dir: data_dir.clone(),
                settings: Mutex::new(settings),
                queue: queue::QueueManager::new(data_dir),
                pending_links: Mutex::new(Vec::new()),
                allowed_assets: Mutex::new(std::collections::HashSet::new()),
                removed_history: Mutex::new(std::collections::HashMap::new()),
                settings_write: tokio::sync::Mutex::new(()),
            });
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Getta");
            }
            let language = app
                .try_state::<AppState>()
                .and_then(|state| state.settings.lock().ok().map(|s| s.language.clone()))
                .unwrap_or_else(|| "en".to_string());
            let (show_label, clipboard_label, quit_label) = tray::tray_labels(&language);
            tray::setup(app, &show_label, &clipboard_label, &quit_label)?;

            // Poll followed channels with auto-download enabled in the background.
            let poll_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::follows::poll_auto(poll_app).await;
            });

            // Optional loopback API. The token is generated once and shown
            // in Settings. Nothing is exposed outside 127.0.0.1.
            let api_app = app.handle().clone();
            let (api_enabled, api_token) = app
                .try_state::<AppState>()
                .and_then(|state| {
                    state.settings.lock().ok().map(|s| (s.api_enabled, s.api_token.clone()))
                })
                .unwrap_or((false, String::new()));
            if api_enabled {
                let token = if api_token.trim().is_empty() {
                    let generated = uuid::Uuid::new_v4().to_string();
                    // Persist it so the token shown in Settings matches the
                    // one the server uses, across restarts.
                    if let Some(state) = api_app.try_state::<AppState>() {
                        if let Ok(mut settings) = state.settings.lock() {
                            settings.api_token = generated.clone();
                            let _ = crate::settings::save(&state.data_dir, &settings);
                        }
                    }
                    generated
                } else {
                    api_token
                };
                crate::api_server::start(api_app, token);
            }

            // Poll RSS feeds and the clipboard for new links.
            let rss_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::automation::poll_rss(rss_app).await;
            });
            let clipboard_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::automation::poll_clipboard(clipboard_app).await;
            });

            // Watch a folder for text files containing links.
            let watch_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::automation::poll_watch_folder(watch_app).await;
            });

            // Release scheduled downloads even when the UI is idle.
            let schedule_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    if let Some(state) = schedule_app.try_state::<AppState>() {
                        state.queue.tick_scheduled(&schedule_app);
                    }
                }
            });

            // Verify the engines still run; tell the UI when they do not.
            let check_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let check_app_for_task = check_app.clone();
                let ok = tokio::task::spawn_blocking(move || engine_ok(&check_app_for_task))
                    .await
                    .unwrap_or(true);
                if !ok {
                    use tauri::Emitter;
                    let _ = check_app.emit("engine-broken", ());
                }
            });

            // Register the global fetch shortcut (CmdOrCtrl+Shift+D).
            {
                use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
                match "CmdOrCtrl+Shift+D".parse::<Shortcut>() {
                    Ok(shortcut) => {
                        if let Err(e) = app.global_shortcut().register(shortcut) {
                            tracing::warn!("global shortcut unavailable: {e}");
                        }
                    }
                    Err(e) => tracing::warn!("invalid shortcut: {e}"),
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::analyze_url,
            commands::run_tool,
            commands::start_download,
            commands::pause_download,
            commands::resume_download,
            commands::cancel_download,
            commands::retry_download,
            commands::clear_schedule,
            commands::history_patch,
            commands::batch_rename,
            commands::get_health,
            commands::read_audit,
            commands::export_library_html,
            commands::create_backup,
            commands::restore_backup,
            commands::list_profiles,
            commands::save_profile,
            commands::load_profile,
            commands::history_restore,
            commands::reset_safe_mode,
            commands::create_diagnostic_bundle,
            commands::import_link_file,
            commands::batch_queue_update,
            commands::remove_download,
            commands::clear_finished,
            commands::pause_all,
            commands::resume_all,
            commands::queue_snapshot,
            commands::move_item,
            commands::retry_all_failed,
            commands::move_item_to,
            commands::get_recovery_items,
            commands::restore_recovery,
            commands::dismiss_recovery,
            commands::follow_list,
            commands::follow_add,
            commands::follow_remove,
            commands::follow_set_auto,
            commands::follow_check_now,
            commands::follow_set_interval,
            commands::follow_check_all,
            commands::delete_files,
            commands::get_diagnostics,
            commands::export_queue,
            commands::import_queue,
            commands::get_clipboard_text,
            commands::set_clipboard_text,
            commands::cookie_bucket_check,
            commands::probe_chapters,
            commands::find_duplicates,
            commands::history_list,
            commands::history_clear,
            commands::history_remove,
            commands::export_history_csv,
            commands::export_history_json,
            commands::settings_get,
            commands::settings_update,
            commands::settings_reset,
            commands::take_pending_links,
            commands::import_links_file,
            commands::engine_status,
            commands::engine_install,
            commands::reveal_in_folder,
            commands::open_with_default,
            commands::default_output_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Getta");
}

