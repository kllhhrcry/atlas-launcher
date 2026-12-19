use image::imageops::FilterType;
use launcher_domain::{GamePalette, LauncherError};
use std::path::{Path, PathBuf};

/// Decodes PNG/JPEG/WebP artwork bytes, downsamples to 64x36, and computes
/// the adaptive two-tone Glass Dusk palette in pure Rust (zero JS in themes).
pub fn extract_palette_from_image_bytes(bytes: &[u8]) -> Result<GamePalette, LauncherError> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| LauncherError::Validation(format!("artwork decode failed: {e}")))?;
    let small = img.resize_exact(64, 36, FilterType::Triangle).to_rgb8();
    let pixels: Vec<[u8; 3]> = small.pixels().map(|p| p.0).collect();
    Ok(launcher_themes::extract_two_tone_palette(&pixels))
}

/// Atomic local disk cache for game artwork (`cover`, `hero`, `logo`, `header`).
pub struct ArtworkCache {
    root: PathBuf,
}

impl ArtworkCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn asset_path(&self, kind: &str, key: &str, ext: &str) -> PathBuf {
        let safe_key: String = key
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        self.root.join(kind).join(format!("{safe_key}.{ext}"))
    }

    /// Writes bytes atomically via sibling `.tmp` + rename so readers never see partial files.
    pub fn put_atomic(&self, kind: &str, key: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, LauncherError> {
        let path = self.asset_path(kind, key, ext);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| LauncherError::Io(e.to_string()))?;
        }
        let tmp = path.with_extension(format!("{ext}.tmp"));
        std::fs::write(&tmp, bytes).map_err(|e| LauncherError::Io(e.to_string()))?;
        std::fs::rename(&tmp, &path).map_err(|e| LauncherError::Io(e.to_string()))?;
        Ok(path)
    }

    pub fn read(&self, kind: &str, key: &str, ext: &str) -> Option<Vec<u8>> {
        let path = self.asset_path(kind, key, ext);
        if path.is_file() {
            std::fs::read(&path).ok()
        } else {
            None
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}
