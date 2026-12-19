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

/// Default width in pixels for grid cover thumbnails (prevents WebKit/WebView2
/// from decoding hundreds of full 600x900 covers in large libraries).
pub const COVER_THUMB_WIDTH: u32 = 360;

/// On-disk atomic JPEG thumbnail cache producing fast 360px cover previews.
pub struct ThumbnailCache {
    root: PathBuf,
}

impl ThumbnailCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Generates (or returns cached) a downscaled JPEG thumbnail at `max_width` pixels wide
    /// using atomic `.tmp` -> rename so readers never observe partial image writes.
    pub fn get_or_generate_jpeg(
        &self,
        cache_key: &str,
        source_bytes: &[u8],
        max_width: u32,
    ) -> Result<PathBuf, LauncherError> {
        let safe_key: String = cache_key
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_key.is_empty() {
            return Err(LauncherError::Validation("empty thumbnail cache key".into()));
        }
        std::fs::create_dir_all(&self.root).map_err(|e| LauncherError::Io(e.to_string()))?;
        let dst = self.root.join(format!("{safe_key}_{max_width}w.jpg"));
        if dst.is_file() {
            return Ok(dst);
        }

        let img = image::load_from_memory(source_bytes)
            .map_err(|e| LauncherError::Validation(format!("thumbnail decode error: {e}")))?;
        let thumb = if img.width() > max_width {
            img.thumbnail(max_width, u32::MAX)
        } else {
            img
        };

        let tmp = dst.with_extension("jpg.tmp");
        let mut out = std::fs::File::create(&tmp).map_err(|e| LauncherError::Io(e.to_string()))?;
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
            .encode_image(&thumb.to_rgb8())
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        drop(out);
        std::fs::rename(&tmp, &dst).map_err(|e| LauncherError::Io(e.to_string()))?;
        Ok(dst)
    }
}
