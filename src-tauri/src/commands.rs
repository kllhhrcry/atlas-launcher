use launcher_boost::{BoostState, GameBooster};
use launcher_db::{Database, GameLaunchConfig};
use launcher_domain::{
    AppSettings, Game, GamePalette, SanitizedCss, SourceCatalogItem, SourceFeed, SteamCatalogMatch,
    SteamFeaturedSection, StoreGameCard, StoreGameMetadata, ThemeManifest,
};
use launcher_downloads::{
    Aria2RpcConfig, DownloadManager, TransferProtocol, TransferRequest, TransferSnapshot,
    TransferState,
};
use launcher_launch::runner::{build_launch_spec, RunnerKind};
use launcher_launch::storage::safe_uninstall_game_dir;
use launcher_launch::ProcessTracker;
use launcher_metadata::providers::MetadataPatch;
use launcher_metadata::{ThumbnailCache, COVER_THUMB_WIDTH};
use launcher_plugins::{PluginManifest, PluginSandbox};
use serde::Serialize;
use std::path::{Path, PathBuf};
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
    pub indexed_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearchResponse {
    pub items: Vec<SourceCatalogItem>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreCatalogResponse {
    pub games: Vec<StoreGameCard>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSourceImportReport {
    pub imported: Vec<SourceImportReport>,
    pub errors: Vec<String>,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderKeyStatus {
    pub has_steamgriddb: bool,
    pub has_igdb_client_id: bool,
    pub has_igdb_access_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aria2StatusReport {
    pub available: bool,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedArtworkReport {
    pub game: Game,
    pub cached_thumb_url: String,
}

const KEYRING_SERVICE: &str = "atlas-launcher";

fn allowed_keyring_account(provider: &str) -> Result<&'static str, String> {
    match provider {
        "steamgriddb" => Ok("steamgriddb_api_key"),
        "igdb_client_id" => Ok("igdb_client_id"),
        "igdb_access_token" => Ok("igdb_access_token"),
        _ => Err(format!("unknown metadata credential provider '{provider}'")),
    }
}

fn read_keyring_secret(account: &str) -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, account)
        .ok()
        .and_then(|e| e.get_password().ok())
        .filter(|s| !s.trim().is_empty())
}

pub(crate) fn persist_manifest_to_db(
    db: &Database,
    parsed: launcher_sources::SourceManifest,
    manifest_url: String,
) -> Result<SourceImportReport, String> {
    let unified = launcher_sources::merge_manifests(&[parsed.clone()]);
    let catalog_items = launcher_sources::manifest_to_catalog_items(&parsed);
    let source = SourceFeed {
        id: parsed.source_id.clone(),
        name: parsed.name.clone(),
        manifest_url,
        enabled: true,
        item_count: catalog_items.len() as u32,
        last_error: None,
        last_refreshed_at: None,
    };
    db.upsert_source(&source).map_err(|e| e.to_string())?;
    let indexed_count = db
        .replace_source_items(&source.id, &catalog_items)
        .map_err(|e| e.to_string())?;
    let refreshed_source = db
        .get_source(&source.id)
        .map_err(|e| e.to_string())?
        .unwrap_or(source);
    Ok(SourceImportReport {
        source: refreshed_source,
        unified_count: unified.len(),
        indexed_count,
    })
}

fn persist_imported_games(
    db: &Database,
    found: Vec<launcher_importers::ImportedGame>,
) -> Result<LibraryScanReport, String> {
    let discovered = found.len();
    for (idx, item) in found.into_iter().enumerate() {
        let install_path = item.install_path.clone();
        let exe_rel = item.executable_rel.clone();
        let game = item.into_canonical_game();
        let game_id = game.id.clone();
        db.upsert_game(&game, 100 + idx as i64)
            .map_err(|e| e.to_string())?;

        if let Some(rel) = exe_rel {
            let full_exe = if Path::new(&rel).is_absolute() {
                PathBuf::from(&rel)
            } else {
                Path::new(&install_path).join(&rel)
            };
            if let Ok(mut cfg) = db.get_launch_config(&game_id) {
                if cfg.executable_path.trim().is_empty() {
                    cfg.executable_path = full_exe.to_string_lossy().into_owned();
                    let _ = db.save_launch_config(&cfg);
                }
            }
        }
    }
    let games = db.list_games().map_err(|e| e.to_string())?;
    Ok(LibraryScanReport { discovered, games })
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

fn extract_palette_from_url(url: &str) -> GamePalette {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return GamePalette::default();
    }
    let client = match reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .user_agent("AtlasLauncher/0.2")
        .build()
    {
        Ok(c) => c,
        Err(_) => return GamePalette::default(),
    };
    let Ok(resp) = client.get(trimmed).send() else {
        return GamePalette::default();
    };
    let Ok(bytes) = resp.bytes() else {
        return GamePalette::default();
    };
    launcher_metadata::extract_palette_from_image_bytes(&bytes).unwrap_or_default()
}

#[tauri::command]
pub fn refresh_game_metadata(state: State<'_, AppState>, game_id: String) -> Result<Game, String> {
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let mut game = games
        .into_iter()
        .find(|g| g.id == game_id)
        .ok_or_else(|| format!("game '{game_id}' not found"))?;

    let resolved_app_id = match game.steam_app_id {
        Some(id) => Some(id),
        None => launcher_metadata::search_steam_best_match(&game.title)
            .ok()
            .flatten()
            .map(|m| m.app_id),
    };

    let mut patches: Vec<MetadataPatch> = Vec::new();
    let mut custom_cover: Option<String> = None;

    if let Some(app_id) = resolved_app_id {
        game.steam_app_id = Some(app_id);
        let norm = launcher_sources::normalize_title(&game.title);
        let bundle = launcher_metadata::fetch_complete_steam_metadata(app_id, &norm, Some(&game.title));
        let _ = state.db.save_catalog_metadata_cache(&bundle);
        patches.push(MetadataPatch {
            title: bundle.canonical_title,
            developer: bundle.developer,
            publisher: bundle.publisher,
            release_year: bundle.release_year,
            summary: bundle.summary,
            genres: (!bundle.genres.is_empty()).then_some(bundle.genres),
            proton_tier: bundle.proton_tier,
            header_url: bundle.header_url,
            cover_url: bundle.cover_url,
            hero_url: bundle.hero_url,
            logo_url: bundle.logo_url,
            metacritic_score: bundle.metascore.and_then(|s| s.parse::<u8>().ok()),
            review_percentage: bundle.review_percentage,
            recommendations: bundle.recommendations,
            achievements_total: bundle.achievements_total,
            price_label: bundle.price_label,
            platforms: (!bundle.platforms.is_empty()).then_some(bundle.platforms),
            screenshots: (!bundle.screenshots.is_empty()).then_some(bundle.screenshots),
            build_id: bundle.build_id,
            install_dir: bundle.install_dir,
            steam_deck_category: bundle.steam_deck_category,
            depot_size_bytes: bundle.depot_size_bytes,
            launch_executables: (!bundle.launch_executables.is_empty()).then_some(bundle.launch_executables),
        });
        if let Some(sgdb_key) = read_keyring_secret("steamgriddb_api_key") {
            if let Ok(Some(url)) = launcher_metadata::fetch_steamgriddb_cover(app_id, &sgdb_key) {
                custom_cover = Some(url);
            }
        }
    }

    let mut merged = launcher_metadata::merge_metadata_waterfall(&game, &patches, None);
    if let Some(cover) = custom_cover {
        merged.cover_url = cover;
    }
    let palette_src = if !merged.header_url.is_empty() {
        merged.header_url.as_str()
    } else {
        merged.cover_url.as_str()
    };
    if !palette_src.is_empty() {
        merged.palette = extract_palette_from_url(palette_src);
    }
    state
        .db
        .upsert_game(&merged, 0)
        .map_err(|e| e.to_string())?;
    Ok(merged)
}

#[tauri::command]
pub fn cache_game_artwork(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<CachedArtworkReport, String> {
    let games = state.db.list_games().map_err(|e| e.to_string())?;
    let mut game = games
        .into_iter()
        .find(|g| g.id == game_id)
        .ok_or_else(|| format!("game '{game_id}' not found"))?;

    let art_url = if !game.cover_url.is_empty() {
        game.cover_url.clone()
    } else if !game.header_url.is_empty() {
        game.header_url.clone()
    } else {
        return Err("game has no artwork URL to cache".into());
    };

    if !(art_url.starts_with("https://") || art_url.starts_with("http://")) {
        return Err("artwork URL must be http:// or https://".into());
    }

    let bytes = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("AtlasLauncher/0.1")
        .build()
        .map_err(|e| e.to_string())?
        .get(&art_url)
        .send()
        .map_err(|e| e.to_string())?
        .bytes()
        .map_err(|e| e.to_string())?;

    let thumbs_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("thumbs");
    let thumb_cache = ThumbnailCache::new(&thumbs_dir);
    let thumb_path = thumb_cache
        .get_or_generate_jpeg(&game.id, &bytes, COVER_THUMB_WIDTH)
        .map_err(|e| e.to_string())?;

    if let Ok(palette) = launcher_metadata::extract_palette_from_image_bytes(&bytes) {
        game.palette = palette;
        state.db.upsert_game(&game, 0).map_err(|e| e.to_string())?;
    }

    let filename = thumb_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("cover.jpg");
    let cached_thumb_url = format!("launcher-asset://localhost/thumbs/{filename}");
    Ok(CachedArtworkReport {
        game,
        cached_thumb_url,
    })
}

#[tauri::command]
pub fn extract_palette_from_art_bytes(bytes: Vec<u8>) -> Result<GamePalette, String> {
    launcher_metadata::extract_palette_from_image_bytes(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn scan_local_libraries(state: State<'_, AppState>) -> Result<LibraryScanReport, String> {
    let found = launcher_importers::scan_system_libraries();
    persist_imported_games(&state.db, found)
}

#[tauri::command]
pub fn scan_custom_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<LibraryScanReport, String> {
    let p = PathBuf::from(folder_path.trim());
    if !p.is_dir() {
        return Err(format!("Selected folder does not exist: {}", p.display()));
    }
    let found = launcher_importers::scan_local_folder(&p);
    persist_imported_games(&state.db, found)
}

#[tauri::command]
pub fn add_local_game(
    state: State<'_, AppState>,
    title: String,
    executable_path: String,
) -> Result<Game, String> {
    let exe_trimmed = executable_path.trim();
    if exe_trimmed.is_empty() {
        return Err("Executable path cannot be empty".into());
    }
    let exe_p = PathBuf::from(exe_trimmed);
    let clean_title = if title.trim().is_empty() {
        exe_p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Game")
            .to_string()
    } else {
        title.trim().to_string()
    };
    let slug: String = clean_title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    let id = format!(
        "local-{}",
        if slug.is_empty() { "game" } else { slug.as_str() }
    );
    let parent_str = exe_p
        .parent()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();

    let norm = launcher_sources::normalize_title(&clean_title);
    let enriched = fetch_and_cache_steam_metadata(&state.db, &norm, &clean_title, None);

    let game = Game {
        id: id.clone(),
        dedup_key: format!("local:{id}"),
        title: enriched.canonical_title.unwrap_or(clean_title),
        steam_app_id: enriched.steam_app_id,
        developer: enriched.developer.unwrap_or_else(|| "Local".into()),
        release_year: enriched.release_year,
        summary: enriched
            .summary
            .unwrap_or_else(|| format!("Added manually from {parent_str}")),
        genres: if enriched.genres.is_empty() {
            vec!["Local".into()]
        } else {
            enriched.genres
        },
        origin: "Local".into(),
        installed: true,
        favorite: false,
        hidden: false,
        playtime_seconds: 0,
        last_played_label: "Never".into(),
        size_bytes: enriched.depot_size_bytes.unwrap_or(0),
        size_label: "Local".into(),
        achievements_unlocked: 0,
        achievements_total: enriched.achievements_total.unwrap_or(0),
        proton_tier: enriched.proton_tier.unwrap_or_else(|| "Native".into()),
        hltb_main: "-".into(),
        hltb_extras: "-".into(),
        hltb_complete: "-".into(),
        cover_url: enriched.cover_url.clone().unwrap_or_default(),
        hero_url: enriched.hero_url.clone().unwrap_or_default(),
        logo_url: enriched.logo_url.clone().unwrap_or_default(),
        header_url: enriched.header_url.clone().unwrap_or_default(),
        palette: enriched
            .header_url
            .as_deref()
            .or(enriched.cover_url.as_deref())
            .map(extract_palette_from_url)
            .unwrap_or_default(),
        screenshots: enriched.screenshots,
        review_percentage: enriched.review_percentage,
        metacritic_score: enriched.metascore.and_then(|s| s.parse::<u8>().ok()),
        build_id: enriched.build_id,
        platforms: enriched.platforms,
        steam_deck_category: enriched.steam_deck_category,
    };

    state.db.upsert_game(&game, 50).map_err(|e| e.to_string())?;
    state
        .db
        .save_launch_config(&GameLaunchConfig {
            game_id: id,
            executable_path: exe_trimmed.to_string(),
            launch_args: String::new(),
            runner: "auto".into(),
            boost_enabled: true,
        })
        .map_err(|e| e.to_string())?;
    Ok(game)
}

#[tauri::command]
pub fn load_demo_library(state: State<'_, AppState>) -> Result<Vec<Game>, String> {
    state
        .db
        .load_demo_library()
        .map_err(|e| e.to_string())?;
    state.db.list_games().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_demo_games(state: State<'_, AppState>) -> Result<Vec<Game>, String> {
    state
        .db
        .clear_demo_games()
        .map_err(|e| e.to_string())?;
    state.db.list_games().map_err(|e| e.to_string())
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
    let parsed =
        launcher_sources::parse_any_source_manifest(&raw_json).map_err(|e| e.to_string())?;
    persist_manifest_to_db(&state.db, parsed, manifest_url)
}

#[tauri::command]
pub fn import_source_manifest_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<SourceImportReport, String> {
    let trimmed = path.trim();
    let raw_json = std::fs::read_to_string(trimmed)
        .map_err(|e| format!("Failed to read JSON feed file '{trimmed}': {e}"))?;
    let stem_hint = Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.replace(['-', '_'], " "));
    let parsed = launcher_sources::parse_any_source_manifest_with_hint(
        &raw_json,
        stem_hint.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    persist_manifest_to_db(&state.db, parsed, format!("file://{trimmed}"))
}

#[tauri::command]
pub fn import_source_manifest_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<BatchSourceImportReport, String> {
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let stem_hint = Path::new(trimmed)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.replace(['-', '_'], " "));
        match std::fs::read_to_string(trimmed)
            .map_err(|e| format!("Failed to read '{trimmed}': {e}"))
            .and_then(|raw| {
                launcher_sources::parse_any_source_manifest_with_hint(&raw, stem_hint.as_deref())
                    .map_err(|e| format!("{trimmed}: {e}"))
            })
            .and_then(|parsed| persist_manifest_to_db(&state.db, parsed, format!("file://{trimmed}")))
        {
            Ok(rep) => imported.push(rep),
            Err(err) => errors.push(err),
        }
    }
    if imported.is_empty() && !errors.is_empty() {
        return Err(errors.join(" | "));
    }
    Ok(BatchSourceImportReport { imported, errors })
}

#[tauri::command]
pub fn fetch_source_manifest_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<SourceImportReport, String> {
    let extracted = launcher_sources::extract_feed_urls(&url);
    let target = extracted
        .into_iter()
        .next()
        .unwrap_or_else(|| url.trim().to_string());
    let parsed = launcher_sources::fetch_manifest_url(&target).map_err(|e| e.to_string())?;
    persist_manifest_to_db(&state.db, parsed, target)
}

#[tauri::command]
pub fn fetch_source_manifest_urls(
    state: State<'_, AppState>,
    raw_input: String,
) -> Result<BatchSourceImportReport, String> {
    let urls = launcher_sources::extract_feed_urls(&raw_input);
    if urls.is_empty() {
        return Err("No valid http:// or https:// JSON source URLs found in input".into());
    }
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    for url in urls {
        match launcher_sources::fetch_manifest_url(&url)
            .map_err(|e| e.to_string())
            .and_then(|parsed| persist_manifest_to_db(&state.db, parsed, url.clone()))
        {
            Ok(rep) => imported.push(rep),
            Err(err) => errors.push(err),
        }
    }
    if imported.is_empty() && !errors.is_empty() {
        return Err(errors.join(" | "));
    }
    Ok(BatchSourceImportReport { imported, errors })
}

#[tauri::command]
pub fn refresh_all_source_feeds(
    state: State<'_, AppState>,
) -> Result<BatchSourceImportReport, String> {
    let sources = state.db.list_sources().map_err(|e| e.to_string())?;
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    for src in sources.into_iter().filter(|s| s.enabled) {
        let fetched = if src.manifest_url.starts_with("https://")
            || src.manifest_url.starts_with("http://")
        {
            launcher_sources::fetch_manifest_url(&src.manifest_url)
        } else if let Some(local_path) = src.manifest_url.strip_prefix("file://") {
            let hint = Path::new(local_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.replace(['-', '_'], " "));
            std::fs::read_to_string(local_path)
                .map_err(|e| launcher_domain::LauncherError::Io(e.to_string()))
                .and_then(|raw| {
                    launcher_sources::parse_any_source_manifest_with_hint(&raw, hint.as_deref())
                })
        } else {
            continue;
        };
        match fetched {
            Ok(mut parsed) => {
                parsed.source_id = src.id;
                match persist_manifest_to_db(&state.db, parsed, src.manifest_url) {
                    Ok(rep) => imported.push(rep),
                    Err(e) => errors.push(e),
                }
            }
            Err(err) => {
                let msg = err.to_string();
                let _ = state.db.set_source_error(&src.id, &msg);
                errors.push(format!("{}: {msg}", src.name));
            }
        }
    }
    Ok(BatchSourceImportReport { imported, errors })
}

#[tauri::command]
pub fn browse_store_catalog(
    state: State<'_, AppState>,
    query: String,
    source_id: Option<String>,
    sort: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<StoreCatalogResponse, String> {
    let sort_key = sort.as_deref().unwrap_or("newest");
    let (games, total) = state
        .db
        .browse_store_catalog(
            &query,
            source_id.as_deref(),
            sort_key,
            limit.unwrap_or(60),
            offset.unwrap_or(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(StoreCatalogResponse { games, total })
}

fn fetch_and_cache_steam_metadata(
    db: &Database,
    normalized_title: &str,
    display_title: &str,
    known_steam_app_id: Option<u32>,
) -> StoreGameMetadata {
    let norm = normalized_title.trim().to_string();
    let clean_name = launcher_sources::clean_display_title(display_title);

    if let Ok(Some(cached)) = db.get_catalog_metadata_cache(&norm) {
        let has_full_pics = cached.steam_app_id.is_some()
            && (!cached.screenshots.is_empty() || cached.build_id.is_some());
        if has_full_pics || (cached.steam_app_id.is_none() && cached.canonical_title.is_some()) {
            return cached;
        }
    }

    let search_q = if clean_name.len() >= 2 {
        clean_name.as_str()
    } else {
        norm.as_str()
    };

    let resolved_app_id: Result<Option<u32>, launcher_domain::LauncherError> =
        if let Some(app_id) = known_steam_app_id {
            Ok(Some(app_id))
        } else {
            launcher_metadata::search_steam_best_match(search_q).map(|m| m.map(|hit| hit.app_id))
        };

    match resolved_app_id {
        Ok(Some(app_id)) => {
            let meta =
                launcher_metadata::fetch_complete_steam_metadata(app_id, &norm, Some(&clean_name));
            let _ = db.save_catalog_metadata_cache(&meta);
            meta
        }
        Ok(None) => {
            // Only cache a negative sentinel when Steam genuinely responded with 0 matches
            // (never cache transient HTTP 429/network failures).
            let fallback = StoreGameMetadata {
                normalized_title: norm,
                canonical_title: Some(clean_name),
                ..Default::default()
            };
            let _ = db.save_catalog_metadata_cache(&fallback);
            fallback
        }
        Err(_) => StoreGameMetadata {
            normalized_title: norm,
            canonical_title: Some(clean_name),
            ..Default::default()
        },
    }
}

#[tauri::command]
pub fn fetch_steam_featured_catalog() -> Result<Vec<SteamFeaturedSection>, String> {
    launcher_metadata::fetch_steam_featured_catalog().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fetch_steam_game_details(
    state: State<'_, AppState>,
    app_id: u32,
    fallback_title: Option<String>,
) -> Result<StoreGameMetadata, String> {
    let title_hint = fallback_title.as_deref().unwrap_or("");
    let norm = if !title_hint.trim().is_empty() {
        launcher_sources::normalize_title(title_hint)
    } else {
        format!("steam-{app_id}")
    };
    Ok(fetch_and_cache_steam_metadata(
        &state.db,
        &norm,
        title_hint,
        Some(app_id),
    ))
}

#[tauri::command]
pub fn resolve_store_game_artwork(
    state: State<'_, AppState>,
    normalized_title: String,
    display_title: String,
    steam_app_id: Option<u32>,
) -> Result<StoreGameMetadata, String> {
    let norm = normalized_title.trim();
    if norm.is_empty() {
        return Ok(StoreGameMetadata::default());
    }
    Ok(fetch_and_cache_steam_metadata(
        &state.db,
        norm,
        &display_title,
        steam_app_id,
    ))
}

#[tauri::command]
pub fn refresh_source_feed(
    state: State<'_, AppState>,
    source_id: String,
) -> Result<SourceImportReport, String> {
    let src = state
        .db
        .get_source(&source_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Source feed '{source_id}' not found"))?;

    let parsed_res = if src.manifest_url.starts_with("https://")
        || src.manifest_url.starts_with("http://")
    {
        launcher_sources::fetch_manifest_url(&src.manifest_url)
    } else if let Some(local_path) = src.manifest_url.strip_prefix("file://") {
        std::fs::read_to_string(local_path)
            .map_err(|e| launcher_domain::LauncherError::Io(e.to_string()))
            .and_then(|raw| launcher_sources::parse_any_source_manifest(&raw))
    } else {
        return Err("This feed was pasted manually and has no refreshable URL or file path".into());
    };

    match parsed_res {
        Ok(mut parsed) => {
            parsed.source_id = src.id;
            persist_manifest_to_db(&state.db, parsed, src.manifest_url)
        }
        Err(err) => {
            let msg = err.to_string();
            let _ = state.db.set_source_error(&source_id, &msg);
            Err(msg)
        }
    }
}

#[tauri::command]
pub fn delete_source_feed(state: State<'_, AppState>, source_id: String) -> Result<bool, String> {
    state
        .db
        .delete_source(&source_id)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub fn toggle_source_feed(
    state: State<'_, AppState>,
    source_id: String,
    enabled: bool,
) -> Result<SourceFeed, String> {
    state
        .db
        .toggle_source_enabled(&source_id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_source_catalog(
    state: State<'_, AppState>,
    query: String,
    source_id: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<CatalogSearchResponse, String> {
    let lim = limit.unwrap_or(60);
    let off = offset.unwrap_or(0);
    let items = state
        .db
        .search_catalog_items(&query, source_id.as_deref(), lim, off)
        .map_err(|e| e.to_string())?;
    let total = state
        .db
        .count_catalog_items(&query, source_id.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(CatalogSearchResponse { items, total })
}

#[tauri::command]
pub fn match_game_download_options(
    state: State<'_, AppState>,
    title: String,
    steam_app_id: Option<u32>,
) -> Result<Vec<SourceCatalogItem>, String> {
    state
        .db
        .match_game_downloads(&title, steam_app_id, 40)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_steam_store_catalog(query: String) -> Result<Vec<SteamCatalogMatch>, String> {
    launcher_metadata::search_steam_store_catalog(&query).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_catalog_game_to_library(
    state: State<'_, AppState>,
    title: String,
    steam_app_id: Option<u32>,
    summary: Option<String>,
    size_label: Option<String>,
    size_bytes: Option<u64>,
) -> Result<Game, String> {
    let raw_title = title.trim();
    if raw_title.is_empty() {
        return Err("Game title cannot be empty".into());
    }
    let clean_name = launcher_sources::clean_display_title(raw_title);
    let norm = launcher_sources::normalize_title(raw_title);
    let enriched = fetch_and_cache_steam_metadata(&state.db, &norm, &clean_name, steam_app_id);

    let final_title = enriched
        .canonical_title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(clean_name);
    let final_app_id = enriched.steam_app_id.or(steam_app_id);

    let slug: String = final_title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    let id = match final_app_id {
        Some(app_id) => format!("steam-{app_id}"),
        None => format!("cat-{}", if slug.is_empty() { "game" } else { &slug }),
    };
    let dedup_key = launcher_sources::dedup_key_for(&final_title, final_app_id);

    let game = Game {
        id,
        dedup_key,
        title: final_title,
        steam_app_id: final_app_id,
        developer: enriched.developer.unwrap_or_else(|| "Independent".into()),
        release_year: enriched.release_year,
        summary: enriched
            .summary
            .or(summary)
            .unwrap_or_else(|| "Added from Store".into()),
        genres: if enriched.genres.is_empty() {
            vec!["Game".into()]
        } else {
            enriched.genres
        },
        origin: "Source".into(),
        installed: false,
        favorite: false,
        hidden: false,
        playtime_seconds: 0,
        last_played_label: "Never".into(),
        size_bytes: size_bytes.or(enriched.depot_size_bytes).unwrap_or(0),
        size_label: size_label.unwrap_or_else(|| "Unknown".into()),
        achievements_unlocked: 0,
        achievements_total: enriched.achievements_total.unwrap_or(0),
        proton_tier: enriched.proton_tier.unwrap_or_else(|| "Unrated".into()),
        hltb_main: "-".into(),
        hltb_extras: "-".into(),
        hltb_complete: "-".into(),
        cover_url: enriched.cover_url.clone().unwrap_or_default(),
        hero_url: enriched.hero_url.clone().unwrap_or_default(),
        logo_url: enriched.logo_url.clone().unwrap_or_default(),
        header_url: enriched.header_url.clone().unwrap_or_default(),
        palette: enriched
            .header_url
            .as_deref()
            .or(enriched.cover_url.as_deref())
            .map(extract_palette_from_url)
            .unwrap_or_default(),
        screenshots: enriched.screenshots,
        review_percentage: enriched.review_percentage,
        metacritic_score: enriched.metascore.and_then(|s| s.parse::<u8>().ok()),
        build_id: enriched.build_id,
        platforms: enriched.platforms,
        steam_deck_category: enriched.steam_deck_category,
    };
    state.db.upsert_game(&game, 25).map_err(|e| e.to_string())?;
    Ok(game)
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
pub fn start_torrent_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    game_id: String,
    title: String,
    magnet_uri: String,
    rpc_endpoint: Option<String>,
    rpc_secret: Option<String>,
) -> Result<TransferSnapshot, String> {
    let trimmed = magnet_uri.trim();
    if !(trimmed.starts_with("magnet:?")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("http://"))
    {
        return Err("Torrent transfer requires a magnet:? URI or http(s):// .torrent URL".into());
    }
    let safe_game_id: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if safe_game_id.is_empty() {
        return Err("Invalid game_id".into());
    }
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let games_root = app_data.join("games");
    let dest_dir = games_root.join(&safe_game_id);

    let rpc = Aria2RpcConfig {
        endpoint: rpc_endpoint
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Aria2RpcConfig::default().endpoint),
        secret_token: rpc_secret.filter(|s| !s.trim().is_empty()),
        bin_dir: Some(app_data.join("bin")),
    };

    let db_clone = Arc::clone(&state.db);
    let app_clone = app.clone();
    let snap = state.downloads.start_torrent_download(
        TransferRequest {
            id,
            game_id: safe_game_id,
            title,
            protocol: TransferProtocol::Torrent,
            uri: trimmed.to_string(),
            destination_dir: dest_dir,
            expected_sha256: None,
        },
        rpc,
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
pub fn check_aria2_status(
    app: AppHandle,
    rpc_endpoint: Option<String>,
    rpc_secret: Option<String>,
) -> Aria2StatusReport {
    let bin_dir = app.path().app_data_dir().ok().map(|d| d.join("bin"));
    let cfg = Aria2RpcConfig {
        endpoint: rpc_endpoint
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Aria2RpcConfig::default().endpoint),
        secret_token: rpc_secret.filter(|s| !s.trim().is_empty()),
        bin_dir,
    };
    match cfg.ping() {
        Ok(ver) => Aria2StatusReport {
            available: true,
            version: Some(ver.clone()),
            message: format!("aria2c RPC online (v{ver})"),
        },
        Err(_) => Aria2StatusReport {
            available: cfg!(target_os = "windows"),
            version: None,
            message: if cfg!(target_os = "windows") {
                "Built-in aria2c auto-installs on first torrent download".into()
            } else {
                "aria2c RPC idle (auto-spawns on magnet start)".into()
            },
        },
    }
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
pub fn list_plugins(app: AppHandle) -> Vec<PluginManifest> {
    let plugins_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("plugins");
    launcher_plugins::load_plugins_from_dir(&plugins_dir)
}

#[tauri::command]
pub fn install_lpkg_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<PluginManifest, String> {
    let bytes = std::fs::read(path.trim())
        .map_err(|e| format!("Failed to read .lpkg bundle '{}': {e}", path.trim()))?;
    let plugins_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("plugins");
    launcher_plugins::install_lpkg_bytes(&plugins_dir, &bytes, &state.sandbox)
        .map_err(|e| e.to_string())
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
pub fn save_provider_secret(provider: String, secret: String) -> Result<ProviderKeyStatus, String> {
    let account = allowed_keyring_account(&provider)?;
    let entry = keyring::Entry::new(KEYRING_SERVICE, account).map_err(|e| e.to_string())?;
    if secret.trim().is_empty() {
        let _ = entry.delete_credential();
    } else {
        entry
            .set_password(secret.trim())
            .map_err(|e| format!("OS keyring unavailable or locked: {e}"))?;
    }
    Ok(get_provider_key_status())
}

#[tauri::command]
pub fn get_provider_key_status() -> ProviderKeyStatus {
    ProviderKeyStatus {
        has_steamgriddb: read_keyring_secret("steamgriddb_api_key").is_some(),
        has_igdb_client_id: read_keyring_secret("igdb_client_id").is_some(),
        has_igdb_access_token: read_keyring_secret("igdb_access_token").is_some(),
    }
}

#[tauri::command]
pub fn running_game_ids(state: State<'_, AppState>) -> Vec<String> {
    state.tracker.running_game_ids()
}
