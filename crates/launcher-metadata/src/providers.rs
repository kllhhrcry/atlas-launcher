use launcher_domain::LauncherError;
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
