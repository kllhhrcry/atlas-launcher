export type ThemeId = "glass-dusk" | "steam-classic" | "hearth-dark";
export type PerformanceTier = "full" | "balanced" | "low";
export type RouteId = "home" | "library" | "sources" | "downloads" | "extensions" | "settings";

export interface GamePalette {
  accent: string;
  accentSecondary: string;
  accentInk: string;
  ambientRgb: string;
}

export interface SteamScreenshot {
  id: number;
  thumbnailUrl: string;
  fullUrl: string;
}

export interface SteamLaunchEntry {
  executable: string;
  arguments?: string | null;
  oslist?: string | null;
  description?: string | null;
}

export interface SteamFeaturedSection {
  key: string;
  title: string;
  items: SteamCatalogMatch[];
}

export interface Game {
  id: string;
  dedupKey: string;
  title: string;
  steamAppId?: number | null;
  developer: string;
  releaseYear?: number | null;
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
  screenshots?: SteamScreenshot[];
  reviewPercentage?: number | null;
  metacriticScore?: number | null;
  buildId?: string | null;
  platforms?: string[];
  steamDeckCategory?: string | null;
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
  lastError?: string | null;
  lastRefreshedAt?: number | null;
}

export interface SourceTransferOption {
  protocol: "https" | "torrent" | string;
  uri: string;
  sha256?: string | null;
  sizeBytes?: number | null;
}

export interface SourceCatalogItem {
  id: string;
  sourceId: string;
  sourceName: string;
  dedupKey: string;
  title: string;
  normalizedTitle: string;
  steamAppId?: number | null;
  version?: string | null;
  uploadDate?: string | null;
  sizeLabel?: string | null;
  sizeBytes?: number | null;
  transfers: SourceTransferOption[];
}

export interface SteamCatalogMatch {
  appId: number;
  title: string;
  tinyImage: string;
  coverUrl: string;
  heroUrl: string;
  headerUrl: string;
  logoUrl: string;
  metascore?: string | null;
  priceLabel?: string | null;
}

export interface StoreGameCard {
  dedupKey: string;
  title: string;
  normalizedTitle: string;
  steamAppId?: number | null;
  developer?: string | null;
  releaseYear?: number | null;
  summary?: string | null;
  genres?: string[];
  protonTier?: string | null;
  metascore?: string | null;
  reviewPercentage?: number | null;
  buildId?: string | null;
  installDir?: string | null;
  platforms?: string[];
  steamDeckCategory?: string | null;
  recommendations?: number | null;
  achievementsTotal?: number | null;
  publisher?: string | null;
  priceLabel?: string | null;
  depotSizeBytes?: number | null;
  launchExecutables?: SteamLaunchEntry[];
  screenshots?: SteamScreenshot[];
  coverUrl?: string | null;
  headerUrl?: string | null;
  heroUrl?: string | null;
  logoUrl?: string | null;
  sourceCount: number;
  sourceNames: string[];
  releaseCount: number;
  latestUploadDate?: string | null;
  sizeLabel?: string | null;
  sizeBytes?: number | null;
  hasHttps: boolean;
  hasTorrent: boolean;
}

export interface ResolvedStoreArt {
  normalizedTitle: string;
  canonicalTitle?: string | null;
  steamAppId?: number | null;
  developer?: string | null;
  releaseYear?: number | null;
  summary?: string | null;
  genres?: string[];
  protonTier?: string | null;
  metascore?: string | null;
  reviewPercentage?: number | null;
  buildId?: string | null;
  installDir?: string | null;
  platforms?: string[];
  steamDeckCategory?: string | null;
  recommendations?: number | null;
  achievementsTotal?: number | null;
  publisher?: string | null;
  priceLabel?: string | null;
  depotSizeBytes?: number | null;
  launchExecutables?: SteamLaunchEntry[];
  screenshots?: SteamScreenshot[];
  coverUrl?: string | null;
  headerUrl?: string | null;
  heroUrl?: string | null;
  logoUrl?: string | null;
}

export interface ProviderKeyStatus {
  hasSteamgriddb: boolean;
  hasIgdbClientId: boolean;
  hasIgdbAccessToken: boolean;
}

export interface Aria2StatusReport {
  available: boolean;
  version?: string | null;
  message: string;
}

export interface DownloadItem {
  id: string;
  gameId: string;
  title: string;
  subtitle: string;
  protocol: "HTTPS" | "Torrent";
  status: "queued" | "downloading" | "paused" | "verifying" | "extracting" | "completed" | "failed";
  progress: number;
  speedMbps: number;
  error?: string | null;
  destinationDir?: string;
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
