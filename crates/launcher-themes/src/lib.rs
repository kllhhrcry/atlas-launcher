pub mod bundle;
pub mod palette;
pub mod sanitizer;

use launcher_domain::{SanitizedCss, ThemeManifest};

pub use bundle::{pack_ltheme_bytes, unpack_ltheme_bytes, LoadedThemeBundle};
pub use palette::{contrast_ratio, extract_two_tone_palette};
pub use sanitizer::sanitize_css;

/// Returns the three built-in zero-JS themes shipped with Atlas Launcher.
/// `glass-dusk` is the default theme; `steam-classic` and `hearth-dark` are built-in alternatives.
pub fn builtin_themes() -> Vec<ThemeManifest> {
    vec![
        ThemeManifest {
            id: "glass-dusk".into(),
            name: "Glass Dusk".into(),
            version: "1.0.0".into(),
            author: "Atlas Team (MIT inspired by Yareli0i/glass-dusk)".into(),
            description: "Smoky translucent glass over blurred live game artwork, right-side floating sidebar, and adaptive two-tone per-game accents.".into(),
            built_in: true,
            is_default: true,
        },
        ThemeManifest {
            id: "steam-classic".into(),
            name: "Steam Classic".into(),
            version: "1.0.0".into(),
            author: "Atlas Team".into(),
            description: "Original pure-CSS recreation of Steam's 2-row top header, dense sidebar, hero Play bar, Store, and downloads strip (zero Valve assets).".into(),
            built_in: true,
            is_default: false,
        },
        ThemeManifest {
            id: "hearth-dark".into(),
            name: "Hearth Dark".into(),
            version: "1.0.0".into(),
            author: "Atlas Team".into(),
            description: "Warm near-black surfaces, collapsible left rail with quick-launch list and disk meter, and selectable warm accent presets.".into(),
            built_in: true,
            is_default: false,
        },
    ]
}

/// Validates a theme ID and returns true if it matches safe slug characters.
pub fn is_valid_theme_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Convenience helper used by IPC and tests to sanitize user/theme CSS.
pub fn validate_and_sanitize_css(raw: &str) -> SanitizedCss {
    sanitize_css(raw)
}
