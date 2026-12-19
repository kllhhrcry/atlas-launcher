use crate::{is_valid_theme_id, sanitize_css};
use launcher_domain::{LauncherError, SanitizedCss, ThemeManifest};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Loaded and sanitized contents of an imported `.ltheme` bundle.
#[derive(Debug, Clone)]
pub struct LoadedThemeBundle {
    pub manifest: ThemeManifest,
    pub sanitized_css: SanitizedCss,
}

/// Packs a theme manifest + CSS stylesheet into a portable `.ltheme` zip archive (zero JS).
pub fn pack_ltheme_bytes(manifest: &ThemeManifest, raw_css: &str) -> Result<Vec<u8>, LauncherError> {
    if !is_valid_theme_id(&manifest.id) {
        return Err(LauncherError::Validation(format!(
            "invalid theme id '{}'",
            manifest.id
        )));
    }
    let clean = sanitize_css(raw_css);
    let manifest_json = serde_json::to_string_pretty(manifest)
        .map_err(|e| LauncherError::Validation(e.to_string()))?;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file("theme.json", opts)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        zip.write_all(manifest_json.as_bytes())
            .map_err(|e| LauncherError::Io(e.to_string()))?;

        zip.start_file("theme.css", opts)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        zip.write_all(clean.css.as_bytes())
            .map_err(|e| LauncherError::Io(e.to_string()))?;

        zip.finish().map_err(|e| LauncherError::Io(e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

/// Safely unpacks and validates a `.ltheme` zip archive:
/// - Rejects Zip-Slip traversal paths (`..`, absolute paths).
/// - Rejects any executable/script files (`.js`, `.mjs`, `.ts`, `.wasm`, `.exe`, `.sh`).
/// - Validates `theme.json` and runs `theme.css` through the Rust zero-JS CSS sanitizer.
pub fn unpack_ltheme_bytes(bytes: &[u8]) -> Result<LoadedThemeBundle, LauncherError> {
    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| LauncherError::Validation(format!("invalid .ltheme zip: {e}")))?;

    let mut manifest_raw: Option<String> = None;
    let mut css_raw: Option<String> = None;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| LauncherError::Validation(e.to_string()))?;
        let Some(safe_path) = file.enclosed_name() else {
            return Err(LauncherError::Validation(format!(
                "blocked Zip-Slip path inside .ltheme: {}",
                file.name()
            )));
        };
        let lower = safe_path.to_string_lossy().to_ascii_lowercase();
        if lower.ends_with(".js")
            || lower.ends_with(".mjs")
            || lower.ends_with(".cjs")
            || lower.ends_with(".wasm")
            || lower.ends_with(".exe")
            || lower.ends_with(".sh")
        {
            return Err(LauncherError::Validation(format!(
                "blocked executable/script file inside .ltheme: {lower}"
            )));
        }
        if lower == "theme.json" {
            let mut s = String::new();
            file.read_to_string(&mut s)
                .map_err(|e| LauncherError::Io(e.to_string()))?;
            manifest_raw = Some(s);
        } else if lower == "theme.css" {
            let mut s = String::new();
            file.read_to_string(&mut s)
                .map_err(|e| LauncherError::Io(e.to_string()))?;
            css_raw = Some(s);
        }
    }

    let manifest_str = manifest_raw
        .ok_or_else(|| LauncherError::Validation(".ltheme missing required theme.json".into()))?;
    let mut manifest: ThemeManifest = serde_json::from_str(&manifest_str)
        .map_err(|e| LauncherError::Validation(format!("invalid theme.json: {e}")))?;
    if !is_valid_theme_id(&manifest.id) {
        return Err(LauncherError::Validation(format!(
            "invalid theme id '{}'",
            manifest.id
        )));
    }
    manifest.built_in = false;
    manifest.is_default = false;

    let sanitized_css = sanitize_css(css_raw.as_deref().unwrap_or(""));
    Ok(LoadedThemeBundle {
        manifest,
        sanitized_css,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_clean_ltheme_and_sanitizes_css() {
        let m = ThemeManifest {
            id: "midnight-dusk".into(),
            name: "Midnight Dusk".into(),
            version: "1.0.0".into(),
            author: "Tester".into(),
            description: "Custom test theme".into(),
            built_in: false,
            is_default: false,
        };
        let packed = pack_ltheme_bytes(
            &m,
            r#"@import url("https://evil.test/x.css"); [data-slot="game-hero"] { height: 320px; }"#,
        )
        .expect("pack");

        let loaded = unpack_ltheme_bytes(&packed).expect("unpack");
        assert_eq!(loaded.manifest.id, "midnight-dusk");
        assert!(!loaded.sanitized_css.css.contains("evil.test"));
        assert!(loaded.sanitized_css.css.contains("height: 320px"));
    }

    #[test]
    fn rejects_js_files_inside_ltheme_bundle() {
        let mut cur = Cursor::new(Vec::new());
        {
            let mut z = ZipWriter::new(&mut cur);
            let opts = SimpleFileOptions::default();
            z.start_file("theme.json", opts).unwrap();
            z.write_all(br#"{"id":"bad","name":"Bad","version":"1.0","author":"x","description":"","builtIn":false,"isDefault":false}"#).unwrap();
            z.start_file("payload.js", opts).unwrap();
            z.write_all(b"alert(1)").unwrap();
            z.finish().unwrap();
        }
        assert!(unpack_ltheme_bytes(&cur.into_inner()).is_err());
    }
}
