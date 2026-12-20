use crate::ImportedGame;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Known Steam runtime/redistributable AppIDs skipped during library import.
const IGNORED_STEAM_APP_IDS: &[u32] = &[
    228980,  // Steamworks Common Redistributables
    1070560, // Steam Linux Runtime - Soldier
    1391110, // Steam Linux Runtime 2.0
    1628350, // Steam Linux Runtime 3.0 (Sniper)
    1493710, // Proton Experimental
    1887720, // Proton 7.0
    2348590, // Proton 8.0
    2805730, // Proton 9.0
];

/// Parses quoted `"key" "value"` pairs from Valve VDF/ACF files (supporting both
/// multi-line and inline `{ "key" "value" }` blocks).
pub fn parse_vdf_pairs(raw: &str) -> Vec<(String, String)> {
    #[derive(Debug)]
    enum Tok {
        Str(String),
        LBrace,
        RBrace,
    }

    let mut tokens = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            s.push(esc);
                        }
                    } else if c == '"' {
                        break;
                    } else {
                        s.push(c);
                    }
                }
                tokens.push(Tok::Str(s));
            }
            '{' => tokens.push(Tok::LBrace),
            '}' => tokens.push(Tok::RBrace),
            _ => {}
        }
    }

    let mut pairs = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        match (&tokens[i], &tokens[i + 1]) {
            (Tok::Str(k), Tok::Str(v)) => {
                pairs.push((k.clone(), v.clone()));
                i += 2;
            }
            _ => {
                i += 1;
            }
        }
    }
    pairs
}

/// Extracts all Steam library root paths declared in `libraryfolders.vdf`.
pub fn parse_library_folders(vdf_raw: &str) -> Vec<PathBuf> {
    parse_vdf_pairs(vdf_raw)
        .into_iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("path"))
        .map(|(_, v)| PathBuf::from(v))
        .collect()
}

/// Parses a single `appmanifest_<appid>.acf` file into an `ImportedGame`.
pub fn parse_app_manifest(acf_raw: &str, steamapps_dir: &Path) -> Option<ImportedGame> {
    let map: HashMap<String, String> = parse_vdf_pairs(acf_raw)
        .into_iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v))
        .collect();

    let app_id: u32 = map.get("appid")?.parse().ok()?;
    if IGNORED_STEAM_APP_IDS.contains(&app_id) {
        return None;
    }
    let title = map.get("name")?.trim().to_string();
    if title.is_empty() || title.starts_with("Proton ") || title.starts_with("Steam Linux Runtime") {
        return None;
    }
    let install_dir = map.get("installdir").cloned().unwrap_or_default();
    let install_path = steamapps_dir.join("common").join(&install_dir);
    let size_bytes = map
        .get("sizeondisk")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    Some(ImportedGame {
        dedup_key: format!("steam:{app_id}"),
        title,
        origin: "Steam".into(),
        steam_app_id: Some(app_id),
        install_path: install_path.to_string_lossy().into_owned(),
        executable_rel: None,
        size_bytes,
    })
}

/// Scans a Steam `steamapps` directory for all `appmanifest_*.acf` manifests.
pub fn scan_steamapps_dir(steamapps_dir: &Path) -> Vec<ImportedGame> {
    let Ok(entries) = std::fs::read_dir(steamapps_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("appmanifest_") && name.ends_with(".acf") {
            if let Ok(raw) = std::fs::read_to_string(entry.path()) {
                if let Some(game) = parse_app_manifest(&raw, steamapps_dir) {
                    out.push(game);
                }
            }
        }
    }
    out
}

/// Scans standard OS Steam installation paths (Windows & Linux) read-only.
pub fn scan_default_steam() -> Vec<ImportedGame> {
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        roots.push(h.join(".local/share/Steam"));
        roots.push(h.join(".steam/steam"));
        roots.push(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(pf86).join("Steam"));
    }
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        for subkey in ["SOFTWARE\\WOW6432Node\\Valve\\Steam", "SOFTWARE\\Valve\\Steam"] {
            if let Ok(key) = hklm.open_subkey(subkey) {
                if let Ok(path) = key.get_value::<String, _>("InstallPath") {
                    roots.push(PathBuf::from(path));
                }
            }
        }
        for drive in ["C:\\Steam", "D:\\SteamLibrary", "E:\\SteamLibrary"] {
            roots.push(PathBuf::from(drive));
        }
    }

    let mut seen_apps = std::collections::HashSet::new();
    let mut results = Vec::new();

    for root in roots {
        let steamapps = root.join("steamapps");
        let mut library_dirs = vec![steamapps.clone()];
        if let Ok(vdf) = std::fs::read_to_string(steamapps.join("libraryfolders.vdf")) {
            for lib in parse_library_folders(&vdf) {
                library_dirs.push(lib.join("steamapps"));
            }
        }
        for dir in library_dirs {
            for game in scan_steamapps_dir(&dir) {
                if seen_apps.insert(game.dedup_key.clone()) {
                    results.push(game);
                }
            }
        }
    }
    results
}
