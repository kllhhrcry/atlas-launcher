# UI Craft Agent Playbook (Atlas Launcher)

Read this file alongside `DESIGN.md` and `agents/RULES_AND_ARCHITECTURE.md` whenever you design, redesign, or polish any screen in Atlas Launcher.

## 1. Visual North Star
Atlas Launcher must feel like a **fast, tactile, native desktop game launcher** — closer to Steam, Playnite, Glass Dusk, and Kuro than to a web dashboard.

- **Artwork is the hero.** Full-bleed game heroes, crisp 2:3 vertical posters (`library_600x900`), transparent game logos, and subtle artwork-derived accents carry the mood. Chrome stays quiet and recedes behind game art.
- **High desktop information density, zero clutter.** Desktop users have 1380px+ screens and mice/controllers. Avoid oversized mobile padding, giant empty cards, and repetitive pill badges.
- **One semantic DOM, 3 authentic themes (`src/styles/themes.css`):**
  - `glass-dusk` (**default**): Deep obsidian slate (`#0d1017`), smoky translucent glass panels, right-docked library sidebar, dynamic two-tone palette (`--gd-accent`, `--gd-accent-2`, `--gd-accent-ink`) extracted in Rust from the selected game's cover art.
  - `steam-classic`: Crisp dark slate blue-grey, top horizontal nav, classic left game list + right hero/detail pane, authentic Store + App Detail rhythm — 100% original CSS, zero Valve assets.
  - `hearth-dark`: Warm charcoal console-first Home shelf + Library grid with inviting amber/copper highlights.

## 2. Hard Anti-AI-Slop Rules (Reject Any PR That Violates These)
1. **No purple/indigo/pink AI gradients** (`#7c3aed`, `#a855f7`, glowing neon cyan/magenta borders).
2. **No hollow SaaS KPI cards** (4 equal rounded boxes with big numbers and tiny subtitles at the top of a page).
3. **No uncalibrated glassmorphism.** Glass surfaces must stay readable (minimum WCAG AA contrast on text) and automatically fall back to clean opaque surfaces when `settings.perfTier === "low"`.
4. **No mystery-meat icon buttons** without hover tooltips or clear labels for primary actions like **Add Source**, **Scan Library**, **Play**, and **Properties**.
5. **No broken layouts across themes.** Every new page or modal MUST be checked visually in **all 3 built-in themes** (`glass-dusk`, `steam-classic`, `hearth-dark`) AND at both `1380x860` and minimum window size `960x620`.
6. **No em dashes (`—`)** in UI copy; use short, crisp labels (`Hollow Knight · Installed · 42.5 hrs`).

## 3. High-Impact UI Redesign Priorities Right Now

### Priority 1: Redesign `SourcesPage.tsx` (Make Adding & Browsing Feeds Effortless)
Users in `v0.1.0-alpha.2` reported they could not figure out how to add sources or browse games from them. Fix this with a clear, inviting two-part flow visible in **all 3 themes**:
- **Top Action Strip:** Prominent **"+ Add Source Feed"** primary button + search input ("Search games across all feeds...") + active feed filter chips (e.g. `All Feeds`, `Indie Mirrors`, `My NAS`, with item counts and a gear/manage icon).
- **Clean "Add Source Feed" Modal / Drawer (not a cramped raw textarea!):**
  - Tab 1 (**From URL** — default): Single clean URL input (`https://...feed.json`) + **"Fetch & Add Feed"** button with loading spinner and clear inline error banner if HTTP/JSON fails.
  - Tab 2 (**From File**): Native file picker button (`Import .json file...`) via `tauri-plugin-dialog`.
  - Tab 3 (**Paste JSON**): Collapsible code box supporting both Atlas v1 and flat `{ name, downloads[] }` JSON, with a compact format hint.
- **Feed Management Drawer/List:** Shows each added feed's name, URL/origin, game count, enabled switch, **Refresh** button, and **Remove** button.
- **Unified Game Catalog Grid + Download Picker Modal:** Clicking a game from imported feeds opens a clean **Choose Download Source** sheet listing every mirror/URI (`HTTPS` / `Magnet` + file size + feed name + upload date) with a 1-click **Download** button that jumps cleanly into the live transfer indicator.

### Priority 2: First-Run Empty State & Onboarding (`LibraryPage.tsx`)
When a real user installs Atlas Launcher with no games yet, do not trap them in 12 fake demo games:
- Show a crisp, centered atmospheric welcome panel with 3 clear actions:
  1. **Scan Installed PC Games** (Steam, Epic, GOG, Heroic, Lutris)
  2. **Add Local Game / Folder** (native file/folder picker)
  3. **Add a JSON Source Feed**
  - Plus a subtle secondary link: *"Explore with sample demo library"*.

### Priority 3: Library Grid, Hover Micro-Interactions & Game Detail Polish
- Keep poster aspect ratios locked to `2:3` (`aspect-ratio: 2 / 3; object-fit: cover`) with clean subtle elevation and crisp quick-Play hover overlay (zero layout shift on hover!).
- In **Game Detail**, give the **Play / Install / Running** primary CTA unmistakable visual weight using `--gd-accent` / `--gd-accent-ink`, with a clean secondary action bar (`Properties`, `Favorite`, `Refresh Art`, `Open Folder`).
- Ensure **DownloadsPage** has a calm, useful empty state ("No active transfers — browse Sources or paste a direct HTTPS / .zip URL above") when the queue is empty.

### Priority 4: Keyboard & Controller Polish (`CommandPalette.tsx`, `BigPictureOverlay.tsx`)
- Every interactive control must have a crisp `:focus-visible` ring (using `--accent`) so keyboard (`Tab`/`Arrow`/`Ctrl+K`) and gamepad navigation feel native.

## 4. Mandatory Visual QA Loop Before Finishing Any UI Task
1. Run `npm run build` (`tsc --noEmit && vite build`) — zero TypeScript or CSS errors.
2. Open the live app (`npm run dev` or `npx tauri dev`) and inspect:
   - **Glass Dusk** (`1380x860` and `960x620`)
   - **Steam Classic** (`1380x860`)
   - **Hearth Dark** (`1380x860`)
   - **Low Performance Tier** (verify readable opaque fallbacks with blur disabled)
3. Check for: text clipping, overlapping buttons, z-index bugs on modals/drawers, broken poster aspect ratios, and unreadable text contrast over bright cover art.

## 5. Ready-to-Paste Prompt for a UI Craft Agent
```text
Read AGENTS.md, agents/UI_CRAFT_AGENT.md, agents/KNOWN_GAPS_AND_ROADMAP.md, and DESIGN.md.
Load your frontend-design, ui-ux-pro-max, and web-design-guidelines skills.
Redesign SourcesPage.tsx (and coordinate with the SQLite source_catalog_items backend in P0-1) so adding JSON source URLs, importing local .json feeds, managing feeds, and downloading games from merged mirrors feels effortless and visually stunning across Glass Dusk, Steam Classic, and Hearth Dark. Verify npm run build and inspect all 3 themes before finishing.
```
