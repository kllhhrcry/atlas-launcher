use launcher_domain::LauncherError;
use std::path::{Path, PathBuf};

/// Marker written inside every game directory managed by Atlas Launcher.
/// Uninstall refuses to delete any folder missing this marker or outside a registered root.
pub const MANAGED_MARKER_FILE: &str = ".atlas-managed";

/// Initializes a new managed game install directory and stamps `.atlas-managed`.
pub fn prepare_managed_game_dir(root: &Path, slug: &str) -> Result<PathBuf, LauncherError> {
    let clean_slug: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean_slug.is_empty() {
        return Err(LauncherError::Validation("invalid empty game folder slug".into()));
    }
    let dir = root.join(&clean_slug);
    std::fs::create_dir_all(&dir).map_err(|e| LauncherError::Io(e.to_string()))?;
    std::fs::write(dir.join(MANAGED_MARKER_FILE), format!("atlas-managed:{clean_slug}\n"))
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    Ok(dir)
}

/// Safely removes a managed game directory ONLY if:
/// 1. Both `managed_root` and `target_dir` exist and canonicalize cleanly.
/// 2. `target_dir` is a strict child of `managed_root` (never equal to root, never escaping via `..`).
/// 3. `target_dir/.atlas-managed` marker file is present.
pub fn safe_uninstall_game_dir(managed_root: &Path, target_dir: &Path) -> Result<(), LauncherError> {
    let canon_root = std::fs::canonicalize(managed_root)
        .map_err(|e| LauncherError::Io(format!("root canonicalize failed: {e}")))?;
    let canon_target = std::fs::canonicalize(target_dir)
        .map_err(|e| LauncherError::Io(format!("target canonicalize failed: {e}")))?;

    if canon_target == canon_root || !canon_target.starts_with(&canon_root) {
        return Err(LauncherError::Validation(
            "refusing uninstall: target is outside managed storage root".into(),
        ));
    }

    let marker = canon_target.join(MANAGED_MARKER_FILE);
    if !marker.is_file() {
        return Err(LauncherError::Validation(
            "refusing uninstall: directory lacks .atlas-managed marker".into(),
        ));
    }

    std::fs::remove_dir_all(&canon_target).map_err(|e| LauncherError::Io(e.to_string()))
}
