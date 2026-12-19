pub mod commands;
pub mod linux_env;

use commands::AppState;
use launcher_boost::GameBooster;
use launcher_db::Database;
use launcher_downloads::DownloadManager;
use launcher_launch::ProcessTracker;
use launcher_plugins::PluginSandbox;
use std::sync::Arc;
use tauri::Manager;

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

            app.manage(AppState {
                db: Arc::new(db),
                tracker: Arc::new(ProcessTracker::new()),
                sandbox: Arc::new(sandbox),
                downloads: Arc::new(DownloadManager::new()),
                booster: Arc::new(GameBooster::new()),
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
