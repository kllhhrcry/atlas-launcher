# Project Design & Architecture References

This directory preserves the design references, open-source repository reviews, license checks, and interactive prototype artifacts that shaped **Atlas Launcher**. Keeping these references inside the repository makes it easy to revisit visual decisions, security constraints, and architectural tradeoffs during implementation.

## Core Project Specifications (Workspace Root)

- [`DESIGN.md`](../../DESIGN.md) - Locked visual design system, 3 built-in themes (**Glass Dusk** default, **Steam Classic**, **Hearth Dark**), CSS Grid named-area shell, semantic `data-slot` contract, performance tiers (`full` / `balanced` / `low`), and Theme Studio UX.
- [`launcher-architecture-plan.md`](../../launcher-architecture-plan.md) - Complete Tauri 2 + Rust workspace architecture, SQLite WAL schema, neutral JSON source manifest, `TransferProvider` download engine, Wasmtime WIT plugin sandbox, zero-JS CSS sanitizer, Linux WebKitGTK mitigations, and 6-milestone roadmap.
- [`launcher-ui-preview.html`](../../launcher-ui-preview.html) - Interactive single-file HTML prototype showcasing all 3 built-in themes live on one semantic DOM (defaults to **Glass Dusk**), including Library Home, Game Detail, Steam Classic Store + App Detail, Glass Dusk smoky-glass Store, live Downloads throughput canvas, Command Palette (`Ctrl+K`), Theme Studio, and Big Picture mode.

---

## Visual & Theme References

| Reference | URL | License | What We Adopted | What We Rejected / Guarded Against |
| --- | --- | --- | --- | --- |
| **Glass Dusk** (`Yareli0i/glass-dusk`) | https://github.com/Yareli0i/glass-dusk | **MIT** (Copyright 2026 Yareli; JetBrains Mono SIL OFL 1.1) | Became the primary aesthetic direction for our **default `glass-dusk` theme**: smoky translucent glass over full-bleed blurred game artwork (`blur(60px) saturate(1.4) brightness(0.4)`), fine film grain, right-side floating glass sidebar, adaptive per-game two-tone accent palette (`--gd-accent` + `--gd-accent-2` with auto-contrast ink), Library Home greeting + JetBrains Mono ExtraBold tabular stats + multi-segment playtime bar + wide `CONTINUE` glass banner, rounded hero cards, and smoky-glass Store. | Rather than injecting JavaScript via Millennium (`dusk.js`), our Rust host extracts each game's two-tone palette from cached artwork in `crates/launcher-themes` and exposes it as CSS custom properties (`--gd-accent`, `--gd-accent-2`, `--gd-accent-ink`, `--game-hero-url`), keeping themes 100% zero-JS safe CSS. |
| **Aika** (`hatewxb/Aika`) | https://github.com/hatewxb/Aika | None (All Rights Reserved) | Conceptual layered CSS structure, GPU performance tiers (`full` / `balanced` / `low`), tabbed theme options, 3D cover tilt + specular hover craft, and proof that stable semantic `data-slot` contracts avoid brittle class-hash remapping. | Arbitrary JS in themes. **Zero CSS, JS, or shaders copied.** |
| **Ascendara** (`ascendara/Ascendara`) | https://github.com/ascendara/Ascendara | MIT | Artwork-first Library visual restraint, compact disk-usage meter in sidebar, clean poster wall density. | Electron runtime. |
| **Anti-Slop** (`miqdadbadjuber/anti-slop`) | https://github.com/miqdadbadjuber/anti-slop | MIT | Write `DESIGN.md` with measured `:root` tokens before coding UI, cap palette/glow noise, enforce WCAG 2.1 AA contrast checks inside Theme Studio. | N/A (workflow discipline). |
| **Anthropic `frontend-design` / `hallmark`** | https://github.com/nutlope/hallmark | Reference | Avoid generic purple/blue AI gradients, repeated rounded SaaS stat cards, tracked uppercase eyebrow spam, and fake placeholder graphics; use real artwork and purposeful motion. | N/A (design guardrails). |

---

## Architecture & Engineering References

| Repository | URL | License | Patterns Adopted | Explicitly Rejected |
| --- | --- | --- | --- | --- |
| **Kryoto Desktop** (`Kryoto-Dev/kryoto-desktop`) | https://github.com/Kryoto-Dev/kryoto-desktop | MIT (bundles GPL-3.0 uBlock) | Tauri 2 + React 19 + Tailwind v4 stack; strict `capabilities/` + `permissions/` verified by Rust unit tests; multi-drive storage manager + marker-verified safe uninstall; segmented HTTP resume + SHA-256 verification; Linux WebKitGTK `display_env` / AppImage TLS fixes. | Stacked child webview for store/menus; flat JSON library file; GPL-3.0 uBlock; piracy hoster resolvers. |
| **Union.Manifold** (`fyiel/Union.Manifold`) | https://github.com/fyiel/Union.Manifold | MIT | `SourceGame` -> `UnifiedGame` deduplication (`dedup_key`, `Capabilities`, `source-health` ledger); origin-checked custom asset protocol; validated theme tokens; IPC latency wrapper. | Hardcoded piracy source adapters (`steamrip`, `onlinefix`), hoster scrapers, mandatory external `aria2c`/`7z` sidecars. |
| **Kuro Launcher** (`Kurolauncher/kuro-launcher`) | https://github.com/Kurolauncher/kuro-launcher | **PolyForm Noncommercial 1.0.0** | Clean-room study only (same Tauri 2 + React + Rust stack as Atlas): lazy single-thread on-disk cover thumbnail downscaling (`360px` JPEG cache via `protocol-asset` to prevent WebKit/WebView2 from decoding hundreds of full 600x900 covers), exponentially-damped `rAF` wheel smoothing, engine-aware local folder detection (Unity/Unreal/Godot/GameMaker/Ren'Py/RPG Maker), filesystem install watcher, and OS-level Game Booster concepts (Windows P-core/E-core CPU Sets + EcoQoS + `NtSetTimerResolution` + power plan restore; Linux `nice`/`ionice`/affinity). | PolyForm Noncommercial license forbids commercial use and code copying; **zero code copied**. |
| **Irori** (`irori-app/irori`) | https://github.com/irori-app/irori | **GPL-3.0-or-later** | Clean-room inspiration only: multi-store crate separation, testing resumable/segmented HTTP downloads against a local loopback test server in `cargo test`, `Cargo.toml` `[profile.ci]` for fast low-memory CI builds, and broad read-only launcher importers (Heroic/Lutris/Steam/Epic/GOG). | Forked GPUI (`gpui-pre`) limits theming to static JSON palette files (`catppuccin.json`, etc.) rather than full layout-morphing zero-JS CSS themes (Glass Dusk / Steam Classic / Hearth Dark) or sandboxed UI plugins. **Zero GPL-3.0 code copied.** |
| **Hydra Launcher** (`hydralauncher/hydra`) | https://github.com/hydralauncher/hydra | Apache-2.0 + Commons Clause v1.0 | Multi-crate pure-Rust workspace layout; `std`-only Big Picture spatial focus engine (`launcher-bp-nav`); multi-copy installation grouping; Linux UMU/Proton launching. | Pure-Rust GPUI custom CSS engine (`hydra-theme` lacks live editing and standard CSS); LevelDB; cloud-coupled piracy sync; LGPL/UnRAR binaries. **No code copied.** |
| **Millennium** (`SteamClientHomebrew/Millennium`) | https://github.com/SteamClientHomebrew/Millennium | MIT | Declarative `skin.json` theme options/conditions, live Quick CSS watching, Ed25519-signed bundle format concepts (`starlight`). | Unrestricted `luaL_openlibs` + `std::filesystem` ("false sandbox"); process injection / CDP hooking / CSS hash remapping. |
| **Vortex Unlocked** (`Chaython/Vortex-unlocked`) | https://github.com/Chaython/Vortex-unlocked | GPL-3.0 | Conceptual URI-addressed capability contract (`provides`/`requires`) and clone-to-customize theme workflow. | Electron in-process extensions; bypassing third-party service gates. **No code copied.** |
| **UnionCrax.Direct** (`veeeanti/UnionCrax.Direct`) | https://github.com/veeeanti/UnionCrax.Direct | MIT | Cautionary reference against Windows-only C++ overlay DLL injection (AV and anti-cheat risk). | Electron monolith; DLL injection. |

---

## Key Glass Dusk Palette Extraction Math (Adopted into Pure Rust)

Implemented cleanly in `crates/launcher-themes/src/palette.rs` (inspired by `Yareli0i/glass-dusk`, MIT):
1. Downsample cached game hero artwork and bucket pixels across 18 hue slices, filtering out low-saturation (`s < 0.28`) or dark (`v < 0.28`) pixels and weighting by `s * s * v`.
2. Take the winning bucket's hue, clamp saturation to `[0.42, 0.68]` and lightness to `0.56` for reliable readability on dark smoky glass (`--gd-accent`).
3. Pick a neighboring second hue (`26°` to `50°` away in the direction of the second-strongest artwork hue, or `+30°` for monochrome art) and binary-search its lightness to match the relative luminance of `--gd-accent` (`--gd-accent-2`) so the same contrast-checked ink (`--gd-accent-ink`) reads cleanly across both ends of the gradient.
4. Expose `--gd-accent`, `--gd-accent-2`, `--gd-accent-ink`, `--game-ambient`, and `--game-hero-url` from the Tauri host directly onto `:root` so zero JavaScript is ever executed by a theme.
