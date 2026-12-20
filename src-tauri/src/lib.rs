pub mod commands;
pub mod linux_env;

use commands::AppState;
use launcher_boost::GameBooster;
use launcher_db::Database;
use launcher_downloads::DownloadManager;
use launcher_launch::ProcessTracker;
use launcher_plugins::PluginSandbox;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExitedEvent {
    game_id: String,
    elapsed_seconds: u64,
}

fn content_type_for_path(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    linux_env::configure_linux_display_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("launcher-asset", |ctx, request| {
            let cache_root = ctx
                .app_handle()
                .path()
                .app_cache_dir()
                .unwrap_or_else(|_| PathBuf::from(".atlas-cache"))
                .join("thumbs");
            let _ = std::fs::create_dir_all(&cache_root);

            let raw_path = request.uri().path().trim_start_matches('/');
            let file_name = raw_path
                .rsplit('/')
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                .collect::<String>();

            let candidate = cache_root.join(&file_name);
            let canon_root = std::fs::canonicalize(&cache_root).ok();
            let canon_file = std::fs::canonicalize(&candidate).ok();

            if let (Some(root), Some(file)) = (canon_root, canon_file) {
                if file.starts_with(&root) && file.is_file() {
                    if let Ok(bytes) = std::fs::read(&file) {
                        return tauri::http::Response::builder()
                            .status(200)
                            .header("Content-Type", content_type_for_path(&file))
                            .header("Cache-Control", "public, max-age=31536000, immutable")
                            .body(bytes)
                            .unwrap_or_else(|_| {
                                tauri::http::Response::builder()
                                    .status(500)
                                    .body(Vec::new())
                                    .unwrap()
                            });
                    }
                }
            }

            tauri::http::Response::builder()
                .status(404)
                .body(b"Asset not found".to_vec())
                .unwrap()
        })
        .setup(|app| {
            let db_path = app
                .path()
                .app_data_dir()
                .map(|d| d.join("atlas.sqlite3"))
                .unwrap_or_else(|_| PathBuf::from("atlas.sqlite3"));

            let db = Database::open_file(&db_path)
                .or_else(|_| Database::open_in_memory())
                .expect("failed to initialize launcher sqlite database");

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

            // Background startup auto-fetch for enabled HTTP(S) JSON source feeds older than 6 hours.
            {
                let db_sync = Arc::clone(&db_arc);
                let app_sync = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(3));
                    let now_secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let stale_cutoff = now_secs - 6 * 3600;
                    if let Ok(sources) = db_sync.list_sources() {
                        let mut any_updated = false;
                        for src in sources {
                            if !src.enabled {
                                continue;
                            }
                            if !(src.manifest_url.starts_with("https://")
                                || src.manifest_url.starts_with("http://"))
                            {
                                continue;
                            }
                            let is_stale = src
                                .last_refreshed_at
                                .map(|ts| ts < stale_cutoff)
                                .unwrap_or(true);
                            if !is_stale && src.item_count > 0 {
                                continue;
                            }
                            match launcher_sources::fetch_manifest_url(&src.manifest_url) {
                                Ok(mut parsed) => {
                                    parsed.source_id = src.id;
                                    if commands::persist_manifest_to_db(
                                        &db_sync,
                                        parsed,
                                        src.manifest_url,
                                    )
                                    .is_ok()
                                    {
                                        any_updated = true;
                                    }
                                }
                                Err(err) => {
                                    let _ = db_sync.set_source_error(&src.id, &err.to_string());
                                }
                            }
                        }
                        if any_updated {
                            let _ = app_sync.emit("atlas://sources-updated", true);
                        }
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
            commands::cache_game_artwork,
            commands::extract_palette_from_art_bytes,
            commands::scan_local_libraries,
            commands::scan_custom_folder,
            commands::add_local_game,
            commands::load_demo_library,
            commands::clear_demo_games,
            commands::list_sources,
            commands::import_source_manifest_json,
            commands::import_source_manifest_file,
            commands::import_source_manifest_files,
            commands::fetch_source_manifest_url,
            commands::fetch_source_manifest_urls,
            commands::refresh_source_feed,
            commands::refresh_all_source_feeds,
            commands::delete_source_feed,
            commands::toggle_source_feed,
            commands::search_source_catalog,
            commands::browse_store_catalog,
            commands::resolve_store_game_artwork,
            commands::match_game_download_options,
            commands::search_steam_store_catalog,
            commands::fetch_steam_featured_catalog,
            commands::fetch_steam_game_details,
            commands::add_catalog_game_to_library,
            commands::get_boost_status,
            commands::set_boost_enabled,
            commands::engage_game_boost,
            commands::disengage_game_boost,
            commands::start_http_download,
            commands::start_torrent_download,
            commands::check_aria2_status,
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
            commands::install_lpkg_plugin,
            commands::verify_plugin_sandbox,
            commands::save_provider_secret,
            commands::get_provider_key_status,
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

    #[test]
    fn csp_locks_script_src_to_self() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("valid tauri conf");
        let csp = conf["app"]["security"]["csp"].as_str().expect("csp string");
        assert!(csp.contains("script-src 'self';"));
        assert!(!csp.contains("unsafe-eval"));
    }
}
