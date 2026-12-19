use crate::ImportedGame;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicItemManifest {
    app_name: String,
    display_name: String,
    install_location: String,
    #[serde(default)]
    launch_executable: Option<String>,
    #[serde(default)]
    install_size: u64,
    #[serde(rename = "bIsIncompleteInstall", default)]
    is_incomplete: bool,
}

/// Parses an Epic Games Launcher `Manifests/*.item` JSON manifest.
pub fn parse_epic_manifest(raw: &str) -> Option<ImportedGame> {
    let m: EpicItemManifest = serde_json::from_str(raw).ok()?;
    if m.is_incomplete || m.display_name.trim().is_empty() {
        return None;
    }
    Some(ImportedGame {
        dedup_key: format!("epic:{}", m.app_name.to_ascii_lowercase()),
        title: m.display_name.trim().to_string(),
        origin: "Epic".into(),
        steam_app_id: None,
        install_path: m.install_location,
        executable_rel: m.launch_executable,
        size_bytes: m.install_size,
    })
}

/// Scans an Epic Games `Manifests/` directory for installed `.item` files.
pub fn scan_epic_manifests_dir(dir: &Path) -> Vec<ImportedGame> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("item") {
            if let Ok(raw) = std::fs::read_to_string(&p) {
                if let Some(game) = parse_epic_manifest(&raw) {
                    out.push(game);
                }
            }
        }
    }
    out
}

pub fn scan_default_epic() -> Vec<ImportedGame> {
    let mut dirs = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push(PathBuf::from(pd).join("Epic/EpicGamesLauncher/Data/Manifests"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".config/heroic/legendaryConfig/legendary"));
    }
    dirs.into_iter()
        .flat_map(|d| scan_epic_manifests_dir(&d))
        .collect()
}
