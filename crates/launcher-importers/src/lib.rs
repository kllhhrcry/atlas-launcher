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
            screenshots: vec![],
            review_percentage: None,
            metacritic_score: None,
            build_id: None,
            platforms: vec![],
            steam_deck_category: None,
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

/// Common helper, crash-handler, redistributable, and uninstaller executable name fragments to skip.
const IGNORED_EXE_SUBSTRINGS: &[&str] = &[
    "unitycrashhandler",
    "crashreportclient",
    "crashhandler",
    "unins",
    "uninstall",
    "vcredist",
    "dxsetup",
    "ue4prereq",
    "ueprereq",
    "redist",
    "vc_redist",
    "dotnetfx",
    "directx",
    "cleanup",
    "easyanticheat_setup",
    "battleye",
];

fn is_ignored_helper_exe(filename_lower: &str) -> bool {
    IGNORED_EXE_SUBSTRINGS
        .iter()
        .any(|bad| filename_lower.contains(bad))
}

fn is_candidate_game_binary(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if is_ignored_helper_exe(&lower) {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "x86_64" | "appimage" | "sh" | "bin")
}

/// Auto-detects the most likely primary game executable inside `dir` (up to depth 2),
/// skipping crash handlers, uninstallers, and redistributables.
pub fn detect_main_executable(dir: &Path, title_hint: &str) -> Option<String> {
    let title_tokens: Vec<String> = title_hint
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 3)
        .map(ToString::to_string)
        .collect();

    let mut candidates: Vec<(i64, String)> = Vec::new();
    let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(dir.to_path_buf(), 0)];

    while let Some((cur, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if depth < 2 {
                    let dname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if !matches!(
                        dname.as_str(),
                        "_commonredist" | "redist" | "directx" | "vcredist" | "__pycache__"
                    ) {
                        stack.push((p, depth + 1));
                    }
                }
                continue;
            }
            if !p.is_file() || !is_candidate_game_binary(&p) {
                continue;
            }
            let Ok(rel) = p.strip_prefix(dir) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let stem_lower = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let ext_lower = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            let mut score: i64 = 100 - (depth as i64 * 25);
            if matches!(ext_lower.as_str(), "exe" | "x86_64" | "appimage") {
                score += 40;
            }
            for tok in &title_tokens {
                if stem_lower.contains(tok) {
                    score += 60;
                }
            }
            if let Ok(meta) = p.metadata() {
                // Larger binaries are far more likely to be the game than tiny stub scripts.
                score += (meta.len() / (512 * 1024)).min(30) as i64;
            }
            candidates.push((score, rel_str));
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    candidates.into_iter().next().map(|(_, rel)| rel)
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
        let exe = detect_main_executable(&dir, &title);
        if exe.is_some() || detect_game_engine(&dir).is_some() {
            let engine = detect_game_engine(&dir);
            out.push(ImportedGame {
                dedup_key: format!("local:{}", title.to_ascii_lowercase()),
                title,
                origin: engine.unwrap_or("Local").into(),
                steam_app_id: None,
                install_path: dir.to_string_lossy().into_owned(),
                executable_rel: exe,
                size_bytes: 0,
            });
        }
    }
    out
}

/// Runs read-only auto-discovery across default Steam, Epic, GOG, Heroic, and Lutris locations.
pub fn scan_system_libraries() -> Vec<ImportedGame> {
    let mut all = steam::scan_default_steam();
    all.extend(epic::scan_default_epic());

    // Scan default GOG Games folders on Windows and Linux.
    let mut gog_roots: Vec<std::path::PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let h = std::path::PathBuf::from(&home);
        gog_roots.push(h.join("GOG Games"));
        gog_roots.push(h.join("Games/GOG"));

        // Heroic Games Launcher installed.json
        let heroic_json = h.join(".config/heroic/legendaryConfig/legendary/installed.json");
        if let Ok(raw) = std::fs::read_to_string(&heroic_json) {
            all.extend(heroic_lutris::parse_heroic_installed_json(&raw));
        }

        // Lutris YAML game configs
        let lutris_dir = h.join(".config/lutris/games");
        if let Ok(entries) = std::fs::read_dir(&lutris_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if matches!(p.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")) {
                    let slug = p.file_stem().and_then(|s| s.to_str()).unwrap_or("game");
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Some(g) = heroic_lutris::parse_lutris_game_yaml(&raw, slug) {
                            all.push(g);
                        }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        for drive in ["C:\\GOG Games", "D:\\GOG Games", "E:\\GOG Games"] {
            gog_roots.push(std::path::PathBuf::from(drive));
        }
        if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
            gog_roots.push(std::path::PathBuf::from(pf86).join("GOG Galaxy\\Games"));
        }
    }
    for root in gog_roots {
        all.extend(gog::scan_gog_games_dir(&root));
    }

    // Deduplicate by dedup_key and auto-resolve missing executables from install_path.
    let mut seen = std::collections::HashSet::new();
    let mut deduped = Vec::new();
    for mut item in all {
        if seen.insert(item.dedup_key.clone()) {
            if item.executable_rel.is_none() && !item.install_path.is_empty() {
                item.executable_rel =
                    detect_main_executable(Path::new(&item.install_path), &item.title);
            }
            deduped.push(item);
        }
    }
    deduped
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

        let exe_dir = dir.join("Hollow Knight");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::write(exe_dir.join("UnityCrashHandler64.exe"), b"crash").unwrap();
        std::fs::write(exe_dir.join("unins000.exe"), b"unins").unwrap();
        std::fs::write(exe_dir.join("hollow_knight.exe"), b"game-binary").unwrap();
        assert_eq!(
            detect_main_executable(&exe_dir, "Hollow Knight").as_deref(),
            Some("hollow_knight.exe")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
