pub mod commands;
pub mod linux_env;

use commands::AppState;
use launcher_boost::GameBooster;
use launcher_db::Database;
use launcher_downloads::DownloadManager;
use launcher_launch::ProcessTracker;
use launcher_plugins::PluginSandbox;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExitedEvent {
    game_id: String,
    elapsed_seconds: u64,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    linux_env::configure_linux_display_env();

    tauri::Builder::default()
        .setup(|app| {
            let db_path = app
                .path()
                .app_data_dir()
                .map(|d| d.join("atlas.sqlite3"))
                .unwrap_or_else(|_| std::path::PathBuf::from("atlas.sqlite3"));

            let db = Database::open_file(&db_path)
                .or_else(|_| Database::open_in_memory())
                .expect("failed to initialize launcher sqlite database");
            db.seed_demo_if_empty()
                .expect("failed to seed initial demo library");

            let sandbox = PluginSandbox::new().expect("failed to initialize Wasmtime sandbox");

            let db_arc = Arc::new(db);
            let tracker_arc = Arc::new(ProcessTracker::new());
            let booster_arc = Arc::new(GameBooster::new());

            // Lightweight 2s process reaper: commits playtime to SQLite, disengages Game Boost,
            // and notifies the React UI via `atlas://game-exited` whenever a child process closes.
            {
                let db_bg = Arc::clone(&db_arc);
                let tracker_bg = Arc::clone(&tracker_arc);
                let booster_bg = Arc::clone(&booster_arc);
                let app_handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let exited = tracker_bg.poll_exited();
                    for summary in exited {
                        booster_bg.disengage();
                        if summary.elapsed_seconds > 0 {
                            let _ = db_bg
                                .add_playtime_seconds(&summary.game_id, summary.elapsed_seconds);
                        }
                        let _ = app_handle.emit(
                            "atlas://game-exited",
                            GameExitedEvent {
                                game_id: summary.game_id,
                                elapsed_seconds: summary.elapsed_seconds,
                            },
                        );
                    }
                });
            }

            app.manage(AppState {
                db: db_arc,
                tracker: tracker_arc,
                sandbox: Arc::new(sandbox),
                downloads: Arc::new(DownloadManager::new()),
                booster: booster_arc,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_games,
            commands::toggle_favorite,
            commands::set_installed,
            commands::add_playtime_seconds,
            commands::refresh_game_metadata,
            commands::extract_palette_from_art_bytes,
            commands::scan_local_libraries,
            commands::list_sources,
            commands::import_source_manifest_json,
            commands::fetch_source_manifest_url,
            commands::get_boost_status,
            commands::set_boost_enabled,
            commands::engage_game_boost,
            commands::disengage_game_boost,
            commands::start_http_download,
            commands::get_game_launch_config,
            commands::save_game_launch_config,
            commands::launch_game_process,
            commands::stop_game_process,
            commands::safe_uninstall_game,
            commands::enqueue_transfer,
            commands::list_transfers,
            commands::pause_transfer,
            commands::resume_transfer,
            commands::cancel_transfer,
            commands::list_themes,
            commands::get_settings,
            commands::save_settings,
            commands::sanitize_theme_css,
            commands::export_ltheme_bundle,
            commands::import_ltheme_bundle,
            commands::list_plugins,
            commands::verify_plugin_sandbox,
            commands::running_game_ids,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Atlas Launcher");
}

#[cfg(test)]
mod tests {
    #[test]
    fn capability_manifest_has_no_remote_urls_or_wildcards() {
        let cap: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/main.json"))
                .expect("valid capability json");
        assert!(cap.get("remote").is_none(), "remote IPC access is forbidden");
        let windows = cap["windows"].as_array().expect("windows array");
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].as_str(), Some("main"));
    }
}
