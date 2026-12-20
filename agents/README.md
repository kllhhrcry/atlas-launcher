# Atlas Launcher — Agent Handoff Overview

Atlas Launcher is a cross-platform (**Windows + Linux first-class**, macOS best-effort) desktop game launcher built with **Rust + Tauri 2 + React 19 + TypeScript + Tailwind CSS v4 + SQLite**.

## Current Project Status (`v0.1.0-alpha.2`)
- **Repository:** `https://github.com/kllhhrcry/atlas-launcher` (private, `main` branch)
- **Live Pre-Release:** `v0.1.0-alpha.2` with automated Windows + Linux installers built on GitHub Actions:
  - Windows NSIS `.exe` (`Atlas.Launcher_0.1.0_x64-setup.exe`, 6.06 MiB, per-user/all-users + native uninstaller)
  - Windows WiX `.msi` (`Atlas.Launcher_0.1.0_x64_en-US.msi`, 8.53 MiB)
  - Linux `.deb` (`Atlas.Launcher_0.1.0_amd64.deb`, 9.84 MiB) and `.AppImage` (`83.79 MiB`)
- **Build & Test Health:** `npm run build` passes cleanly; `cargo test --workspace` passes **31/31 tests** across all **13 Rust workspace crates**.

## What Is Already Built
1. **Desktop Shell (`src-tauri`):** Tauri 2 app with strict capabilities (`capabilities/main.json`, no remote IPC), Linux Wayland/NVIDIA WebKitGTK guards (`linux_env.rs`), SQLite WAL database initialization, 2-second child process exit reaper emitting `atlas://game-exited`, and multi-size PNG + Windows `.ico` icons.
2. **Three Built-In Zero-JS Themes (`src/styles/themes.css` + `crates/launcher-themes`):**
   - **Glass Dusk (default):** Right-docked translucent glass sidebar, hero backdrop, Rust-computed two-tone artwork palette (`--gd-accent`, `--gd-accent-2`, `--gd-accent-ink`), smoky-glass Store/Sources view.
   - **Steam Classic:** Clean-room 100% original Steam-inspired layout (header nav, left sidebar, Store + App Detail view, zero Valve assets).
   - **Hearth Dark:** Warm dark console-style Home + Library view.
   - Live **Theme Studio Drawer** (`ThemeStudioDrawer.tsx`) with Rust CSS sanitizer (`sanitize_css` blocking `@import`, external `url()`, `expression()`), `.ltheme` zip import/export, and Ed25519 signing CLI (`crates/launcher-pkg-cli`).
3. **Storage & Importers (`crates/launcher-db`, `crates/launcher-importers`):** SQLite WAL migrations (`games`, `sources`, `settings`, `game_launch_configs`), 12-game demo seed, parsers for Steam VDF/ACF, Epic `.item`, GOG `.info`, Heroic/Lutris, and engine-aware local folder scanner (Unity, Unreal, Godot, GameMaker, Ren'Py, RPG Maker).
4. **Downloads & Launching (`crates/launcher-downloads`, `crates/launcher-launch`, `crates/launcher-boost`):**
   - Real background HTTP(S) worker with `Range` `.part` pause/resume, SHA-256 verification, Zip-Slip-safe `.zip` extraction, `.atlas-managed` marker stamping, and live `atlas://download-progress` Tauri events.
   - `ProcessTracker` spawning Native / `umu-run` Proton / Wine child processes with playtime persistence and `.atlas-managed` safe uninstall guard.
   - Clean-room `GameBooster` (`crates/launcher-boost`) with CPU topology detection, anti-cheat PID protection list, and reversible Linux `ionice` priority containment.
5. **Sources, Metadata & Zero-RCE Plugins (`crates/launcher-sources`, `crates/launcher-metadata`, `crates/launcher-plugins`):**
   - Parser supporting both Atlas v1 JSON feeds and flat `{ name, downloads: [{ title, uris[], uploadDate, fileSize }] }` community JSON feeds + live HTTP(S) URL fetcher.
   - Steam Store `appdetails` + ProtonDB metadata fetcher, waterfall merger, `ArtworkCache`, 360px `ThumbnailCache`, and image-to-palette extractor.
   - Fuel-metered Wasmtime sandbox (`wit/launcher-plugin.wit`), SSRF-blocking domain allowlist, and Tier-2 sandboxed `<iframe>` host (`SandboxedPluginFrame.tsx`).

## Reading Order for New Agents
1. Read `agents/RULES_AND_ARCHITECTURE.md` to understand hard boundaries and design invariants.
2. Read `agents/SKILLS_AND_ROLES.md` to install the verified open-source skills for your role (UI Craft, Sources/Transfers, OS/Performance, or Security/Release).
3. If touching any UI, read `agents/UI_CRAFT_AGENT.md` and `DESIGN.md` first.
4. Read `agents/KNOWN_GAPS_AND_ROADMAP.md` and start at **P0 #1** (fixing Sources/Catalog persistence and Manage Feeds UX — the user's immediate pain point from testing `v0.1.0-alpha.2`).
5. Use `agents/CRATE_AND_IPC_MAP.md` as a quick lookup while editing Rust crates, Tauri commands, React pages, or CI workflows.
6. For historical design context and audited reference repos, see `DESIGN.md`, `launcher-architecture-plan.md`, and `docs/references/README.md`.

## Development & Release Commands
```bash
# Install frontend deps
npm ci

# Typecheck + build frontend (dist/)
npm run build

# Run all Rust tests across all 13 crates
cargo test --workspace

# Run desktop app in dev mode
npx tauri dev

# Build Linux .deb locally
npx tauri build --bundles deb

# Cut a new Windows + Linux GitHub Pre-Release:
# Keep src-tauri/tauri.conf.json "version" strictly numeric (e.g. "0.1.1" — WiX MSI rejects "-alpha.3"!)
git tag v0.1.0-alpha.3
git push origin main v0.1.0-alpha.3
```
