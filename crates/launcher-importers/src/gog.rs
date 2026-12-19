use crate::ImportedGame;
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GogPlayTask {
    #[serde(default)]
    is_primary: bool,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GogInfo {
    game_id: String,
    name: String,
    #[serde(default)]
    play_tasks: Vec<GogPlayTask>,
}

/// Parses a `goggame-<id>.info` JSON file inside a GOG game install directory.
pub fn parse_gog_info(raw: &str, install_dir: &Path) -> Option<ImportedGame> {
    let info: GogInfo = serde_json::from_str(raw).ok()?;
    if info.name.trim().is_empty() {
        return None;
    }
    let exe = info
        .play_tasks
        .iter()
        .find(|t| t.is_primary)
        .or_else(|| info.play_tasks.first())
        .and_then(|t| t.path.clone());

    Some(ImportedGame {
        dedup_key: format!("gog:{}", info.game_id.trim()),
        title: info.name.trim().to_string(),
        origin: "GOG".into(),
        steam_app_id: None,
        install_path: install_dir.to_string_lossy().into_owned(),
        executable_rel: exe,
        size_bytes: 0,
    })
}

/// Scans a GOG Games root directory for subdirectories containing `goggame-*.info`.
pub fn scan_gog_games_dir(root: &Path) -> Vec<ImportedGame> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        if let Ok(files) = std::fs::read_dir(&dir) {
            for f in files.flatten() {
                let name = f.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("goggame-") && name.ends_with(".info") {
                    if let Ok(raw) = std::fs::read_to_string(f.path()) {
                        if let Some(game) = parse_gog_info(&raw, &dir) {
                            out.push(game);
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}
