use launcher_domain::LauncherError;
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
}
