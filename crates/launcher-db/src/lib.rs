pub mod seed;

use launcher_domain::{
    AppSettings, Game, GamePalette, LauncherError, SourceCatalogItem, SourceFeed,
    SourceTransferOption, SteamLaunchEntry, SteamScreenshot, StoreGameCard, StoreGameMetadata,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

const MIGRATION_0001: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS games (
    id TEXT PRIMARY KEY,
    dedup_key TEXT UNIQUE NOT NULL,
    title TEXT NOT NULL,
    steam_app_id INTEGER,
    developer TEXT NOT NULL DEFAULT '',
    release_year INTEGER,
    summary TEXT NOT NULL DEFAULT '',
    genres_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL DEFAULT 'Local',
    installed INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0,
    playtime_seconds INTEGER NOT NULL DEFAULT 0,
    last_played_label TEXT NOT NULL DEFAULT 'Never',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    size_label TEXT NOT NULL DEFAULT '0 GB',
    achievements_unlocked INTEGER NOT NULL DEFAULT 0,
    achievements_total INTEGER NOT NULL DEFAULT 0,
    proton_tier TEXT NOT NULL DEFAULT 'Native',
    hltb_main TEXT NOT NULL DEFAULT '-',
    hltb_extras TEXT NOT NULL DEFAULT '-',
    hltb_complete TEXT NOT NULL DEFAULT '-',
    cover_url TEXT NOT NULL DEFAULT '',
    hero_url TEXT NOT NULL DEFAULT '',
    logo_url TEXT NOT NULL DEFAULT '',
    header_url TEXT NOT NULL DEFAULT '',
    palette_json TEXT NOT NULL DEFAULT '{}',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    manifest_url TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    item_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS game_launch_configs (
    game_id TEXT PRIMARY KEY,
    executable_path TEXT NOT NULL DEFAULT '',
    launch_args TEXT NOT NULL DEFAULT '',
    runner TEXT NOT NULL DEFAULT 'auto',
    boost_enabled INTEGER NOT NULL DEFAULT 1
);
"#;

const MIGRATION_0002_CATALOG: &str = r#"
CREATE TABLE IF NOT EXISTS source_catalog_items (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL,
    dedup_key TEXT NOT NULL,
    title TEXT NOT NULL,
    normalized_title TEXT NOT NULL,
    steam_app_id INTEGER,
    version TEXT,
    upload_date TEXT,
    size_label TEXT,
    size_bytes INTEGER,
    transfers_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_source_catalog_source ON source_catalog_items(source_id);
CREATE INDEX IF NOT EXISTS idx_source_catalog_dedup ON source_catalog_items(dedup_key);
CREATE INDEX IF NOT EXISTS idx_source_catalog_steam ON source_catalog_items(steam_app_id);

CREATE VIRTUAL TABLE IF NOT EXISTS source_catalog_fts
    USING fts5(title, normalized_title, content='source_catalog_items', content_rowid='rowid');

CREATE TRIGGER IF NOT EXISTS trg_source_catalog_ai AFTER INSERT ON source_catalog_items BEGIN
    INSERT INTO source_catalog_fts(rowid, title, normalized_title)
    VALUES (new.rowid, new.title, new.normalized_title);
END;

CREATE TRIGGER IF NOT EXISTS trg_source_catalog_ad AFTER DELETE ON source_catalog_items BEGIN
    INSERT INTO source_catalog_fts(source_catalog_fts, rowid, title, normalized_title)
    VALUES ('delete', old.rowid, old.title, old.normalized_title);
END;

CREATE TRIGGER IF NOT EXISTS trg_source_catalog_au AFTER UPDATE ON source_catalog_items BEGIN
    INSERT INTO source_catalog_fts(source_catalog_fts, rowid, title, normalized_title)
    VALUES ('delete', old.rowid, old.title, old.normalized_title);
    INSERT INTO source_catalog_fts(rowid, title, normalized_title)
    VALUES (new.rowid, new.title, new.normalized_title);
END;
"#;

const MIGRATION_0003_ART_CACHE: &str = r#"
CREATE TABLE IF NOT EXISTS catalog_art_cache (
    normalized_title TEXT PRIMARY KEY,
    steam_app_id INTEGER,
    cover_url TEXT NOT NULL DEFAULT '',
    header_url TEXT NOT NULL DEFAULT '',
    hero_url TEXT NOT NULL DEFAULT '',
    resolved_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_source_catalog_norm ON source_catalog_items(normalized_title);
"#;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLaunchConfig {
    pub game_id: String,
    pub executable_path: String,
    pub launch_args: String,
    pub runner: String,
    pub boost_enabled: bool,
}

impl GameLaunchConfig {
    pub fn default_for(game_id: &str) -> Self {
        Self {
            game_id: game_id.to_string(),
            executable_path: String::new(),
            launch_args: String::new(),
            runner: "auto".into(),
            boost_enabled: true,
        }
    }
}

/// Sanitizes an arbitrary query string into a safe SQLite FTS5 MATCH expression.
/// Each alphanumeric token becomes a quoted prefix term joined with AND (e.g. `"hollow"* "knight"*`).
pub fn build_fts5_query(raw: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    if tokens.is_empty() {
        return None;
    }
    let expr = tokens
        .into_iter()
        .take(12)
        .map(|t| format!("\"{t}\"*"))
        .collect::<Vec<_>>()
        .join(" ");
    Some(expr)
}

fn normalize_for_match(raw: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens.join(" ")
}

fn clean_fallback_title(raw: &str) -> String {
    let mut stripped = String::with_capacity(raw.len());
    let mut sq = 0u32;
    let mut pa = 0u32;
    for ch in raw.chars() {
        match ch {
            '[' => sq += 1,
            ']' => sq = sq.saturating_sub(1),
            '(' => pa += 1,
            ')' => pa = pa.saturating_sub(1),
            _ if sq == 0 && pa == 0 => stripped.push(ch),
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
        let trimmed = lower.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        let is_ver = trimmed.starts_with('v')
            && trimmed.len() >= 2
            && trimmed.as_bytes().get(1).map(|b| b.is_ascii_digit()).unwrap_or(false);
        let is_tag = matches!(
            trimmed,
            "build" | "portable" | "repack" | "gog" | "steamrip" | "alpha" | "beta" | "patch" | "update" | "x64" | "win64" | "linux"
        );
        if (is_ver || is_tag) && !kept.is_empty() {
            break;
        }
        kept.push(tok);
    }
    let out = kept
        .join(" ")
        .trim_end_matches(|c: char| matches!(c, '-' | ':' | '|' | '/' | '+'))
        .trim()
        .to_string();
    if out.is_empty() { raw.trim().to_string() } else { out }
}

/// Thread-safe SQLite database handle using WAL mode and forward-only migrations.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open_file(path: impl AsRef<Path>) -> Result<Self, LauncherError> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent).map_err(|e| LauncherError::Io(e.to_string()))?;
        }
        let conn = Connection::open(path).map_err(|e| LauncherError::Database(e.to_string()))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init(true)?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, LauncherError> {
        let conn =
            Connection::open_in_memory().map_err(|e| LauncherError::Database(e.to_string()))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init(false)?;
        Ok(db)
    }

    fn init(&self, enable_wal: bool) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        if enable_wal {
            conn.execute_batch("PRAGMA journal_mode = WAL;")
                .map_err(|e| LauncherError::Database(e.to_string()))?;
        }
        conn.execute_batch(MIGRATION_0001)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (1, strftime('%s','now'))",
            [],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;

        let current_ver: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 1) FROM schema_migrations",
                [],
                |r| r.get(0),
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        if current_ver < 2 {
            // Add health columns to sources if missing (safe on pre-existing v1 DBs).
            let mut stmt = conn
                .prepare("PRAGMA table_info(sources)")
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let cols: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| LauncherError::Database(e.to_string()))?
                .filter_map(Result::ok)
                .collect();
            drop(stmt);

            if !cols.iter().any(|c| c == "last_error") {
                conn.execute("ALTER TABLE sources ADD COLUMN last_error TEXT", [])
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
            }
            if !cols.iter().any(|c| c == "last_refreshed_at") {
                conn.execute(
                    "ALTER TABLE sources ADD COLUMN last_refreshed_at INTEGER",
                    [],
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            }

            conn.execute_batch(MIGRATION_0002_CATALOG)
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            conn.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (2, strftime('%s','now'))",
                [],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }

        if current_ver < 3 {
            conn.execute_batch(MIGRATION_0003_ART_CACHE)
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            conn.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (3, strftime('%s','now'))",
                [],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }

        if current_ver < 4 {
            let mut stmt = conn
                .prepare("PRAGMA table_info(catalog_art_cache)")
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let cols: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| LauncherError::Database(e.to_string()))?
                .filter_map(Result::ok)
                .collect();
            drop(stmt);

            let additions = [
                ("canonical_title", "TEXT NOT NULL DEFAULT ''"),
                ("developer", "TEXT NOT NULL DEFAULT ''"),
                ("release_year", "INTEGER"),
                ("summary", "TEXT NOT NULL DEFAULT ''"),
                ("genres_json", "TEXT NOT NULL DEFAULT '[]'"),
                ("logo_url", "TEXT NOT NULL DEFAULT ''"),
                ("proton_tier", "TEXT NOT NULL DEFAULT ''"),
                ("metascore", "TEXT"),
            ];
            for (col, spec) in additions {
                if !cols.iter().any(|c| c == col) {
                    conn.execute(
                        &format!("ALTER TABLE catalog_art_cache ADD COLUMN {col} {spec}"),
                        [],
                    )
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                }
            }
            conn.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (4, strftime('%s','now'))",
                [],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }

        if current_ver < 5 {
            let ensure_cols = |table: &str, specs: &[(&str, &str)]| -> Result<(), LauncherError> {
                let mut stmt = conn
                    .prepare(&format!("PRAGMA table_info({table})"))
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                let existing: Vec<String> = stmt
                    .query_map([], |r| r.get::<_, String>(1))
                    .map_err(|e| LauncherError::Database(e.to_string()))?
                    .filter_map(Result::ok)
                    .collect();
                drop(stmt);
                for (col, spec) in specs {
                    if !existing.iter().any(|c| c == col) {
                        conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {col} {spec}"), [])
                            .map_err(|e| LauncherError::Database(e.to_string()))?;
                    }
                }
                Ok(())
            };

            ensure_cols(
                "catalog_art_cache",
                &[
                    ("review_percentage", "INTEGER"),
                    ("build_id", "TEXT NOT NULL DEFAULT ''"),
                    ("install_dir", "TEXT NOT NULL DEFAULT ''"),
                    ("platforms_json", "TEXT NOT NULL DEFAULT '[]'"),
                    ("steam_deck_category", "TEXT NOT NULL DEFAULT ''"),
                    ("recommendations", "INTEGER"),
                    ("achievements_total", "INTEGER"),
                    ("publisher", "TEXT NOT NULL DEFAULT ''"),
                    ("price_label", "TEXT NOT NULL DEFAULT ''"),
                    ("depot_size_bytes", "INTEGER"),
                    ("launch_json", "TEXT NOT NULL DEFAULT '[]'"),
                    ("screenshots_json", "TEXT NOT NULL DEFAULT '[]'"),
                ],
            )?;

            ensure_cols(
                "games",
                &[
                    ("screenshots_json", "TEXT NOT NULL DEFAULT '[]'"),
                    ("review_percentage", "INTEGER"),
                    ("metacritic_score", "INTEGER"),
                    ("build_id", "TEXT NOT NULL DEFAULT ''"),
                    ("platforms_json", "TEXT NOT NULL DEFAULT '[]'"),
                    ("steam_deck_category", "TEXT NOT NULL DEFAULT ''"),
                ],
            )?;

            conn.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (5, strftime('%s','now'))",
                [],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }

        if current_ver < 6 {
            // Migrate default Glass Dusk sidebar placement from right -> left for existing installs
            if let Ok(raw) = conn.query_row::<String, _, _>(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            ) {
                if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&raw) {
                    if parsed.glass_dusk_sidebar == "right" {
                        parsed.glass_dusk_sidebar = "left".into();
                        if let Ok(updated) = serde_json::to_string(&parsed) {
                            let _ = conn.execute(
                                "UPDATE settings SET value_json = ?1 WHERE key = 'app_settings'",
                                params![updated],
                            );
                        }
                    }
                }
            }
            conn.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (6, strftime('%s','now'))",
                [],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        }

        Ok(())
    }

    pub fn has_any_games(&self) -> Result<bool, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM games WHERE hidden = 0", [], |r| r.get(0))
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(count > 0)
    }

    /// Explicitly seeds the 12 sample demo games, demo source feeds, and sample catalog items.
    /// Kept idempotent so users can opt into the demo library from the First-Run Onboarding screen.
    pub fn seed_demo_if_empty(&self) -> Result<(), LauncherError> {
        if !self.has_any_games()? {
            self.load_demo_library()?;
        }
        Ok(())
    }

    pub fn load_demo_library(&self) -> Result<usize, LauncherError> {
        let demo_games = seed::default_demo_games();
        let count = demo_games.len();
        for (idx, game) in demo_games.into_iter().enumerate() {
            self.upsert_game(&game, idx as i64)?;
        }
        for src in seed::default_demo_sources() {
            self.upsert_source(&src)?;
        }
        let demo_items = seed::default_demo_catalog_items();
        let mut by_source: std::collections::HashMap<String, Vec<SourceCatalogItem>> =
            std::collections::HashMap::new();
        for item in demo_items {
            by_source.entry(item.source_id.clone()).or_default().push(item);
        }
        for (sid, items) in by_source {
            self.replace_source_items(&sid, &items)?;
        }
        Ok(count)
    }

    /// Removes the built-in demo games and demo source feeds cleanly without touching user imports.
    pub fn clear_demo_games(&self) -> Result<usize, LauncherError> {
        let demo_ids: Vec<String> = seed::default_demo_games()
            .into_iter()
            .map(|g| g.id)
            .collect();
        let demo_src_ids: Vec<String> = seed::default_demo_sources()
            .into_iter()
            .map(|s| s.id)
            .collect();

        let mut removed = 0usize;
        {
            let mut conn = self.conn.lock().expect("db mutex poisoned");
            let tx = conn
                .transaction()
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for id in &demo_ids {
                removed += tx
                    .execute("DELETE FROM games WHERE id = ?1", params![id])
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                let _ = tx.execute("DELETE FROM game_launch_configs WHERE game_id = ?1", params![id]);
            }
            for sid in &demo_src_ids {
                let _ = tx.execute("DELETE FROM source_catalog_items WHERE source_id = ?1", params![sid]);
                let _ = tx.execute("DELETE FROM sources WHERE id = ?1", params![sid]);
            }
            tx.commit()
                .map_err(|e| LauncherError::Database(e.to_string()))?;
        }
        Ok(removed)
    }

    pub fn upsert_game(&self, g: &Game, sort_order: i64) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let genres_json =
            serde_json::to_string(&g.genres).map_err(|e| LauncherError::Database(e.to_string()))?;
        let palette_json =
            serde_json::to_string(&g.palette).map_err(|e| LauncherError::Database(e.to_string()))?;
        let screenshots_json = serde_json::to_string(&g.screenshots)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let platforms_json = serde_json::to_string(&g.platforms)
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        conn.execute(
            r#"
            INSERT INTO games (
                id, dedup_key, title, steam_app_id, developer, release_year, summary,
                genres_json, origin, installed, favorite, hidden, playtime_seconds,
                last_played_label, size_bytes, size_label, achievements_unlocked,
                achievements_total, proton_tier, hltb_main, hltb_extras, hltb_complete,
                cover_url, hero_url, logo_url, header_url, palette_json, sort_order,
                screenshots_json, review_percentage, metacritic_score, build_id,
                platforms_json, steam_deck_category
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21, ?22,
                ?23, ?24, ?25, ?26, ?27, ?28,
                ?29, ?30, ?31, ?32,
                ?33, ?34
            )
            ON CONFLICT(dedup_key) DO UPDATE SET
                title = excluded.title,
                steam_app_id = COALESCE(excluded.steam_app_id, games.steam_app_id),
                developer = CASE WHEN excluded.developer != '' THEN excluded.developer ELSE games.developer END,
                release_year = COALESCE(excluded.release_year, games.release_year),
                summary = CASE WHEN excluded.summary != '' THEN excluded.summary ELSE games.summary END,
                genres_json = CASE WHEN excluded.genres_json != '[]' THEN excluded.genres_json ELSE games.genres_json END,
                installed = excluded.installed,
                favorite = excluded.favorite,
                playtime_seconds = MAX(games.playtime_seconds, excluded.playtime_seconds),
                last_played_label = excluded.last_played_label,
                achievements_total = MAX(games.achievements_total, excluded.achievements_total),
                proton_tier = CASE WHEN excluded.proton_tier != '' THEN excluded.proton_tier ELSE games.proton_tier END,
                cover_url = CASE WHEN excluded.cover_url != '' THEN excluded.cover_url ELSE games.cover_url END,
                hero_url = CASE WHEN excluded.hero_url != '' THEN excluded.hero_url ELSE games.hero_url END,
                logo_url = CASE WHEN excluded.logo_url != '' THEN excluded.logo_url ELSE games.logo_url END,
                header_url = CASE WHEN excluded.header_url != '' THEN excluded.header_url ELSE games.header_url END,
                palette_json = excluded.palette_json,
                screenshots_json = CASE WHEN excluded.screenshots_json != '[]' THEN excluded.screenshots_json ELSE games.screenshots_json END,
                review_percentage = COALESCE(excluded.review_percentage, games.review_percentage),
                metacritic_score = COALESCE(excluded.metacritic_score, games.metacritic_score),
                build_id = CASE WHEN excluded.build_id != '' THEN excluded.build_id ELSE games.build_id END,
                platforms_json = CASE WHEN excluded.platforms_json != '[]' THEN excluded.platforms_json ELSE games.platforms_json END,
                steam_deck_category = CASE WHEN excluded.steam_deck_category != '' THEN excluded.steam_deck_category ELSE games.steam_deck_category END
            "#,
            params![
                g.id,
                g.dedup_key,
                g.title,
                g.steam_app_id,
                g.developer,
                g.release_year,
                g.summary,
                genres_json,
                g.origin,
                g.installed as i32,
                g.favorite as i32,
                g.hidden as i32,
                g.playtime_seconds as i64,
                g.last_played_label,
                g.size_bytes as i64,
                g.size_label,
                g.achievements_unlocked,
                g.achievements_total,
                g.proton_tier,
                g.hltb_main,
                g.hltb_extras,
                g.hltb_complete,
                g.cover_url,
                g.hero_url,
                g.logo_url,
                g.header_url,
                palette_json,
                sort_order,
                screenshots_json,
                g.review_percentage,
                g.metacritic_score,
                g.build_id.as_deref().unwrap_or(""),
                platforms_json,
                g.steam_deck_category.as_deref().unwrap_or(""),
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_games(&self) -> Result<Vec<Game>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn
            .prepare(
                r#"
                SELECT
                    id, dedup_key, title, steam_app_id, developer, release_year, summary,
                    genres_json, origin, installed, favorite, hidden, playtime_seconds,
                    last_played_label, size_bytes, size_label, achievements_unlocked,
                    achievements_total, proton_tier, hltb_main, hltb_extras, hltb_complete,
                    cover_url, hero_url, logo_url, header_url, palette_json,
                    screenshots_json, review_percentage, metacritic_score, build_id,
                    platforms_json, steam_deck_category
                FROM games
                WHERE hidden = 0
                ORDER BY sort_order ASC, title ASC
                "#,
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], map_game_row)
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let mut games = Vec::new();
        for row in rows {
            games.push(row.map_err(|e| LauncherError::Database(e.to_string()))?);
        }
        Ok(games)
    }

    pub fn toggle_favorite(&self, game_id: &str) -> Result<bool, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let current: Option<i32> = conn
            .query_row(
                "SELECT favorite FROM games WHERE id = ?1",
                params![game_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let Some(cur) = current else {
            return Err(LauncherError::NotFound(game_id.into()));
        };
        let next = if cur == 0 { 1 } else { 0 };
        conn.execute(
            "UPDATE games SET favorite = ?1 WHERE id = ?2",
            params![next, game_id],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(next == 1)
    }

    pub fn set_installed(&self, game_id: &str, installed: bool) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn
            .execute(
                "UPDATE games SET installed = ?1 WHERE id = ?2",
                params![installed as i32, game_id],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        if changed == 0 {
            return Err(LauncherError::NotFound(game_id.into()));
        }
        Ok(())
    }

    pub fn add_playtime_seconds(
        &self,
        game_id: &str,
        delta_seconds: u64,
    ) -> Result<u64, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn
            .execute(
                "UPDATE games SET playtime_seconds = playtime_seconds + ?1, last_played_label = 'Just now' WHERE id = ?2",
                params![delta_seconds as i64, game_id],
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        if changed == 0 {
            return Err(LauncherError::NotFound(game_id.into()));
        }
        let total: i64 = conn
            .query_row(
                "SELECT playtime_seconds FROM games WHERE id = ?1",
                params![game_id],
                |r| r.get(0),
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(total.max(0) as u64)
    }

    pub fn upsert_source(&self, s: &SourceFeed) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            r#"
            INSERT INTO sources (id, name, manifest_url, enabled, item_count, last_error, last_refreshed_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, strftime('%s','now')))
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                manifest_url = excluded.manifest_url,
                enabled = excluded.enabled,
                item_count = excluded.item_count,
                last_error = excluded.last_error,
                last_refreshed_at = COALESCE(excluded.last_refreshed_at, strftime('%s','now'))
            "#,
            params![
                s.id,
                s.name,
                s.manifest_url,
                s.enabled as i32,
                s.item_count,
                s.last_error,
                s.last_refreshed_at,
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_source(&self, source_id: &str) -> Result<Option<SourceFeed>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.query_row(
            "SELECT id, name, manifest_url, enabled, item_count, last_error, last_refreshed_at FROM sources WHERE id = ?1",
            params![source_id],
            map_source_row,
        )
        .optional()
        .map_err(|e| LauncherError::Database(e.to_string()))
    }

    pub fn list_sources(&self) -> Result<Vec<SourceFeed>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT id, name, manifest_url, enabled, item_count, last_error, last_refreshed_at FROM sources ORDER BY name ASC",
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], map_source_row)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn toggle_source_enabled(
        &self,
        source_id: &str,
        enabled: bool,
    ) -> Result<SourceFeed, LauncherError> {
        {
            let conn = self.conn.lock().expect("db mutex poisoned");
            let changed = conn
                .execute(
                    "UPDATE sources SET enabled = ?1 WHERE id = ?2",
                    params![enabled as i32, source_id],
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            if changed == 0 {
                return Err(LauncherError::NotFound(format!("source '{source_id}'")));
            }
        }
        self.get_source(source_id)?
            .ok_or_else(|| LauncherError::NotFound(format!("source '{source_id}'")))
    }

    pub fn set_source_error(&self, source_id: &str, err: &str) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "UPDATE sources SET last_error = ?1 WHERE id = ?2",
            params![err, source_id],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn delete_source(&self, source_id: &str) -> Result<(), LauncherError> {
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn
            .transaction()
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        tx.execute(
            "DELETE FROM source_catalog_items WHERE source_id = ?1",
            params![source_id],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        let changed = tx
            .execute("DELETE FROM sources WHERE id = ?1", params![source_id])
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        tx.commit()
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        if changed == 0 {
            return Err(LauncherError::NotFound(format!("source '{source_id}'")));
        }
        Ok(())
    }

    /// Replaces all indexed catalog entries for `source_id` atomically inside a single transaction.
    /// SQLite FTS5 triggers automatically keep `source_catalog_fts` in sync.
    pub fn replace_source_items(
        &self,
        source_id: &str,
        items: &[SourceCatalogItem],
    ) -> Result<usize, LauncherError> {
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn
            .transaction()
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        tx.execute(
            "DELETE FROM source_catalog_items WHERE source_id = ?1",
            params![source_id],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;

        {
            let mut stmt = tx
                .prepare(
                    r#"
                    INSERT INTO source_catalog_items (
                        id, source_id, dedup_key, title, normalized_title,
                        steam_app_id, version, upload_date, size_label, size_bytes,
                        transfers_json, updated_at
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5,
                        ?6, ?7, ?8, ?9, ?10,
                        ?11, strftime('%s','now')
                    )
                    "#,
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;

            for item in items {
                let transfers_json = serde_json::to_string(&item.transfers)
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                stmt.execute(params![
                    item.id,
                    source_id,
                    item.dedup_key,
                    item.title,
                    item.normalized_title,
                    item.steam_app_id,
                    item.version,
                    item.upload_date,
                    item.size_label,
                    item.size_bytes.map(|b| b as i64),
                    transfers_json,
                ])
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            }
        }

        tx.execute(
            "UPDATE sources SET item_count = ?1, last_error = NULL, last_refreshed_at = strftime('%s','now') WHERE id = ?2",
            params![items.len() as u32, source_id],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;

        tx.commit()
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(items.len())
    }

    /// Searches indexed catalog items across enabled feeds (or a specific `source_id`) using SQLite FTS5.
    pub fn search_catalog_items(
        &self,
        query: &str,
        source_id: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<SourceCatalogItem>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let lim = limit.clamp(1, 200) as i64;
        let off = offset as i64;
        let src_filter = source_id.map(str::trim).filter(|s| !s.is_empty());

        let mut out = Vec::new();
        if let Some(fts_expr) = build_fts5_query(query) {
            if let Some(sid) = src_filter {
                let mut stmt = conn
                    .prepare(
                        r#"
                        SELECT
                            c.id, c.source_id, s.name, c.dedup_key, c.title, c.normalized_title,
                            c.steam_app_id, c.version, c.upload_date, c.size_label, c.size_bytes,
                            c.transfers_json
                        FROM source_catalog_fts f
                        JOIN source_catalog_items c ON c.rowid = f.rowid
                        JOIN sources s ON s.id = c.source_id
                        WHERE source_catalog_fts MATCH ?1 AND c.source_id = ?2
                        ORDER BY bm25(source_catalog_fts), c.title ASC
                        LIMIT ?3 OFFSET ?4
                        "#,
                    )
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                let rows = stmt
                    .query_map(params![fts_expr, sid, lim, off], map_catalog_row)
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                for r in rows {
                    out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
                }
            } else {
                let mut stmt = conn
                    .prepare(
                        r#"
                        SELECT
                            c.id, c.source_id, s.name, c.dedup_key, c.title, c.normalized_title,
                            c.steam_app_id, c.version, c.upload_date, c.size_label, c.size_bytes,
                            c.transfers_json
                        FROM source_catalog_fts f
                        JOIN source_catalog_items c ON c.rowid = f.rowid
                        JOIN sources s ON s.id = c.source_id
                        WHERE source_catalog_fts MATCH ?1 AND s.enabled = 1
                        ORDER BY bm25(source_catalog_fts), c.title ASC
                        LIMIT ?2 OFFSET ?3
                        "#,
                    )
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                let rows = stmt
                    .query_map(params![fts_expr, lim, off], map_catalog_row)
                    .map_err(|e| LauncherError::Database(e.to_string()))?;
                for r in rows {
                    out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
                }
            }
        } else if let Some(sid) = src_filter {
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT
                        c.id, c.source_id, s.name, c.dedup_key, c.title, c.normalized_title,
                        c.steam_app_id, c.version, c.upload_date, c.size_label, c.size_bytes,
                        c.transfers_json
                    FROM source_catalog_items c
                    JOIN sources s ON s.id = c.source_id
                    WHERE c.source_id = ?1
                    ORDER BY c.title ASC
                    LIMIT ?2 OFFSET ?3
                    "#,
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![sid, lim, off], map_catalog_row)
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for r in rows {
                out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT
                        c.id, c.source_id, s.name, c.dedup_key, c.title, c.normalized_title,
                        c.steam_app_id, c.version, c.upload_date, c.size_label, c.size_bytes,
                        c.transfers_json
                    FROM source_catalog_items c
                    JOIN sources s ON s.id = c.source_id
                    WHERE s.enabled = 1
                    ORDER BY c.updated_at DESC, c.title ASC
                    LIMIT ?1 OFFSET ?2
                    "#,
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![lim, off], map_catalog_row)
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for r in rows {
                out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
            }
        }

        Ok(out)
    }

    /// Counts total matching catalog entries for pagination UI.
    pub fn count_catalog_items(
        &self,
        query: &str,
        source_id: Option<&str>,
    ) -> Result<usize, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let src_filter = source_id.map(str::trim).filter(|s| !s.is_empty());
        let count: i64 = if let Some(fts_expr) = build_fts5_query(query) {
            if let Some(sid) = src_filter {
                conn.query_row(
                    r#"
                    SELECT COUNT(*)
                    FROM source_catalog_fts f
                    JOIN source_catalog_items c ON c.rowid = f.rowid
                    WHERE source_catalog_fts MATCH ?1 AND c.source_id = ?2
                    "#,
                    params![fts_expr, sid],
                    |r| r.get(0),
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?
            } else {
                conn.query_row(
                    r#"
                    SELECT COUNT(*)
                    FROM source_catalog_fts f
                    JOIN source_catalog_items c ON c.rowid = f.rowid
                    JOIN sources s ON s.id = c.source_id
                    WHERE source_catalog_fts MATCH ?1 AND s.enabled = 1
                    "#,
                    params![fts_expr],
                    |r| r.get(0),
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?
            }
        } else if let Some(sid) = src_filter {
            conn.query_row(
                "SELECT COUNT(*) FROM source_catalog_items WHERE source_id = ?1",
                params![sid],
                |r| r.get(0),
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?
        } else {
            conn.query_row(
                r#"
                SELECT COUNT(*)
                FROM source_catalog_items c
                JOIN sources s ON s.id = c.source_id
                WHERE s.enabled = 1
                "#,
                [],
                |r| r.get(0),
            )
            .map_err(|e| LauncherError::Database(e.to_string()))?
        };
        Ok(count.max(0) as usize)
    }

    /// Finds and ranks all download options across enabled feeds matching a game's
    /// Steam AppID and/or normalized title tokens.
    pub fn match_game_downloads(
        &self,
        game_title: &str,
        steam_app_id: Option<u32>,
        limit: usize,
    ) -> Result<Vec<SourceCatalogItem>, LauncherError> {
        let mut results: Vec<SourceCatalogItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let max_items = limit.clamp(1, 100);

        if let Some(app_id) = steam_app_id {
            let conn = self.conn.lock().expect("db mutex poisoned");
            let mut stmt = conn
                .prepare(
                    r#"
                    SELECT
                        c.id, c.source_id, s.name, c.dedup_key, c.title, c.normalized_title,
                        c.steam_app_id, c.version, c.upload_date, c.size_label, c.size_bytes,
                        c.transfers_json
                    FROM source_catalog_items c
                    JOIN sources s ON s.id = c.source_id
                    WHERE c.steam_app_id = ?1 AND s.enabled = 1
                    ORDER BY s.name ASC, c.title ASC
                    LIMIT ?2
                    "#,
                )
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            let rows = stmt
                .query_map(params![app_id, max_items as i64], map_catalog_row)
                .map_err(|e| LauncherError::Database(e.to_string()))?;
            for r in rows {
                let item = r.map_err(|e| LauncherError::Database(e.to_string()))?;
                if seen.insert(item.id.clone()) {
                    results.push(item);
                }
            }
        }

        let norm_target = normalize_for_match(game_title);
        if !norm_target.is_empty() && results.len() < max_items {
            let fts_hits = self.search_catalog_items(&norm_target, None, max_items, 0)?;
            let mut exact = Vec::new();
            let mut fuzzy = Vec::new();
            for item in fts_hits {
                if !seen.insert(item.id.clone()) {
                    continue;
                }
                if item.normalized_title == norm_target {
                    exact.push(item);
                } else {
                    fuzzy.push(item);
                }
            }
            results.extend(exact);
            results.extend(fuzzy);
        }

        results.truncate(max_items);
        Ok(results)
    }

    /// Caches full canonical Steam Store metadata & artwork for a normalized catalog title in SQLite.
    pub fn save_catalog_metadata_cache(&self, meta: &StoreGameMetadata) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let genres_json = serde_json::to_string(&meta.genres)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let platforms_json = serde_json::to_string(&meta.platforms)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let launch_json = serde_json::to_string(&meta.launch_executables)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let screenshots_json = serde_json::to_string(&meta.screenshots)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        conn.execute(
            r#"
            INSERT INTO catalog_art_cache (
                normalized_title, steam_app_id, cover_url, header_url, hero_url, resolved_at,
                canonical_title, developer, release_year, summary, genres_json, logo_url, proton_tier, metascore,
                review_percentage, build_id, install_dir, platforms_json, steam_deck_category,
                recommendations, achievements_total, publisher, price_label, depot_size_bytes,
                launch_json, screenshots_json
            )
            VALUES (
                ?1, ?2, ?3, ?4, ?5, strftime('%s','now'),
                ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22, ?23,
                ?24, ?25
            )
            ON CONFLICT(normalized_title) DO UPDATE SET
                steam_app_id = COALESCE(excluded.steam_app_id, catalog_art_cache.steam_app_id),
                cover_url = CASE WHEN excluded.cover_url != '' THEN excluded.cover_url ELSE catalog_art_cache.cover_url END,
                header_url = CASE WHEN excluded.header_url != '' THEN excluded.header_url ELSE catalog_art_cache.header_url END,
                hero_url = CASE WHEN excluded.hero_url != '' THEN excluded.hero_url ELSE catalog_art_cache.hero_url END,
                canonical_title = CASE WHEN excluded.canonical_title != '' THEN excluded.canonical_title ELSE catalog_art_cache.canonical_title END,
                developer = CASE WHEN excluded.developer != '' THEN excluded.developer ELSE catalog_art_cache.developer END,
                release_year = COALESCE(excluded.release_year, catalog_art_cache.release_year),
                summary = CASE WHEN excluded.summary != '' THEN excluded.summary ELSE catalog_art_cache.summary END,
                genres_json = CASE WHEN excluded.genres_json != '[]' THEN excluded.genres_json ELSE catalog_art_cache.genres_json END,
                logo_url = CASE WHEN excluded.logo_url != '' THEN excluded.logo_url ELSE catalog_art_cache.logo_url END,
                proton_tier = CASE WHEN excluded.proton_tier != '' THEN excluded.proton_tier ELSE catalog_art_cache.proton_tier END,
                metascore = COALESCE(excluded.metascore, catalog_art_cache.metascore),
                review_percentage = COALESCE(excluded.review_percentage, catalog_art_cache.review_percentage),
                build_id = CASE WHEN excluded.build_id != '' THEN excluded.build_id ELSE catalog_art_cache.build_id END,
                install_dir = CASE WHEN excluded.install_dir != '' THEN excluded.install_dir ELSE catalog_art_cache.install_dir END,
                platforms_json = CASE WHEN excluded.platforms_json != '[]' THEN excluded.platforms_json ELSE catalog_art_cache.platforms_json END,
                steam_deck_category = CASE WHEN excluded.steam_deck_category != '' THEN excluded.steam_deck_category ELSE catalog_art_cache.steam_deck_category END,
                recommendations = COALESCE(excluded.recommendations, catalog_art_cache.recommendations),
                achievements_total = COALESCE(excluded.achievements_total, catalog_art_cache.achievements_total),
                publisher = CASE WHEN excluded.publisher != '' THEN excluded.publisher ELSE catalog_art_cache.publisher END,
                price_label = CASE WHEN excluded.price_label != '' THEN excluded.price_label ELSE catalog_art_cache.price_label END,
                depot_size_bytes = COALESCE(excluded.depot_size_bytes, catalog_art_cache.depot_size_bytes),
                launch_json = CASE WHEN excluded.launch_json != '[]' THEN excluded.launch_json ELSE catalog_art_cache.launch_json END,
                screenshots_json = CASE WHEN excluded.screenshots_json != '[]' THEN excluded.screenshots_json ELSE catalog_art_cache.screenshots_json END,
                resolved_at = excluded.resolved_at
            "#,
            params![
                meta.normalized_title,
                meta.steam_app_id,
                meta.cover_url.as_deref().unwrap_or(""),
                meta.header_url.as_deref().unwrap_or(""),
                meta.hero_url.as_deref().unwrap_or(""),
                meta.canonical_title.as_deref().unwrap_or(""),
                meta.developer.as_deref().unwrap_or(""),
                meta.release_year,
                meta.summary.as_deref().unwrap_or(""),
                genres_json,
                meta.logo_url.as_deref().unwrap_or(""),
                meta.proton_tier.as_deref().unwrap_or(""),
                meta.metascore.as_deref(),
                meta.review_percentage,
                meta.build_id.as_deref().unwrap_or(""),
                meta.install_dir.as_deref().unwrap_or(""),
                platforms_json,
                meta.steam_deck_category.as_deref().unwrap_or(""),
                meta.recommendations,
                meta.achievements_total,
                meta.publisher.as_deref().unwrap_or(""),
                meta.price_label.as_deref().unwrap_or(""),
                meta.depot_size_bytes.map(|b| b as i64),
                launch_json,
                screenshots_json,
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    /// Backwards-compatible wrapper for artwork-only cache saves.
    pub fn save_catalog_art_cache(
        &self,
        normalized_title: &str,
        steam_app_id: Option<u32>,
        cover_url: &str,
        header_url: &str,
        hero_url: &str,
    ) -> Result<(), LauncherError> {
        self.save_catalog_metadata_cache(&StoreGameMetadata {
            normalized_title: normalized_title.to_string(),
            steam_app_id,
            cover_url: (!cover_url.is_empty()).then(|| cover_url.to_string()),
            header_url: (!header_url.is_empty()).then(|| header_url.to_string()),
            hero_url: (!hero_url.is_empty()).then(|| hero_url.to_string()),
            ..Default::default()
        })
    }

    /// Looks up cached canonical Steam metadata for `normalized_title` if already resolved.
    pub fn get_catalog_metadata_cache(
        &self,
        normalized_title: &str,
    ) -> Result<Option<StoreGameMetadata>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.query_row(
            r#"
            SELECT
                normalized_title, canonical_title, steam_app_id, developer, release_year,
                summary, genres_json, proton_tier, metascore,
                cover_url, header_url, hero_url, logo_url,
                review_percentage, build_id, install_dir, platforms_json, steam_deck_category,
                recommendations, achievements_total, publisher, price_label, depot_size_bytes,
                launch_json, screenshots_json
            FROM catalog_art_cache
            WHERE normalized_title = ?1
            "#,
            params![normalized_title],
            |r| {
                let opt_str = |idx: usize| -> rusqlite::Result<Option<String>> {
                    let s: String = r.get::<_, Option<String>>(idx)?.unwrap_or_default();
                    Ok((!s.trim().is_empty()).then_some(s))
                };
                let genres_json: String = r.get::<_, Option<String>>(6)?.unwrap_or_else(|| "[]".into());
                let platforms_json: String = r.get::<_, Option<String>>(16)?.unwrap_or_else(|| "[]".into());
                let launch_json: String = r.get::<_, Option<String>>(23)?.unwrap_or_else(|| "[]".into());
                let shots_json: String = r.get::<_, Option<String>>(24)?.unwrap_or_else(|| "[]".into());
                let depot_sz: Option<i64> = r.get(22)?;
                Ok(StoreGameMetadata {
                    normalized_title: r.get(0)?,
                    canonical_title: opt_str(1)?,
                    steam_app_id: r.get(2)?,
                    developer: opt_str(3)?,
                    release_year: r.get(4)?,
                    summary: opt_str(5)?,
                    genres: serde_json::from_str(&genres_json).unwrap_or_default(),
                    proton_tier: opt_str(7)?,
                    metascore: r.get(8)?,
                    review_percentage: r.get(13)?,
                    build_id: opt_str(14)?,
                    install_dir: opt_str(15)?,
                    platforms: serde_json::from_str(&platforms_json).unwrap_or_default(),
                    steam_deck_category: opt_str(17)?,
                    recommendations: r.get(18)?,
                    achievements_total: r.get(19)?,
                    publisher: opt_str(20)?,
                    price_label: opt_str(21)?,
                    depot_size_bytes: depot_sz.map(|b| b.max(0) as u64),
                    launch_executables: serde_json::from_str::<Vec<SteamLaunchEntry>>(&launch_json)
                        .unwrap_or_default(),
                    screenshots: serde_json::from_str::<Vec<SteamScreenshot>>(&shots_json)
                        .unwrap_or_default(),
                    cover_url: opt_str(9)?,
                    header_url: opt_str(10)?,
                    hero_url: opt_str(11)?,
                    logo_url: opt_str(12)?,
                })
            },
        )
        .optional()
        .map_err(|e| LauncherError::Database(e.to_string()))
    }

    /// Returns deduplicated Store game cards grouped across all enabled JSON source feeds
    /// (with cached canonical Steam metadata & artwork joined in), supporting FTS5 search, feed filter, and sorting.
    pub fn browse_store_catalog(
        &self,
        query: &str,
        source_id: Option<&str>,
        sort: &str,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<StoreGameCard>, usize), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let lim = limit.clamp(1, 120) as i64;
        let off = offset as i64;
        let src_filter = source_id.map(str::trim).filter(|s| !s.is_empty());

        let order_clause = match sort {
            "sources" => "source_count DESC, release_count DESC, display_title ASC",
            "title" => "display_title ASC",
            "size" => "COALESCE(max_size_bytes, 0) DESC, display_title ASC",
            _ => "COALESCE(latest_upload_date, '') DESC, source_count DESC, display_title ASC",
        };

        let (base_from, has_fts) = match (build_fts5_query(query), src_filter) {
            (Some(_), Some(_)) => (
                "FROM source_catalog_fts f
                 JOIN source_catalog_items c ON c.rowid = f.rowid
                 JOIN sources s ON s.id = c.source_id
                 LEFT JOIN catalog_art_cache a ON a.normalized_title = c.normalized_title
                 LEFT JOIN games g ON g.steam_app_id = COALESCE(c.steam_app_id, a.steam_app_id)
                 WHERE source_catalog_fts MATCH ?1 AND c.source_id = ?2",
                true,
            ),
            (Some(_), None) => (
                "FROM source_catalog_fts f
                 JOIN source_catalog_items c ON c.rowid = f.rowid
                 JOIN sources s ON s.id = c.source_id
                 LEFT JOIN catalog_art_cache a ON a.normalized_title = c.normalized_title
                 LEFT JOIN games g ON g.steam_app_id = COALESCE(c.steam_app_id, a.steam_app_id)
                 WHERE source_catalog_fts MATCH ?1 AND s.enabled = 1",
                true,
            ),
            (None, Some(_)) => (
                "FROM source_catalog_items c
                 JOIN sources s ON s.id = c.source_id
                 LEFT JOIN catalog_art_cache a ON a.normalized_title = c.normalized_title
                 LEFT JOIN games g ON g.steam_app_id = COALESCE(c.steam_app_id, a.steam_app_id)
                 WHERE c.source_id = ?1",
                false,
            ),
            (None, None) => (
                "FROM source_catalog_items c
                 JOIN sources s ON s.id = c.source_id
                 LEFT JOIN catalog_art_cache a ON a.normalized_title = c.normalized_title
                 LEFT JOIN games g ON g.steam_app_id = COALESCE(c.steam_app_id, a.steam_app_id)
                 WHERE s.enabled = 1",
                false,
            ),
        };

        let count_sql = format!("SELECT COUNT(DISTINCT c.normalized_title) {base_from}");
        let fts_expr = build_fts5_query(query);
        let total: i64 = match (has_fts, &fts_expr, src_filter) {
            (true, Some(f), Some(sid)) => conn.query_row(&count_sql, params![f, sid], |r| r.get(0)),
            (true, Some(f), None) => conn.query_row(&count_sql, params![f], |r| r.get(0)),
            (false, _, Some(sid)) => conn.query_row(&count_sql, params![sid], |r| r.get(0)),
            _ => conn.query_row(&count_sql, [], |r| r.get(0)),
        }
        .map_err(|e| LauncherError::Database(e.to_string()))?;

        let select_sql = format!(
            r#"
            SELECT
                MIN(c.dedup_key) AS dedup_key,
                MIN(c.title) AS raw_title,
                c.normalized_title,
                COALESCE(MAX(c.steam_app_id), MAX(a.steam_app_id)) AS steam_app_id,
                COALESCE(NULLIF(MAX(a.canonical_title), ''), NULLIF(MAX(g.title), '')) AS display_title,
                COALESCE(NULLIF(MAX(a.developer), ''), NULLIF(MAX(g.developer), '')) AS developer,
                COALESCE(MAX(a.release_year), MAX(g.release_year)) AS release_year,
                COALESCE(NULLIF(MAX(a.summary), ''), NULLIF(MAX(g.summary), '')) AS summary,
                COALESCE(NULLIF(MAX(a.genres_json), '[]'), NULLIF(MAX(g.genres_json), '[]'), '[]') AS genres_json,
                COALESCE(NULLIF(MAX(a.proton_tier), ''), NULLIF(MAX(g.proton_tier), '')) AS proton_tier,
                MAX(a.metascore) AS metascore,
                COALESCE(NULLIF(MAX(a.cover_url), ''), NULLIF(MAX(g.cover_url), '')) AS cover_url,
                COALESCE(NULLIF(MAX(a.header_url), ''), NULLIF(MAX(g.header_url), '')) AS header_url,
                COALESCE(NULLIF(MAX(a.hero_url), ''), NULLIF(MAX(g.hero_url), '')) AS hero_url,
                COALESCE(NULLIF(MAX(a.logo_url), ''), NULLIF(MAX(g.logo_url), '')) AS logo_url,
                COUNT(DISTINCT c.source_id) AS source_count,
                GROUP_CONCAT(DISTINCT s.name) AS source_names,
                COUNT(*) AS release_count,
                MAX(c.upload_date) AS latest_upload_date,
                MAX(c.size_label) AS size_label,
                MAX(c.size_bytes) AS max_size_bytes,
                MAX(CASE WHEN c.transfers_json LIKE '%"protocol":"https"%' THEN 1 ELSE 0 END) AS has_https,
                MAX(CASE WHEN c.transfers_json LIKE '%"protocol":"torrent"%' THEN 1 ELSE 0 END) AS has_torrent,
                COALESCE(MAX(a.review_percentage), MAX(g.review_percentage)) AS review_percentage,
                COALESCE(NULLIF(MAX(a.build_id), ''), NULLIF(MAX(g.build_id), '')) AS build_id,
                NULLIF(MAX(a.install_dir), '') AS install_dir,
                COALESCE(NULLIF(MAX(a.platforms_json), '[]'), NULLIF(MAX(g.platforms_json), '[]'), '[]') AS platforms_json,
                COALESCE(NULLIF(MAX(a.steam_deck_category), ''), NULLIF(MAX(g.steam_deck_category), '')) AS steam_deck_category,
                MAX(a.recommendations) AS recommendations,
                COALESCE(MAX(a.achievements_total), MAX(g.achievements_total)) AS achievements_total,
                NULLIF(MAX(a.publisher), '') AS publisher,
                NULLIF(MAX(a.price_label), '') AS price_label,
                MAX(a.depot_size_bytes) AS depot_size_bytes,
                COALESCE(NULLIF(MAX(a.launch_json), '[]'), '[]') AS launch_json,
                COALESCE(NULLIF(MAX(a.screenshots_json), '[]'), NULLIF(MAX(g.screenshots_json), '[]'), '[]') AS screenshots_json
            {base_from}
            GROUP BY c.normalized_title
            ORDER BY {order_clause}
            LIMIT ?{} OFFSET ?{}
            "#,
            match (has_fts, src_filter.is_some()) {
                (true, true) => 3,
                (true, false) | (false, true) => 2,
                (false, false) => 1,
            },
            match (has_fts, src_filter.is_some()) {
                (true, true) => 4,
                (true, false) | (false, true) => 3,
                (false, false) => 2,
            }
        );

        let mut stmt = conn
            .prepare(&select_sql)
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<StoreGameCard> {
            let raw_title: String = r.get(1)?;
            let steam_app_id: Option<u32> = r.get(3)?;
            let canonical_title: Option<String> = r.get(4)?;
            let title = canonical_title
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| clean_fallback_title(&raw_title));

            let genres_json: String = r.get::<_, Option<String>>(8)?.unwrap_or_else(|| "[]".into());
            let genres: Vec<String> = serde_json::from_str(&genres_json).unwrap_or_default();

            let cached_cover: Option<String> = r.get(11)?;
            let cached_header: Option<String> = r.get(12)?;
            let cached_hero: Option<String> = r.get(13)?;
            let cached_logo: Option<String> = r.get(14)?;

            let names_csv: String = r.get::<_, Option<String>>(16)?.unwrap_or_default();
            let source_names: Vec<String> = names_csv
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
            let size_bytes: Option<i64> = r.get(20)?;

            let base_cdn = steam_app_id.map(|app_id| {
                format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}")
            });
            let cover_url = cached_cover
                .filter(|s| !s.is_empty())
                .or_else(|| base_cdn.as_ref().map(|b| format!("{b}/library_600x900.jpg")));
            let header_url = cached_header
                .filter(|s| !s.is_empty())
                .or_else(|| base_cdn.as_ref().map(|b| format!("{b}/header.jpg")));
            let hero_url = cached_hero
                .filter(|s| !s.is_empty())
                .or_else(|| base_cdn.as_ref().map(|b| format!("{b}/library_hero.jpg")));
            let logo_url = cached_logo
                .filter(|s| !s.is_empty())
                .or_else(|| base_cdn.as_ref().map(|b| format!("{b}/logo.png")));

            let platforms_json: String = r.get::<_, Option<String>>(26)?.unwrap_or_else(|| "[]".into());
            let launch_json: String = r.get::<_, Option<String>>(33)?.unwrap_or_else(|| "[]".into());
            let shots_json: String = r.get::<_, Option<String>>(34)?.unwrap_or_else(|| "[]".into());
            let depot_sz: Option<i64> = r.get(32)?;

            Ok(StoreGameCard {
                dedup_key: r.get(0)?,
                title,
                normalized_title: r.get(2)?,
                steam_app_id,
                developer: r.get(5)?,
                release_year: r.get(6)?,
                summary: r.get(7)?,
                genres,
                proton_tier: r.get(9)?,
                metascore: r.get(10)?,
                review_percentage: r.get(23)?,
                build_id: r.get(24)?,
                install_dir: r.get(25)?,
                platforms: serde_json::from_str(&platforms_json).unwrap_or_default(),
                steam_deck_category: r.get(27)?,
                recommendations: r.get(28)?,
                achievements_total: r.get(29)?,
                publisher: r.get(30)?,
                price_label: r.get(31)?,
                depot_size_bytes: depot_sz.map(|b| b.max(0) as u64),
                launch_executables: serde_json::from_str(&launch_json).unwrap_or_default(),
                screenshots: serde_json::from_str(&shots_json).unwrap_or_default(),
                cover_url,
                header_url,
                hero_url,
                logo_url,
                source_count: r.get::<_, i64>(15)?.max(0) as u32,
                source_names,
                release_count: r.get::<_, i64>(17)?.max(0) as u32,
                latest_upload_date: r.get(18)?,
                size_label: r.get(19)?,
                size_bytes: size_bytes.map(|b| b.max(0) as u64),
                has_https: r.get::<_, i32>(21)? != 0,
                has_torrent: r.get::<_, i32>(22)? != 0,
            })
        };

        let mut cards = Vec::new();
        let rows = match (has_fts, &fts_expr, src_filter) {
            (true, Some(f), Some(sid)) => stmt.query_map(params![f, sid, lim, off], map_row),
            (true, Some(f), None) => stmt.query_map(params![f, lim, off], map_row),
            (false, _, Some(sid)) => stmt.query_map(params![sid, lim, off], map_row),
            _ => stmt.query_map(params![lim, off], map_row),
        }
        .map_err(|e| LauncherError::Database(e.to_string()))?;

        for row in rows {
            cards.push(row.map_err(|e| LauncherError::Database(e.to_string()))?);
        }

        Ok((cards, total.max(0) as usize))
    }

    pub fn get_settings(&self) -> Result<AppSettings, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LauncherError::Database(e.to_string()))?;

        match raw {
            Some(s) => serde_json::from_str(&s)
                .map_err(|e| LauncherError::Database(format!("corrupt settings json: {e}"))),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let raw = serde_json::to_string(settings)
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        conn.execute(
            r#"
            INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1)
            ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json
            "#,
            params![raw],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_launch_config(&self, game_id: &str) -> Result<GameLaunchConfig, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let row: Option<GameLaunchConfig> = conn
            .query_row(
                "SELECT game_id, executable_path, launch_args, runner, boost_enabled FROM game_launch_configs WHERE game_id = ?1",
                params![game_id],
                |r| {
                    Ok(GameLaunchConfig {
                        game_id: r.get(0)?,
                        executable_path: r.get(1)?,
                        launch_args: r.get(2)?,
                        runner: r.get(3)?,
                        boost_enabled: r.get::<_, i32>(4)? != 0,
                    })
                },
            )
            .optional()
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(row.unwrap_or_else(|| GameLaunchConfig::default_for(game_id)))
    }

    pub fn save_launch_config(&self, cfg: &GameLaunchConfig) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            r#"
            INSERT INTO game_launch_configs (game_id, executable_path, launch_args, runner, boost_enabled)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(game_id) DO UPDATE SET
                executable_path = excluded.executable_path,
                launch_args = excluded.launch_args,
                runner = excluded.runner,
                boost_enabled = excluded.boost_enabled
            "#,
            params![
                cfg.game_id,
                cfg.executable_path,
                cfg.launch_args,
                cfg.runner,
                cfg.boost_enabled as i32
            ],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }
}

fn map_source_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SourceFeed> {
    Ok(SourceFeed {
        id: r.get(0)?,
        name: r.get(1)?,
        manifest_url: r.get(2)?,
        enabled: r.get::<_, i32>(3)? != 0,
        item_count: r.get(4)?,
        last_error: r.get(5)?,
        last_refreshed_at: r.get(6)?,
    })
}

fn map_catalog_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SourceCatalogItem> {
    let transfers_json: String = r.get(11)?;
    let transfers: Vec<SourceTransferOption> =
        serde_json::from_str(&transfers_json).unwrap_or_default();
    let size_bytes: Option<i64> = r.get(10)?;
    Ok(SourceCatalogItem {
        id: r.get(0)?,
        source_id: r.get(1)?,
        source_name: r.get(2)?,
        dedup_key: r.get(3)?,
        title: r.get(4)?,
        normalized_title: r.get(5)?,
        steam_app_id: r.get(6)?,
        version: r.get(7)?,
        upload_date: r.get(8)?,
        size_label: r.get(9)?,
        size_bytes: size_bytes.map(|b| b.max(0) as u64),
        transfers,
    })
}

fn map_game_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    let genres_json: String = r.get(7)?;
    let palette_json: String = r.get(26)?;
    let screenshots_json: String = r.get::<_, Option<String>>(27)?.unwrap_or_else(|| "[]".into());
    let build_id: String = r.get::<_, Option<String>>(30)?.unwrap_or_default();
    let platforms_json: String = r.get::<_, Option<String>>(31)?.unwrap_or_else(|| "[]".into());
    let steam_deck: String = r.get::<_, Option<String>>(32)?.unwrap_or_default();

    let genres: Vec<String> = serde_json::from_str(&genres_json).unwrap_or_default();
    let palette: GamePalette = serde_json::from_str(&palette_json).unwrap_or_default();
    let screenshots: Vec<SteamScreenshot> = serde_json::from_str(&screenshots_json).unwrap_or_default();
    let platforms: Vec<String> = serde_json::from_str(&platforms_json).unwrap_or_default();

    Ok(Game {
        id: r.get(0)?,
        dedup_key: r.get(1)?,
        title: r.get(2)?,
        steam_app_id: r.get(3)?,
        developer: r.get(4)?,
        release_year: r.get(5)?,
        summary: r.get(6)?,
        genres,
        origin: r.get(8)?,
        installed: r.get::<_, i32>(9)? != 0,
        favorite: r.get::<_, i32>(10)? != 0,
        hidden: r.get::<_, i32>(11)? != 0,
        playtime_seconds: r.get::<_, i64>(12)?.max(0) as u64,
        last_played_label: r.get(13)?,
        size_bytes: r.get::<_, i64>(14)?.max(0) as u64,
        size_label: r.get(15)?,
        achievements_unlocked: r.get(16)?,
        achievements_total: r.get(17)?,
        proton_tier: r.get(18)?,
        hltb_main: r.get(19)?,
        hltb_extras: r.get(20)?,
        hltb_complete: r.get(21)?,
        cover_url: r.get(22)?,
        hero_url: r.get(23)?,
        logo_url: r.get(24)?,
        header_url: r.get(25)?,
        palette,
        screenshots,
        review_percentage: r.get(28)?,
        metacritic_score: r.get(29)?,
        build_id: (!build_id.trim().is_empty()).then_some(build_id),
        platforms,
        steam_deck_category: (!steam_deck.trim().is_empty()).then_some(steam_deck),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_idempotently_and_toggles_favorites() {
        let db = Database::open_in_memory().expect("open in-memory sqlite");
        db.seed_demo_if_empty().expect("first seed");
        db.seed_demo_if_empty().expect("second seed idempotent");

        let games = db.list_games().expect("list games");
        assert_eq!(games.len(), 12);
        assert_eq!(games[0].id, "hollow-knight");
        assert!(games[0].favorite);

        let now_fav = db.toggle_favorite("hollow-knight").expect("toggle fav");
        assert!(!now_fav);
        let refreshed = db.list_games().expect("relist");
        assert!(!refreshed[0].favorite);

        let cleared = db.clear_demo_games().expect("clear demo");
        assert_eq!(cleared, 12);
        assert!(db.list_games().expect("empty").is_empty());
    }

    #[test]
    fn settings_default_to_glass_dusk_and_persist() {
        let db = Database::open_in_memory().expect("open");
        let mut s = db.get_settings().expect("default settings");
        assert_eq!(s.active_theme, "glass-dusk");
        assert_eq!(s.glass_dusk_sidebar, "left");

        s.active_theme = "steam-classic".into();
        s.steam_compact_header = true;
        db.save_settings(&s).expect("save");

        let mut cfg = db.get_launch_config("hollow-knight").expect("default cfg");
        assert_eq!(cfg.runner, "auto");
        assert!(cfg.boost_enabled);
        cfg.executable_path = "/games/hk/hollow_knight".into();
        cfg.launch_args = "-vulkan".into();
        cfg.runner = "umu-proton".into();
        db.save_launch_config(&cfg).expect("save cfg");
        let loaded = db.get_launch_config("hollow-knight").expect("load cfg");
        assert_eq!(loaded, cfg);

        let loaded = db.get_settings().expect("reload");
        assert_eq!(loaded.active_theme, "steam-classic");
        assert!(loaded.steam_compact_header);
    }

    #[test]
    fn indexes_source_catalog_with_fts5_matches_and_respects_toggle_and_delete() {
        let db = Database::open_in_memory().expect("open");
        let feed_a = SourceFeed {
            id: "feed-a".into(),
            name: "Mirror Alpha".into(),
            manifest_url: "https://alpha.example/feed.json".into(),
            enabled: true,
            item_count: 0,
            last_error: None,
            last_refreshed_at: None,
        };
        let feed_b = SourceFeed {
            id: "feed-b".into(),
            name: "Mirror Beta".into(),
            manifest_url: "https://beta.example/feed.json".into(),
            enabled: true,
            item_count: 0,
            last_error: None,
            last_refreshed_at: None,
        };
        db.upsert_source(&feed_a).expect("feed a");
        db.upsert_source(&feed_b).expect("feed b");

        let item_a = SourceCatalogItem {
            id: "feed-a:0".into(),
            source_id: "feed-a".into(),
            source_name: "Mirror Alpha".into(),
            dedup_key: "steam:367520".into(),
            title: "Hollow Knight v1.5.78 (Linux)".into(),
            normalized_title: "hollow knight".into(),
            steam_app_id: Some(367520),
            version: Some("1.5.78".into()),
            upload_date: Some("2026-03-01".into()),
            size_label: Some("9.1 GB".into()),
            size_bytes: Some(9_770_000_000),
            transfers: vec![SourceTransferOption {
                protocol: "https".into(),
                uri: "https://alpha.example/hk.zip".into(),
                sha256: None,
                size_bytes: Some(9_770_000_000),
            }],
        };
        let item_b = SourceCatalogItem {
            id: "feed-b:0".into(),
            source_id: "feed-b".into(),
            source_name: "Mirror Beta".into(),
            dedup_key: "title:hollowknight".into(),
            title: "Hollow Knight Voidheart [Portable]".into(),
            normalized_title: "hollow knight voidheart".into(),
            steam_app_id: None,
            version: None,
            upload_date: Some("2026-03-05".into()),
            size_label: Some("9.2 GB".into()),
            size_bytes: Some(9_878_000_000),
            transfers: vec![SourceTransferOption {
                protocol: "torrent".into(),
                uri: "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into(),
                sha256: None,
                size_bytes: Some(9_878_000_000),
            }],
        };
        db.replace_source_items("feed-a", &[item_a]).expect("insert a");
        db.replace_source_items("feed-b", &[item_b]).expect("insert b");

        // FTS5 search handles special characters cleanly and finds both feeds
        let hits = db.search_catalog_items("Hollow: Knight!", None, 50, 0).expect("fts search");
        assert_eq!(hits.len(), 2);
        assert_eq!(db.count_catalog_items("Hollow", None).expect("count"), 2);

        // Multi-source game download matcher ranks Steam AppID match first + FTS match second
        let matched = db
            .match_game_downloads("Hollow Knight", Some(367520), 20)
            .expect("match downloads");
        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0].source_id, "feed-a");
        assert_eq!(matched[1].source_id, "feed-b");

        // Grouped Store catalog browse returns cards + joins persistent art cache
        db.save_catalog_art_cache(
            "hollow knight",
            Some(367520),
            "https://cdn.example/cover.jpg",
            "https://cdn.example/header.jpg",
            "https://cdn.example/hero.jpg",
        )
        .expect("art cache");
        let (store_cards, store_total) = db
            .browse_store_catalog("Hollow", None, "newest", 20, 0)
            .expect("browse store");
        assert_eq!(store_total, 2);
        let hk_card = store_cards
            .iter()
            .find(|c| c.normalized_title == "hollow knight")
            .expect("hk card");
        assert_eq!(hk_card.header_url.as_deref(), Some("https://cdn.example/header.jpg"));
        assert!(hk_card.has_https);

        // Disabling feed-b hides its items from global search & download matcher
        db.toggle_source_enabled("feed-b", false).expect("disable b");
        let enabled_only = db.match_game_downloads("Hollow Knight", Some(367520), 20).expect("enabled only");
        assert_eq!(enabled_only.len(), 1);
        assert_eq!(enabled_only[0].source_id, "feed-a");

        // Deleting feed-a removes its catalog rows and FTS entries cleanly
        db.delete_source("feed-a").expect("delete a");
        assert_eq!(db.search_catalog_items("Hollow", Some("feed-a"), 10, 0).expect("empty").len(), 0);
        assert_eq!(db.list_sources().expect("sources").len(), 1);
    }
}
