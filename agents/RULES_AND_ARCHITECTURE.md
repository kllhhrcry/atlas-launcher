# Rules, Constraints & Locked Architecture

Follow every constraint below strictly. These decisions were settled with the user after extensive research across 10+ launcher repos (`docs/references/README.md`).

## 1. Locked Technology Stack
- **Shell & Backend:** Rust workspace (13 crates) + **Tauri 2** (`src-tauri`).
- **Frontend:** React 19 + TypeScript + Vite 6 + Tailwind CSS v4 + Zustand + Radix UI + Lucide icons.
- **Database:** Bundled SQLite (`rusqlite`) in WAL mode with forward-only SQL migrations (`crates/launcher-db`).
- **Plugin Sandbox:** Wasmtime + WIT (`wit/launcher-plugin.wit`) fuel-metered backend + Tier-1 declarative JSON UI slots + Tier-2 sandboxed `<iframe>` (`sandbox="allow-scripts"`, zero `window.__TAURI__`).
- **Target OS:** Windows 10/11 and Linux (X11 + Wayland, including NVIDIA WebKitGTK guards in `src-tauri/src/linux_env.rs`) are first-class. macOS is best-effort.

## 2. Ruled-Out Approaches (Do Not Re-Propose or Switch)
- **No pure-Rust UI frameworks (GPUI, gpui-ce, wgpui, egui):** Rejected because non-DOM Rust UIs cannot safely support live layout-morphing zero-JS CSS themes or third-party UI plugins.
- **No Electron:** Rejected for memory/binary bloat (our Windows NSIS installer is 6.06 MiB with Tauri 2).
- **No Lua/native DLL plugin host (Millennium-style):** Rejected because unrestricted Lua/DLL plugins allow arbitrary RCE.
- **No JavaScript inside user themes:** Rejected per user security requirement.
- **No hosted backend proxy:** Launcher is strictly local-first (direct public APIs + optional user keys stored in OS keyring).
- **No separate stacked/child webview for Store/Sources:** Everything renders inside one React shell.
- **No fake procedural SVG placeholder covers:** Use real artwork URLs or local cached images.

## 3. Security & Neutrality Rules
1. **Zero-JS Theming:** Themes consist solely of `theme.json` + CSS sanitized in Rust (`crates/launcher-themes/src/sanitizer.rs`). Sanitizer must continue blocking `@import`, external `http(s)://` `url()`, `javascript:`, `expression()`, and `-moz-binding`.
2. **Tauri Capabilities & CSP:**
   - Keep `src-tauri/capabilities/main.json` locked to `main` window only with **zero remote URLs or wildcards** (guarded by a unit test in `src-tauri/src/lib.rs`).
   - Keep `script-src 'self'` strict in `src-tauri/tauri.conf.json`. Never add `'unsafe-inline'` or `'unsafe-eval'` to `script-src`.
3. **Neutral Source Feeds Only:**
   - Atlas Launcher accepts user-supplied JSON source feeds (both Atlas structured v1 schema and flat `{ name, downloads: [{ title, uris[], uploadDate, fileSize }] }` community feed schema) from any URL or local file the user adds.
   - **Never** hardcode, bundle, or recommend piracy URLs, piracy indexers, or site-specific piracy scrapers in the repo.
   - Validate all transfer URIs strictly (`https://`, `http://`, `magnet:?` only; reject `javascript:`, `file:`, `data:`, etc.).
4. **Safe Uninstall Guard:** Never delete any directory unless it canonicalizes strictly inside a registered managed games root AND contains `.atlas-managed` (`crates/launcher-launch/src/storage.rs`).
5. **Anti-Cheat Safety in Game Booster:** Never touch protected anti-cheat or OS system PIDs (`vgc.exe`, `EasyAntiCheat`, `BEService`, `csrss.exe`, etc. in `crates/launcher-boost/src/lib.rs`).

## 4. Licensing Rules
- Enforced by `deny.toml` (MIT / Apache-2.0 / BSD / ISC / MPL-2.0).
- **Zero copied code** from GPL-3.0 repos (`irori`, `Vortex-unlocked`), Commons-Clause repos (`hydra`), or PolyForm Noncommercial repos (`Kurolauncher/kuro-launcher`). Study architectural patterns clean-room only.
- **Zero Valve assets:** `steam-classic` theme must stay 100% original CSS/icons (no Valve logos, fonts, or copied Steam stylesheets).

## 5. UI & Theme Architecture Invariants
- **One semantic DOM, three radically different layouts via CSS Grid Named Areas (`src/styles/themes.css`):** Theme switching changes `data-theme="glass-dusk" | "steam-classic" | "hearth-dark"` on the root shell without JS layout rewrites. Preserve `data-slot` attributes documented in `DESIGN.md`.
- **Glass Dusk is the default theme.** Keep its right-docked translucent sidebar, live artwork palette extraction (`--gd-accent`, `--gd-accent-2`, `--gd-accent-ink`), and obsidian/ice-blue tone.
- **Anti-AI-slop discipline:** Real game artwork first, tight information density, crisp typography, no purple/blue AI gradients, no repeated hollow SaaS metric cards.
- **Performance Tiers (`high` / `balanced` / `low`):** Blur/backdrop-filter and `smoothScroll.ts` must respect `settings.perfTier` so low-spec GPUs and WebKitGTK stay fast.

## 6. Windows Packaging Gotcha (Critical!)
- **WiX `.msi` rejects non-numeric semver prerelease tags** like `0.1.0-alpha.2` (`optional pre-release identifier in app version must be numeric-only`).
- Always keep `"version"` in `src-tauri/tauri.conf.json` strictly numeric (`"0.1.0"`, `"0.1.1"`, `"0.2.0"`). Put `-alpha.N` / `-beta.N` only on the Git tag and GitHub Release name.
