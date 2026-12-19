pub mod seed;

use launcher_domain::{AppSettings, Game, GamePalette, LauncherError, SourceFeed};
use rusqlite::{params, Connection, OptionalExtension};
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
        Ok(())
    }

    pub fn seed_demo_if_empty(&self) -> Result<(), LauncherError> {
        let count: i64 = {
            let conn = self.conn.lock().expect("db mutex poisoned");
            conn.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
                .map_err(|e| LauncherError::Database(e.to_string()))?
        };
        if count == 0 {
            for (idx, game) in seed::default_demo_games().into_iter().enumerate() {
                self.upsert_game(&game, idx as i64)?;
            }
            for src in seed::default_demo_sources() {
                self.upsert_source(&src)?;
            }
        }
        Ok(())
    }

    pub fn upsert_game(&self, g: &Game, sort_order: i64) -> Result<(), LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let genres_json =
            serde_json::to_string(&g.genres).map_err(|e| LauncherError::Database(e.to_string()))?;
        let palette_json =
            serde_json::to_string(&g.palette).map_err(|e| LauncherError::Database(e.to_string()))?;

        conn.execute(
            r#"
            INSERT INTO games (
                id, dedup_key, title, steam_app_id, developer, release_year, summary,
                genres_json, origin, installed, favorite, hidden, playtime_seconds,
                last_played_label, size_bytes, size_label, achievements_unlocked,
                achievements_total, proton_tier, hltb_main, hltb_extras, hltb_complete,
                cover_url, hero_url, logo_url, header_url, palette_json, sort_order
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21, ?22,
                ?23, ?24, ?25, ?26, ?27, ?28
            )
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                installed = excluded.installed,
                favorite = excluded.favorite,
                playtime_seconds = excluded.playtime_seconds,
                last_played_label = excluded.last_played_label,
                palette_json = excluded.palette_json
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
                    cover_url, hero_url, logo_url, header_url, palette_json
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
            INSERT INTO sources (id, name, manifest_url, enabled, item_count)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                manifest_url = excluded.manifest_url,
                enabled = excluded.enabled,
                item_count = excluded.item_count
            "#,
            params![s.id, s.name, s.manifest_url, s.enabled as i32, s.item_count],
        )
        .map_err(|e| LauncherError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_sources(&self) -> Result<Vec<SourceFeed>, LauncherError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn
            .prepare("SELECT id, name, manifest_url, enabled, item_count FROM sources ORDER BY name ASC")
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SourceFeed {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    manifest_url: r.get(2)?,
                    enabled: r.get::<_, i32>(3)? != 0,
                    item_count: r.get(4)?,
                })
            })
            .map_err(|e| LauncherError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LauncherError::Database(e.to_string()))?);
        }
        Ok(out)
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

fn map_game_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    let genres_json: String = r.get(7)?;
    let palette_json: String = r.get(26)?;
    let genres: Vec<String> = serde_json::from_str(&genres_json).unwrap_or_default();
    let palette: GamePalette = serde_json::from_str(&palette_json).unwrap_or_default();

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
    }

    #[test]
    fn settings_default_to_glass_dusk_and_persist() {
        let db = Database::open_in_memory().expect("open");
        let mut s = db.get_settings().expect("default settings");
        assert_eq!(s.active_theme, "glass-dusk");
        assert_eq!(s.glass_dusk_sidebar, "right");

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
}
