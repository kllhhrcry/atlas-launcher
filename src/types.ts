export type ThemeId = "glass-dusk" | "steam-classic" | "hearth-dark";
export type PerformanceTier = "full" | "balanced" | "low";
export type RouteId = "home" | "library" | "sources" | "downloads" | "extensions" | "settings";

export interface GamePalette {
  accent: string;
  accentSecondary: string;
  accentInk: string;
  ambientRgb: string;
}

export interface Game {
  id: string;
  dedupKey: string;
  title: string;
  steamAppId?: number;
  developer: string;
  releaseYear?: number;
  summary: string;
  genres: string[];
  origin: string;
  installed: boolean;
  favorite: boolean;
  hidden: boolean;
  playtimeSeconds: number;
  lastPlayedLabel: string;
  sizeBytes: number;
  sizeLabel: string;
  achievementsUnlocked: number;
  achievementsTotal: number;
  protonTier: string;
  hltbMain: string;
  hltbExtras: string;
  hltbComplete: string;
  coverUrl: string;
  heroUrl: string;
  logoUrl: string;
  headerUrl: string;
  palette: GamePalette;
}

export interface AppSettings {
  activeTheme: string;
  perfTier: PerformanceTier;
  density: "comfortable" | "compact";
  glassDuskAccentMode: "two-tone" | "solid";
  glassDuskSidebar: "right" | "left";
  glassDuskBackground: "art" | "midnight";
  glassDuskGrain: boolean;
  hearthPreset: "amber" | "moss" | "steel" | "rose";
  steamCompactHeader: boolean;
  steamNavAlign: "left" | "center";
  steamHideSidebarIcons: boolean;
  steamShowStatusBar: boolean;
  customCss: string;
}

export interface ThemeManifest {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  builtIn: boolean;
  isDefault: boolean;
}

export interface SanitizedCss {
  css: string;
  warnings: string[];
  clean: boolean;
}

export interface SourceFeed {
  id: string;
  name: string;
  manifestUrl: string;
  enabled: boolean;
  itemCount: number;
}

export interface DownloadItem {
  id: string;
  gameId: string;
  title: string;
  subtitle: string;
  protocol: "HTTPS" | "Torrent";
  status: "downloading" | "paused";
  progress: number;
  speedMbps: number;
}

export type PluginCapability =
  | { kind: "libraryRead" }
  | { kind: "storageKv" }
  | { kind: "networkDomain"; host: string }
  | { kind: "uiSlot"; slot: string };

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  entryWasm: string;
  capabilities: PluginCapability[];
  maxFuel: number;
}

export interface SandboxSelfTestReport {
  wasmResult: number;
  infiniteLoopTrapped: boolean;
}
