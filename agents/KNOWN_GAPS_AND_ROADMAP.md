# Known Gaps & Priority Roadmap to v1.0

Start from the top of this list. **P0 items are real functional blockers discovered during `v0.1.0-alpha.2` Windows testing.**

---

## P0 — Fix Immediately (Blockers for Usable Alpha 3)

### P0-1: Sources / Feeds Cannot Add Usable Games to the Catalog (User's Exact Bug Report!)
**Root cause (verified in code):**
1. In `src-tauri/src/commands.rs`, `import_source_manifest_json` and `fetch_source_manifest_url` parse the feed via `launcher_sources::parse_any_source_manifest` and merge via `merge_manifests`, **but only save the `SourceFeed` metadata row (`id`, `name`, `manifest_url`, `item_count`) into SQLite and immediately throw away all parsed games and transfer URIs (`https://` / `magnet:?`)!**
2. In `src/pages/SourcesPage.tsx`, the catalog grid currently displays `games` (the 12 local seeded library games) instead of unified entries from imported JSON feeds!
3. Also, in `SourcesPage.tsx`, the **Manage Feeds** button is easy to miss or hidden depending on which view/theme (`steam-classic` Store vs `glass-dusk` Sources) is active, and there is no way to delete, disable, refresh, or inspect errors on an individual feed.

**Exact fix to implement (how flat community JSON feeds actually work end-to-end):**
Flat JSON feeds (`{ name, downloads: [{ title, uris[], uploadDate, fileSize }] }`) contain **only release titles, transfer URIs, sizes, and dates** — no cover art, descriptions, or Steam AppIDs. Therefore Atlas needs **two connected layers**:
- **Layer A — Local Feed Index (SQLite + FTS5):** Every imported feed's `downloads[]` rows are persisted in SQLite (`source_catalog_items`) and indexed with SQLite FTS5 by normalized title tokens so matching across 50,000+ feed entries takes <5ms.
- **Layer B — Game Catalogue & "Download Options" Matcher:** Users browse/search games via real metadata (Steam Store search / `appdetails` + local library), and clicking **"Download Options"** on any game page queries the FTS5 feed index across all enabled feeds to show every matching release (feed name, raw release title, `fileSize`, `uploadDate`, and `HTTPS` / `Magnet` transfer buttons). Users can also browse/search raw feed entries directly inside Sources.

1. **SQLite schema (`crates/launcher-db/src/lib.rs`):** Add `source_catalog_items` + an FTS5 virtual table:
   ```sql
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
   CREATE VIRTUAL TABLE IF NOT EXISTS source_catalog_fts
       USING fts5(title, normalized_title, content='source_catalog_items', content_rowid='rowid');
   ```
   Add `replace_source_items(source_id, items)` (in one transaction), `delete_source(source_id)`, `toggle_source_enabled(source_id, enabled)`, `match_game_downloads(game_title, steam_app_id)` (ranks exact/token matches across enabled feeds), and `search_catalog_items(query, source_id_filter, limit, offset)`.
2. **Backend (`src-tauri/src/commands.rs`):**
   - Make `import_source_manifest_json` and `fetch_source_manifest_url` persist all parsed `SourceGameEntry` records into `source_catalog_items` + `source_catalog_fts` in one SQLite transaction.
   - Add `refresh_source_feed(source_id)`, `delete_source_feed(source_id)`, `toggle_source_feed(source_id, enabled)`, `match_game_download_options(title, steam_app_id)`, `search_source_catalog(query, source_id, limit, offset)`, and a live `search_steam_store_catalog(query)` metadata command (`https://store.steampowered.com/api/storesearch/?term=...&l=english&cc=US`) so users can search ANY game with real Steam art and immediately see matching download options from their added JSON feeds!
   - Support importing a local `.json` feed file via native file dialog (`tauri-plugin-dialog`) in addition to pasting a URL or raw JSON.
3. **Frontend (`src/pages/SourcesPage.tsx` + `src/stores/useLauncherStore.ts`):**
   - Show a prominent, always-accessible **"+ Add Source Feed"** bar/button at the top of `SourcesPage` in **ALL 3 themes** (`glass-dusk`, `steam-classic`, `hearth-dark`).
   - Show the list of added feeds with item count, enable/disable toggle, **Refresh**, and **Remove** buttons.
   - On any game detail view (Catalogue or Library), show a **"Download Options (N sources)"** button/modal listing every matched feed entry (`sourceName`, `title`, `fileSize`, `uploadDate`, `HTTPS` / `Magnet` buttons) that starts a real download in `DownloadManager` and adds the game to the user's Library.
   - Surface real fetch/parse error messages clearly in the UI (never silently swallow errors).

---

### P0-2: Real BitTorrent (`magnet:?`) & `aria2c` Transfer Execution
**Current state:**
- `crates/launcher-downloads/src/lib.rs` runs real background HTTP(S) + `.zip` downloads end-to-end, and `aria2.rs` builds JSON-RPC payloads, **but `magnet:?` links cannot actually download yet** because nothing executes BitTorrent transfers or talks to an `aria2c` daemon.

**Exact fix to implement:**
1. Integrate **`librqbit`** (pure Rust, Apache-2.0/MIT — verify license against `deny.toml`!) OR add an optional `aria2c` RPC client runner (`crates/launcher-downloads/src/aria2.rs`) that can connect to a user-configured or auto-spawned `aria2c --enable-rpc` daemon.
2. Add `start_torrent_download(id, game_id, title, magnet_uri)` in `DownloadManager` emitting the exact same `atlas://download-progress` `TransferSnapshot` events (progress %, speed bytes/sec, pause, resume, cancel) so `DownloadsPage.tsx` graphs and controls HTTPS and Torrent transfers identically.
3. Support extracting `.7z` (`sevenz-rust`, Apache-2.0) and `.tar.gz`/`.tar.zst` (`flate2`/`zstd`/`tar`) in addition to `.zip`, all with path-traversal protection.

---

### P0-3: Real Windows & Linux Local Game Discovery + Native File Pickers
**Current state:**
- `crates/launcher-importers` parses Steam VDF/ACF, Epic `.item`, GOG `.info`, Heroic, Lutris, and local folders, **but:**
  - Windows registry paths (`HKLM\SOFTWARE\WOW6432Node\Valve\Steam`, `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests`, GOG Galaxy DB) need full Windows runtime testing and auto-executable resolution (`executable_path` populated into `game_launch_configs` on import!).
  - Users currently have to type executable paths manually in `GamePropertiesModal.tsx` and storage paths in `SettingsPage.tsx`.

**Exact fix to implement:**
1. Add `tauri-plugin-dialog` (`@tauri-apps/plugin-dialog`) to `src-tauri/Cargo.toml`, `package.json`, and `capabilities/main.json` (`dialog:default`).
2. Add **"Browse..."** buttons for:
   - Custom executable path in `GamePropertiesModal.tsx`
   - Managed install storage folder & Proton path in `SettingsPage.tsx`
   - "Add Local Game (.exe)" and "Scan Custom Folder" buttons in `LibraryPage.tsx`
   - "Import `.json` Feed" and "Import `.ltheme` Theme" buttons
3. On Windows, add `winreg` under `[target.'cfg(windows)'.dependencies]` in `crates/launcher-importers/Cargo.toml` to locate Steam/GOG/Ubisoft/EA install roots reliably regardless of drive letter (`C:\`, `D:\`, `E:\`).
4. Auto-detect the main game `.exe` inside each discovered folder (skipping `UnityCrashHandler64.exe`, `unins000.exe`, `CrashReportClient.exe`, `vcredist*.exe`) and store it in `game_launch_configs` so clicking **Play** immediately launches real games.

---

### P0-4: First-Run Clean Library Mode (Stop Forcing 12 Demo Games)
**Current state:**
- `src-tauri/src/lib.rs` calls `db.seed_demo_if_empty()` unconditionally on startup, which puts 12 fake demo games (Hollow Knight, Elden Ring, etc.) into every real user's library.

**Exact fix to implement:**
- Add a clean empty state + First-Run Setup card when the library has 0 games:
  - Button 1: **Scan my PC for installed games** (Steam, Epic, GOG, Heroic, Lutris, custom folder)
  - Button 2: **Add a JSON Source Feed**
  - Button 3: **Load Sample Demo Library** (optional, clearly labeled, plus a "Clear Demo Games" button in Settings)

---

## P1 — Performance, Offline Caching & Core Desktop Polish

### P1-1: Wire `launcher-asset://` Custom Protocol + 360px `ThumbnailCache`
- `crates/launcher-metadata/src/artwork.rs` already implements `ArtworkCache` and `ThumbnailCache` (`360px` atomic JPEG cache), **but they are not yet connected to a Tauri custom URI protocol.**
- Register `register_uri_scheme_protocol("launcher-asset", ...)` in `src-tauri/src/lib.rs` serving cached covers/thumbnails from `app_cache_dir/thumbs` (strict canonical path check inside cache root) so 1,000-game libraries render offline with minimal GPU memory.
- Add background artwork enrichment after local scan or source import (using Steam Store `appdetails` / Steam CDN `library_600x900.jpg` + `library_hero.jpg` + Rust two-tone Glass Dusk palette extraction).

### P1-2: OS Keyring for Optional Metadata API Keys
- `SettingsPage.tsx` has inputs for SteamGridDB and IGDB keys, currently only showing a toast.
- Add the `keyring` crate (MIT/Apache-2.0) to store/retrieve optional SteamGridDB and IGDB client credentials securely in Windows Credential Manager / Linux Secret Service (never in SQLite plaintext), and wire them as providers in `crates/launcher-metadata/src/providers.rs`.

### P1-3: Real `.lpkg` Plugin Loading & Tier-1 UI Slots
- `crates/launcher-plugins` runs real Wasmtime fuel-metered modules, and `ExtensionsPage.tsx` verifies the sandbox, **but plugins are still loaded from `default_plugin_manifests()` instead of scanning `app_data_dir/plugins/*.lpkg`.**
- Wire `.lpkg` zip extraction + Ed25519 signature check (`launcher-pkg-cli`'s `verify_bundle_bytes`) + loading `.wasm` modules from disk + rendering Tier-1 declarative JSON cards inside Game Detail.

### P1-4: Native `gilrs` Gamepad Big Picture + System Tray
- Add `gilrs` in a background thread inside `src-tauri` feeding `crates/launcher-bp-nav` spatial focus events (`atlas://gamepad-nav`) into `BigPictureOverlay.tsx`.
- Add Tauri 2 system tray icon (`tray-icon` feature) with **Show Atlas**, **Recent Games (Quick Launch)**, and **Quit**, plus optional "Minimize to tray when launching a game".

---

## P2 — Windows Game Booster, Auto-Updater & Polish

### P2-1: Full Windows Win32 Hooks in `crates/launcher-boost`
- Currently `crates/launcher-boost/src/lib.rs` detects logical CPU topology, protects anti-cheat PIDs, and applies Linux `ionice`.
- Add `#[cfg(target_os = "windows")]` Win32 calls (`windows` crate): `SetPriorityClass(HIGH_PRIORITY_CLASS)` on game PID (skipping protected anti-cheat PIDs), `GetSystemCpuSetInformation` / `SetProcessDefaultCpuSets` for P-core vs E-core pinning, power-plan save & restore on game exit, and `K32EmptyWorkingSet` RAM trim (all behind opt-in checkboxes in Settings).

### P2-2: Auto-Updater (`tauri-plugin-updater`)
- Configure `tauri-plugin-updater` pointing to GitHub Releases `latest.json` with a minisign public key, so alpha/beta testers automatically receive updates in-app.

### P2-3: Clean Up Minor Compiler Warnings
- Remove unused workspace/crate manifest warnings noted by Cargo (`chrono` in root `Cargo.toml`, `launcher-domain` in `crates/launcher-boost/Cargo.toml`, `ulid` in `crates/launcher-db/Cargo.toml`, `serde_json` in `crates/launcher-domain/Cargo.toml`).
