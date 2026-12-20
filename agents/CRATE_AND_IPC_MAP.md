# Crate, Schema, IPC & CI Reference Map

Quick lookup of every module in Atlas Launcher so agents can navigate immediately without scanning the whole repo.

## 1. Rust Workspace Crates (13 Total)

| Crate | Path | Responsibility | Key Exports |
| --- | --- | --- | --- |
| `atlas-launcher` | `src-tauri/` | Tauri 2 shell, IPC commands, event emitter, Linux Wayland guards, 2s process exit reaper | `run()`, `AppState`, `commands::*` |
| `launcher-domain` | `crates/launcher-domain/` | Shared serializable domain models & error enum | `Game`, `GamePalette`, `AppSettings`, `ThemeManifest`, `SourceFeed`, `LauncherError` |
| `launcher-db` | `crates/launcher-db/` | Bundled SQLite WAL DB, migrations, CRUD queries, demo seed | `Database`, `GameLaunchConfig`, `seed_demo_if_empty` |
| `launcher-themes` | `crates/launcher-themes/` | Built-in themes, zero-JS CSS sanitizer, Glass Dusk palette math, `.ltheme` zip pack/unpack | `builtin_themes`, `sanitize_css`, `extract_two_tone_palette`, `pack_ltheme_bytes`, `unpack_ltheme_bytes` |
| `launcher-bp-nav` | `crates/launcher-bp-nav/` | Spatial 2D focus navigation engine for Big Picture / gamepad mode | `SpatialNav`, `Direction`, `FocusNode` |
| `launcher-importers` | `crates/launcher-importers/` | Steam VDF/ACF, Epic `.item`, GOG `.info`, Heroic, Lutris, engine-aware local folder scanner | `scan_system_libraries`, `scan_local_folder`, `detect_game_engine` |
| `launcher-launch` | `crates/launcher-launch/` | Real OS child process spawner/tracker, Native/UMU-Proton/Wine specs, `.atlas-managed` uninstall | `ProcessTracker`, `RunnerKind`, `build_launch_spec`, `safe_uninstall_game_dir` |
| `launcher-boost` | `crates/launcher-boost/` | Clean-room Game Booster (CPU topology, anti-cheat PID skip, reversible priority/I/O) | `GameBooster`, `BoostState`, `detect_cpu_topology`, `is_protected_process` |
| `launcher-sources` | `crates/launcher-sources/` | Neutral JSON source manifest parser (Atlas v1 + flat `{name, downloads[]}`), dedup, URL fetch | `parse_any_source_manifest`, `parse_and_validate_manifest`, `fetch_manifest_url`, `merge_manifests`, `SourceHealthLedger` |
| `launcher-metadata` | `crates/launcher-metadata/` | Steam Store `appdetails` + ProtonDB providers, waterfall merger, `ArtworkCache`, 360px `ThumbnailCache` | `fetch_steam_appdetails`, `fetch_protondb_tier`, `merge_metadata_waterfall`, `extract_palette_from_image_bytes`, `ThumbnailCache` |
| `launcher-downloads` | `crates/launcher-downloads/` | Real background HTTP(S) Range `.part` downloader, SHA-256 verify, Zip-Slip `.zip` extract, `aria2c` RPC builder | `DownloadManager::start_http_download`, `download_file_resumable`, `verify_file_sha256`, `extract_zip_safely`, `Aria2RpcConfig` |
| `launcher-plugins` | `crates/launcher-plugins/` | Real Wasmtime fuel-metered sandbox + SSRF-blocking domain allowlist | `PluginSandbox`, `check_network_capability`, `default_plugin_manifests` |
| `launcher-pkg-cli` | `crates/launcher-pkg-cli/` | CLI for Ed25519 signing/verifying `.ltheme` / `.lpkg` bundles | `sign_bundle_bytes`, `verify_bundle_bytes`, `pack-theme`, `verify-theme` |

## 2. SQLite Schema (`crates/launcher-db/src/lib.rs`)
- `schema_migrations(version, applied_at)`
- `games(id, dedup_key, title, steam_app_id, developer, release_year, summary, genres_json, origin, installed, favorite, hidden, playtime_seconds, last_played_label, size_bytes, size_label, achievements_unlocked, achievements_total, proton_tier, hltb_main, hltb_extras, hltb_complete, cover_url, hero_url, logo_url, header_url, palette_json, sort_order)`
- `sources(id, name, manifest_url, enabled, item_count)` *(Note: add `source_catalog_items` here for P0-1!)*
- `settings(key, value_json)`
- `game_launch_configs(game_id, executable_path, launch_args, runner, boost_enabled)`

## 3. Tauri IPC Commands (`src-tauri/src/commands.rs`)
- **Library & Metadata:** `list_games`, `toggle_favorite`, `set_installed`, `add_playtime_seconds`, `refresh_game_metadata`, `extract_palette_from_art_bytes`, `scan_local_libraries`
- **Launch, Boost & Storage:** `get_game_launch_config`, `save_game_launch_config`, `launch_game_process`, `stop_game_process`, `running_game_ids`, `safe_uninstall_game`, `get_boost_status`, `set_boost_enabled`, `engage_game_boost`, `disengage_game_boost`
- **Sources:** `list_sources`, `import_source_manifest_json`, `fetch_source_manifest_url`
- **Downloads:** `start_http_download`, `enqueue_transfer`, `list_transfers`, `pause_transfer`, `resume_transfer`, `cancel_transfer`
- **Themes & Settings:** `list_themes`, `get_settings`, `save_settings`, `sanitize_theme_css`, `export_ltheme_bundle`, `import_ltheme_bundle`
- **Plugins:** `list_plugins`, `verify_plugin_sandbox`

### Live Tauri Events (Backend -> Frontend)
- `atlas://download-progress` -> payload `TransferSnapshot` (subscribed in `src/App.tsx` -> `useLauncherStore.applyTransferEvent`)
- `atlas://game-exited` -> payload `{ gameId, elapsedSeconds }` (emitted by 2s reaper in `src-tauri/src/lib.rs` -> `useLauncherStore.handleGameExited`)

## 4. Frontend Structure (`src/`)
- `src/App.tsx` — Root shell, theme pill switcher, Glass Dusk `--gd-art` live palette sync, keyboard shortcuts (`Ctrl+K`, `F11`), `smoothScroll.ts` hook, Tauri event subscriptions.
- `src/stores/useLauncherStore.ts` — Single Zustand store holding games, sources, downloads, settings, running processes, UI route/modal state.
- `src/lib/ipc.ts` — Typed Tauri `invoke` + `listen` wrapper with automatic browser-preview fallback (`isDesktopRuntime()`).
- `src/styles/themes.css` — All 3 built-in themes on one CSS Grid named-area DOM.
- `src/pages/`:
  - `HomePage.tsx` (Hearth Dark home)
  - `LibraryPage.tsx` (Glass Dusk Library Home + Steam Classic pane/grid/list + App Detail)
  - `SourcesPage.tsx` (Store / Sources catalog + Manage Feeds panel — **P0-1 focus**)
  - `DownloadsPage.tsx` (Real-time `<canvas>` throughput chart + Direct HTTPS/.zip Worker bar + transfer queue)
  - `ExtensionsPage.tsx` (Wasmtime sandbox self-test + Tier-2 `SandboxedPluginFrame`)
  - `SettingsPage.tsx` (Themes, Performance Tier, Game Boost toggle, Storage, Proton, optional metadata keys)
- `src/components/`:
  - `PosterCard.tsx`, `ThemeStudioDrawer.tsx`, `CommandPalette.tsx`, `BigPictureOverlay.tsx`, `GamePropertiesModal.tsx`, `SandboxedPluginFrame.tsx`

## 5. GitHub Actions CI & Releases (`.github/workflows/`)
- `.github/workflows/ci.yml` — Runs `npm run build` and `cargo test --workspace` on `ubuntu-22.04` and `windows-latest` for every push/PR to `main`.
- `.github/workflows/release.yml` — Builds and publishes installers to GitHub Releases on `v*` tag push or `workflow_dispatch`:
  - `windows-latest`: `--bundles nsis,msi` (`Atlas.Launcher_<ver>_x64-setup.exe` + `_x64_en-US.msi`)
  - `ubuntu-22.04`: `--bundles deb,appimage` (`Atlas.Launcher_<ver>_amd64.deb` + `.AppImage`)
  - Uses `Swatinem/rust-cache@v2` so subsequent builds take only a few minutes.
  - **Reminder:** Keep `src-tauri/tauri.conf.json` `"version"` strictly numeric (`X.Y.Z`) so WiX MSI succeeds.
