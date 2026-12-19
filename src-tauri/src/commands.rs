use launcher_boost::{BoostState, GameBooster};
use launcher_db::{Database, GameLaunchConfig};
use launcher_domain::{AppSettings, Game, GamePalette, SanitizedCss, SourceFeed, ThemeManifest};
use launcher_downloads::{
    DownloadManager, TransferProtocol, TransferRequest, TransferSnapshot, TransferState,
};
use launcher_launch::runner::{build_launch_spec, RunnerKind};
use launcher_launch::storage::safe_uninstall_game_dir;
use launcher_launch::ProcessTracker;
use launcher_metadata::providers::MetadataPatch;
use launcher_plugins::{PluginManifest, PluginSandbox};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub tracker: Arc<ProcessTracker>,
    pub sandbox: Arc<PluginSandbox>,
    pub downloads: Arc<DownloadManager>,
    pub booster: Arc<GameBooster>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryScanReport {
    pub discovered: usize,
    pub games: Vec<Game>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceImportReport {
    pub source: SourceFeed,
    pub unified_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedThemeResult {
    pub manifest: ThemeManifest,
    pub sanitized_css: SanitizedCss,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxSelfTestReport {
    pub wasm_result: i32,
    pub infinite_loop_trapped: bool,
}

#[tauri::command]
pub fn list_games(state: State<'_, AppState>) -> Result<Vec<Game>, String> {
    state.db.list_games().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_favorite(state: State<'_, AppState>, game_id: String) -> Result<bool, String> {
    state.db.toggle_favorite(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_installed(
    state: State<'_, AppState>,
    game_id: String,
    installed: bool,
) -> Result<(), String> {
    state
        .db
        .set_installed(&game_id, installed)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_playtime_seconds(
    state: State<'_, AppState>,
    game_id: String,
    delta_seconds: u64,
) -> Result<u64, String> {
    state
        .db
        .add_playtime_seconds(&game_id, delta_seconds)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn refresh_game_metadata(state: State<'_, AppState>, game_id: String) -> Result<Game, String> {
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let game = games
        .into_iter()
        .find(|g| g.id == game_id)
        .ok_or_else(|| format!("game '{game_id}' not found"))?;

    let mut patches: Vec<MetadataPatch> = Vec::new();
    if let Some(app_id) = game.steam_app_id {
        if let Ok(steam_patch) = launcher_metadata::fetch_steam_appdetails(app_id) {
            patches.push(steam_patch);
        }
        if let Ok(tier) = launcher_metadata::fetch_protondb_tier(app_id) {
            patches.push(MetadataPatch {
                proton_tier: Some(tier),
                ..Default::default()
            });
        }
    }

    let merged = launcher_metadata::merge_metadata_waterfall(&game, &patches, None);
    state
        .db
        .upsert_game(&merged, 0)
        .map_err(|e| e.to_string())?;
    Ok(merged)
}

#[tauri::command]
pub fn extract_palette_from_art_bytes(bytes: Vec<u8>) -> Result<GamePalette, String> {
    launcher_metadata::extract_palette_from_image_bytes(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn scan_local_libraries(state: State<'_, AppState>) -> Result<LibraryScanReport, String> {
    let found = launcher_importers::scan_system_libraries();
    let discovered = found.len();
    for (idx, item) in found.into_iter().enumerate() {
        let game = item.into_canonical_game();
        state
            .db
            .upsert_game(&game, 100 + idx as i64)
            .map_err(|e| e.to_string())?;
    }
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    Ok(LibraryScanReport { discovered, games })
}

#[tauri::command]
pub fn list_sources(state: State<'_, AppState>) -> Result<Vec<SourceFeed>, String> {
    state.db.list_sources().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_source_manifest_json(
    state: State<'_, AppState>,
    raw_json: String,
    manifest_url: String,
) -> Result<SourceImportReport, String> {
    let parsed = launcher_sources::parse_any_source_manifest(&raw_json)
        .map_err(|e| e.to_string())?;
    let unified = launcher_sources::merge_manifests(&[parsed.clone()]);
    let source = SourceFeed {
        id: parsed.source_id,
        name: parsed.name,
        manifest_url,
        enabled: true,
        item_count: parsed.games.len() as u32,
    };
    state.db.upsert_source(&source).map_err(|e| e.to_string())?;
    Ok(SourceImportReport {
        source,
        unified_count: unified.len(),
    })
}

#[tauri::command]
pub fn fetch_source_manifest_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<SourceImportReport, String> {
    let parsed = launcher_sources::fetch_manifest_url(&url).map_err(|e| e.to_string())?;
    let unified = launcher_sources::merge_manifests(&[parsed.clone()]);
    let source = SourceFeed {
        id: parsed.source_id,
        name: parsed.name,
        manifest_url: url,
        enabled: true,
        item_count: parsed.games.len() as u32,
    };
    state.db.upsert_source(&source).map_err(|e| e.to_string())?;
    Ok(SourceImportReport {
        source,
        unified_count: unified.len(),
    })
}

#[tauri::command]
pub fn get_boost_status(state: State<'_, AppState>) -> BoostState {
    state.booster.status()
}

#[tauri::command]
pub fn set_boost_enabled(state: State<'_, AppState>, enabled: bool) -> BoostState {
    state.booster.set_enabled(enabled)
}

#[tauri::command]
pub fn engage_game_boost(state: State<'_, AppState>, game_id: String) -> BoostState {
    state.booster.engage(&game_id, None)
}

#[tauri::command]
pub fn disengage_game_boost(state: State<'_, AppState>) -> BoostState {
    state.booster.disengage()
}

#[tauri::command]
pub fn start_http_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    game_id: String,
    title: String,
    url: String,
    expected_sha256: Option<String>,
) -> Result<TransferSnapshot, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are allowed for direct downloads".into());
    }
    let safe_game_id: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if safe_game_id.is_empty() {
        return Err("Invalid game_id".into());
    }
    let games_root = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("games");
    let dest_dir = games_root.join(&safe_game_id);

    let db_clone = Arc::clone(&state.db);
    let app_clone = app.clone();
    let snap = state.downloads.start_http_download(
        TransferRequest {
            id,
            game_id: safe_game_id,
            title,
            protocol: TransferProtocol::Https,
            uri: url,
            destination_dir: dest_dir,
            expected_sha256,
        },
        Arc::new(move |ev| {
            if ev.state == TransferState::Completed {
                let _ = db_clone.set_installed(&ev.game_id, true);
            }
            let _ = app_clone.emit("atlas://download-progress", &ev);
        }),
    );
    Ok(snap)
}

#[tauri::command]
pub fn get_game_launch_config(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<GameLaunchConfig, String> {
    state
        .db
        .get_launch_config(&game_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_game_launch_config(
    state: State<'_, AppState>,
    config: GameLaunchConfig,
) -> Result<GameLaunchConfig, String> {
    state
        .db
        .save_launch_config(&config)
        .map_err(|e| e.to_string())?;
    Ok(config)
}

#[tauri::command]
pub fn launch_game_process(
    state: State<'_, AppState>,
    game_id: String,
    executable: String,
    args: Vec<String>,
    runner: Option<String>,
    boost: Option<bool>,
) -> Result<u32, String> {
    let exe_path = PathBuf::from(&executable);
    let working_dir = exe_path.parent().map(PathBuf::from);
    let prefix_str = working_dir
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into());
    let runner_kind = match runner.as_deref() {
        Some("umu-proton") => RunnerKind::UmuProton {
            proton_path: "GE-Proton".into(),
            prefix_dir: prefix_str,
            umu_game_id: Some(game_id.clone()),
        },
        Some("wine") => RunnerKind::Wine {
            wine_binary: "wine".into(),
            prefix_dir: prefix_str,
        },
        _ => RunnerKind::Native,
    };
    let spec = build_launch_spec(&executable, &args, working_dir, &runner_kind);
    let pid = state
        .tracker
        .launch(&game_id, &spec)
        .map_err(|e| e.to_string())?;
    if boost.unwrap_or(true) {
        state.booster.engage(&game_id, Some(pid));
    }
    Ok(pid)
}

#[tauri::command]
pub fn stop_game_process(state: State<'_, AppState>, game_id: String) -> Result<u64, String> {
    let summary = state
        .tracker
        .stop(&game_id)
        .map_err(|e| e.to_string())?;
    state.booster.disengage();
    if summary.elapsed_seconds > 0 {
        let _ = state
            .db
            .add_playtime_seconds(&game_id, summary.elapsed_seconds);
    }
    Ok(summary.elapsed_seconds)
}

#[tauri::command]
pub fn safe_uninstall_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<bool, String> {
    let safe_game_id: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    let games_root = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("games");
    let target_dir = games_root.join(&safe_game_id);
    if target_dir.exists() {
        safe_uninstall_game_dir(&games_root, &target_dir).map_err(|e| e.to_string())?;
    }
    state
        .db
        .set_installed(&safe_game_id, false)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub fn enqueue_transfer(
    state: State<'_, AppState>,
    id: String,
    game_id: String,
    title: String,
    protocol: TransferProtocol,
    uri: String,
) -> TransferSnapshot {
    state.downloads.enqueue(TransferRequest {
        id,
        game_id,
        title,
        protocol,
        uri,
        destination_dir: PathBuf::from("downloads"),
        expected_sha256: None,
    })
}

#[tauri::command]
pub fn list_transfers(state: State<'_, AppState>) -> Vec<TransferSnapshot> {
    state.downloads.list()
}

#[tauri::command]
pub fn pause_transfer(state: State<'_, AppState>, id: String) -> Result<TransferSnapshot, String> {
    state.downloads.pause(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resume_transfer(state: State<'_, AppState>, id: String) -> Result<TransferSnapshot, String> {
    state.downloads.resume(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cancel_transfer(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.downloads.cancel(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_themes() -> Vec<ThemeManifest> {
    launcher_themes::builtin_themes()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    if !launcher_themes::is_valid_theme_id(&settings.active_theme) {
        return Err(format!("invalid theme id: {}", settings.active_theme));
    }
    let sanitized = launcher_themes::sanitize_css(&settings.custom_css);
    settings.custom_css = sanitized.css;
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(settings)
}

#[tauri::command]
pub fn sanitize_theme_css(raw_css: String) -> SanitizedCss {
    launcher_themes::sanitize_css(&raw_css)
}

#[tauri::command]
pub fn export_ltheme_bundle(
    manifest: ThemeManifest,
    raw_css: String,
) -> Result<Vec<u8>, String> {
    launcher_themes::pack_ltheme_bytes(&manifest, &raw_css).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_ltheme_bundle(bytes: Vec<u8>) -> Result<ImportedThemeResult, String> {
    let loaded = launcher_themes::unpack_ltheme_bytes(&bytes).map_err(|e| e.to_string())?;
    Ok(ImportedThemeResult {
        manifest: loaded.manifest,
        sanitized_css: loaded.sanitized_css,
    })
}

#[tauri::command]
pub fn list_plugins() -> Vec<PluginManifest> {
    launcher_plugins::default_plugin_manifests()
}

#[tauri::command]
pub fn verify_plugin_sandbox(
    state: State<'_, AppState>,
) -> Result<SandboxSelfTestReport, String> {
    let ok_wat = br#"(module (func (export "answer") (result i32) i32.const 42))"#;
    let wasm_result = state
        .sandbox
        .run_sandboxed_i32(ok_wat, "answer", 50_000)
        .map_err(|e| e.to_string())?;
    let dos_wat = br#"(module (func (export "spin") (result i32) (loop $l br $l) i32.const 0))"#;
    let infinite_loop_trapped = state
        .sandbox
        .run_sandboxed_i32(dos_wat, "spin", 10_000)
        .is_err();
    Ok(SandboxSelfTestReport {
        wasm_result,
        infinite_loop_trapped,
    })
}

#[tauri::command]
pub fn running_game_ids(state: State<'_, AppState>) -> Vec<String> {
    state.tracker.running_game_ids()
}
