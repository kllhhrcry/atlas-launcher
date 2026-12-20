import type { AppSettings, DownloadItem, Game, SourceCatalogItem, SourceFeed, ThemeManifest } from "../types";

/**
 * Real-data policy: no hardcoded demo games, fake feeds, or simulated downloads ship by default.
 * Games come from local library scans, user-supplied .json feeds, and live Steam Store / SteamCMD.net PICS APIs.
 */
export const FALLBACK_GAMES: Game[] = [];

export const DEFAULT_SETTINGS: AppSettings = {
  activeTheme: "glass-dusk",
  perfTier: "full",
  density: "comfortable",
  glassDuskAccentMode: "two-tone",
  glassDuskSidebar: "right",
  glassDuskBackground: "art",
  glassDuskGrain: true,
  hearthPreset: "amber",
  steamCompactHeader: false,
  steamNavAlign: "left",
  steamHideSidebarIcons: false,
  steamShowStatusBar: true,
  customCss: `/* Target semantic [data-slot] selectors.\n   Try @import url("https://example.com/a.css") to test Rust sanitizer blocking. */\n[data-slot="game-hero"] {\n  height: 344px;\n}`,
};

export const FALLBACK_THEMES: ThemeManifest[] = [
  {
    id: "glass-dusk",
    name: "Glass Dusk",
    version: "1.0.0",
    author: "Atlas Team (MIT inspired by Yareli0i/glass-dusk)",
    description: "Smoky translucent glass over blurred live game artwork, right-side floating sidebar, and adaptive two-tone per-game accents.",
    builtIn: true,
    isDefault: true,
  },
  {
    id: "steam-classic",
    name: "Steam Classic",
    version: "1.0.0",
    author: "Atlas Team",
    description: "Original pure-CSS recreation of Steam's 2-row top header, dense sidebar, hero Play bar, Store, and downloads strip.",
    builtIn: true,
    isDefault: false,
  },
  {
    id: "hearth-dark",
    name: "Hearth Dark",
    version: "1.0.0",
    author: "Atlas Team",
    description: "Warm near-black surfaces, collapsible left rail with quick-launch list and disk meter, and selectable warm accent presets.",
    builtIn: true,
    isDefault: false,
  },
];

export const FALLBACK_SOURCES: SourceFeed[] = [];

export const FALLBACK_CATALOG_ITEMS: SourceCatalogItem[] = [];

export const INITIAL_DOWNLOADS: DownloadItem[] = [];
