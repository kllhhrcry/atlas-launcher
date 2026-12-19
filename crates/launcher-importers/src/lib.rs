pub mod epic;
pub mod gog;
pub mod heroic_lutris;
pub mod steam;

use launcher_domain::{Game, GamePalette};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Lightweight game record discovered by any read-only local library importer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedGame {
    pub dedup_key: String,
    pub title: String,
    pub origin: String,
    pub steam_app_id: Option<u32>,
    pub install_path: String,
    pub executable_rel: Option<String>,
    pub size_bytes: u64,
}

impl ImportedGame {
    pub fn into_canonical_game(self) -> Game {
        let slug: String = self
            .title
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let id = format!(
            "imp-{}-{}",
            self.origin.to_ascii_lowercase(),
            slug.trim_matches('-')
        );
        let size_gb = self.size_bytes as f64 / 1_000_000_000.0;
        let size_label = if self.size_bytes == 0 {
            "Local".into()
        } else {
            format!("{size_gb:.1} GB")
        };

        let (cover_url, hero_url, logo_url, header_url) = match self.steam_app_id {
            Some(app_id) => {
                let base = format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}"
                );
                (
                    format!("{base}/library_600x900.jpg"),
                    format!("{base}/library_hero.jpg"),
                    format!("{base}/logo.png"),
                    format!("{base}/header.jpg"),
                )
            }
            None => (String::new(), String::new(), String::new(), String::new()),
        };

        Game {
            id,
            dedup_key: self.dedup_key,
            title: self.title,
            steam_app_id: self.steam_app_id,
            developer: self.origin.clone(),
            release_year: None,
            summary: format!("Imported from {} ({})", self.origin, self.install_path),
            genres: vec![self.origin.clone()],
            origin: self.origin,
            installed: true,
            favorite: false,
            hidden: false,
            playtime_seconds: 0,
            last_played_label: "Never".into(),
            size_bytes: self.size_bytes,
            size_label,
            achievements_unlocked: 0,
            achievements_total: 0,
            proton_tier: "Detected".into(),
            hltb_main: "-".into(),
            hltb_extras: "-".into(),
            hltb_complete: "-".into(),
            cover_url,
            hero_url,
            logo_url,
            header_url,
            palette: GamePalette::default(),
        }
    }
}

/// Identifies a standalone game directory's engine by file signatures so local folder scans
/// skip non-game utility folders automatically (Unity, Unreal, Godot, GameMaker, Ren'Py, RPG Maker).
pub fn detect_game_engine(dir: &Path) -> Option<&'static str> {
    if dir.join("UnityPlayer.dll").is_file() || dir.join("UnityPlayer.so").is_file() {
        return Some("Unity");
    }
    if dir.join("Engine/Binaries").is_dir() {
        return Some("Unreal Engine");
    }
    if dir.join("data.win").is_file() {
        return Some("GameMaker");
    }
    if dir.join("renpy").is_dir() {
        return Some("Ren'Py");
    }
    if dir.join("www/data").is_dir() || dir.join("Game.rgss3a").is_file() {
        return Some("RPG Maker");
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with("_Data") && entry.path().is_dir() {
                return Some("Unity");
            }
            if name.ends_with(".pck") && entry.path().is_file() {
                return Some("Godot");
            }
        }
    }
    None
}

/// Scans a user-chosen local folder for game subdirectories containing executables.
pub fn scan_local_folder(root: &Path) -> Vec<ImportedGame> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let title = entry.file_name().to_string_lossy().to_string();
        if title.starts_with('.') {
            continue;
        }
        let exe = std::fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|f| {
                let p = f.path();
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                if matches!(ext, "exe" | "x86_64" | "sh" | "AppImage") {
                    Some(f.file_name().to_string_lossy().to_string())
                } else {
                    None
                }
            });
        if exe.is_some() {
            out.push(ImportedGame {
                dedup_key: format!("local:{}", title.to_ascii_lowercase()),
                title,
                origin: "Local".into(),
                steam_app_id: None,
                install_path: dir.to_string_lossy().into_owned(),
                executable_rel: exe,
                size_bytes: 0,
            });
        }
    }
    out
}

/// Runs read-only auto-discovery across default Steam and Epic install locations.
pub fn scan_system_libraries() -> Vec<ImportedGame> {
    let mut all = steam::scan_default_steam();
    all.extend(epic::scan_default_epic());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_vdf_and_acf_and_skips_proton() {
        let vdf = r#"
        "libraryfolders" {
            "0" { "path" "/mnt/games/SteamLibrary" }
            "1" { "path" "D:\\SteamLibrary" }
        }
        "#;
        let paths = steam::parse_library_folders(vdf);
        assert_eq!(paths.len(), 2);

        let acf = r#"
        "AppState" {
            "appid" "367520"
            "name" "Hollow Knight"
            "installdir" "Hollow Knight"
            "SizeOnDisk" "9770000000"
        }
        "#;
        let g = steam::parse_app_manifest(acf, Path::new("/steam/steamapps")).expect("parsed");
        assert_eq!(g.steam_app_id, Some(367520));
        assert_eq!(g.title, "Hollow Knight");
        assert_eq!(g.size_bytes, 9_770_000_000);

        let proton = r#""AppState" { "appid" "2805730" "name" "Proton 9.0" "installdir" "Proton" }"#;
        assert!(steam::parse_app_manifest(proton, Path::new("/steam/steamapps")).is_none());
    }

    #[test]
    fn parses_epic_and_gog_manifests() {
        let epic_raw = r#"{
            "AppName": "Sugar",
            "DisplayName": "Outer Wilds",
            "InstallLocation": "/games/OuterWilds",
            "LaunchExecutable": "OuterWilds.exe",
            "InstallSize": 8400000000,
            "bIsIncompleteInstall": false
        }"#;
        let eg = epic::parse_epic_manifest(epic_raw).expect("epic parsed");
        assert_eq!(eg.dedup_key, "epic:sugar");
        assert_eq!(eg.executable_rel.as_deref(), Some("OuterWilds.exe"));

        let gog_raw = r#"{
            "gameId": "1423049311",
            "name": "Cyberpunk 2077",
            "playTasks": [
                { "isPrimary": true, "path": "bin/x64/Cyberpunk2077.exe" }
            ]
        }"#;
        let gg = gog::parse_gog_info(gog_raw, Path::new("/games/Cyberpunk")).expect("gog parsed");
        assert_eq!(gg.dedup_key, "gog:1423049311");
        assert_eq!(gg.executable_rel.as_deref(), Some("bin/x64/Cyberpunk2077.exe"));

        let heroic_raw = r#"{
            "Sugar": {
                "title": "Outer Wilds",
                "install_path": "/home/user/Games/Heroic/OuterWilds",
                "executable": "OuterWilds.exe",
                "install_size": 8400000000
            }
        }"#;
        let hg = heroic_lutris::parse_heroic_installed_json(heroic_raw);
        assert_eq!(hg.len(), 1);
        assert_eq!(hg[0].origin, "Heroic");

        let lutris_yml = "name: Celeste\ngame:\n  exe: /games/celeste/Celeste.bin.x86_64\n  working_dir: /games/celeste\n";
        let lg = heroic_lutris::parse_lutris_game_yaml(lutris_yml, "celeste").expect("lutris parsed");
        assert_eq!(lg.title, "Celeste");
        assert_eq!(lg.origin, "Lutris");

        let dir = std::env::temp_dir().join(format!("atlas-eng-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let unity_dir = dir.join("MyUnityGame");
        std::fs::create_dir_all(unity_dir.join("MyUnityGame_Data")).unwrap();
        assert_eq!(detect_game_engine(&unity_dir), Some("Unity"));
        let godot_dir = dir.join("MyGodotGame");
        std::fs::create_dir_all(&godot_dir).unwrap();
        std::fs::write(godot_dir.join("game.pck"), b"GDPC").unwrap();
        assert_eq!(detect_game_engine(&godot_dir), Some("Godot"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
