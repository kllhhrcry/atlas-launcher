use launcher_domain::{
    LauncherError, SteamCatalogMatch, SteamFeaturedSection, SteamLaunchEntry, SteamPicsInfo,
    SteamScreenshot, StoreGameMetadata,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;

const STEAM_ASSET_CDN: &str = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";

/// Partial metadata patch emitted by any provider in the waterfall.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataPatch {
    pub title: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_year: Option<u16>,
    pub summary: Option<String>,
    pub genres: Option<Vec<String>>,
    pub proton_tier: Option<String>,
    pub header_url: Option<String>,
    pub cover_url: Option<String>,
    pub hero_url: Option<String>,
    pub logo_url: Option<String>,
    pub metacritic_score: Option<u8>,
    pub review_percentage: Option<u8>,
    pub recommendations: Option<u32>,
    pub achievements_total: Option<u32>,
    pub price_label: Option<String>,
    pub platforms: Option<Vec<String>>,
    pub screenshots: Option<Vec<SteamScreenshot>>,
    pub build_id: Option<String>,
    pub install_dir: Option<String>,
    pub steam_deck_category: Option<String>,
    pub depot_size_bytes: Option<u64>,
    pub launch_executables: Option<Vec<SteamLaunchEntry>>,
}

/// Optional user-supplied credentials (stored in OS keyring / env, never SQLite).
#[derive(Debug, Clone, Default)]
pub struct OptionalApiKeys {
    pub igdb_client_id: Option<String>,
    pub igdb_access_token: Option<String>,
    pub steamgriddb_api_key: Option<String>,
}

/// Parses public Steam Store `api/appdetails?appids=<id>` JSON into a clean `MetadataPatch`
/// including official Storepage screenshots, achievements, recommendations, platforms, and price.
pub fn parse_steam_appdetails_json(app_id: u32, raw: &str) -> Result<MetadataPatch, LauncherError> {
    let root: Value = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("steam appdetails json error: {e}")))?;
    let entry = root
        .get(app_id.to_string())
        .ok_or_else(|| LauncherError::NotFound(format!("steam app {app_id} missing in response")))?;
    if !entry.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return Err(LauncherError::NotFound(format!("steam app {app_id} lookup unsuccessful")));
    }
    let data = entry
        .get("data")
        .ok_or_else(|| LauncherError::NotFound("steam app data missing".into()))?;

    let title = data.get("name").and_then(Value::as_str).map(ToString::to_string);
    let summary = data
        .get("short_description")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let developer = data
        .get("developers")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let publisher = data
        .get("publishers")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string);
    let genres = data.get("genres").and_then(Value::as_array).map(|arr| {
        arr.iter()
            .filter_map(|g| g.get("description").and_then(Value::as_str).map(ToString::to_string))
            .collect::<Vec<_>>()
    });
    let release_year = data
        .get("release_date")
        .and_then(|rd| rd.get("date"))
        .and_then(Value::as_str)
        .and_then(extract_four_digit_year);
    let header_url = data
        .get("header_image")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let metacritic_score = data
        .get("metacritic")
        .and_then(|m| m.get("score"))
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok());
    let recommendations = data
        .get("recommendations")
        .and_then(|r| r.get("total"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let achievements_total = data
        .get("achievements")
        .and_then(|a| a.get("total"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let price_label = if data.get("is_free").and_then(Value::as_bool).unwrap_or(false) {
        Some("Free".into())
    } else {
        data.get("price_overview")
            .and_then(|p| p.get("final_formatted"))
            .and_then(Value::as_str)
            .map(ToString::to_string)
    };
    let platforms = data.get("platforms").map(|p| {
        let mut out = Vec::new();
        if p.get("windows").and_then(Value::as_bool).unwrap_or(false) {
            out.push("Windows".into());
        }
        if p.get("linux").and_then(Value::as_bool).unwrap_or(false) {
            out.push("Linux".into());
        }
        if p.get("mac").and_then(Value::as_bool).unwrap_or(false) {
            out.push("macOS".into());
        }
        out
    });
    let screenshots = data.get("screenshots").and_then(Value::as_array).map(|arr| {
        arr.iter()
            .filter_map(|s| {
                let id = s.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
                let thumb = s.get("path_thumbnail").and_then(Value::as_str)?.trim();
                let full = s.get("path_full").and_then(Value::as_str).unwrap_or(thumb).trim();
                if thumb.is_empty() {
                    return None;
                }
                Some(SteamScreenshot {
                    id,
                    thumbnail_url: thumb.to_string(),
                    full_url: full.to_string(),
                })
            })
            .take(16)
            .collect::<Vec<_>>()
    });

    Ok(MetadataPatch {
        title,
        developer,
        publisher,
        release_year,
        summary,
        genres,
        proton_tier: None,
        header_url,
        metacritic_score,
        recommendations,
        achievements_total,
        price_label,
        platforms,
        screenshots,
        ..Default::default()
    })
}

fn asset_path_to_url(app_id: u32, raw_path: &str) -> Option<String> {
    let clean = raw_path.trim().trim_start_matches('/');
    if clean.is_empty() {
        return None;
    }
    if clean.starts_with("https://") || clean.starts_with("http://") {
        return Some(clean.to_string());
    }
    Some(format!("{STEAM_ASSET_CDN}/{app_id}/{clean}"))
}

fn pick_english_str(obj: Option<&Value>) -> Option<String> {
    let val = obj?;
    if let Some(s) = val.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    let map = val.as_object()?;
    map.get("english")
        .or_else(|| map.values().next())
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Parses `https://api.steamcmd.net/v1/info/<app_id>` Steam PICS JSON into structured
/// `SteamPicsInfo` (hashed CDN artwork, launch executables, installdir, review %, build ID, depots).
pub fn parse_steamcmd_pics_json(app_id: u32, raw: &str) -> Result<SteamPicsInfo, LauncherError> {
    let root: Value = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("steamcmd pics json error: {e}")))?;
    if root.get("status").and_then(Value::as_str) != Some("success") {
        return Err(LauncherError::NotFound(format!(
            "steamcmd.net returned non-success for app {app_id}"
        )));
    }
    let entry = root
        .get("data")
        .and_then(|d| d.get(app_id.to_string()))
        .ok_or_else(|| LauncherError::NotFound(format!("steamcmd app {app_id} missing")))?;

    let common = entry.get("common");
    let config = entry.get("config");
    let depots = entry.get("depots");

    let name = common
        .and_then(|c| c.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let app_type = common
        .and_then(|c| c.get("type"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let mut developer = None;
    let mut publisher = None;
    if let Some(assocs) = common.and_then(|c| c.get("associations")).and_then(Value::as_object) {
        for item in assocs.values() {
            let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
            let nm = item.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
            if nm.is_empty() {
                continue;
            }
            if kind == "developer" && developer.is_none() {
                developer = Some(nm.to_string());
            } else if kind == "publisher" && publisher.is_none() {
                publisher = Some(nm.to_string());
            }
        }
    }
    if developer.is_none() {
        developer = entry
            .get("extended")
            .and_then(|e| e.get("developer"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
    }

    let release_year = common
        .and_then(|c| c.get("steam_release_date"))
        .and_then(|v| v.as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| v.as_i64()))
        .map(|ts| {
            // Convert Unix epoch seconds to approximate Gregorian year cleanly without chrono dep
            let days = ts.div_euclid(86_400);
            let approx_year = 1970 + ((days * 400) / 146_097);
            approx_year.clamp(1970, 2100) as u16
        });

    let review_percentage = common
        .and_then(|c| c.get("review_percentage"))
        .and_then(|v| v.as_str().and_then(|s| s.parse::<u8>().ok()).or_else(|| v.as_u64().and_then(|n| u8::try_from(n).ok())));
    let metacritic_score = common
        .and_then(|c| c.get("metacritic_score"))
        .and_then(|v| v.as_str().and_then(|s| s.parse::<u8>().ok()).or_else(|| v.as_u64().and_then(|n| u8::try_from(n).ok())));

    let platforms = common
        .and_then(|c| c.get("oslist"))
        .and_then(Value::as_str)
        .map(|raw_os| {
            let mut list = Vec::new();
            let low = raw_os.to_ascii_lowercase();
            if low.contains("windows") {
                list.push("Windows".into());
            }
            if low.contains("linux") {
                list.push("Linux".into());
            }
            if low.contains("macos") || low.contains("mac") {
                list.push("macOS".into());
            }
            list
        })
        .unwrap_or_default();

    let steam_deck_category = common
        .and_then(|c| c.get("steam_deck_compatibility"))
        .and_then(|sd| sd.get("category"))
        .and_then(|v| v.as_str().map(ToString::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))
        .and_then(|code| match code.as_str() {
            "3" => Some("Steam Deck Verified".into()),
            "2" => Some("Steam Deck Playable".into()),
            "1" => Some("Steam Deck Unsupported".into()),
            _ => None,
        });

    let assets = common.and_then(|c| c.get("library_assets_full"));
    let header_url = pick_english_str(common.and_then(|c| c.get("header_image")))
        .and_then(|p| asset_path_to_url(app_id, &p));
    let cover_url = pick_english_str(
        assets
            .and_then(|a| a.get("library_capsule"))
            .and_then(|x| x.get("image2x").or_else(|| x.get("image"))),
    )
    .and_then(|p| asset_path_to_url(app_id, &p));
    let hero_url = pick_english_str(
        assets
            .and_then(|a| a.get("library_hero"))
            .and_then(|x| x.get("image2x").or_else(|| x.get("image"))),
    )
    .and_then(|p| asset_path_to_url(app_id, &p));
    let logo_url = pick_english_str(
        assets
            .and_then(|a| a.get("library_logo"))
            .and_then(|x| x.get("image2x").or_else(|| x.get("image"))),
    )
    .and_then(|p| asset_path_to_url(app_id, &p));

    let install_dir = config
        .and_then(|c| c.get("installdir"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let mut launch_executables = Vec::new();
    if let Some(launches) = config.and_then(|c| c.get("launch")).and_then(Value::as_object) {
        let mut keys: Vec<&String> = launches.keys().collect();
        keys.sort_by_key(|k| k.parse::<u32>().unwrap_or(9999));
        for key in keys {
            if let Some(item) = launches.get(key) {
                if let Some(exe) = item.get("executable").and_then(Value::as_str).map(str::trim) {
                    if !exe.is_empty() {
                        launch_executables.push(SteamLaunchEntry {
                            executable: exe.to_string(),
                            arguments: item
                                .get("arguments")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(ToString::to_string),
                            oslist: item
                                .get("config")
                                .and_then(|c| c.get("oslist"))
                                .and_then(Value::as_str)
                                .map(ToString::to_string),
                            description: item
                                .get("description")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(ToString::to_string),
                        });
                    }
                }
            }
        }
    }

    let build_id = depots
        .and_then(|d| d.get("branches"))
        .and_then(|b| b.get("public"))
        .and_then(|p| p.get("buildid"))
        .and_then(|v| v.as_str().map(ToString::to_string).or_else(|| v.as_u64().map(|n| n.to_string())));

    // Sum maxsize across primary public depots to approximate install footprint
    let mut depot_size_bytes: u64 = 0;
    if let Some(dmap) = depots.and_then(Value::as_object) {
        for (k, val) in dmap {
            if !k.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if val.get("sharedinstall").and_then(Value::as_str) == Some("1") {
                continue;
            }
            if let Some(sz) = val
                .get("maxsize")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
            {
                depot_size_bytes = depot_size_bytes.saturating_add(sz);
            }
        }
    }

    Ok(SteamPicsInfo {
        app_id,
        name,
        app_type,
        developer,
        publisher,
        release_year,
        review_percentage,
        metacritic_score,
        platforms,
        steam_deck_category,
        install_dir,
        build_id,
        depot_size_bytes: (depot_size_bytes > 0).then_some(depot_size_bytes),
        launch_executables,
        cover_url,
        header_url,
        hero_url,
        logo_url,
    })
}

/// Live fetch of Steam PICS AppInfo from `https://api.steamcmd.net/v1/info/<app_id>` (zero auth).
pub fn fetch_steamcmd_pics(app_id: u32) -> Result<SteamPicsInfo, LauncherError> {
    let url = format!("https://api.steamcmd.net/v1/info/{app_id}");
    let body = http_client()?
        .get(&url)
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    parse_steamcmd_pics_json(app_id, &body)
}

/// Parses live Steam Store `api/featuredcategories/` JSON into clean game-only sections.
pub fn parse_steam_featuredcategories_json(raw: &str) -> Result<Vec<SteamFeaturedSection>, LauncherError> {
    let root: Value = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("steam featuredcategories json error: {e}")))?;

    let specs = [
        ("top_sellers", "Top Sellers"),
        ("specials", "Specials"),
        ("new_releases", "New Releases"),
        ("coming_soon", "Coming Soon"),
    ];

    let mut sections = Vec::new();
    for (key, title) in specs {
        let Some(items) = root
            .get(key)
            .and_then(|sec| sec.get("items"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for item in items {
            // Skip hardware / bundles (type == 0 are standard apps/games)
            let item_type = item.get("type").and_then(Value::as_u64).unwrap_or(0);
            if item_type != 0 {
                continue;
            }
            let Some(app_id) = item.get("id").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()) else {
                continue;
            };
            let Some(name) = item.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let low_name = name.to_ascii_lowercase();
            if low_name.contains("steam deck")
                || low_name.contains("steam frame")
                || low_name.contains("steam machine")
                || low_name.contains("steam controller")
                || low_name.contains("valve index")
            {
                continue;
            }
            if !seen.insert(app_id) {
                continue;
            }
            let base = format!("{STEAM_ASSET_CDN}/{app_id}");
            let header_url = item
                .get("header_image")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("{base}/header.jpg"));
            let tiny_image = item
                .get("small_capsule_image")
                .and_then(Value::as_str)
                .unwrap_or(&header_url)
                .to_string();
            let final_cents = item.get("final_price").and_then(Value::as_u64);
            let price_label = match final_cents {
                Some(0) => Some("Free".into()),
                Some(c) => Some(format!("${:.2}", (c as f64) / 100.0)),
                None => None,
            };
            out.push(SteamCatalogMatch {
                app_id,
                title: name.to_string(),
                tiny_image,
                cover_url: format!("{base}/library_600x900.jpg"),
                hero_url: format!("{base}/library_hero.jpg"),
                header_url,
                logo_url: format!("{base}/logo.png"),
                metascore: None,
                price_label,
            });
        }
        if !out.is_empty() {
            sections.push(SteamFeaturedSection {
                key: key.to_string(),
                title: title.to_string(),
                items: out,
            });
        }
    }
    Ok(sections)
}

/// Live fetch of Steam Store featured categories (`Top Sellers`, `Specials`, `New Releases`, `Coming Soon`).
pub fn fetch_steam_featured_catalog() -> Result<Vec<SteamFeaturedSection>, LauncherError> {
    let body = http_client()?
        .get("https://store.steampowered.com/api/featuredcategories/")
        .query(&[("cc", "US"), ("l", "english")])
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    parse_steam_featuredcategories_json(&body)
}

/// Combines SteamCMD.net PICS (`/v1/info/<app_id>`), Steam Store `appdetails` (screenshots +
/// descriptions + achievements), and ProtonDB compatibility into one complete `StoreGameMetadata`.
pub fn fetch_complete_steam_metadata(
    app_id: u32,
    normalized_title: &str,
    fallback_title: Option<&str>,
) -> StoreGameMetadata {
    let pics = fetch_steamcmd_pics(app_id).ok();
    let store = fetch_steam_appdetails(app_id).ok();
    let proton = fetch_protondb_tier(app_id).ok();

    let base = format!("{STEAM_ASSET_CDN}/{app_id}");

    let canonical_title = store
        .as_ref()
        .and_then(|s| s.title.clone())
        .or_else(|| pics.as_ref().and_then(|p| p.name.clone()))
        .or_else(|| fallback_title.map(ToString::to_string));

    let developer = store
        .as_ref()
        .and_then(|s| s.developer.clone())
        .or_else(|| pics.as_ref().and_then(|p| p.developer.clone()));
    let publisher = store
        .as_ref()
        .and_then(|s| s.publisher.clone())
        .or_else(|| pics.as_ref().and_then(|p| p.publisher.clone()));
    let release_year = store
        .as_ref()
        .and_then(|s| s.release_year)
        .or_else(|| pics.as_ref().and_then(|p| p.release_year));
    let summary = store.as_ref().and_then(|s| s.summary.clone());
    let genres = store
        .as_ref()
        .and_then(|s| s.genres.clone())
        .unwrap_or_default();

    let platforms = {
        let sp = store
            .as_ref()
            .and_then(|s| s.platforms.clone())
            .unwrap_or_default();
        if !sp.is_empty() {
            sp
        } else {
            pics.as_ref().map(|p| p.platforms.clone()).unwrap_or_default()
        }
    };

    let metascore = store
        .as_ref()
        .and_then(|s| s.metacritic_score)
        .or_else(|| pics.as_ref().and_then(|p| p.metacritic_score))
        .map(|s| s.to_string());

    // Prefer exact content-hashed CDN paths from SteamCMD PICS, falling back to appdetails/legacy CDN
    let cover_url = pics
        .as_ref()
        .and_then(|p| p.cover_url.clone())
        .or_else(|| Some(format!("{base}/library_600x900.jpg")));
    let header_url = store
        .as_ref()
        .and_then(|s| s.header_url.clone())
        .or_else(|| pics.as_ref().and_then(|p| p.header_url.clone()))
        .or_else(|| Some(format!("{base}/header.jpg")));
    let hero_url = pics
        .as_ref()
        .and_then(|p| p.hero_url.clone())
        .or_else(|| Some(format!("{base}/library_hero.jpg")));
    let logo_url = pics
        .as_ref()
        .and_then(|p| p.logo_url.clone())
        .or_else(|| Some(format!("{base}/logo.png")));

    StoreGameMetadata {
        normalized_title: normalized_title.to_string(),
        canonical_title,
        steam_app_id: Some(app_id),
        developer,
        release_year,
        summary,
        genres,
        proton_tier: proton,
        metascore,
        review_percentage: pics.as_ref().and_then(|p| p.review_percentage),
        build_id: pics.as_ref().and_then(|p| p.build_id.clone()),
        install_dir: pics.as_ref().and_then(|p| p.install_dir.clone()),
        platforms,
        steam_deck_category: pics.as_ref().and_then(|p| p.steam_deck_category.clone()),
        recommendations: store.as_ref().and_then(|s| s.recommendations),
        achievements_total: store.as_ref().and_then(|s| s.achievements_total),
        publisher,
        price_label: store.as_ref().and_then(|s| s.price_label.clone()),
        depot_size_bytes: pics.as_ref().and_then(|p| p.depot_size_bytes),
        launch_executables: pics
            .as_ref()
            .map(|p| p.launch_executables.clone())
            .unwrap_or_default(),
        screenshots: store
            .as_ref()
            .and_then(|s| s.screenshots.clone())
            .unwrap_or_default(),
        cover_url,
        header_url,
        hero_url,
        logo_url,
    }
}

/// Parses public ProtonDB `/api/v1/reports/summaries/<appid>.json` tier into a display label.
pub fn parse_protondb_summary_json(raw: &str) -> Result<String, LauncherError> {
    let v: Value = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("protondb json error: {e}")))?;
    let tier = v
        .get("tier")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_ascii_lowercase();
    let pretty = match tier.as_str() {
        "native" => "Linux Native",
        "platinum" => "ProtonDB Platinum",
        "gold" => "ProtonDB Gold",
        "silver" => "ProtonDB Silver",
        "bronze" => "ProtonDB Bronze",
        "borked" => "ProtonDB Borked",
        _ => "ProtonDB Unrated",
    };
    Ok(pretty.to_string())
}

fn extract_four_digit_year(date_str: &str) -> Option<u16> {
    date_str
        .split(|c: char| !c.is_ascii_digit())
        .find(|tok| tok.len() == 4)
        .and_then(|y| y.parse::<u16>().ok())
        .filter(|&y| (1970..=2100).contains(&y))
}

fn http_client() -> Result<reqwest::blocking::Client, LauncherError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("AtlasLauncher/0.1 (+https://github.com/kllhhrcry/atlas-launcher)")
        .build()
        .map_err(|e| LauncherError::Io(e.to_string()))
}

/// Live zero-config Steam Store `appdetails` fetch.
pub fn fetch_steam_appdetails(app_id: u32) -> Result<MetadataPatch, LauncherError> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&l=english");
    let body = http_client()?
        .get(&url)
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    parse_steam_appdetails_json(app_id, &body)
}

/// Live zero-config ProtonDB compatibility tier fetch.
pub fn fetch_protondb_tier(app_id: u32) -> Result<String, LauncherError> {
    let url = format!("https://www.protondb.com/api/v1/reports/summaries/{app_id}.json");
    let body = http_client()?
        .get(&url)
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    parse_protondb_summary_json(&body)
}

/// Parses Steam Store public `api/storesearch` JSON into rich `SteamCatalogMatch` entries.
pub fn parse_steam_storesearch_json(raw: &str) -> Result<Vec<SteamCatalogMatch>, LauncherError> {
    let root: Value = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("steam storesearch json error: {e}")))?;
    let Some(items) = root.get("items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(app_id) = item.get("id").and_then(Value::as_u64).map(|n| n as u32) else {
            continue;
        };
        let Some(title) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let tiny_image = item
            .get("tiny_image")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let metascore = item
            .get("metascore")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let price_label = item
            .get("price")
            .and_then(|p| p.get("final"))
            .and_then(Value::as_u64)
            .map(|cents| {
                if cents == 0 {
                    "Free".to_string()
                } else {
                    format!("${:.2}", cents as f64 / 100.0)
                }
            });

        let base = format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}"
        );
        out.push(SteamCatalogMatch {
            app_id,
            title: title.to_string(),
            tiny_image,
            cover_url: format!("{base}/library_600x900.jpg"),
            hero_url: format!("{base}/library_hero.jpg"),
            header_url: format!("{base}/header.jpg"),
            logo_url: format!("{base}/logo.png"),
            metascore,
            price_label,
        });
    }
    Ok(out)
}

/// Generates clean search variations for Steam Store lookup (inspired by Ascendara's gameInfoService):
/// strips edition tags (`GOTY`, `Definitive`, `Remastered`, `™®©`), dash suffixes, and colon subtitles.
pub fn generate_search_variations(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut push_unique = |s: String| {
        let t = s.trim().to_string();
        if t.len() >= 2 && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&t)) {
            out.push(t);
        }
    };

    push_unique(trimmed.to_string());

    if let Some((before_dash, _)) = trimmed.split_once(" - ") {
        push_unique(before_dash.to_string());
    }
    if let Some((before_colon, _)) = trimmed.split_once(':') {
        push_unique(before_colon.to_string());
    }

    let cleaned: String = trimmed
        .chars()
        .map(|c| match c {
            '™' | '®' | '©' => ' ',
            ':' | '-' | '–' | '—' => ' ',
            _ => c,
        })
        .collect();
    let edition_words = [
        "edition", "remastered", "goty", "complete", "definitive",
        "enhanced", "ultimate", "deluxe", "premium", "gold", "standard",
        "directors", "cut", "anniversary",
    ];
    let stripped: String = cleaned
        .split_whitespace()
        .filter(|w| !edition_words.contains(&w.to_ascii_lowercase().as_str()))
        .collect::<Vec<_>>()
        .join(" ");
    push_unique(stripped);
    out
}

/// Searches Steam Store across clean title variations, retrying transient 429/5xx once,
/// and returns the best base-game match (distinguishing network failure from genuine no-match).
pub fn search_steam_best_match(query: &str) -> Result<Option<SteamCatalogMatch>, LauncherError> {
    let mut last_err: Option<LauncherError> = None;
    for variant in generate_search_variations(query) {
        match search_steam_store_catalog(&variant) {
            Ok(hits) => {
                if let Some(best) = pick_best_steam_match(&variant, &hits) {
                    return Ok(Some(best.clone()));
                }
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    if let Some(e) = last_err {
        Err(e)
    } else {
        Ok(None)
    }
}

/// Live zero-config Steam Store catalog search (`https://store.steampowered.com/api/storesearch/`).
pub fn search_steam_store_catalog(query: &str) -> Result<Vec<SteamCatalogMatch>, LauncherError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client()?;
    let mut last_err = None;
    for attempt in 0..2 {
        match client
            .get("https://store.steampowered.com/api/storesearch/")
            .query(&[("term", trimmed), ("l", "english"), ("cc", "US")])
            .send()
        {
            Ok(resp) if resp.status().as_u16() == 429 || resp.status().is_server_error() => {
                last_err = Some(LauncherError::Io(format!("Steam search HTTP {}", resp.status())));
                if attempt == 0 {
                    std::thread::sleep(Duration::from_millis(800));
                }
            }
            Ok(resp) => {
                let body = resp.text().map_err(|e| LauncherError::Io(e.to_string()))?;
                return parse_steam_storesearch_json(&body);
            }
            Err(e) => {
                last_err = Some(LauncherError::Io(e.to_string()));
                if attempt == 0 {
                    std::thread::sleep(Duration::from_millis(600));
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| LauncherError::Io("steam search failed".into())))
}

fn norm_tokens(s: &str) -> String {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Picks the best-matching Steam Store search result for `query` (preferring exact
/// normalized title matches, then prefix matches, then highest token overlap).
pub fn pick_best_steam_match<'a>(
    query: &str,
    hits: &'a [SteamCatalogMatch],
) -> Option<&'a SteamCatalogMatch> {
    let q_norm = norm_tokens(query);
    if q_norm.is_empty() || hits.is_empty() {
        return hits.first();
    }
    let q_words: std::collections::HashSet<&str> = q_norm.split_whitespace().collect();

    hits.iter()
        .map(|h| {
            let h_norm = norm_tokens(&h.title);
            let mut score: i32 = 0;
            if h_norm == q_norm {
                score += 1000;
            } else if h_norm.starts_with(&q_norm) {
                score += 500 - (h_norm.len() as i32 - q_norm.len() as i32).max(0);
            } else if q_norm.starts_with(&h_norm) {
                score += 420;
            }
            let h_words: std::collections::HashSet<&str> = h_norm.split_whitespace().collect();
            let overlap = q_words.intersection(&h_words).count() as i32;
            let extra = h_words.difference(&q_words).count() as i32;
            score += overlap * 80 - extra * 20;
            // Avoid soundtracks / DLC / demos when matching a base game title
            if h_norm.contains("soundtrack") || h_norm.contains("ost") || h_norm.ends_with(" demo") {
                score -= 400;
            }
            (score, h)
        })
        .max_by_key(|(score, _)| *score)
        .filter(|(score, _)| *score > 0)
        .map(|(_, h)| h)
}

/// Optional SteamGridDB cover lookup when the user provides a keyring-stored API key.
pub fn fetch_steamgriddb_cover(steam_app_id: u32, api_key: &str) -> Result<Option<String>, LauncherError> {
    let key = api_key.trim();
    if key.is_empty() {
        return Ok(None);
    }
    let url = format!("https://www.steamgriddb.com/api/v2/grids/steam/{steam_app_id}?dimensions=600x900");
    let body = http_client()?
        .get(&url)
        .header("Authorization", format!("Bearer {key}"))
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    let v: Value = serde_json::from_str(&body)
        .map_err(|e| LauncherError::Validation(format!("steamgriddb json error: {e}")))?;
    Ok(v.get("data")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|g| g.get("url"))
        .and_then(Value::as_str)
        .map(ToString::to_string))
}
