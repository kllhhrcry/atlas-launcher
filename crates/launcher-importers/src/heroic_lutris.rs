use crate::ImportedGame;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct HeroicInstalledEntry {
    #[serde(default)]
    title: String,
    #[serde(default)]
    install_path: String,
    #[serde(default)]
    executable: Option<String>,
    #[serde(default)]
    install_size: u64,
}

/// Parses Heroic Games Launcher's `legendary/installed.json` map (read-only).
pub fn parse_heroic_installed_json(raw: &str) -> Vec<ImportedGame> {
    let Ok(map) = serde_json::from_str::<HashMap<String, HeroicInstalledEntry>>(raw) else {
        return Vec::new();
    };
    map.into_iter()
        .filter(|(_, e)| !e.title.trim().is_empty() && !e.install_path.trim().is_empty())
        .map(|(app_name, e)| ImportedGame {
            dedup_key: format!("heroic:{}", app_name.to_ascii_lowercase()),
            title: e.title.trim().to_string(),
            origin: "Heroic".into(),
            steam_app_id: None,
            install_path: e.install_path,
            executable_rel: e.executable,
            size_bytes: e.install_size,
        })
        .collect()
}

/// Parses a lightweight Lutris game config YAML file (`~/.config/lutris/games/*.yml`) read-only.
pub fn parse_lutris_game_yaml(raw: &str, slug_fallback: &str) -> Option<ImportedGame> {
    let mut exe: Option<String> = None;
    let mut working_dir: Option<String> = None;
    let mut name: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("exe:") {
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                exe = Some(v.to_string());
            }
        } else if let Some(val) = trimmed.strip_prefix("working_dir:") {
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                working_dir = Some(v.to_string());
            }
        } else if let Some(val) = trimmed.strip_prefix("name:") {
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                name = Some(v.to_string());
            }
        }
    }

    let install_path = working_dir.or_else(|| {
        exe.as_deref()
            .and_then(|p| Path::new(p).parent().map(|d| d.to_string_lossy().into_owned()))
    })?;
    let title = name.unwrap_or_else(|| slug_fallback.replace('-', " "));

    Some(ImportedGame {
        dedup_key: format!("lutris:{}", slug_fallback.to_ascii_lowercase()),
        title,
        origin: "Lutris".into(),
        steam_app_id: None,
        install_path,
        executable_rel: exe,
        size_bytes: 0,
    })
}
