# Agent Skills & Specialist Roles for Atlas Launcher

Every part of Atlas Launcher maps to verified, open-source Agent Skills (compatible with **Claude Code, Cursor, Codex CLI, Gemini CLI, Windsurf**, and any `SKILL.md`-compatible agent via `npx skills add` from `vercel-labs/skills`).

> **Security note:** Before installing community skills that include executable scripts, inspect their `SKILL.md` and `scripts/` folder, or verify their audit status at `skills.sh`.

---

## 1. Quick-Install Skill Pack (Copy & Run in Repo Root)

```bash
# 1. Flagship UI / Visual Craft (Anti-AI-Slop + Design Systems + Motion)
npx skills add https://github.com/anthropics/skills --skill frontend-design
npx skills add nextlevelbuilder/ui-ux-pro-max-skill --skill ui-ux-pro-max
npx skills add vercel-labs/agent-skills --skill web-design-guidelines --skill react-best-practices
npx skills add emilkowalski/skills
npx skills add wshobson/agents --skill tailwind-design-system

# 2. Tauri 2 + React + Rust Desktop Engineering (Exact Atlas Stack!)
npx skills add NikolaKaplin/tauri-react-skills
npx skills add https://github.com/nodnarbnitram/claude-code-extensions --skill tauri-v2
npx skills add full-stack-skills/tauri-skills

# 3. SQLite Storage, Rust & Cross-Stack Code Review
npx skills add tursodatabase/agent-skills
npx skills add sanyuan0704/sanyuan-skills --path skills/code-review-expert
```

---

## 2. Skills Mapped to Every Layer of Atlas Launcher

| Project Area | Files / Crates | Best Verified Skills | Why It Matters Here |
| --- | --- | --- | --- |
| **Visual Design & Anti-AI-Slop UI** | `src/styles/themes.css`, `src/pages/*`, `DESIGN.md` | `anthropics/skills` (`frontend-design`), `nextlevelbuilder/ui-ux-pro-max-skill` (`ui-ux-pro-max`) | Eliminates generic SaaS/AI templates; guides deliberate visual hierarchy, typography, density, and artwork-first game launcher layouts. Also read `agents/UI_CRAFT_AGENT.md`. |
| **Micro-Interactions & Motion** | `src/lib/smoothScroll.ts`, `ThemeStudioDrawer.tsx`, `BigPictureOverlay.tsx` | `emilkowalski/skills` (animation & motion review) | Keeps transitions crisp, fast, interruptible, and respectful of `settings.perfTier` (`high` / `balanced` / `low`). |
| **React 19, Tailwind v4 & Radix UI** | `src/components/*`, `src/stores/useLauncherStore.ts` | `vercel-labs/agent-skills` (`react-best-practices`, `web-design-guidelines`), `wshobson/agents` (`tailwind-design-system`), `secondsky/claude-skills` (`tailwind-v4-shadcn`) | Prevents re-render jank in 1,000-game grids, keeps Zustand selectors surgical, and keeps Tailwind v4 CSS custom properties clean across all 3 themes. |
| **Tauri 2 Shell, IPC & Security** | `src-tauri/src/*`, `src-tauri/capabilities/main.json`, `tauri.conf.json` | `NikolaKaplin/tauri-react-skills` (`tauri-core-systems`, `tauri-react-architecture`), `full-stack-skills/tauri-skills`, `nodnarbnitram/claude-code-extensions` (`tauri-v2`) | Covers Tauri 2 capabilities, native `tauri-plugin-dialog` file pickers, custom `launcher-asset://` protocols, system tray, and CSP hardening without RCE regressions. |
| **SQLite Catalog & Migrations** | `crates/launcher-db/` | `tursodatabase/agent-skills` | Guides fast batched transactions (importing 10,000+ JSON feed items in <100ms), indexes, and safe forward-only migrations. |
| **Cross-Platform Packaging & Release** | `.github/workflows/release.yml`, `src-tauri/icons/` | `NikolaKaplin/tauri-react-skills` (`tauri-release-distribution`) | Handles Windows NSIS/WiX signing & quirks (numeric semver for MSI), Linux `.deb`/`.AppImage`, and `tauri-plugin-updater`. |
| **Multi-Language Code Review** | Entire Rust + TypeScript workspace | `sanyuan0704/sanyuan-skills` (`code-review-expert`) | Reviews Rust + React 19 + TypeScript + CSS changes together for regressions, leaks, and unsafe paths. |

---

## 3. Recommended 4-Agent Split (Run in Sequence or Parallel)

If you run multiple specialized AI agents against this repo, split ownership cleanly so they do not step on each other's files:

### Agent 1: **UI Craft & Theme Specialist**
- **Load skills:** `frontend-design`, `ui-ux-pro-max`, `web-design-guidelines`, `emilkowalski/skills`, `tailwind-design-system`
- **Read first:** `agents/UI_CRAFT_AGENT.md`, `DESIGN.md`, `src/styles/themes.css`
- **Owns:** `src/pages/*`, `src/components/*`, `src/styles/themes.css`
- **Mission:** Make every screen (especially **Sources / Manage Feeds**, **Library Home**, **Game Detail**, **Downloads**, **Game Properties**, and **Empty / First-Run Onboarding**) look and feel like a flagship native desktop game launcher across all 3 themes (`glass-dusk`, `steam-classic`, `hearth-dark`).

### Agent 2: **Sources & Transfers Backend Engineer**
- **Load skills:** `tauri-core-systems`, `tauri-data-storage`, `tursodatabase/agent-skills`
- **Read first:** `agents/KNOWN_GAPS_AND_ROADMAP.md` (P0-1 & P0-2), `agents/CRATE_AND_IPC_MAP.md`
- **Owns:** `crates/launcher-sources/`, `crates/launcher-downloads/`, `crates/launcher-db/`
- **Mission:** Persist parsed JSON feed items in SQLite (`source_catalog_items`), wire search/dedup/refresh/delete feed IPC, add real BitTorrent (`librqbit` or `aria2c` RPC) + `.7z`/`.tar.zst` extraction emitting live `atlas://download-progress` events.

### Agent 3: **OS Integration & Performance Engineer**
- **Load skills:** `tauri-v2`, `full-stack-skills/tauri-skills`
- **Read first:** `agents/KNOWN_GAPS_AND_ROADMAP.md` (P0-3, P1-1, P1-2, P1-4, P2-1)
- **Owns:** `crates/launcher-importers/`, `crates/launcher-metadata/`, `crates/launcher-boost/`, `src-tauri/`
- **Mission:** Add `tauri-plugin-dialog` native file pickers, Windows Registry Steam/Epic/GOG discovery + auto-exe binding, `launcher-asset://` 360px `ThumbnailCache` protocol, OS `keyring` storage for optional SteamGridDB/IGDB keys, `gilrs` gamepad Big Picture, system tray, and Windows Win32 hooks in `launcher-boost`.

### Agent 4: **Security, Plugins & Release Engineer**
- **Load skills:** `tauri-release-distribution`, `code-review-expert`
- **Read first:** `agents/RULES_AND_ARCHITECTURE.md`, `deny.toml`, `.github/workflows/release.yml`
- **Owns:** `crates/launcher-plugins/`, `crates/launcher-pkg-cli/`, `.github/workflows/`
- **Mission:** Real `.lpkg` plugin loading from disk with Ed25519 signature verification, Tier-1 declarative JSON slot rendering, `tauri-plugin-updater`, license/CSP audits, and cutting clean tagged releases.
