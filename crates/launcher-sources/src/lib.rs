use launcher_domain::{LauncherError, SourceCatalogItem, SourceTransferOption};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Supported neutral transfer URIs declared inside user-supplied JSON source manifests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "protocol", rename_all = "lowercase")]
pub enum ReleaseTransfer {
    Https {
        url: String,
        #[serde(default)]
        sha256: Option<String>,
        #[serde(default)]
        size_bytes: Option<u64>,
    },
    Torrent {
        magnet: String,
        #[serde(default)]
        size_bytes: Option<u64>,
    },
}

/// One game entry inside a neutral user-supplied source JSON manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceGameEntry {
    pub title: String,
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub upload_date: Option<String>,
    #[serde(default)]
    pub size_label: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    pub transfers: Vec<ReleaseTransfer>,
}

/// Neutral user-supplied JSON catalog manifest (`schemaVersion = 1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceManifest {
    pub schema_version: u32,
    pub source_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub games: Vec<SourceGameEntry>,
}

/// A single source's release option merged onto a `UnifiedCatalogGame`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedRelease {
    pub source_id: String,
    pub source_name: String,
    pub version: Option<String>,
    pub transfers: Vec<ReleaseTransfer>,
}

/// Deduplicated multi-source catalog item (`SourceGame` -> `UnifiedGame`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedCatalogGame {
    pub dedup_key: String,
    pub title: String,
    pub steam_app_id: Option<u32>,
    pub summary: String,
    pub genres: Vec<String>,
    pub releases: Vec<MergedRelease>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceHealth {
    pub source_id: String,
    pub ok: bool,
    pub consecutive_failures: u32,
    pub last_error: Option<String>,
    pub item_count: usize,
}

/// Tracks health and failure counts per configured source feed.
#[derive(Debug, Default)]
pub struct SourceHealthLedger {
    entries: HashMap<String, SourceHealth>,
}

impl SourceHealthLedger {
    pub fn record_success(&mut self, source_id: &str, item_count: usize) {
        self.entries.insert(
            source_id.to_string(),
            SourceHealth {
                source_id: source_id.to_string(),
                ok: true,
                consecutive_failures: 0,
                last_error: None,
                item_count,
            },
        );
    }

    pub fn record_failure(&mut self, source_id: &str, err: impl Into<String>) {
        let entry = self
            .entries
            .entry(source_id.to_string())
            .or_insert_with(|| SourceHealth {
                source_id: source_id.to_string(),
                ok: false,
                consecutive_failures: 0,
                last_error: None,
                item_count: 0,
            });
        entry.ok = false;
        entry.consecutive_failures += 1;
        entry.last_error = Some(err.into());
    }

    pub fn snapshot(&self) -> Vec<SourceHealth> {
        self.entries.values().cloned().collect()
    }
}

/// Extracts a clean, human-readable game title from a raw release string while preserving
/// original capitalization (stripping version tokens like `v1.5.78`, `Build 1234`, `Portable`,
/// `Repack`, and bracketed/parenthesized release notes).
pub fn clean_display_title(raw: &str) -> String {
    let mut stripped = String::with_capacity(raw.len());
    let mut depth_sq = 0u32;
    let mut depth_pa = 0u32;
    for ch in raw.chars() {
        match ch {
            '[' => depth_sq += 1,
            ']' => depth_sq = depth_sq.saturating_sub(1),
            '(' => depth_pa += 1,
            ')' => depth_pa = depth_pa.saturating_sub(1),
            _ if depth_sq == 0 && depth_pa == 0 => stripped.push(ch),
            _ => {}
        }
    }
    let base = if stripped.trim().len() >= 2 {
        stripped.trim()
    } else {
        raw.trim()
    };

    let mut kept: Vec<&str> = Vec::new();
    for tok in base.split_whitespace() {
        let lower = tok.to_ascii_lowercase();
        let trimmed_lower = lower.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        let is_version = trimmed_lower.starts_with('v')
            && trimmed_lower.len() >= 2
            && trimmed_lower
                .as_bytes()
                .get(1)
                .map(|b| b.is_ascii_digit())
                .unwrap_or(false);
        let is_release_tag = matches!(
            trimmed_lower,
            "build"
                | "portable"
                | "repack"
                | "gog"
                | "steamrip"
                | "multi"
                | "dlcs"
                | "alpha"
                | "beta"
                | "patch"
                | "hotfix"
                | "update"
                | "x64"
                | "win64"
                | "linux"
        );
        if (is_version || is_release_tag) && !kept.is_empty() {
            break;
        }
        kept.push(tok);
    }

    let joined = kept
        .join(" ")
        .trim_end_matches(|c: char| matches!(c, '-' | ':' | '|' | '/' | '+'))
        .trim()
        .to_string();

    if joined.is_empty() {
        raw.trim().to_string()
    } else {
        joined
    }
}

/// Normalizes a raw release or game title into clean lowercase space-separated tokens
/// for fast SQLite FTS5 indexing and cross-feed matching.
pub fn normalize_title(raw: &str) -> String {
    // Strip bracketed/parenthesized release annotations when a non-empty base title remains.
    let mut stripped = String::with_capacity(raw.len());
    let mut depth_sq = 0u32;
    let mut depth_pa = 0u32;
    for ch in raw.chars() {
        match ch {
            '[' => depth_sq += 1,
            ']' => depth_sq = depth_sq.saturating_sub(1),
            '(' => depth_pa += 1,
            ')' => depth_pa = depth_pa.saturating_sub(1),
            _ if depth_sq == 0 && depth_pa == 0 => stripped.push(ch),
            _ => {}
        }
    }
    let candidate = if stripped.trim().len() >= 2 {
        stripped.as_str()
    } else {
        raw
    };

    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in candidate.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }

    // Drop trailing version tokens like "v1", "v0", "build", "repack", "gog" while keeping at least 1 token.
    let mut out = Vec::new();
    for (i, tok) in tokens.iter().enumerate() {
        let is_ver = tok.starts_with('v')
            && tok.len() >= 2
            && tok[1..].chars().all(|c| c.is_ascii_digit());
        let is_pure_digits = i > 0 && tok.chars().all(|c| c.is_ascii_digit()) && tok.len() >= 4;
        if (is_ver && !out.is_empty())
            || matches!(tok.as_str(), "build" | "portable" | "repack") && !out.is_empty()
        {
            break;
        }
        if is_pure_digits && tokens.get(i.saturating_sub(1)).map(String::as_str) == Some("build") {
            continue;
        }
        out.push(tok.clone());
    }
    if out.is_empty() {
        tokens.join(" ")
    } else {
        out.join(" ")
    }
}

/// Formats byte counts into a human-readable size label when a feed omits `fileSize`.
pub fn format_size_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else if bytes as f64 >= MB {
        format!("{:.0} MB", bytes as f64 / MB)
    } else if bytes > 0 {
        format!("{} KB", (bytes / 1024).max(1))
    } else {
        String::new()
    }
}

/// Converts every game entry in a validated `SourceManifest` into persisted `SourceCatalogItem` rows.
pub fn manifest_to_catalog_items(manifest: &SourceManifest) -> Vec<SourceCatalogItem> {
    manifest
        .games
        .iter()
        .enumerate()
        .map(|(idx, g)| {
            let norm = normalize_title(&g.title);
            let dedup_key = dedup_key_for(&norm, g.steam_app_id);
            let transfers: Vec<SourceTransferOption> = g
                .transfers
                .iter()
                .map(|t| match t {
                    ReleaseTransfer::Https {
                        url,
                        sha256,
                        size_bytes,
                    } => SourceTransferOption {
                        protocol: "https".into(),
                        uri: url.clone(),
                        sha256: sha256.clone(),
                        size_bytes: *size_bytes,
                    },
                    ReleaseTransfer::Torrent { magnet, size_bytes } => SourceTransferOption {
                        protocol: "torrent".into(),
                        uri: magnet.clone(),
                        sha256: None,
                        size_bytes: *size_bytes,
                    },
                })
                .collect();

            let inferred_bytes = g
                .size_bytes
                .or_else(|| transfers.iter().find_map(|t| t.size_bytes));
            let size_label = g.size_label.clone().or_else(|| {
                inferred_bytes
                    .map(format_size_bytes)
                    .filter(|s| !s.is_empty())
            });

            SourceCatalogItem {
                id: format!("{}:{}", manifest.source_id, idx),
                source_id: manifest.source_id.clone(),
                source_name: manifest.name.clone(),
                dedup_key,
                title: g.title.clone(),
                normalized_title: norm,
                steam_app_id: g.steam_app_id,
                version: g.version.clone(),
                upload_date: g.upload_date.clone(),
                size_label,
                size_bytes: inferred_bytes,
                transfers,
            }
        })
        .collect()
}

/// Computes a deterministic deduplication key (`steam:<id>` when Steam AppID exists,
/// else normalized alphanumeric title slug).
pub fn dedup_key_for(title: &str, steam_app_id: Option<u32>) -> String {
    if let Some(id) = steam_app_id {
        return format!("steam:{id}");
    }
    let norm: String = title
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    format!("title:{norm}")
}

/// Parses and validates a neutral v1 source JSON manifest.
pub fn parse_and_validate_manifest(raw: &str) -> Result<SourceManifest, LauncherError> {
    let manifest: SourceManifest = serde_json::from_str(raw)
        .map_err(|e| LauncherError::Validation(format!("invalid source JSON: {e}")))?;

    if manifest.schema_version != 1 {
        return Err(LauncherError::Validation(format!(
            "unsupported schemaVersion {}, expected 1",
            manifest.schema_version
        )));
    }
    if manifest.source_id.trim().is_empty() || manifest.name.trim().is_empty() {
        return Err(LauncherError::Validation(
            "sourceId and name must be non-empty".into(),
        ));
    }
    for game in &manifest.games {
        if game.title.trim().is_empty() {
            return Err(LauncherError::Validation("game title cannot be empty".into()));
        }
        if game.transfers.is_empty() {
            return Err(LauncherError::Validation(format!(
                "game '{}' declares zero transfer URLs",
                game.title
            )));
        }
        for t in &game.transfers {
            match t {
                ReleaseTransfer::Https { url, .. } => {
                    if !(url.starts_with("https://") || url.starts_with("http://")) {
                        return Err(LauncherError::Validation(format!(
                            "invalid http(s) URL in '{}': {url}",
                            game.title
                        )));
                    }
                }
                ReleaseTransfer::Torrent { magnet, .. } => {
                    if !magnet.starts_with("magnet:?") {
                        return Err(LauncherError::Validation(format!(
                            "invalid magnet URI in '{}'",
                            game.title
                        )));
                    }
                }
            }
        }
    }
    Ok(manifest)
}

/// Deduplicates and merges game entries across any number of configured source manifests.
pub fn merge_manifests(manifests: &[SourceManifest]) -> Vec<UnifiedCatalogGame> {
    let mut merged: BTreeMap<String, UnifiedCatalogGame> = BTreeMap::new();

    for manifest in manifests {
        for g in &manifest.games {
            let key = dedup_key_for(&g.title, g.steam_app_id);
            let entry = merged.entry(key.clone()).or_insert_with(|| UnifiedCatalogGame {
                dedup_key: key,
                title: g.title.clone(),
                steam_app_id: g.steam_app_id,
                summary: g.summary.clone().unwrap_or_default(),
                genres: g.genres.clone(),
                releases: Vec::new(),
            });
            if entry.summary.is_empty() {
                if let Some(s) = &g.summary {
                    entry.summary = s.clone();
                }
            }
            for genre in &g.genres {
                if !entry.genres.contains(genre) {
                    entry.genres.push(genre.clone());
                }
            }
            entry.releases.push(MergedRelease {
                source_id: manifest.source_id.clone(),
                source_name: manifest.name.clone(),
                version: g.version.clone(),
                transfers: g.transfers.clone(),
            });
        }
    }

    merged.into_values().collect()
}

/// Parses human-readable size strings like `"9.1 GB"`, `"1,250 MB"`, `"750 MB"`, or `"1.4 GiB"` into bytes.
pub fn parse_human_size_bytes(raw: &str) -> Option<u64> {
    let cleaned: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|&c| c != ',')
        .collect();
    let num_end = cleaned
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(cleaned.len());
    let val: f64 = cleaned[..num_end].trim().parse().ok()?;
    let unit = cleaned[num_end..].trim();
    let mult: f64 = match unit {
        "B" | "" => 1.0,
        "K" | "KB" | "KIB" => 1024.0,
        "M" | "MB" | "MIB" => 1024.0 * 1024.0,
        "G" | "GB" | "GIB" => 1024.0 * 1024.0 * 1024.0,
        "T" | "TB" | "TIB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((val * mult).round() as u64)
}

fn normalize_upload_date(raw: Option<String>) -> Option<String> {
    let s = raw?.trim().to_string();
    if s.is_empty() {
        return None;
    }
    // Trim ISO-8601 timestamps like "2026-03-01T14:22:00.000Z" to "2026-03-01" for crisp UI display.
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        return Some(s[..10].to_string());
    }
    Some(s)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Extracts one or more valid HTTP(S) `.json` source URLs from user input.
/// Supports newline/space-separated URLs and deep-link wrappers carrying `?urls=https%3A%2F%2F...`
/// or `?url=https%3A%2F%2F...` query parameters.
pub fn extract_feed_urls(raw_input: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for token in raw_input.split_whitespace() {
        let trimmed = token.trim().trim_matches(|c| matches!(c, '"' | '\'' | '<' | '>' | ','));
        if trimmed.is_empty() {
            continue;
        }
        if let Some(q_idx) = trimmed.find('?') {
            let query = &trimmed[q_idx + 1..];
            let mut extracted_param = false;
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if matches!(k.to_ascii_lowercase().as_str(), "url" | "urls" | "source") {
                        for part in percent_decode(v).split(',') {
                            let cand = part.trim();
                            if cand.starts_with("https://") || cand.starts_with("http://") {
                                if !urls.iter().any(|u| u == cand) {
                                    urls.push(cand.to_string());
                                }
                                extracted_param = true;
                            }
                        }
                    }
                }
            }
            if extracted_param {
                continue;
            }
        }
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            if !urls.iter().any(|u| u == trimmed) {
                urls.push(trimmed.to_string());
            }
        }
    }
    urls
}

fn is_dangerous_uri_scheme(lower_uri: &str) -> bool {
    lower_uri.starts_with("javascript:")
        || lower_uri.starts_with("vbscript:")
        || lower_uri.starts_with("file:")
        || lower_uri.starts_with("data:")
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FlatDownloadItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    uris: Vec<String>,
    #[serde(default)]
    upload_date: Option<String>,
    #[serde(default)]
    file_size: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FlatCommunityFeed {
    #[serde(default)]
    name: String,
    downloads: Vec<FlatDownloadItem>,
}

/// Auto-detects and validates either:
/// 1. Atlas structured v1 manifests (`{ schemaVersion: 1, sourceId, name, games: [...] }`), or
/// 2. Flat community JSON feeds (`{ name, downloads: [{ title, uris[], uploadDate, fileSize }] }`).
/// Strips UTF-8 BOMs, normalizes ISO upload dates, and handles real-world community feeds with
/// thousands of items while strictly blocking unsafe `javascript:`/`file:`/`data:` URI schemes.
pub fn parse_any_source_manifest(raw: &str) -> Result<SourceManifest, LauncherError> {
    parse_any_source_manifest_with_hint(raw, None)
}

pub fn parse_any_source_manifest_with_hint(
    raw: &str,
    name_hint: Option<&str>,
) -> Result<SourceManifest, LauncherError> {
    let clean_raw = raw.trim_start_matches('\u{feff}').trim();
    let val: serde_json::Value = serde_json::from_str(clean_raw)
        .map_err(|e| LauncherError::Validation(format!("invalid source JSON: {e}")))?;

    if val.get("schemaVersion").is_some() {
        return parse_and_validate_manifest(clean_raw);
    }

    if val.get("downloads").and_then(serde_json::Value::as_array).is_some() {
        let flat: FlatCommunityFeed = serde_json::from_value(val)
            .map_err(|e| LauncherError::Validation(format!("invalid flat feed JSON: {e}")))?;
        let name = {
            let trimmed = flat.name.trim();
            if !trimmed.is_empty() {
                trimmed.to_string()
            } else if let Some(hint) = name_hint.map(str::trim).filter(|s| !s.is_empty()) {
                hint.to_string()
            } else {
                return Err(LauncherError::Validation("feed name cannot be empty".into()));
            }
        };
        let slug: String = name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let source_id = slug.trim_matches('-').to_string();
        if source_id.is_empty() {
            return Err(LauncherError::Validation("feed name yields empty sourceId".into()));
        }

        let mut games = Vec::with_capacity(flat.downloads.len());
        for item in flat.downloads {
            let title = item.title.trim().to_string();
            if title.is_empty() {
                continue;
            }
            let size_label = item
                .file_size
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("n/a"))
                .map(ToString::to_string);
            let size_bytes = size_label.as_deref().and_then(parse_human_size_bytes);
            let mut transfers = Vec::new();
            let mut seen_uris = std::collections::HashSet::new();
            for uri in item.uris {
                let u = uri.trim();
                if u.is_empty() {
                    continue;
                }
                let lower = u.to_ascii_lowercase();
                if is_dangerous_uri_scheme(&lower) {
                    return Err(LauncherError::Validation(format!(
                        "blocked unsupported URI scheme in '{title}'"
                    )));
                }
                if !seen_uris.insert(u.to_string()) {
                    continue;
                }
                if lower.starts_with("https://") || lower.starts_with("http://") {
                    transfers.push(ReleaseTransfer::Https {
                        url: u.to_string(),
                        sha256: None,
                        size_bytes,
                    });
                } else if lower.starts_with("magnet:?") {
                    transfers.push(ReleaseTransfer::Torrent {
                        magnet: u.to_string(),
                        size_bytes,
                    });
                }
            }
            if transfers.is_empty() {
                continue;
            }
            games.push(SourceGameEntry {
                title,
                steam_app_id: None,
                version: None,
                upload_date: normalize_upload_date(item.upload_date),
                size_label,
                size_bytes,
                summary: None,
                genres: Vec::new(),
                transfers,
            });
        }

        return Ok(SourceManifest {
            schema_version: 1,
            source_id,
            name,
            description: "Imported community JSON source feed".into(),
            games,
        });
    }

    Err(LauncherError::Validation(
        "unrecognized source JSON: expected Atlas v1 (schemaVersion) or flat feed (name + downloads[])".into(),
    ))
}

fn infer_name_hint_from_url(url: &str) -> Option<String> {
    let without_query = url.split('?').next().unwrap_or(url);
    let seg = without_query.rsplit('/').next()?.trim();
    let stem = seg.strip_suffix(".json").unwrap_or(seg).trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.replace(['-', '_'], " "))
    }
}

/// Fetches and validates a user-supplied HTTP(S) JSON source manifest URL live.
pub fn fetch_manifest_url(url: &str) -> Result<SourceManifest, LauncherError> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(LauncherError::Validation(
            "source manifest URL must start with http:// or https://".into(),
        ));
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .user_agent("AtlasLauncher/0.1 (+https://github.com/kllhhrcry/atlas-launcher)")
        .build()
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    let resp = client
        .get(url)
        .header("Accept", "application/json, text/plain;q=0.9, */*;q=0.5")
        .send()
        .map_err(|e| LauncherError::Io(format!("network error fetching {url}: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(LauncherError::Io(format!(
            "HTTP {status} while fetching source feed {url}"
        )));
    }
    let body = resp
        .text()
        .map_err(|e| LauncherError::Io(format!("failed reading response from {url}: {e}")))?;
    let hint = infer_name_hint_from_url(url);
    parse_any_source_manifest_with_hint(&body, hint.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_deduplicates_across_multiple_sources() {
        let nas = parse_and_validate_manifest(
            r#"{
                "schemaVersion": 1,
                "sourceId": "personal-nas",
                "name": "Personal NAS",
                "games": [{
                    "title": "Hollow Knight",
                    "steamAppId": 367520,
                    "version": "1.5.78",
                    "genres": ["Metroidvania"],
                    "transfers": [{"protocol": "https", "url": "https://nas.local/hk.zip"}]
                }]
            }"#,
        )
        .expect("nas valid");

        let mirror = parse_and_validate_manifest(
            r#"{
                "schemaVersion": 1,
                "sourceId": "open-mirror",
                "name": "Open Mirror",
                "games": [{
                    "title": "Hollow Knight (Linux)",
                    "steamAppId": 367520,
                    "version": "1.5.78",
                    "genres": ["Indie"],
                    "transfers": [{"protocol": "torrent", "magnet": "magnet:?xt=urn:btih:0123456789abcdef"}]
                }]
            }"#,
        )
        .expect("mirror valid");

        let unified = merge_manifests(&[nas, mirror]);
        assert_eq!(unified.len(), 1);
        assert_eq!(unified[0].dedup_key, "steam:367520");
        assert_eq!(unified[0].releases.len(), 2);
        assert_eq!(unified[0].genres, vec!["Metroidvania", "Indie"]);
    }

    #[test]
    fn rejects_invalid_schema_or_unsafe_url() {
        let bad = r#"{"schemaVersion":2,"sourceId":"x","name":"X","games":[]}"#;
        assert!(parse_and_validate_manifest(bad).is_err());

        let bad_url = r#"{"schemaVersion":1,"sourceId":"x","name":"X","games":[{"title":"G","transfers":[{"protocol":"https","url":"javascript:alert(1)"}]}]}"#;
        assert!(parse_and_validate_manifest(bad_url).is_err());
    }

    #[test]
    fn auto_detects_flat_community_json_feed_format() {
        let flat = r#"{
            "name": "Open Indie Mirrors",
            "downloads": [
                {
                    "title": "Veloren v0.16",
                    "uris": [
                        "https://mirrors.example.org/veloren-0.16.zip",
                        "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"
                    ],
                    "uploadDate": "2026-03-01",
                    "fileSize": "1.5 GB"
                }
            ]
        }"#;
        let parsed = parse_any_source_manifest(flat).expect("flat feed parsed");
        assert_eq!(parsed.source_id, "open-indie-mirrors");
        assert_eq!(parsed.games.len(), 1);
        assert_eq!(parsed.games[0].transfers.len(), 2);
        assert_eq!(parse_human_size_bytes("1.5 GB"), Some(1_610_612_736));

        let bad_flat = r#"{"name":"Bad","downloads":[{"title":"X","uris":["javascript:alert(1)"]}]}"#;
        assert!(parse_any_source_manifest(bad_flat).is_err());

        let items = manifest_to_catalog_items(&parsed);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].normalized_title, "veloren");
        assert_eq!(items[0].size_label.as_deref(), Some("1.5 GB"));
        assert_eq!(items[0].upload_date.as_deref(), Some("2026-03-01"));
        assert_eq!(items[0].transfers.len(), 2);
        assert_eq!(
            normalize_title("Hollow Knight: Voidheart [v1.5.78] (GOG)"),
            "hollow knight voidheart"
        );
    }

    #[test]
    fn handles_bom_iso_dates_comma_sizes_and_multi_url_extraction() {
        let bom_json = "\u{feff}{\"name\":\"Community Mirror\",\"downloads\":[{\"title\":\"Game A\",\"uris\":[\"\",\"HTTPS://mirror.example/a.zip\",\"MAGNET:?xt=urn:btih:0123456789abcdef\"],\"uploadDate\":\"2026-03-14T18:30:00.000Z\",\"fileSize\":\"1,250 MB\"}]}";
        let parsed = parse_any_source_manifest(bom_json).expect("bom flat feed parsed");
        assert_eq!(parsed.games.len(), 1);
        assert_eq!(parsed.games[0].upload_date.as_deref(), Some("2026-03-14"));
        assert_eq!(parsed.games[0].transfers.len(), 2);
        assert_eq!(parse_human_size_bytes("1,250 MB"), Some(1_310_720_000));

        let extracted = extract_feed_urls(
            "https://example.org/a.json\napp://install-source?urls=https%3A%2F%2Fexample.org%2Fb.json",
        );
        assert_eq!(
            extracted,
            vec![
                "https://example.org/a.json".to_string(),
                "https://example.org/b.json".to_string()
            ]
        );
        assert_eq!(
            clean_display_title("Hollow Knight v1.5.78 (Linux + Windows Archive)"),
            "Hollow Knight"
        );
        assert_eq!(clean_display_title("Celeste v1.4.0.0 Portable"), "Celeste");
        assert_eq!(clean_display_title("Balatro v1.0.1o"), "Balatro");
        assert_eq!(
            clean_display_title("Veloren v0.16 Open-Source Voxel RPG"),
            "Veloren"
        );
        assert_eq!(
            clean_display_title("0 A.D. Alpha 27 Empires Ascendant"),
            "0 A.D."
        );
    }
}
