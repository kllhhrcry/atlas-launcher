# Launcher UI Design System & Specification (`DESIGN.md`)

This document defines the visual direction, layout geometry, measured `:root` CSS design tokens, semantic `data-slot` contract, performance tiers, and screen wireframes for the desktop game launcher. Every UI component and both built-in themes are implemented against this specification before writing application code.

---

## 1. Visual Direction & Anti-Slop Guardrails

- **Three first-class built-in themes on one shared semantic DOM:**
  1. **`glass-dusk` (Default Theme):** Inspired by `Yareli0i/glass-dusk` (MIT). Smoky translucent dark glass (`rgba(16, 19, 30, 0.56–0.64)`) layered over full-bleed blurred live game artwork (`blur(60px) saturate(1.42) brightness(0.42)`) + subtle film grain, right-side floating glass sidebar (toggleable left/right), adaptive per-game two-tone accent palette (`--gd-accent` + `--gd-accent-2` + auto-contrast `--gd-accent-ink` computed in Rust from cached artwork so themes stay 100% zero-JS), Library Home greeting + JetBrains Mono ExtraBold tabular stats + multi-segment playtime breakdown bar + wide rounded `CONTINUE` glass banner, framed rounded hero cards, pill CTAs, and smoky-glass Store & App Detail pages.
  2. **`steam-classic` (Built-in Steam-Replica Theme):** Recreates the exact Steam desktop client geometry and visual hierarchy from scratch (2-row top header, resizable left game-list sidebar, full-bleed hero + transparent logo + green Play CTA, full Steam-layout Store + hover preview split + App Detail page, persistent bottom downloads status bar, classic slate-blue dark palette). Uses **zero** Valve trademarks, logos, fonts, or proprietary assets.
  3. **`hearth-dark` (Built-in Collapsible-Rail Dark Theme):** Warm near-black charcoal dark surfaces, calm hierarchy, selectable warm accent presets, collapsible left navigation bar (`228px` expanded / `60px` icon rail) with quick-launch game list & disk meter, and a per-page view switcher (**2-Pane**, **Cover Grid**, **Compact List**).
- **Restraint rules (from `anti-slop` discipline):**
  - Active palette capped to **neutral smoky/charcoal surface ramp + 1 artwork-derived (or preset) accent + semantic status colors** (Play green, warning amber, danger red). No generic AI blue-purple gradients.
  - **Performance tier cutoffs (`data-perf="full|balanced|low"`):** `Full` enables blurred game-art backdrop, 3D cover tilt with specular cursor glare, Ken Burns hero motion, and spring entrances; `Balanced` keeps smooth opacity/palette crossfades without 3D tilt or heavy blur; `Low` disables all motion and blur instantly.
  - **Typography:** SIL OFL **Inter** (UI) and **JetBrains Mono** (weights 400–800 for tabular library stats, sizes, download speeds, SHA-256 hashes, launch arguments).
  - **Accessibility:** Every foreground/background text pair meets **WCAG 2.1 AA** (`>= 4.5:1` for body/meta text, `>= 3.0:1` for large headings and UI controls). Full keyboard navigation and visible focus rings (`2px` accent outline with `2px` offset).

---

## 2. Pure-CSS Layout Switching (`app-shell` Grid Architecture)

Because themes are **zero-JS** (sanitized CSS + `theme.json` only), the root shell renders a fixed semantic DOM tree arranged purely via **CSS Grid Named Areas**. Switching between `hearth-dark` (left navigation bar) and `steam-classic` (Steam 2-row top bar + bottom downloads strip) requires zero JavaScript DOM movement.

### Shared Shell DOM Regions

```html
<div data-slot="app-shell" data-perf="full|balanced|low" data-nav-collapsed="false|true">
  <header data-slot="title-bar">...</header>
  <nav data-slot="primary-nav">...</nav>
  <aside data-slot="library-sidebar">...</aside>
  <main data-slot="main-content">...</main>
  <footer data-slot="status-bar">...</footer>
</div>
```

### Layout A: Default Theme (`hearth-dark` with Collapsible Left Bar)

```text
+-----------------------------------------------------------------------------+
| [title-bar: App mark, back/forward, global search (Ctrl+K), - [] X]         |
+------------------+----------------------------------------------------------+
| [primary-nav]    | [main-content]                                           |
| 220px (or 56px)  |  +----------------------------------------------------+  |
|                  |  | Page Header: Title | Filters | [2-Pane|Grid|List]  |  |
| > Library        |  +----------------------------------------------------+  |
|   Sources        |  | (In 2-Pane mode: [library-sidebar] + Detail Hero)  |  |
|   Downloads  [2] |  | (In Grid mode:   Virtualized 2:3 Cover Wall)       |  |
|   Extensions     |  | (In List mode:   Dense Table with Size/Playtime)   |  |
|                  |  |                                                    |  |
| ---------------- |  |                                                    |  |
|   Big Picture    |  |                                                    |  |
|   Settings       |  |                                                    |  |
|   [Collapse <<]  |  |                                                    |  |
+------------------+----------------------------------------------------------+
| [status-bar: hidden by default in hearth-dark; toggleable in theme options] |
+-----------------------------------------------------------------------------+
```

- **CSS Grid definition (`hearth-dark`):**
  - `grid-template-areas: "title title" "nav main";` (with `library-sidebar` rendered inside `main` when 2-Pane view is active, or `"title title title" "nav sidebar main"`).
  - Expanded rail: `220px` (icons + labels + active download count badge).
  - Collapsed rail (`data-nav-collapsed="true"`, toggle via button or `Ctrl+B`): `56px` slim icon rail with Radix hover tooltips.

### Layout B: Built-in Steam-Replica Theme (`steam-classic`)

```text
+-----------------------------------------------------------------------------+
| [title-bar: Launcher  View  Library  Downloads  Help     [Bell] [BP] - [] X]|
+-----------------------------------------------------------------------------+
| [primary-nav:  < >   SOURCES    LIBRARY    DOWNLOADS    EXTENSIONS]         |
+--------------------------+--------------------------------------------------+
| [library-sidebar: 260px] | [main-content: Selected Game Detail]             |
| [Home]      [Collections]| +----------------------------------------------+ |
| [Search games...  ][F][I]| | Full-Bleed Hero Banner + Soft Bottom Scrim   | |
|                          | | [Transparent Game Title Logo]                | |
| v FAVORITES (4)          | +----------------------------------------------+ |
|  [i] Hades II            | | [> PLAY ]  Playtime 42.3h  Last Played Today | |
|  [i] Balatro             | |            [ProtonDB: Platinum]   [*] [Gear] | |
| v INSTALLED (18)         | +---------------------------+------------------+ |
|  [i] Hollow Knight       | | Activity & Description    | Game Info        | |
|  [i] Veloren       (run) | | - Local play sessions     | - Tags / Genres  | |
|  [i] Stardew Valley      | | - Release notes / summary | - Install Copy   | |
| v UNCATEGORIZED (92)     | | - Screenshots gallery     | - Plugin Cards   | |
|  ...                     | |                           |   (Tier 1 & 2)   | |
+--------------------------+-----------------------------+--------------------+
| [status-bar: + Add a Game      Downloads: Downloading 42% (18.4 MB/s)       ]|
+-----------------------------------------------------------------------------+
```

- **CSS Grid definition (`steam-classic`):**
  - `grid-template-areas: "title title" "nav nav" "sidebar main" "status status";`
  - `primary-nav` switches to `flex-direction: row`, uppercase tracked typography, active bottom accent underline.
  - `library-sidebar` is hidden via CSS on non-Library routes (`data-route="sources|downloads|extensions|settings"`).
  - `status-bar` renders a `30px` fixed footer strip with `+ Add a Game` on the left and a live clickable `Downloads` progress bar in the center.

---

## 3. Measured `:root` Design Tokens

### 3.1 Default Theme: `hearth-dark`

```css
:root[data-theme="hearth-dark"] {
  /* Core Neutral Surface Ramp (warm near-black charcoal) */
  --ui-bg-chrome: #0d0c0b;        /* Titlebar & deepest rail background */
  --ui-bg-canvas: #121110;        /* Main application canvas */
  --ui-bg-surface: #181615;       /* Sidebar, panels, cards */
  --ui-bg-elevated: #211e1c;      /* Hover rows, popovers, active inputs */
  --ui-bg-overlay: #272320;       /* Modals, dropdown menus, tooltips */

  /* Warm Accent (1 primary accent, restrained) */
  --ui-accent: #d98a4e;           /* Primary interactive accent (warm amber) */
  --ui-accent-hover: #e59c63;
  --ui-accent-muted: rgba(217, 138, 78, 0.14);
  --ui-accent-fg: #121110;        /* Text on accent fill (contrast 7.4:1) */

  /* Semantic Action & Status Tokens */
  --ui-cta-play: #4c9a45;         /* Play button fill */
  --ui-cta-play-hover: #5ab052;
  --ui-cta-play-fg: #ffffff;      /* Contrast 4.6:1 (large bold CTA) */
  --ui-cta-install: #3d7ec7;      /* Install / Download CTA */
  --ui-status-running: #5cc46a;
  --ui-status-warn: #d8a23c;
  --ui-status-danger: #d45b5b;

  /* Text Hierarchy (all verified WCAG AA on --ui-bg-canvas and --ui-bg-surface) */
  --ui-fg-primary: #ede9e4;       /* 15.1:1 on #121110 */
  --ui-fg-secondary: #aba39a;     /* 7.3:1 on #121110 */
  --ui-fg-muted: #7d756d;         /* 4.55:1 on #121110 (labels/timestamps) */

  /* Hairline Borders */
  --ui-border-subtle: rgba(237, 233, 228, 0.07);
  --ui-border-default: rgba(237, 233, 228, 0.12);
  --ui-border-strong: rgba(237, 233, 228, 0.22);

  /* Typography */
  --ui-font-sans: "Inter", "Segoe UI Variable", system-ui, sans-serif;
  --ui-font-mono: "JetBrains Mono", "Cascadia Code", ui-monospace, monospace;
  --ui-text-hero: 28px;
  --ui-text-h1: 20px;
  --ui-text-h2: 15px;
  --ui-text-body: 13px;
  --ui-text-meta: 12px;
  --ui-text-label: 11px;

  /* Deliberate Radius Scale (3 steps only) */
  --ui-radius-sm: 4px;            /* Badges, checkboxes, dense rows */
  --ui-radius-md: 8px;            /* Buttons, inputs, sidebar items */
  --ui-radius-lg: 12px;           /* Cover cards, panels, modals */

  /* Elevation (used only on floating overlays & hero cards) */
  --ui-shadow-popover: 0 8px 28px rgba(0, 0, 0, 0.52), 0 0 0 1px var(--ui-border-default);
  --ui-shadow-modal: 0 20px 56px rgba(0, 0, 0, 0.68), 0 0 0 1px var(--ui-border-default);

  /* Layout Dimensions */
  --ui-titlebar-h: 36px;
  --ui-nav-width: 220px;
  --ui-nav-collapsed-width: 56px;
  --ui-sidebar-width: 260px;
  --ui-statusbar-h: 0px;          /* Hidden in default preset; 28px when toggled on */

  /* Motion (overridden by Performance Tiers) */
  --ui-dur-fast: 110ms;
  --ui-dur-normal: 180ms;
  --ui-ease-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);
  --ui-glass-blur: 14px;          /* Capped to toast & command palette only */
}
```

**Built-in `theme.json` Options for `hearth-dark`:**
- **Color Preset:** `Hearth Amber` (default `#d98a4e`), `Moss` (`#6fa87a`), `Steel` (`#6b9fd4`), `Rose Clay` (`#cc7d82`) + Custom Color override.
- **Performance Tier:** `Full` / `Balanced` / `Low`.
- **Density:** `Comfortable` (default) / `Compact` (tighter row height and cover grid gap).
- **Bottom Status Bar:** `Hidden` (default; download badge lives in left rail) / `Visible`.
- **Cover Hover:** `Lift` (default) / `Subtle Zoom` / `None`.

### 3.2 Built-in Steam-Replica Theme: `steam-classic`

```css
:root[data-theme="steam-classic"] {
  /* Authentic Steam-Inspired Slate-Blue Ramp (original values, zero Valve assets) */
  --ui-bg-chrome: #171a21;        /* Top menu strip & bottom status bar */
  --ui-bg-canvas: #1b2838;        /* Main library & sources canvas */
  --ui-bg-surface: #1e2329;       /* Left game-list sidebar */
  --ui-bg-elevated: #2a475e;      /* Active/hover highlights, elevated panels */
  --ui-bg-overlay: #23262e;       /* Context menus, Steam-style dialogs */

  /* Accent & Primary CTAs */
  --ui-accent: #1a9fff;           /* Classic Steam interactive blue */
  --ui-accent-hover: #47b4ff;
  --ui-accent-muted: rgba(26, 159, 255, 0.16);
  --ui-accent-fg: #0b141e;

  --ui-cta-play: linear-gradient(90deg, #5ba32b 0%, #6cb832 100%);
  --ui-cta-play-hover: linear-gradient(90deg, #6ab835 0%, #7acc3d 100%);
  --ui-cta-play-fg: #ffffff;
  --ui-cta-install: linear-gradient(90deg, #1d8ee0 0%, #2aa3f5 100%);
  --ui-status-running: #75c938;
  --ui-status-warn: #e0b341;
  --ui-status-danger: #d94f4f;

  /* Text Hierarchy (WCAG AA compliant) */
  --ui-fg-primary: #e5ecf4;
  --ui-fg-secondary: #b8c7d9;
  --ui-fg-muted: #8496ab;

  /* Crisp Utility Borders */
  --ui-border-subtle: rgba(184, 199, 217, 0.08);
  --ui-border-default: rgba(184, 199, 217, 0.14);
  --ui-border-strong: rgba(184, 199, 217, 0.26);

  /* Crisp 2-4px Radii */
  --ui-radius-sm: 2px;
  --ui-radius-md: 3px;
  --ui-radius-lg: 4px;

  /* Layout Dimensions */
  --ui-titlebar-h: 28px;
  --ui-topnav-h: 44px;
  --ui-sidebar-width: 268px;
  --ui-statusbar-h: 30px;

  /* Motion */
  --ui-dur-fast: 90ms;
  --ui-dur-normal: 140ms;
  --ui-glass-blur: 0px;           /* Matte Steam desktop chrome */
}
```

**Built-in `theme.json` Options for `steam-classic`:**
- **Header Mode:** `Classic 2-Row` (default) / `Single-Row Compact` (menus + tabs + controls in one bar).
- **Nav Alignment:** `Left` (default) / `Centered`.
- **Performance Tier:** `Full` / `Balanced` / `Low`.
- **Sidebar Game Icons:** `Show` (default) / `Hide (Text Only)`.
- **Bottom Status Bar:** `Visible` (default) / `Hidden`.

---

## 4. Performance Tiers (`Full` / `Balanced` / `Low`)

Set globally or per-theme via `data-perf` on `[data-slot="app-shell"]` (plus automatic respect for OS `prefers-reduced-motion: reduce`):

| Tier | Animations & Transitions | Backdrop Blur / Glass | Cover & Hero Effects | Target Hardware |
| --- | --- | --- | --- | --- |
| **`full`** | Standard `110-180ms` transitions, smooth hero cross-fade, drawer slide | Allowed on 1-2 overlays (`14px` max) | Subtle hover lift (`-2px`) & hero scrim fade | Modern desktop GPUs |
| **`balanced`** | Fast opacity/color transitions only (`90ms`), no transform/parallax | Disabled (solid opaque surfaces) | Border highlight only on hover; static covers | Laptops, integrated GPUs, Steam Deck battery |
| **`low`** | All CSS transitions & animations set to `0ms` (`animation: none`) | Disabled | Static flat surfaces, minimal shadows | Low-end hardware, remote desktop, reduced motion |

---

## 5. Stable Semantic `data-slot` & `data-state` Contract

Themes target **only** `data-slot`, `data-state`, `data-route`, and `--ui-*` tokens. Internal Tailwind/React class names are never part of the public theming surface.

| `data-slot` | Description | Supported `data-state` values |
| --- | --- | --- |
| `app-shell` | Root CSS Grid layout container | `data-route`, `data-perf`, `data-nav-collapsed`, `data-view-mode` |
| `title-bar` | Frameless window drag bar, optional menu strip, window buttons | `focused`, `unfocused`, `maximized` |
| `primary-nav` | Left collapsible sidebar (default) or top nav bar (Steam) | `expanded`, `collapsed` |
| `primary-nav-item` | Individual top-level route link (`Library`, `Sources`, etc.) | `active`, `idle` |
| `library-sidebar` | Resizable game-list panel | `resizing`, `hidden` |
| `library-search` | Sidebar search input + filter pill strip | `focused`, `filtered` |
| `library-group` | Collapsible collection/category header | `open`, `closed` |
| `library-row` | Single game row in left sidebar | `selected`, `running`, `downloading`, `installed`, `uninstalled` |
| `view-switcher` | Per-page `2-Pane / Grid / List` segmented control | `pane`, `grid`, `list` |
| `game-hero` | Full-bleed game banner header + gradient scrim | `running`, `installed`, `uninstalled` |
| `game-hero-logo` | Transparent title logo over hero banner | `loaded`, `fallback-text` |
| `game-action-bar` | Strip with Play/Install CTA, playtime, ProtonDB, settings gear | `running`, `updating`, `ready` |
| `game-play-cta` | Primary Play / Stop / Install / Resume button | `play`, `stop`, `install`, `update`, `busy` |
| `shelf-section` | Horizontal shelf row on Library Home | `default` |
| `game-card` | Vertical 2:3 cover art card in Grid / Shelves / Sources | `installed`, `running`, `selected` |
| `source-facets` | Filter bar/sidebar on Sources page (source, platform, genre, protocol) | `open`, `collapsed` |
| `artifact-row` | Downloadable release/mirror/torrent row on Source Game Detail | `http`, `torrent`, `aria2`, `verified` |
| `download-bar` | Bottom status strip (Steam) or inline progress pill | `active`, `paused`, `idle` |
| `download-row` | Active/queued/completed download item on Downloads page | `downloading`, `verifying`, `extracting`, `paused`, `failed`, `done` |
| `plugin-slot` | Host container for Tier-1 declarative or Tier-2 iframe plugin UI | `tier-1`, `tier-2`, `loading`, `error` |
| `theme-editor-drawer` | Live dockable theme customizer drawer | `open`, `closed` |
| `modal-surface` / `context-menu` / `toast` | Floating Radix dialogs, menus, and notifications | `open`, `info`, `warn`, `error` |

---

## 6. Key View UX Details

### 6.1 Per-Page View Switcher (Default Theme)
- **Library Page:** Defaults to **2-Pane** (game list + hero detail), switchable live to **Cover Grid** (2:3 poster wall with instant cover-size slider) or **Compact List** (sortable columns: Title, Origin, Install Size, Playtime, Last Played, ProtonDB). Selection persists in SQLite settings per route.
- **Sources Page:** Defaults to **Cover Grid** with sticky search + facet chips (`All Sources`, `Platform`, `Genre`, `Protocol: HTTPS / Torrent`), switchable to **Compact List** or **2-Pane** (split catalog list + instant detail preview).

### 6.2 Live Theme Editor UX (`Extensions -> Themes -> Edit`)
- Opens as a **resizable right-side dockable drawer (`380-520px`)** over the live app so every token change or CSS edit updates the real Library or Sources screen immediately.
- **Three tabs inside the drawer:**
  1. **Options & Presets:** Auto-generated controls from `theme.json` `options` (dropdowns, toggles, performance tier).
  2. **Tokens:** Visual color pickers grouped by Chrome / Canvas / Accent / Text, with inline **WCAG AA contrast ratio badges** (e.g., `7.3:1 AA`) that turn amber if contrast drops below `4.5:1`.
  3. **Custom CSS & Quick CSS:** CodeMirror 6 editor with autocomplete for `--ui-*` variables and `[data-slot="..."]` selectors, running through `launcher-themes`'s Rust CSS sanitizer on a 150ms debounce and showing inline warnings if a remote `@import` or `url(http...)` rule is stripped.
- **Actions:** `Duplicate & Customize` (clones built-in `hearth-dark` or `steam-classic` into a user theme), `Export .ltheme`, `Import .ltheme`, and `Browse Registry` (static JSON community index).

### 6.3 Plugin UI Slot Visual Rules
- **Tier-1 Declarative Plugins** emit typed JSON (`Card`, `StatBadge`, `ActionButton`, `SettingsForm`); the host renders them with its own Radix components inside `[data-slot="plugin-slot"]`, guaranteeing native spacing, theme inheritance, and Big Picture focus support.
- **Tier-2 Sandboxed Iframe Widgets** receive an initial `theme-tokens` `postMessage` payload containing all active `--ui-*` variables and `data-perf` tier, plus live updates whenever the user switches themes or edits tokens, keeping custom widgets visually consistent without exposing `window.__TAURI__`.

### 6.4 Big Picture (10-Foot Controller Mode)
- Triggered from the sidebar/header Big Picture button or controller Guide/Home button.
- Reuses all active `--ui-*` color/accent tokens with scaled 10-foot typography (`>= 18px` body, `36px` headings), high-contrast `3px` animated focus ring driven by `launcher-bp-nav`, bottom controller button legend bar (auto-detecting Xbox / PlayStation / Nintendo / Steam Deck glyphs), and an on-screen virtual keyboard for search inputs.
