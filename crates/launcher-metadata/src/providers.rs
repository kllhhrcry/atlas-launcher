use launcher_domain::{LauncherError, SteamCatalogMatch};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// Partial metadata patch emitted by any provider in the waterfall.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataPatch {
    pub title: Option<String>,
    pub developer: Option<String>,
    pub release_year: Option<u16>,
    pub summary: Option<String>,
    pub genres: Option<Vec<String>>,
    pub proton_tier: Option<String>,
    pub header_url: Option<String>,
}

/// Optional user-supplied credentials (stored in OS keyring / env, never SQLite).
#[derive(Debug, Clone, Default)]
pub struct OptionalApiKeys {
    pub igdb_client_id: Option<String>,
    pub igdb_access_token: Option<String>,
    pub steamgriddb_api_key: Option<String>,
}

/// Parses public Steam Store `api/appdetails?appids=<id>` JSON into a clean `MetadataPatch`.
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

    Ok(MetadataPatch {
        title,
        developer,
        release_year,
        summary,
        genres,
        proton_tier: None,
        header_url,
    })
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

/// Live zero-config Steam Store catalog search (`https://store.steampowered.com/api/storesearch/`).
pub fn search_steam_store_catalog(query: &str) -> Result<Vec<SteamCatalogMatch>, LauncherError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let body = http_client()?
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("term", trimmed), ("l", "english"), ("cc", "US")])
        .send()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .text()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    parse_steam_storesearch_json(&body)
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
