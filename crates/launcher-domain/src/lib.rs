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
