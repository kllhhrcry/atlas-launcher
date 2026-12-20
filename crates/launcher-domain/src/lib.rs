use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical two-tone adaptive accent palette extracted from a game's artwork.
/// Exposed by the Rust host onto `:root` so zero-JS CSS themes (including Glass Dusk)
/// dynamically adapt to every game's artwork without running theme JavaScript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePalette {
    /// Primary accent hex (e.g. "#7ea6f2"), clamped for readability on dark glass.
    pub accent: String,
    /// Luminance-matched neighbor accent hex for two-tone gradients (e.g. "#9b8ef0").
    pub accent_secondary: String,
    /// Auto-selected foreground ink hex ("#0c0e14" or "#ffffff") meeting contrast targets.
    pub accent_ink: String,
    /// RGB triplet for subtle ambient radial glow (e.g. "92, 134, 212").
    pub ambient_rgb: String,
}

impl Default for GamePalette {
    fn default() -> Self {
        Self {
            accent: "#5e90e4".into(),
            accent_secondary: "#8c82e8".into(),
            accent_ink: "#0c0e14".into(),
            ambient_rgb: "94, 144, 228".into(),
        }
    }
}

/// Canonical unified game entity persisted in SQLite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub dedup_key: String,
    pub title: String,
    pub steam_app_id: Option<u32>,
    pub developer: String,
    pub release_year: Option<u16>,
    pub summary: String,
    pub genres: Vec<String>,
    pub origin: String,
    pub installed: bool,
    pub favorite: bool,
    pub hidden: bool,
    pub playtime_seconds: u64,
    pub last_played_label: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub achievements_unlocked: u32,
    pub achievements_total: u32,
    pub proton_tier: String,
    pub hltb_main: String,
    pub hltb_extras: String,
    pub hltb_complete: String,
    pub cover_url: String,
    pub hero_url: String,
    pub logo_url: String,
    pub header_url: String,
    pub palette: GamePalette,
    #[serde(default)]
    pub screenshots: Vec<SteamScreenshot>,
    #[serde(default)]
    pub review_percentage: Option<u8>,
    #[serde(default)]
    pub metacritic_score: Option<u8>,
    #[serde(default)]
    pub build_id: Option<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub steam_deck_category: Option<String>,
}

/// Official Steam Storepage screenshot (thumbnail + full-res 1920x1080 URL).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamScreenshot {
    pub id: u32,
    pub thumbnail_url: String,
    pub full_url: String,
}

/// Launch target entry parsed from SteamCMD.net PICS `config.launch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamLaunchEntry {
    pub executable: String,
    #[serde(default)]
    pub arguments: Option<String>,
    #[serde(default)]
    pub oslist: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Structured Steam PICS / AppInfo data parsed from `https://api.steamcmd.net/v1/info/<app_id>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamPicsInfo {
    pub app_id: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub app_type: Option<String>,
    #[serde(default)]
    pub developer: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub release_year: Option<u16>,
    #[serde(default)]
    pub review_percentage: Option<u8>,
    #[serde(default)]
    pub metacritic_score: Option<u8>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub steam_deck_category: Option<String>,
    #[serde(default)]
    pub install_dir: Option<String>,
    #[serde(default)]
    pub build_id: Option<String>,
    #[serde(default)]
    pub depot_size_bytes: Option<u64>,
    #[serde(default)]
    pub launch_executables: Vec<SteamLaunchEntry>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub header_url: Option<String>,
    #[serde(default)]
    pub hero_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
}

/// Featured live Steam Store category section (Top Sellers, New Releases, Specials, Coming Soon).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamFeaturedSection {
    pub key: String,
    pub title: String,
    pub items: Vec<SteamCatalogMatch>,
}

/// One concrete install or external store copy linked to a canonical `Game`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInstallation {
    pub id: String,
    pub game_id: String,
    pub label: String,
    pub install_path: Option<String>,
    pub executable_rel: Option<String>,
    pub runner: String,
    pub is_primary: bool,
}

/// Built-in and user-installed theme performance tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PerformanceTier {
    #[default]
    Full,
    Balanced,
    Low,
}

/// Global user preferences persisted in SQLite `settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub active_theme: String,
    pub perf_tier: PerformanceTier,
    pub density: String,
    pub glass_dusk_accent_mode: String,
    pub glass_dusk_sidebar: String,
    pub glass_dusk_background: String,
    pub glass_dusk_grain: bool,
    pub hearth_preset: String,
    pub steam_compact_header: bool,
    pub steam_nav_align: String,
    pub steam_hide_sidebar_icons: bool,
    pub steam_show_status_bar: bool,
    pub custom_css: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            active_theme: "glass-dusk".into(),
            perf_tier: PerformanceTier::Full,
            density: "comfortable".into(),
            glass_dusk_accent_mode: "two-tone".into(),
            glass_dusk_sidebar: "right".into(),
            glass_dusk_background: "art".into(),
            glass_dusk_grain: true,
            hearth_preset: "amber".into(),
            steam_compact_header: false,
            steam_nav_align: "left".into(),
            steam_hide_sidebar_icons: false,
            steam_show_status_bar: true,
            custom_css: String::new(),
        }
    }
}

/// Declarative zero-JS theme metadata (`theme.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub built_in: bool,
    pub is_default: bool,
}

/// Result of Rust CSS sanitization on user or third-party theme stylesheets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SanitizedCss {
    pub css: String,
    pub warnings: Vec<String>,
    pub clean: bool,
}

/// Neutral, user-supplied JSON source manifest (generic, never piracy-specific).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFeed {
    pub id: String,
    pub name: String,
    pub manifest_url: String,
    pub enabled: bool,
    pub item_count: u32,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_refreshed_at: Option<i64>,
}

/// One validated transfer option attached to a persisted source catalog entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTransferOption {
    pub protocol: String,
    pub uri: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
}

/// Persisted game release entry indexed inside SQLite + FTS5 from any user source feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCatalogItem {
    pub id: String,
    pub source_id: String,
    pub source_name: String,
    pub dedup_key: String,
    pub title: String,
    pub normalized_title: String,
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub upload_date: Option<String>,
    #[serde(default)]
    pub size_label: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    pub transfers: Vec<SourceTransferOption>,
}

/// Deduplicated game card surfaced on the Store page across all enabled JSON source feeds,
/// enriched with canonical Steam Store metadata cached in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreGameCard {
    pub dedup_key: String,
    pub title: String,
    pub normalized_title: String,
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    #[serde(default)]
    pub developer: Option<String>,
    #[serde(default)]
    pub release_year: Option<u16>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub proton_tier: Option<String>,
    #[serde(default)]
    pub metascore: Option<String>,
    #[serde(default)]
    pub review_percentage: Option<u8>,
    #[serde(default)]
    pub build_id: Option<String>,
    #[serde(default)]
    pub install_dir: Option<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub steam_deck_category: Option<String>,
    #[serde(default)]
    pub recommendations: Option<u32>,
    #[serde(default)]
    pub achievements_total: Option<u32>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub price_label: Option<String>,
    #[serde(default)]
    pub depot_size_bytes: Option<u64>,
    #[serde(default)]
    pub launch_executables: Vec<SteamLaunchEntry>,
    #[serde(default)]
    pub screenshots: Vec<SteamScreenshot>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub header_url: Option<String>,
    #[serde(default)]
    pub hero_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
    pub source_count: u32,
    pub source_names: Vec<String>,
    pub release_count: u32,
    #[serde(default)]
    pub latest_upload_date: Option<String>,
    #[serde(default)]
    pub size_label: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    pub has_https: bool,
    pub has_torrent: bool,
}

/// Enriched canonical Steam Store metadata persisted in SQLite `catalog_art_cache`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreGameMetadata {
    pub normalized_title: String,
    #[serde(default)]
    pub canonical_title: Option<String>,
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    #[serde(default)]
    pub developer: Option<String>,
    #[serde(default)]
    pub release_year: Option<u16>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub proton_tier: Option<String>,
    #[serde(default)]
    pub metascore: Option<String>,
    #[serde(default)]
    pub review_percentage: Option<u8>,
    #[serde(default)]
    pub build_id: Option<String>,
    #[serde(default)]
    pub install_dir: Option<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub steam_deck_category: Option<String>,
    #[serde(default)]
    pub recommendations: Option<u32>,
    #[serde(default)]
    pub achievements_total: Option<u32>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub price_label: Option<String>,
    #[serde(default)]
    pub depot_size_bytes: Option<u64>,
    #[serde(default)]
    pub launch_executables: Vec<SteamLaunchEntry>,
    #[serde(default)]
    pub screenshots: Vec<SteamScreenshot>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub header_url: Option<String>,
    #[serde(default)]
    pub hero_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
}

/// Live game metadata hit from Steam Store public catalog search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamCatalogMatch {
    pub app_id: u32,
    pub title: String,
    pub tiny_image: String,
    pub cover_url: String,
    pub hero_url: String,
    pub header_url: String,
    pub logo_url: String,
    #[serde(default)]
    pub metascore: Option<String>,
    #[serde(default)]
    pub price_label: Option<String>,
}

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("database error: {0}")]
    Database(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("io error: {0}")]
    Io(String),
}
