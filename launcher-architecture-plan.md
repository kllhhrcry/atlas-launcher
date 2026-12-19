# Cross-Platform Rust Desktop Game Launcher: Buildable Architecture Plan

## 1. Executive Summary & Locked Decisions

This document defines the complete, buildable architecture for a cross-platform (Windows and Linux first-class; macOS best-effort) desktop game launcher and library manager written in Rust. It synthesizes firsthand code reviews of 8 reference repositories and locks in every architectural, security, theming, source, and delivery decision required to begin implementation.

| Area | Locked Decision | Rationale |
| --- | --- | --- |
| **App Framework** | **Tauri 2** (Rust core + web UI) | Full standard CSS for live/shareable theming, clean UI plugin slots, small installers (~15-30 MB), native Rust performance for all I/O and process work, and strict webview capability boundaries. |
| **Frontend Stack** | **React 19 + TypeScript + Vite + Tailwind CSS v4 + Radix UI** | Proven in `kryoto-desktop` and `Union.Manifold`, accessible headless primitives (Radix), and lowest friction for contributors and UI plugin authors. |
| **Backend Plugins** | **Wasmtime + WebAssembly Component Model (WIT)** | Memory-safe, zero-RCE capability sandbox; eliminates the unrestricted `luaL_openlibs` / `std::filesystem` hole found in Millennium. |
| **UI Plugins** | **Declarative UI descriptors + sandboxed `<iframe sandbox="allow-scripts">` widgets** | Zero access to `window.__TAURI__`; strict CSP and capability-filtered `postMessage` RPC prevent XSS-to-RCE escalation. |
| **Theming** | **Zero-JS declarative `theme.json` + Rust-sanitized CSS** | Eliminates theme RCE and CSS URL data exfiltration while enabling full Steam-style layout/palette reskinning, live editing, and static JSON registry / `.ltheme` sharing. |
| **Built-in Themes** | **Three built-in themes: `glass-dusk` (Default, smoky glass + live game-art palette) + `steam-classic` (Exact Steam UI + Store) + `hearth-dark` (Collapsible left rail)** | Shared pure-CSS Grid named-area shell switches between right-floating glass sidebar, Steam 2-row top-bar + Store, and collapsible left rail with zero theme JS; Rust host computes `--gd-accent`/`--gd-accent-2`/`--gd-accent-ink` from cached artwork; 100% original SIL OFL fonts and SVG icons (zero Valve assets). |
| **Game Sources** | **Neutral user-supplied JSON manifest (URL or local file)** | Generic schema supporting direct HTTP(S), multi-part archives, mirrors, and BitTorrent/magnet URIs; zero bundled piracy sources or hoster scrapers. |
| **Metadata Pipeline** | **Public APIs default + optional user keys (IGDB, SteamGridDB) + plugin trait** | Works out of the box with Steam Store `appdetails`, PCGamingWiki, and ProtonDB; optional user keys stored in OS keyring. |
| **Download Engine** | **Pluggable `TransferProvider` trait (HTTP(S) + BitTorrent + optional `aria2c` + plugins)** | Native Rust segmented HTTP(S) (`reqwest`) + pure-Rust BitTorrent (`librqbit`) + optional `aria2c` fallback + pure-Rust archive extraction (`zip`, `sevenz-rust`, `tar`). |
| **Storage** | **SQLite (`rusqlite` / `sqlx`) + OS keyring (`keyring`) + local asset disk cache** | Replaces flat JSON (`kryoto-desktop`) and legacy LevelDB (`hydra`) with indexed queries, transactions, and clean migrations. |
| **Platforms & CI** | **Windows (NSIS/MSI) + Linux (AppImage, `.deb`, `.rpm`) first-class; macOS deferred** | Explicit Linux WebKitGTK mitigations built into startup (`display_env`, TLS CA handling, emoji font fallback). |
| **License Posture** | **Private / undecided (strictly permissive dependency tree)** | Enforced via `cargo-deny` (MIT/Apache-2.0/BSD/ISC/MPL-2.0 only; no GPL-3.0 or Commons Clause code/assets bundled) so every future licensing option stays open. |

### Framework Decision Justification (Why Tauri 2 Wins)

- **vs. GPUI / `wgpui` (`hydralauncher/hydra`):** Hydra's pure-Rust rewrite to `gpui-ce` proves native GPU rendering can be fast, but `crates/hydra-theme` exposes the exact failure mode for this project: without a DOM, Hydra had to write a custom CSS parser, a virtual DOM skeleton of its old Electron app (`dom.rs`), and a CPU gradient rasterizer (`paint.rs`), while dropping layout/transform/filter CSS and disabling the in-app theme editor (`pages/settings/appearance.rs`). Supporting third-party UI plugins in pure Rust is even harder due to Rust's lack of a stable ABI.
- **vs. `egui`:** Excellent for small binary size and developer tools, but immediate-mode layout fights consumer-grade Steam-style fidelity (dense hero overlays, smooth shelf carousels, rich media, fluid CSS theming) and offers no safe third-party CSS or UI plugin surface.
- **Linux WebKitGTK Risk Mitigation (Mandatory in v1):**
  1. Startup graphics/display guard (`launcher-core/src/linux_env.rs`, modeled on `kryoto-desktop`'s `display_env.rs`): detect Wayland + NVIDIA DMABUF issues and provide an automatic or settings-toggled `WEBKIT_DISABLE_DMABUF_RENDERER=1` fallback.
  2. AppImage TLS certificate bundle resolution (`appimage_tls.rs`) so `rustls` and WebKitGTK trust system CAs across distros.
  3. Bundle SIL OFL bitmap emoji fallback in Linux AppImage builds if host COLRv1 fonts fail to render in WebKitGTK.
  4. Never layer a native child webview over the main shell (avoids `kryoto-desktop`'s `menus.rs` popup-webview z-order workaround); render all catalog/store views natively inside the React shell.

---

## 2. Reference Repository Synthesis

| Repository | License | Borrowed Patterns | Explicitly Rejected |
| --- | --- | --- | --- |
| `hydralauncher/hydra` | Apache-2.0 + Commons Clause v1.0 | Multi-crate Rust workspace boundaries; `hydra-bp-nav` std-only Big Picture focus engine; multi-store `Presentation` grouping; isolated download Tokio runtime; Linux UMU/Proton launching. | Reimplementing CSS on GPUI (`hydra-theme`); LevelDB + untyped JSON maps; cloud-coupled source sync; hardcoded piracy hosters/debrid; LGPL/UnRAR bundled binaries. **No code copied.** |
| `SteamClientHomebrew/Millennium` | MIT | Plugin lifecycle hooks (`on_load`, `config_changed`, `on_unload`); declarative `skin.json` theme conditions; file-watched live Quick CSS; Ed25519-signed single-file bundles (`starlight`). | Unrestricted `luaL_openlibs` + unjailed `std::filesystem` ("false sandbox"); process injection, CDP hooking, webpack scraping, CSS hash remapping. |
| `Kryoto-Dev/kryoto-desktop` | MIT (bundles GPL-3.0 uBlock) | Strict Tauri 2 `capabilities/` + `permissions/` with Rust unit tests verifying every command; multi-drive storage manager + marker-verified `game_folder()` safe uninstall; segmented HTTP resume + SHA-256 verification; signed updater with mirror fallback; Linux WebKitGTK fixes. | Hosted child-webview store architecture and stacked `popup` menu webview; flat JSON library file; GPL-3.0 uBlock bundle; piracy hoster resolvers and `online_fix`. |
| `fyiel/Union.Manifold` | MIT | `SourceGame` to `UnifiedGame` dedup pipeline (`dedup_key`, `Capabilities`, cancellable streaming search, `source-health` ledger); origin-checked custom asset protocol; regex-validated theme tokens (`validate.ts`); IPC latency wrapper (`bridge.ts`). | Hardcoded piracy source adapters (`steamrip`, `onlinefix`, etc.), hoster scrapers, Slipgate proxy, bundled trainer binaries, mandatory `aria2c`/`7z` sidecars. |
| `veeeanti/UnionCrax.Direct` | MIT | Only cautionary proof (`MIGRATION.md` in Manifold) to avoid Windows-only C++ overlay DLL injection in v1. | Electron monolith (`main.cjs`), manual browser updater, DLL injection (AV and anti-cheat risk). |
| `miqdadbadjuber/anti-slop` | MIT | Workflow discipline: write `DESIGN.md` with measured `:root` tokens before coding UI, cap palette/glow/glassmorphism, enforce WCAG contrast checks, keep code comments purposeful. | Not an app or runtime library. |
| `hatewxb/Aika` | **None (All Rights Reserved)** + Commons Clause shaders | Conceptual CSS layering (`tokens` -> `base` -> `components` -> `sections` -> `options`), tabbed theme options, GPU performance tiers (`full`/`balanced`/`low`), cross-window live option sync, and proof that stable semantic DOM slots eliminate selector breakage. | Arbitrary JS in themes. **No CSS, JS, or shaders copied.** |
| `Chaython/Vortex-unlocked` | GPL-3.0 | Conceptual URI-addressed capability contract (`packages/adaptor-api`: `provides`, `requires`, `IMessage`), extension contribution-point taxonomy, and clone-to-customize theme UX (`theme-switcher`). | Electron + Redux in-process extensions; upstream patch-carrier model; bypassing third-party service gates. **No code copied.** |

---

## 3. Workspace & Repository Layout

Keep all domain logic in pure-Rust workspace crates with zero dependency on `tauri`, so every subsystem (SQLite, source parser, metadata merger, download engine, WASM plugin host, CSS sanitizer, Big Picture navigation) compiles fast and is unit-testable headless.

```text
launcher/
├── Cargo.toml                        # Rust workspace root (edition 2024)
├── deny.toml                         # cargo-deny license & advisory gate
├── DESIGN.md                         # Visual direction & measured :root tokens (anti-slop rule)
├── package.json                      # pnpm workspace / frontend scripts
├── vite.config.ts
├── crates/
│   ├── launcher-domain/              # Shared typed models, IDs, errors, capability enums
│   ├── launcher-db/                  # SQLite pool, migrations, repositories, atomic caches
│   ├── launcher-sources/             # Neutral JSON manifest parser, validator, dedup, health ledger
│   ├── launcher-metadata/            # Provider trait, waterfall merger, Steam/PCGW/ProtonDB/IGDB/SGDB
│   ├── launcher-downloads/           # TransferProvider trait, segmented HTTP, librqbit, aria2c, extractor
│   ├── launcher-launch/              # Process spawner, playtime tracker, multi-drive storage, Proton/UMU
│   ├── launcher-importers/           # Read-only Steam VDF/ACF, Epic, GOG, local-folder scanners
│   ├── launcher-plugins/             # Wasmtime Component Model host, WIT bindings, capability enforcer
│   ├── launcher-themes/              # theme.json validator, Rust CSS sanitizer, .ltheme loader, registry
│   ├── launcher-bp-nav/              # std-only Big Picture spatial focus & layer engine
│   └── launcher-pkg-cli/             # CLI to scaffold, lint, pack, and Ed25519-sign .lpkg / .ltheme
├── wit/                              # WebAssembly Interface Type definitions (v1 plugin ABI)
│   └── launcher-plugin.wit
├── src-tauri/                        # Thin Tauri 2 shell wiring crates to IPC, windows, tray, updater
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/                 # main.json, tray.json, updater.json (zero remote access)
│   ├── permissions/                  # shell.toml, tray.toml, updater.toml (tested in lib.rs)
│   └── src/
│       ├── lib.rs                    # Builder, custom protocols (launcher-asset://, plugin-ui://)
│       ├── commands/                 # Thin typed #[tauri::command] adapters per domain
│       ├── events.rs                 # Typed Rust -> UI event emitter
│       ├── gamepad.rs                # Native gilrs polling -> Big Picture events
│       ├── tray.rs                   # System tray + quick launch/download status
│       └── linux_env.rs              # WebKitGTK DMABUF, AppImage TLS, display guards
└── src/                              # React 19 + TypeScript + Tailwind v4 + Radix UI
    ├── main.tsx
    ├── lib/
    │   ├── ipc.ts                    # Typed invoke/listen wrapper + latency telemetry
    │   └── slots.ts                  # Stable semantic data-slot constants
    ├── stores/                       # Zustand stores synced with Rust events
    ├── themes/                       # Theme runtime applier, built-in Steam-inspired theme, live editor
    ├── plugins/                      # Declarative UI slot renderer + sandboxed iframe host
    ├── shell/                        # Frameless titlebar, top nav, bottom download bar, toasts
    ├── pages/
    │   ├── LibraryPage.tsx           # Resizable left sidebar + hero/logo/Play/shelves/details
    │   ├── SourcesPage.tsx           # Unified multi-source browse, search, facets, source manager
    │   ├── DownloadsPage.tsx         # Queue, speed graph, protocol badges, pause/resume/verify
    │   ├── ExtensionsPage.tsx        # Plugins (permissions view) + Themes (live switch/editor/registry)
    │   └── SettingsPage.tsx          # Storage drives, Linux Proton/UMU, API keys, imports, updates
    └── bigpicture/                   # Controller-first overlay/mode wired to launcher-bp-nav
```

---

## 4. Core Data Model & Persistence (`launcher-db`)

Use **SQLite** in WAL mode (`PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;`) inside the OS app-data directory, managed by forward-only SQL migrations. Secrets (IGDB client secret, SteamGridDB API key, plugin secrets) never enter SQLite; they live in the OS credential store via the `keyring` crate (Windows Credential Manager, Linux Secret Service / KWallet, macOS Keychain).

### Core Tables

- **`games`** (canonical unified game identity):
  - `id TEXT PRIMARY KEY` (ULID), `dedup_key TEXT UNIQUE NOT NULL`, `title TEXT NOT NULL`, `sort_title TEXT NOT NULL`
  - `steam_app_id INTEGER`, `igdb_id INTEGER`, `gog_id TEXT`, `epic_id TEXT`
  - `summary TEXT`, `description_md TEXT`, `developer TEXT`, `publisher TEXT`, `release_date TEXT`, `genres_json TEXT`, `tags_json TEXT`, `protondb_tier TEXT`
  - `cover_path TEXT`, `hero_path TEXT`, `logo_path TEXT`, `icon_path TEXT` (local cached asset keys)
  - `custom_overrides_json TEXT` (user-edited title/art/tags; never overwritten by metadata refresh)
  - `favorite INTEGER DEFAULT 0`, `hidden INTEGER DEFAULT 0`, `playtime_seconds INTEGER DEFAULT 0`, `last_played_at INTEGER`, `added_at INTEGER NOT NULL`
- **`game_installations`** (multiple copies per canonical game, e.g., Steam copy + local install, supporting Hydra's `Presentation` grouping):
  - `id TEXT PRIMARY KEY`, `game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE`
  - `origin TEXT NOT NULL` (`managed`, `steam`, `epic`, `gog`, `local`, `plugin:<id>`)
  - `library_root_id TEXT REFERENCES library_roots(id)`
  - `install_dir TEXT NOT NULL`, `executable_rel TEXT NOT NULL`, `launch_args TEXT`, `env_json TEXT`
  - `compat_tool TEXT` (`auto`, `native`, `proton:<name>`, `wine:<path>`, `umu`), `prefix_path TEXT`, `mangohud INTEGER`, `gamemode INTEGER`
  - `version TEXT`, `archive_sha256 TEXT`, `size_bytes INTEGER`, `keep_files INTEGER DEFAULT 0`, `is_primary INTEGER DEFAULT 0`
- **`library_roots`**: `id`, `path`, `label`, `is_default`, `created_at` (multi-drive storage folders).
- **`collections`** & **`collection_games`**: user collections + dynamic filter collections (e.g., Installed, Favorites, Linux Verified).
- **`play_sessions`**: `id`, `game_id`, `installation_id`, `started_at`, `ended_at`, `duration_seconds`, `exit_code`.
- **`game_sources`**: `id`, `name`, `location` (HTTPS URL or local file path), `kind` (`url` | `file` | `plugin`), `enabled`, `etag`, `last_synced_at`, `consecutive_failures`, `last_error`, `trust_level`.
- **`source_entries`**: `id`, `source_id`, `external_id`, `dedup_key`, `title`, `version`, `size_bytes`, `platforms_json`, `downloads_json`, `metadata_hints_json`, `updated_at`.
- **`downloads`**: `id`, `game_id`, `source_entry_id`, `protocol` (`http` | `torrent` | `aria2` | `plugin:<id>`), `status` (`queued` | `resolving` | `downloading` | `paused` | `verifying` | `extracting` | `completed` | `failed` | `canceled`), `queue_order`, `target_root_id`, `temp_path`, `total_bytes`, `received_bytes`, `segments_json`, `expected_sha256`, `etag`, `error_message`, `created_at`, `finished_at`.
- **`plugins`**: `id`, `version`, `enabled`, `package_hash`, `signature_verified`, `granted_capabilities_json`, `settings_json`, `installed_at`.
- **`themes`**: `id`, `name`, `version`, `source` (`builtin` | `local` | `registry`), `is_active`, `options_json`, `performance_tier`, `updated_at`.

### Full-Text Search

Create an SQLite `FTS5` virtual table (`games_fts` and `source_entries_fts`) synced via triggers so searching 50,000+ entries across multiple user-added sources responds in under 10 ms locally with zero external server.

---

## 5. Neutral Game Sources & Metadata Merging Pipeline

### 5.1 Neutral Source Manifest Schema (`v1`)

Users add sources by pasting an `https://` URL, selecting a local `.json` file, or installing a backend source plugin. The core format is completely neutral (suitable for open-source games, indie catalogs, self-hosted NAS libraries, itch-like exports, or personal backups) and never hardcodes piracy sites or file-hoster scrapers.

```json
{
  "$schema": "https://launcher.local/schemas/source-manifest.v1.json",
  "schemaVersion": 1,
  "source": {
    "id": "org.example.indie-catalog",
    "name": "Example Open-Source Games",
    "homepage": "https://example.org/games",
    "updatedAt": "2026-12-01T12:00:00Z"
  },
  "entries": [
    {
      "id": "veloren-0.17",
      "title": "Veloren",
      "version": "0.17.0",
      "platforms": ["windows-x64", "linux-x64"],
      "externalIds": {
        "igdb": 123456,
        "steamAppId": null
      },
      "metadata": {
        "summary": "Multiplayer voxel RPG written in Rust.",
        "genres": ["RPG", "Open World"],
        "developer": "Veloren Contributors",
        "releaseDate": "2025-11-10",
        "coverUrl": "https://example.org/art/veloren-cover.webp"
      },
      "artifacts": [
        {
          "label": "Linux x64 Archive (Direct HTTPS)",
          "platform": "linux-x64",
          "protocol": "http",
          "urls": ["https://cdn.example.org/veloren-0.17-linux.tar.zst"],
          "sizeBytes": 412876544,
          "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
          "archiveFormat": "tar.zst",
          "launchHint": {
            "executable": "veloren-voxygen",
            "args": []
          }
        },
        {
          "label": "Windows x64 (BitTorrent)",
          "platform": "windows-x64",
          "protocol": "torrent",
          "uri": "magnet:?xt=urn:btih:...",
          "sizeBytes": 440123456
        }
      ]
    }
  ]
}
```

### 5.2 Ingestion, Deduplication & Streaming Search

1. **Validation & Size Limits:** Enforce JSON schema validation, reject non-`https://` (unless user allows local/LAN `http://`), cap manifest size (e.g., 50 MB), and use conditional `ETag` / `If-Modified-Since` caching.
2. **Health Ledger:** Track `last_synced_at`, `consecutive_failures`, and `last_error` per source (modeled on `Union.Manifold`'s `source-health.json`) so one dead source never blocks browsing healthy sources.
3. **Deduplication (`dedup_key`):** Compute deterministic keys in priority order: `steam:<app_id>` -> `igdb:<id>` -> `title:<nfkc_alnum_lowercase>`. Multiple sources matching the same `dedup_key` merge into one `UnifiedGame` with all artifacts grouped by source and platform.
4. **Cancellable Streaming Queries:** Assign a monotonic `AtomicU64` request ID to live search queries; cancel stale async work immediately as the user types.

### 5.3 Metadata Provider Waterfall & Asset Cache

Define a clean Rust trait `MetadataProvider` implemented by built-in providers and callable over WIT by WASM plugins:

1. **Tier 0 (User Custom Overrides):** Always wins; stored in `games.custom_overrides_json`.
2. **Tier 1 (Zero-Config Public Defaults):**
   - **Steam Store Public API** (`appdetails` + CDN artwork URLs when `steam_app_id` is present or matched).
   - **PCGamingWiki Cargo API** (save locations, engine, DRM/controller/ultrawide notes, launch fixes).
   - **ProtonDB Public Summary API** (Linux compatibility badge: Platinum/Gold/Silver/Bronze/Borked).
3. **Tier 2 (Optional User-Keyed Rich Providers, stored in OS keyring):**
   - **IGDB** (Twitch OAuth client ID + secret): authoritative descriptions, genres, release dates, developer/publisher, screenshots, trailers.
   - **SteamGridDB** (user API key): high-res vertical covers (600x900), heroes, transparent title logos, and square icons.
4. **Tier 3 (Source Manifest Hints & Third-Party WASM Metadata Plugins):** Fills gaps or provides specialized catalogs (e.g., retro/emulation/itch metadata).
5. **Local Image Cache & `launcher-asset://` Protocol:** Download remote artwork once in Rust, decode/validate with the `image` crate (rejecting non-image payloads or SVGs with scripts), resize oversized images (cap at 2560px wide), store under `cache/assets/<sha256>.webp`, and serve exclusively via an origin-checked Tauri custom protocol `launcher-asset://` (modeled on `Union.Manifold`'s `uc-asset://`).

---

## 6. Multi-Protocol Download, Verification & Extraction Engine (`launcher-downloads`)

Run all transfers on a dedicated Tokio worker pool decoupled from UI IPC commands, emitting throttled progress events (every 250 ms or 64 KB delta) to the frontend.

### 6.1 Pluggable `TransferProvider` Trait

```rust
#[async_trait]
pub trait TransferProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn supports(&self, artifact: &ArtifactSpec) -> bool;
    async fn start(&self, job: TransferJob, ctx: TransferContext) -> Result<TransferHandle>;
}
```

Four built-in/extensible providers ship in v1:
1. **`HttpSegmentedProvider` (Pure Rust, default for `http`/`https`):**
   - Supports single-file and multi-part archives (`urls: Vec<String>`).
   - Probes `HEAD` for `Accept-Ranges: bytes`, `Content-Length`, and `ETag`.
   - Splits large files into configurable parallel byte ranges (default 4 segments), persists segment cursors in SQLite every 5 seconds for crash-safe pause/resume, and detects remote file changes via `ETag` mismatch.
   - Token-bucket global bandwidth limiter (`max_bytes_per_sec`).
2. **`TorrentProvider` (Pure Rust via `librqbit`):**
   - Handles `magnet:` URIs and `.torrent` files natively with zero C++ `libtorrent` build dependency.
   - Supports selective file download, pause/resume, configurable upload/download caps, and automatic stop-seeding policy (`ratio` or `stop_on_complete`).
3. **`Aria2Provider` (Optional Adapter):**
   - Off by default; if the user enables `aria2c` in Settings (pointing to system `aria2c` or a user-installed binary verified by checksum), routes supported downloads over local loopback JSON-RPC with a random per-session secret token.
4. **`WasmResolverProvider` (Plugin Hook):**
   - Allows capability-authorized WASM plugins (`downloads:resolve` + `net:hosts[...]`) to resolve custom source URLs into standard signed HTTP(S) or torrent artifacts handed back to the core transfer providers.

### 6.2 Disk Precheck, Verification & Safe Extraction

1. **Pre-Flight Disk Space Check:** Before starting a download, verify free bytes on the target `library_root` drive cover `archive_size + estimated_install_size + 512 MiB` safety margin (or warn clearly with exact deficit).
2. **Integrity Verification:** Stream SHA-256 while writing or verify post-download whenever `sha256` is present. On mismatch, quarantine the archive and offer `Retry` or explicit `Install Anyway (Unverified)`.
3. **Extraction Engine:**
   - Pure-Rust extraction first: `zip`, `sevenz-rust`, `tar` + `flate2` (`.tar.gz`) / `zstd` (`.tar.zst`) / `xz2` (`.tar.xz`).
   - Strict **Zip-Slip protection**: canonicalize every archive entry path and reject `..`, absolute paths, symlinks escaping the target root, and Windows reserved filenames (`CON`, `NUL`, `COM1`, etc., as seen in `Union.Manifold`).
   - Optional user-configured external `7z` fallback solely for split/solid `.rar` or encrypted archives (keeps core installer permissive and self-contained).
4. **Atomic Install Commit:** Extract into `<library_root>/.staging/<download_id>/`, write a `.launcher-game.json` ownership marker (containing `installation_id`, `game_id`, and file list), then atomically move into `<library_root>/<sanitized_game_name>/` and register the `game_installations` row.

---

## 7. Game Launching, Storage, Linux Compatibility & Library Imports

### 7.1 Cross-Platform Launch & Playtime Tracking (`launcher-launch`)

- **Windows:** Spawn via `std::process::Command` with working directory = executable parent (or override), parsed launch args (`shlex`), optional per-game env vars, and a Windows Job Object to track child processes spawned by wrapper launchers so playtime stays accurate when a launcher exe exits and spawns the real game binary.
- **Linux (Native + Proton/Wine/UMU):**
  - Auto-discover installed runtimes: Steam Proton (`~/.local/share/Steam/steamapps/common/Proton*`), GE-Proton (`compatibilitytools.d`), system Wine, and `umu-run`.
  - Per-game prefix directory under `<data_dir>/prefixes/<installation_id>/` (with storage cleanup UI for orphaned prefixes, borrowed from `kryoto-desktop`).
  - Support per-game `WINEDLLOVERRIDES`, `gamemoderun` wrapper, `mangohud` wrapper, and custom `%command%` Steam-style launch options.
- **Playtime & Crash Logs:** Record `play_sessions` rows, update `games.playtime_seconds` and `last_played_at` atomically on exit, and capture stdout/stderr to rotating per-game log files inspectable in Game Properties.

### 7.2 Multi-Drive Storage & Safe Uninstall

Adopt `kryoto-desktop`'s proven `storage.rs` safety invariants:
- Report drive total/free space via `GetDiskFreeSpaceExW` (Windows) and `statvfs` + `/proc/mounts` (Linux).
- **Move Game Between Drives:** Same-drive = instant atomic rename; cross-drive = streaming copy + size/hash verification + delete old + update SQLite in one transaction.
- **Safe Uninstall (`game_folder` rule):** Only delete directories that live strictly inside a registered `library_root` AND contain this installation's `.launcher-game.json` marker (never delete a library root itself, a parent folder containing other games, or an external non-managed folder).

### 7.3 Auto-Import Existing Libraries (`launcher-importers`)

Read-only scanners (never mutate third-party launcher databases):
- **Steam:** Parse `libraryfolders.vdf` and `appmanifest_*.acf` across Windows registry/Program Files and Linux `~/.local/share/Steam` / Flatpak Steam paths. Launch via `steam://rungameid/<appid>` or direct executable.
- **Epic Games:** Read Epic `Manifests/*.item` (Windows) and Legendary/Heroic installed manifests (Linux/Windows).
- **GOG:** Read GOG Galaxy SQLite/registry entries (Windows) and `goggame-*.info` files in scanned folders.
- **Local Folder Scanner:** Walk user-selected folders, filter out redistributables/uninstallers/crash reporters, heuristic-match title to Steam/IGDB metadata, and let the user confirm executables before adding.
- **Multi-Copy Grouping:** Follow Hydra's `Presentation` model: if a game exists in both Steam and a local install, group them under one canonical `games` entry with a launch-copy selector in Game Properties.

---

## 8. Zero-RCE Security-First Mod & Plugin System (`launcher-plugins`)

### 8.1 Security Threat Model

Plugins are treated as **untrusted third-party code by default**:
- A malicious or buggy plugin must **never** achieve RCE, spawn arbitrary shells, read `~/.ssh` or browser cookies, read OS keyring secrets, call arbitrary Tauri IPC commands, or crash the main launcher process.

### 8.2 Backend Plugins: Wasmtime Component Model (WIT)

Every backend plugin compiles to a `.wasm` component (authorable in Rust, TypeScript via `componentize-js`, Go, Python, or C/C++) and runs inside a per-plugin **Wasmtime** store with:
- **Zero WASI ambient authority:** No raw `wasi:filesystem`, no `wasi:cli`, no raw sockets.
- **Fuel & Epoch Interruption:** Every plugin invocation receives a bounded CPU instruction budget (`fuel`) and wall-clock deadline (e.g., 5s for sync hooks, 60s for background sync jobs); runaway loops trap cleanly without freezing the app.
- **Explicit Capability Manifest (`plugin.toml`):** Users inspect and approve requested capabilities at install time, and can revoke any capability later in Extensions -> Permissions.

```toml
schema_version = 1
id = "community.hltb-badge"
name = "HowLongToBeat Times"
version = "1.0.0"
author = "Jane Doe"
min_launcher_version = "0.1.0"
backend_wasm = "backend.wasm"

[capabilities]
library_read = true
library_write = false
kv_store = true
net_hosts = ["howlongtobeat.com"]
ui_slots = ["game-detail.sidebar-cards", "library.game-badge"]
```

**Core WIT Interface Sketch (`wit/launcher-plugin.wit`):**

```wit
package launcher:plugin@1.0.0;

interface host-http {
    record http-request { method: string, url: string, headers: list<tuple<string, string>>, body: option<list<u8>> }
    record http-response { status: u16, headers: list<tuple<string, string>>, body: list<u8> }
    // Host rejects any URL whose host is not in plugin.toml [capabilities].net_hosts
    // and blocks private/loopback IP ranges (SSRF protection).
    fetch: func(req: http-request) -> result<http-response, string>;
}

interface host-kv {
    // Scoped strictly to plugin_id namespace in SQLite
    get: func(key: string) -> option<string>;
    set: func(key: string, value: string) -> result<_, string>;
    delete: func(key: string) -> result<_, string>;
}

interface host-library {
    record game-summary { id: string, title: string, steam-app-id: option<u64>, playtime-seconds: u64 }
    list-games: func() -> result<list<game-summary>, string>;
    get-game: func(id: string) -> result<option<game-summary>, string>;
}

world backend-plugin {
    import host-http;
    import host-kv;
    import host-library;

    export on-load: func() -> result<_, string>;
    export on-unload: func();
    export on-event: func(topic: string, payload-json: string);
    export handle-rpc: func(method: string, params-json: string) -> result<string, string>;
}
```

Additional optional WIT worlds allow plugins to act as **Source Providers** (`fetch-entries`), **Metadata Providers** (`lookup-game`), or **Download Resolvers** (`resolve-artifact`), cleanly mirroring `Vortex`'s `adaptor-api` URI capability philosophy without in-process JS risks.

### 8.3 UI Plugins: Two Safe Tiers (Zero `window.__TAURI__` Access)

1. **Tier 1: Declarative UI Contributions (Preferred for 80% of plugins):**
   - Plugins return typed JSON descriptors (validated against a strict schema) to contribute:
     - Sidebar navigation items,
     - Game-page stat cards / badges / key-value rows,
     - Context-menu actions (`on_click` invokes the plugin's WASM `handle-rpc`),
     - Settings panels (boolean toggles, text inputs, dropdowns, sliders).
   - Rendered natively by the host's trusted React components, automatically inheriting the active user theme and Big Picture gamepad focus!
2. **Tier 2: Sandboxed Custom UI Widgets (For rich custom UIs):**
   - Plugins bundle static HTML/CSS/JS assets inside their `.lpkg`.
   - The host serves those assets over a dedicated origin-isolated Tauri custom protocol `plugin-ui://<plugin-id>/index.html` with strict CSP (`default-src 'self'; connect-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'`).
   - Mounted inside `<iframe sandbox="allow-scripts">` (omitting `allow-same-origin`, `allow-top-navigation`, `allow-popups`, `allow-forms` unless explicitly opted in).
   - **Zero Tauri bridge injected into the iframe.** The widget talks exclusively to its own WASM backend and allowed host queries via a typed `window.postMessage` channel (`LauncherPluginBridge`) where the host validates `event.source`, message schema, and the plugin's granted capabilities.
   - The host injects the active theme's CSS custom properties (`--ui-*`) into the iframe via `postMessage` on theme change so custom plugin widgets match the active theme live.

### 8.4 Tauri 2 Capability Hardening & Plugin Packaging

- Follow `kryoto-desktop`'s security pattern: define minimal `src-tauri/capabilities/*.json` and `src-tauri/permissions/*.toml` files (`main`, `tray`, `updater`), with zero `remote` URL capabilities on the main shell, and enforce a Rust `#[test]` in `src-tauri/src/lib.rs` that fails CI if any `#[tauri::command]` is missing from permissions or accidentally exposed outside `main`.
- Ship a Rust CLI (`launcher-pkg`, modeled on Millennium's `starlight`) that validates `plugin.toml`, checks WASM exports, bundles assets into a deterministic `.lpkg` ZIP archive, and signs the archive manifest with **Ed25519**. Official/community registries verify signatures; local unsigned plugins show a clear "Unsigned local plugin" warning badge and still stay inside the WASM + iframe sandbox.

---

## 9. Zero-JS Safe Theming Engine & Built-in Steam-Style Theme (`launcher-themes`)

### 9.1 Zero-JS Security Contract

Themes contain **zero executable code** (no JS, no WASM, no inline event handlers). Every theme is a directory or `.ltheme` ZIP containing:

```text
my-theme.ltheme/
├── theme.json            # Metadata, token defaults, tabbed options, GPU performance tiers
├── styles/
│   ├── tokens.css        # Non-color spacing, radii, typography, shadow tokens
│   ├── components.css    # Buttons, cards, inputs, menus, scrollbars
│   ├── sections.css      # Sidebar, game hero, store/source grid, downloads
│   └── options/          # Optional CSS slices toggled by theme.json "options"
└── assets/               # Local fonts (.woff2/.ttf) and images (.webp/.png/.svg-sanitized)
```

**Rust CSS Sanitizer (`crates/launcher-themes/src/sanitize.rs`):**
Before any theme CSS reaches the webview, parse it with `cssparser` / `lightningcss` in Rust:
- **Reject** all `@import` rules pointing to remote URLs (prevents loading remote stylesheets or bypassing sanitizer).
- **Reject** any `url(...)` with `http://`, `https://`, `javascript:`, or `file://` schemes (prevents CSS-based IP/token exfiltration and tracking beacons).
- **Allow & Rewrite** only relative `url("./assets/...")` paths that resolve strictly inside the theme's `assets/` directory, rewriting them to `launcher-asset://theme/<theme-id>/<rel-path>`.
- **Validate** all `theme.json` color tokens against strict OKLCH / hex / RGB / HSL patterns (borrowed from `Union.Manifold`'s `validate.ts`).
- **Reject** SVG assets containing `<script>`, `<foreignObject>`, or `on*` attributes.

### 9.2 Declarative Theme Options & Stable Semantic Slot Contract

Borrowing the best of `Aika`'s `skin.json` without any of its selector fragility:
- **`theme.json` `options`:** Tabbed user-facing toggles (e.g., `Layout -> Compact Header`, `Library -> Cover Density`, `Motion -> Performance Tier: Full / Balanced / Low`) that either set validated `--theme-*` CSS custom properties or toggle a sanitized option CSS file live across all open windows.
- **Stable Semantic DOM Contract (`data-slot` & `data-state`):**
  - Every themeable region exposes documented, versioned attributes: `data-slot="app-shell"`, `title-bar`, `top-nav`, `top-nav-tab`, `library-sidebar`, `library-search`, `library-item`, `game-hero`, `game-hero-logo`, `game-play-button`, `game-action-bar`, `shelf-section`, `game-card`, `source-grid`, `download-bar`, `modal-surface`, `context-menu`, `toast`.
  - Interactive states expose `data-state="active|running|installing|installed|selected|focused"`.
  - Themes target `[data-slot="library-sidebar"]` and override `--ui-*` tokens; internal Tailwind utility classes are never part of the theme API, guaranteeing theme stability across app updates.

### 9.3 Live Theme Editor & Zero-Backend Sharing

- **Live Switch & Clone:** Users can switch themes instantaneously with zero restart, or click **Duplicate & Customize** on any theme (modeled on Vortex's `theme-switcher`) to create an editable copy.
- **Built-in Theme Editor:** Split-pane drawer/window featuring:
  1. **Visual Token Editor** (grouped color pickers with live WCAG AA contrast badges, inspired by `anti-slop`'s `contrast-check.py`, plus radius/font/density controls),
  2. **Raw CSS Editor** (CodeMirror 6 with CSS autocomplete for `--ui-*` variables and `data-slot` names, debounced live preview through the Rust CSS sanitizer with inline error diagnostics),
  3. **Quick CSS Override** (global user CSS snippet layered on top of any active theme, file-watched like Millennium's Quick CSS).
- **Sharing & Browsing (No Hosted Backend Required in v1):**
  - **Export / Import `.ltheme`:** One-click package/share as a single ZIP file (drag-and-drop into the app to install).
  - **Static JSON Community Registry:** Users can browse and one-click install themes (and plugins) from configurable static JSON index URLs (e.g., a GitHub repo + GitHub Pages `registry.json` listing theme ID, preview screenshots, author, version, `.ltheme` download URL, and SHA-256 hash). Anyone can host their own community registry URL without needing a custom backend server.

### 9.4 Built-in Themes (`hearth-dark` Default + `steam-classic` Replica)

Full visual direction, measured `:root` CSS token blocks, ASCII wireframes, WCAG AA contrast checks, and the complete `data-slot` / `data-state` catalog live in `DESIGN.md`. Both themes share one semantic DOM via **CSS Grid Named Areas** (`title-bar`, `primary-nav`, `library-sidebar`, `main-content`, `status-bar`) so switching between the left-bar layout and the Steam top-bar layout requires zero JavaScript. Both ship 100% original assets (SIL OFL **Inter** + **JetBrains Mono**, Lucide/custom SVGs, zero Valve trademarks/assets) and configurable `Full` / `Balanced` / `Low` GPU performance tiers.

1. **`hearth-dark` (Default Theme):**
   - Warm near-black charcoal surface ramp (`#0d0c0b` chrome, `#121110` canvas, `#181615` panels, `#d98a4e` warm amber accent) with 4 built-in color presets (`Hearth Amber`, `Moss`, `Steel`, `Rose Clay`) and restrained `anti-slop` elevation/blur caps.
   - **Collapsible left navigation bar** (`220px` icons + labels, collapses to `56px` slim icon rail with tooltips via toggle or `Ctrl+B`).
   - **Per-page view switcher** (`2-Pane` / `Cover Grid` / `Compact List`) remembered independently for Library and Sources.
2. **`steam-classic` (Exact Steam UI Replica Theme):**
   - Recreates the authentic Steam desktop client geometry from scratch via pure CSS: 2-row top header (compact menu strip + uppercase `SOURCES`, `LIBRARY`, `DOWNLOADS`, `EXTENSIONS` tabs), resizable left game-list sidebar (search, filters, collapsible categories, compact icon+title rows), full-bleed hero + transparent title logo + green `PLAY` CTA + 2-column Activity/Details & Plugin Sidebar Cards, store-style Sources view, and persistent `30px` bottom `Downloads` status strip.
   - Classic slate-blue dark palette (`#171a21` chrome, `#1b2838` canvas, `#1e2329` sidebar, `#2a475e` elevated/hover, `#1a9fff` accent, `#5ba32b` Play CTA), crisp 2-4px radii, and `theme.json` options (single-row compact header toggle, centered tabs toggle, hide/show icons/status bar).

---

## 10. Controller & Big Picture Mode (`launcher-bp-nav`)

- **Core Focus Engine (`crates/launcher-bp-nav`):** Pure-Rust, UI-agnostic spatial navigation crate (modeled on `hydra-bp-nav`):
  - Registers focus **layers** (base shell, modals, context menus, virtual keyboard), **regions** (`Horizontal`, `Vertical`, `Grid`), and **nodes** with bounding rectangles supplied by the UI.
  - Supports directional 2D nearest-neighbor grid navigation, per-region remembered focus, modal focus trapping, and automatic scroll-into-view calculation.
- **Gamepad Input (`src-tauri/src/gamepad.rs`):**
  - Native Rust `gilrs` polling thread (reliable across Windows XInput/DirectInput and Linux evdev/Steam Deck even before DOM focus) with analog-stick deadzone + key-repeat curve, emitting normalized navigation actions (`Up/Down/Left/Right/Confirm/Back/LB/RB/Menu/Search`) to the active window.
  - Auto-switches between pointer and controller input modes (showing controller button glyph hints for Xbox / PlayStation / Nintendo / Steam Deck only when a gamepad is active).
- **Big Picture UI (`src/bigpicture/`):** Fullscreen 10-foot layout reusing the same Zustand stores, Rust IPC commands, and `--ui-*` theme CSS tokens (so custom themes automatically style Big Picture too), including Home carousel, Library grid, Game details, Downloads, Settings, and an on-screen virtual keyboard for search.

---

## 11. Packaging, Licensing Compliance & Phased Implementation Roadmap

### 11.1 Cross-Platform Packaging & Auto-Updates

- **Windows (x64):** NSIS installer + optional portable `.zip` built via GitHub Actions `windows-latest`; WebView2 evergreen bootstrapper.
- **Linux (x64):** AppImage + `.deb` + `.rpm` built via GitHub Actions `ubuntu-22.04` (glibc compatibility floor); explicit `display_env` DMABUF fallback and CA cert discovery.
- **Auto-Updater:** `tauri-plugin-updater` with Ed25519-signed release manifests on GitHub Releases and configurable mirror fallback, restricted strictly to the `main` window capability.
- **Dependency License Gate (`deny.toml`):** Run `cargo deny check licenses advisories` in CI on every PR, allowing only `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, and `MPL-2.0` (blocking `GPL-*`, `AGPL-*`, and Commons Clause).

### 11.2 Six-Milestone Implementation Roadmap

| Milestone | Scope & Deliverables | Verification Gate |
| --- | --- | --- |
| **M1: Skeleton, DB & Security Baseline** | Cargo workspace + Tauri 2 + React 19/Tailwind v4/Radix shell; SQLite migrations (`launcher-db`); OS keyring wrapper; strict Tauri `capabilities/` + `permissions/` + command-coverage unit test; `DESIGN.md` with measured `:root` tokens; Linux WebKitGTK startup guard. | `cargo test`, `cargo clippy -D warnings`, `cargo deny check`, CI builds Windows + Linux artifacts. |
| **M2: Library, Storage, Imports & Launching** | Multi-drive `library_roots`, Steam/Epic/GOG/local importers, `Presentation` multi-copy grouping, Windows + Linux Proton/Wine/UMU launcher, playtime tracking (`play_sessions`), marker-verified `game_folder()` safe uninstall & cross-drive move. | Integration tests for VDF/ACF parsing, playtime recording, move-between-dirs, and safe-uninstall refusal outside markers. |
| **M3: Neutral Sources, Metadata & Multi-Protocol Downloads** | `source-manifest.v1` validator + FTS5 unified search + `dedup_key` merger + `source-health`; public metadata providers (Steam `appdetails`, PCGamingWiki, ProtonDB) + keyring-backed IGDB & SteamGridDB + `launcher-asset://` image cache; `TransferProvider` with segmented HTTP(S), `librqbit` BitTorrent, optional `aria2c`, SHA-256 verification, and Zip-Slip-safe Rust extraction. | Automated tests for manifest dedup, range resume + ETag invalidation, Zip-Slip rejection, and offline asset cache serving. |
| **M4: Zero-JS Theming Engine & Steam-Inspired Theme** | `launcher-themes` Rust CSS sanitizer + `theme.json` option/token validator; stable `data-slot` DOM contract; built-in `classic-slate` Steam-inspired theme across all views; live token + CodeMirror CSS editor + Quick CSS; `.ltheme` export/import + static JSON registry browser. | Sanitizer unit tests proving remote `@import`, `http(s)` `url()`, and scripted SVGs are blocked; WCAG AA contrast check on built-in theme. |
| **M5: Zero-RCE Plugin Host (WASM + Safe UI)** | `wit/launcher-plugin.wit` v1 ABI; `launcher-plugins` Wasmtime host with fuel/timeout limits and capability enforcement (host allowlist + SSRF private-IP block); Tier-1 declarative UI slots + Tier-2 `plugin-ui://` sandboxed iframe bridge; `launcher-pkg` CLI with Ed25519 signing; 2 reference example plugins (e.g., metadata badge + custom source). | Security test suite verifying WASM plugins cannot access ungranted hosts, local files, or infinite-loop the app, and iframe widgets have zero `window.__TAURI__` access. |
| **M6: Controller / Big Picture Mode & Release Hardening** | `launcher-bp-nav` spatial focus engine + `gilrs` gamepad service; Big Picture fullscreen UI + virtual keyboard; signed `tauri-plugin-updater` release workflow; Windows + Linux QA pass (Wayland, X11, Steam Deck, HiDPI scaling). | Deterministic focus-navigation unit tests, end-to-end Playwright UI checks on mock data, and signed release dry run. |
