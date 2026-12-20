import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  Aria2StatusReport,
  Game,
  PluginManifest,
  ProviderKeyStatus,
  ResolvedStoreArt,
  SandboxSelfTestReport,
  SanitizedCss,
  SourceCatalogItem,
  SourceFeed,
  SourceTransferOption,
  SteamCatalogMatch,
  SteamFeaturedSection,
  StoreGameCard,
  ThemeManifest,
} from "../types";
import {
  DEFAULT_SETTINGS,
  FALLBACK_CATALOG_ITEMS,
  FALLBACK_GAMES,
  FALLBACK_SOURCES,
  FALLBACK_THEMES,
} from "./demoData";

interface RealSteamBundle {
  games?: Game[];
  featured?: SteamFeaturedSection[];
  detailsByAppId?: Record<string, ResolvedStoreArt>;
}

function getRealSteamBundle(): RealSteamBundle {
  if (typeof window === "undefined") return {};
  return (window as unknown as { __ATLAS_REAL_STEAM__?: RealSteamBundle }).__ATLAS_REAL_STEAM__ ?? {};
}

async function fetchSteamcmdPicsBrowser(appId: number, fallbackTitle?: string): Promise<ResolvedStoreArt> {
  const cached = getRealSteamBundle().detailsByAppId?.[String(appId)];
  if (cached) return cached;
  const base = `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}`;
  try {
    const resp = await fetch(`https://api.steamcmd.net/v1/info/${appId}`);
    if (resp.ok) {
      const json = await resp.json();
      const info = json?.data?.[String(appId)];
      const common = info?.common ?? {};
      const config = info?.config ?? {};
      const depots = info?.depots ?? {};
      const assets = common?.library_assets_full ?? {};
      const pickEng = (obj: unknown): string | null => {
        if (typeof obj === "string" && obj.trim()) return obj.trim();
        if (obj && typeof obj === "object") {
          const rec = obj as Record<string, unknown>;
          const v = rec.english ?? Object.values(rec)[0];
          return typeof v === "string" && v.trim() ? v.trim() : null;
        }
        return null;
      };
      const toCdn = (p: string | null) => (p ? (p.startsWith("http") ? p : `${base}/${p.replace(/^\/+/, "")}`) : null);
      const assocs = Object.values((common?.associations ?? {}) as Record<string, { name?: string; type?: string }>);
      const dev = assocs.find((a) => a.type === "developer")?.name ?? info?.extended?.developer ?? null;
      const pub = assocs.find((a) => a.type === "publisher")?.name ?? null;
      const osRaw = String(common?.oslist ?? "").toLowerCase();
      const platforms: string[] = [];
      if (osRaw.includes("windows")) platforms.push("Windows");
      if (osRaw.includes("linux")) platforms.push("Linux");
      if (osRaw.includes("mac")) platforms.push("macOS");
      const deckCode = String(common?.steam_deck_compatibility?.category ?? "");
      const deckLabel =
        deckCode === "3" ? "Steam Deck Verified" : deckCode === "2" ? "Steam Deck Playable" : deckCode === "1" ? "Steam Deck Unsupported" : null;
      const launches = Object.values((config?.launch ?? {}) as Record<string, { executable?: string; arguments?: string; description?: string; config?: { oslist?: string } }>)
        .filter((l) => l?.executable)
        .map((l) => ({
          executable: String(l.executable),
          arguments: l.arguments ?? null,
          oslist: l.config?.oslist ?? null,
          description: l.description ?? null,
        }));
      const revPct = Number(common?.review_percentage);
      const mc = common?.metacritic_score ? String(common.metacritic_score) : null;
      const relTs = Number(common?.steam_release_date);
      const relYear = Number.isFinite(relTs) && relTs > 0 ? new Date(relTs * 1000).getUTCFullYear() : null;
      return {
        normalizedTitle: normalizePreviewTitle(common?.name ?? fallbackTitle ?? String(appId)),
        canonicalTitle: common?.name ?? fallbackTitle ?? null,
        steamAppId: appId,
        developer: dev,
        publisher: pub,
        releaseYear: relYear,
        reviewPercentage: Number.isFinite(revPct) && revPct > 0 ? revPct : null,
        metascore: mc,
        buildId: depots?.branches?.public?.buildid ? String(depots.branches.public.buildid) : null,
        installDir: config?.installdir ? String(config.installdir) : null,
        platforms,
        steamDeckCategory: deckLabel,
        launchExecutables: launches,
        coverUrl: toCdn(pickEng(assets?.library_capsule?.image2x ?? assets?.library_capsule?.image)) ?? `${base}/library_600x900.jpg`,
        headerUrl: toCdn(pickEng(common?.header_image)) ?? `${base}/header.jpg`,
        heroUrl: toCdn(pickEng(assets?.library_hero?.image2x ?? assets?.library_hero?.image)) ?? `${base}/library_hero.jpg`,
        logoUrl: toCdn(pickEng(assets?.library_logo?.image2x ?? assets?.library_logo?.image)) ?? `${base}/logo.png`,
      };
    }
  } catch {
    // Non-fatal fallback
  }
  return {
    normalizedTitle: normalizePreviewTitle(fallbackTitle ?? String(appId)),
    canonicalTitle: fallbackTitle ?? null,
    steamAppId: appId,
    coverUrl: `${base}/library_600x900.jpg`,
    headerUrl: `${base}/header.jpg`,
    heroUrl: `${base}/library_hero.jpg`,
    logoUrl: `${base}/logo.png`,
  };
}

export interface RustTransferSnapshot {
  id: string;
  gameId: string;
  title: string;
  protocol: "https" | "torrent" | "aria2";
  state: "queued" | "downloading" | "paused" | "verifying" | "extracting" | "completed" | "failed";
  downloadedBytes: number;
  totalBytes: number | null;
  progressPct: number;
  speedBytesPerSec: number;
  destinationDir: string;
  error: string | null;
}

export interface GameExitedPayload {
  gameId: string;
  elapsedSeconds: number;
}

export interface GameLaunchConfig {
  gameId: string;
  executablePath: string;
  launchArgs: string;
  runner: string;
  boostEnabled: boolean;
}

export interface SourceImportReport {
  source: SourceFeed;
  unifiedCount: number;
  indexedCount: number;
}

export interface CatalogSearchResponse {
  items: SourceCatalogItem[];
  total: number;
}

export interface StoreCatalogResponse {
  games: StoreGameCard[];
  total: number;
}

export interface BatchSourceImportReport {
  imported: SourceImportReport[];
  errors: string[];
}

const FALLBACK_PLUGINS: PluginManifest[] = [
  {
    id: "atlas.hltb",
    name: "HowLongToBeat",
    version: "1.0.0",
    author: "Atlas Community",
    description: "Contributes Main, Extras, and Completionist times via declarative Tier-1 UI cards.",
    entryWasm: "hltb.wasm",
    capabilities: [
      { kind: "libraryRead" },
      { kind: "networkDomain", host: "howlongtobeat.com" },
      { kind: "uiSlot", slot: "game-detail-rail" },
    ],
    maxFuel: 2_000_000,
  },
  {
    id: "atlas.pcgw",
    name: "PCGamingWiki Save Paths",
    version: "1.0.0",
    author: "Atlas Community",
    description: "Adds verified local save path notes and Linux Proton tweaks inside Properties.",
    entryWasm: "pcgw.wasm",
    capabilities: [
      { kind: "libraryRead" },
      { kind: "storageKv" },
      { kind: "networkDomain", host: "www.pcgamingwiki.com" },
    ],
    maxFuel: 2_000_000,
  },
];

// In-memory browser-preview catalog state so Vite preview matches desktop behavior end-to-end.
let previewSources: SourceFeed[] = [...FALLBACK_SOURCES];
let previewCatalog: SourceCatalogItem[] = [...FALLBACK_CATALOG_ITEMS];
let previewKeyStatus: ProviderKeyStatus = {
  hasSteamgriddb: false,
  hasIgdbClientId: false,
  hasIgdbAccessToken: false,
};

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function browserSanitizeCss(raw: string): SanitizedCss {
  const warnings: string[] = [];
  let css = raw;
  if (/@import\b/i.test(css)) {
    warnings.push("Blocked @import rule: remote stylesheets are disallowed.");
    css = css.replace(/@import\b[^;]*(?:;|$)/gi, "/* blocked @import */");
  }
  if (/url\(\s*['"]?\s*(?:https?:|\/\/|javascript:|vbscript:|file:|data:\s*text\/html)/i.test(css)) {
    warnings.push("Blocked unsafe url(): only bundled local assets or launcher-asset:// URLs are allowed.");
    css = css.replace(/url\(\s*['"]?\s*(?:https?:|\/\/|javascript:|vbscript:|file:|data:\s*text\/html)[^)]*\)/gi, "none");
  }
  return { css, warnings, clean: warnings.length === 0 };
}

function normalizePreviewTitle(raw: string): string {
  return raw
    .replace(/\[[^\]]*\]|\([^)]*\)/g, " ")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

function cleanPreviewDisplayTitle(raw: string): string {
  const noBrackets = raw.replace(/\[[^\]]*\]|\([^)]*\)/g, " ").trim();
  const base = noBrackets.length >= 2 ? noBrackets : raw.trim();
  const kept: string[] = [];
  for (const tok of base.split(/\s+/)) {
    const low = tok.toLowerCase().replace(/^[^a-z0-9.]+|[^a-z0-9.]+$/g, "");
    const isVer = /^v\d/.test(low);
    const isTag = ["build", "portable", "repack", "gog", "steamrip", "alpha", "beta", "patch", "update", "x64", "win64", "linux"].includes(low);
    if ((isVer || isTag) && kept.length > 0) break;
    kept.push(tok);
  }
  return kept.join(" ").replace(/[-:|/+]+$/, "").trim() || raw.trim();
}

function parsePreviewManifest(rawJson: string, manifestUrl: string): SourceImportReport {
  const parsed = JSON.parse(rawJson) as {
    schemaVersion?: number;
    sourceId?: string;
    name?: string;
    games?: Array<{
      title: string;
      steamAppId?: number;
      version?: string;
      uploadDate?: string;
      sizeLabel?: string;
      transfers?: Array<{ protocol: string; url?: string; magnet?: string; sha256?: string; sizeBytes?: number }>;
    }>;
    downloads?: Array<{
      title: string;
      uris?: string[];
      uploadDate?: string;
      fileSize?: string;
    }>;
  };

  if (!parsed.name || (!Array.isArray(parsed.games) && !Array.isArray(parsed.downloads))) {
    throw new Error("Unrecognized JSON feed: expected Atlas v1 (schemaVersion + games[]) or flat feed (name + downloads[])");
  }

  const sourceId =
    parsed.sourceId?.trim() ||
    parsed.name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
  const sourceName = parsed.name.trim();
  const items: SourceCatalogItem[] = [];

  if (Array.isArray(parsed.games)) {
    parsed.games.forEach((g, idx) => {
      const transfers: SourceTransferOption[] = (g.transfers ?? [])
        .map((t) => ({
          protocol: t.protocol === "torrent" ? "torrent" : "https",
          uri: t.url ?? t.magnet ?? "",
          sha256: t.sha256 ?? null,
          sizeBytes: t.sizeBytes ?? null,
        }))
        .filter((t) => t.uri.startsWith("https://") || t.uri.startsWith("http://") || t.uri.startsWith("magnet:?"));
      if (!transfers.length) return;
      const norm = normalizePreviewTitle(g.title);
      items.push({
        id: `${sourceId}:${idx}`,
        sourceId,
        sourceName,
        dedupKey: g.steamAppId ? `steam:${g.steamAppId}` : `title:${norm.replace(/\s+/g, "")}`,
        title: g.title,
        normalizedTitle: norm,
        steamAppId: g.steamAppId ?? null,
        version: g.version ?? null,
        uploadDate: g.uploadDate ?? null,
        sizeLabel: g.sizeLabel ?? null,
        sizeBytes: null,
        transfers,
      });
    });
  } else if (Array.isArray(parsed.downloads)) {
    parsed.downloads.forEach((d, idx) => {
      const transfers: SourceTransferOption[] = [];
      for (const rawUri of d.uris ?? []) {
        const uri = rawUri.trim();
        if (uri.startsWith("https://") || uri.startsWith("http://")) {
          transfers.push({ protocol: "https", uri, sha256: null, sizeBytes: null });
        } else if (uri.startsWith("magnet:?")) {
          transfers.push({ protocol: "torrent", uri, sha256: null, sizeBytes: null });
        } else {
          throw new Error(`Blocked unsupported URI scheme in "${d.title}"`);
        }
      }
      if (!transfers.length) return;
      const norm = normalizePreviewTitle(d.title);
      items.push({
        id: `${sourceId}:${idx}`,
        sourceId,
        sourceName,
        dedupKey: `title:${norm.replace(/\s+/g, "")}`,
        title: d.title,
        normalizedTitle: norm,
        steamAppId: null,
        version: null,
        uploadDate: d.uploadDate ?? null,
        sizeLabel: d.fileSize ?? null,
        sizeBytes: null,
        transfers,
      });
    });
  }

  const source: SourceFeed = {
    id: sourceId,
    name: sourceName,
    manifestUrl,
    enabled: true,
    itemCount: items.length,
    lastError: null,
    lastRefreshedAt: Math.floor(Date.now() / 1000),
  };
  previewSources = [...previewSources.filter((s) => s.id !== sourceId), source];
  previewCatalog = [...previewCatalog.filter((c) => c.sourceId !== sourceId), ...items];

  return { source, unifiedCount: items.length, indexedCount: items.length };
}

export const ipc = {
  isDesktopRuntime(): boolean {
    return isTauriRuntime();
  },

  async pickFile(options: { title: string; filters?: Array<{ name: string; extensions: string[] }> }): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const chosen = await openDialog({
      title: options.title,
      multiple: false,
      directory: false,
      filters: options.filters,
    });
    return typeof chosen === "string" ? chosen : null;
  },

  async pickFiles(options: { title: string; filters?: Array<{ name: string; extensions: string[] }> }): Promise<string[]> {
    if (!isTauriRuntime()) return [];
    const chosen = await openDialog({
      title: options.title,
      multiple: true,
      directory: false,
      filters: options.filters,
    });
    if (Array.isArray(chosen)) return chosen.filter((x): x is string => typeof x === "string");
    return typeof chosen === "string" ? [chosen] : [];
  },

  async pickFolder(title: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const chosen = await openDialog({
      title,
      multiple: false,
      directory: true,
    });
    return typeof chosen === "string" ? chosen : null;
  },

  async listGames(): Promise<Game[]> {
    if (!isTauriRuntime()) return getRealSteamBundle().games ?? FALLBACK_GAMES;
    return invoke<Game[]>("list_games");
  },

  async toggleFavorite(gameId: string, current: boolean): Promise<boolean> {
    if (!isTauriRuntime()) return !current;
    return invoke<boolean>("toggle_favorite", { gameId });
  },

  async setInstalled(gameId: string, installed: boolean): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("set_installed", { gameId, installed });
  },

  async listSources(): Promise<SourceFeed[]> {
    if (!isTauriRuntime()) return previewSources;
    return invoke<SourceFeed[]>("list_sources");
  },

  async listThemes(): Promise<ThemeManifest[]> {
    if (!isTauriRuntime()) return FALLBACK_THEMES;
    return invoke<ThemeManifest[]>("list_themes");
  },

  async getSettings(): Promise<AppSettings> {
    if (!isTauriRuntime()) return DEFAULT_SETTINGS;
    return invoke<AppSettings>("get_settings");
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (!isTauriRuntime()) return settings;
    return invoke<AppSettings>("save_settings", { settings });
  },

  async sanitizeThemeCss(rawCss: string): Promise<SanitizedCss> {
    if (!isTauriRuntime()) return browserSanitizeCss(rawCss);
    return invoke<SanitizedCss>("sanitize_theme_css", { rawCss });
  },

  async addPlaytimeSeconds(gameId: string, deltaSeconds: number, currentTotal: number): Promise<number> {
    if (!isTauriRuntime()) return currentTotal + deltaSeconds;
    return invoke<number>("add_playtime_seconds", { gameId, deltaSeconds });
  },

  async scanLocalLibraries(): Promise<{ discovered: number; games: Game[] }> {
    if (!isTauriRuntime()) return { discovered: 0, games: FALLBACK_GAMES };
    return invoke<{ discovered: number; games: Game[] }>("scan_local_libraries");
  },

  async scanCustomFolder(folderPath: string): Promise<{ discovered: number; games: Game[] }> {
    if (!isTauriRuntime()) return { discovered: 0, games: FALLBACK_GAMES };
    return invoke<{ discovered: number; games: Game[] }>("scan_custom_folder", { folderPath });
  },

  async addLocalGame(title: string, executablePath: string): Promise<Game> {
    if (!isTauriRuntime()) {
      const slug = title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "game";
      return {
        id: `local-${slug}`,
        dedupKey: `local:${slug}`,
        title,
        developer: "Local",
        summary: `Added manually from ${executablePath}`,
        genres: ["Local"],
        origin: "Local",
        installed: true,
        favorite: false,
        hidden: false,
        playtimeSeconds: 0,
        lastPlayedLabel: "Never",
        sizeBytes: 0,
        sizeLabel: "Local",
        achievementsUnlocked: 0,
        achievementsTotal: 0,
        protonTier: "Native",
        hltbMain: "-",
        hltbExtras: "-",
        hltbComplete: "-",
        coverUrl: "",
        heroUrl: "",
        logoUrl: "",
        headerUrl: "",
        palette: { accent: "#5e90e4", accentSecondary: "#8c82e8", accentInk: "#0c0e14", ambientRgb: "94, 144, 228" },
      };
    }
    return invoke<Game>("add_local_game", { title, executablePath });
  },

  async loadDemoLibrary(): Promise<Game[]> {
    if (!isTauriRuntime()) {
      previewSources = [...FALLBACK_SOURCES];
      previewCatalog = [...FALLBACK_CATALOG_ITEMS];
      return FALLBACK_GAMES;
    }
    return invoke<Game[]>("load_demo_library");
  },

  async clearDemoGames(): Promise<Game[]> {
    if (!isTauriRuntime()) {
      previewSources = [];
      previewCatalog = [];
      return [];
    }
    return invoke<Game[]>("clear_demo_games");
  },

  async cacheGameArtwork(gameId: string, fallback: Game): Promise<{ game: Game; cachedThumbUrl: string }> {
    if (!isTauriRuntime()) return { game: fallback, cachedThumbUrl: fallback.coverUrl };
    return invoke<{ game: Game; cachedThumbUrl: string }>("cache_game_artwork", { gameId });
  },

  async listPlugins(): Promise<PluginManifest[]> {
    if (!isTauriRuntime()) return FALLBACK_PLUGINS;
    return invoke<PluginManifest[]>("list_plugins");
  },

  async installLpkgPlugin(path: string): Promise<PluginManifest> {
    if (!isTauriRuntime()) {
      throw new Error("Installing .lpkg bundles from disk requires the desktop Tauri runtime.");
    }
    return invoke<PluginManifest>("install_lpkg_plugin", { path });
  },

  async verifyPluginSandbox(): Promise<SandboxSelfTestReport> {
    if (!isTauriRuntime()) return { wasmResult: 42, infiniteLoopTrapped: true };
    return invoke<SandboxSelfTestReport>("verify_plugin_sandbox");
  },

  async exportLthemeBundle(manifest: ThemeManifest, rawCss: string): Promise<Uint8Array> {
    if (!isTauriRuntime()) {
      return new TextEncoder().encode(JSON.stringify({ manifest, css: browserSanitizeCss(rawCss).css }, null, 2));
    }
    const arr = await invoke<number[]>("export_ltheme_bundle", { manifest, rawCss });
    return new Uint8Array(arr);
  },

  async importLthemeBundle(bytes: Uint8Array): Promise<{ manifest: ThemeManifest; sanitizedCss: SanitizedCss }> {
    if (!isTauriRuntime()) {
      const parsed = JSON.parse(new TextDecoder().decode(bytes)) as { manifest: ThemeManifest; css: string };
      return { manifest: parsed.manifest, sanitizedCss: browserSanitizeCss(parsed.css ?? "") };
    }
    return invoke<{ manifest: ThemeManifest; sanitizedCss: SanitizedCss }>("import_ltheme_bundle", {
      bytes: Array.from(bytes),
    });
  },

  async refreshGameMetadata(gameId: string, fallback: Game): Promise<Game> {
    if (!isTauriRuntime()) return fallback;
    return invoke<Game>("refresh_game_metadata", { gameId });
  },

  async importSourceManifestJson(rawJson: string, manifestUrl: string): Promise<SourceImportReport> {
    if (!isTauriRuntime()) {
      return parsePreviewManifest(rawJson, manifestUrl);
    }
    return invoke<SourceImportReport>("import_source_manifest_json", {
      rawJson,
      manifestUrl,
    });
  },

  async importSourceManifestFile(path: string): Promise<SourceImportReport> {
    if (!isTauriRuntime()) {
      throw new Error("Local file import uses the browser file picker in preview mode.");
    }
    return invoke<SourceImportReport>("import_source_manifest_file", { path });
  },

  async importSourceManifestFiles(paths: string[]): Promise<BatchSourceImportReport> {
    if (!isTauriRuntime()) {
      throw new Error("Local file import uses the browser file picker in preview mode.");
    }
    return invoke<BatchSourceImportReport>("import_source_manifest_files", { paths });
  },

  async fetchSourceManifestUrl(url: string): Promise<SourceImportReport> {
    if (!isTauriRuntime()) {
      const resp = await fetch(url);
      if (!resp.ok) throw new Error(`HTTP ${resp.status} while fetching feed URL`);
      const rawJson = await resp.text();
      return parsePreviewManifest(rawJson, url);
    }
    return invoke<SourceImportReport>("fetch_source_manifest_url", { url });
  },

  async fetchSourceManifestUrls(rawInput: string): Promise<BatchSourceImportReport> {
    if (!isTauriRuntime()) {
      const tokens = rawInput
        .split(/\s+/)
        .map((t) => t.trim())
        .filter((t) => t.startsWith("https://") || t.startsWith("http://"));
      if (!tokens.length) throw new Error("No valid http:// or https:// JSON source URLs found");
      const imported: SourceImportReport[] = [];
      const errors: string[] = [];
      for (const u of tokens) {
        try {
          imported.push(await this.fetchSourceManifestUrl(u));
        } catch (err) {
          errors.push(`${u}: ${String(err)}`);
        }
      }
      if (!imported.length && errors.length) throw new Error(errors.join(" | "));
      return { imported, errors };
    }
    return invoke<BatchSourceImportReport>("fetch_source_manifest_urls", { rawInput });
  },

  async refreshSourceFeed(sourceId: string): Promise<SourceImportReport> {
    if (!isTauriRuntime()) {
      const found = previewSources.find((s) => s.id === sourceId);
      if (!found) throw new Error(`Source "${sourceId}" not found`);
      return { source: found, unifiedCount: found.itemCount, indexedCount: found.itemCount };
    }
    return invoke<SourceImportReport>("refresh_source_feed", { sourceId });
  },

  async refreshAllSourceFeeds(): Promise<BatchSourceImportReport> {
    if (!isTauriRuntime()) {
      const enabled = previewSources.filter((s) => s.enabled);
      return {
        imported: enabled.map((source) => ({
          source,
          unifiedCount: source.itemCount,
          indexedCount: source.itemCount,
        })),
        errors: [],
      };
    }
    return invoke<BatchSourceImportReport>("refresh_all_source_feeds");
  },

  async browseStoreCatalog(args: {
    query: string;
    sourceId?: string | null;
    sort?: string;
    limit?: number;
    offset?: number;
  }): Promise<StoreCatalogResponse> {
    if (!isTauriRuntime()) {
      const enabledIds = new Set(previewSources.filter((s) => s.enabled).map((s) => s.id));
      const q = args.query.trim().toLowerCase();
      const filtered = previewCatalog.filter((item) => {
        if (args.sourceId) {
          if (item.sourceId !== args.sourceId) return false;
        } else if (!enabledIds.has(item.sourceId)) {
          return false;
        }
        if (!q) return true;
        return item.title.toLowerCase().includes(q) || item.normalizedTitle.includes(q);
      });
      const grouped = new Map<string, StoreGameCard>();
      for (const item of filtered) {
        const key = item.normalizedTitle || item.dedupKey;
        const existing = grouped.get(key);
        const hasHttps = item.transfers.some((t) => t.protocol === "https");
        const hasTorrent = item.transfers.some((t) => t.protocol === "torrent");
        const matchedGame = FALLBACK_GAMES.find(
          (g) =>
            (item.steamAppId && g.steamAppId === item.steamAppId) ||
            g.title.toLowerCase() === item.normalizedTitle ||
            item.normalizedTitle.startsWith(g.title.toLowerCase())
        );
        const appId = item.steamAppId ?? matchedGame?.steamAppId ?? null;
        const base = appId
          ? `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}`
          : "";
        if (!existing) {
          grouped.set(key, {
            dedupKey: item.dedupKey,
            title: matchedGame?.title ?? cleanPreviewDisplayTitle(item.title),
            normalizedTitle: item.normalizedTitle,
            steamAppId: appId,
            developer: matchedGame?.developer ?? null,
            releaseYear: matchedGame?.releaseYear ?? null,
            summary: matchedGame?.summary ?? null,
            genres: matchedGame?.genres ?? [],
            protonTier: matchedGame?.protonTier ?? null,
            metascore: null,
            coverUrl: matchedGame?.coverUrl ?? (base ? `${base}/library_600x900.jpg` : null),
            headerUrl: matchedGame?.headerUrl ?? (base ? `${base}/header.jpg` : null),
            heroUrl: matchedGame?.heroUrl ?? (base ? `${base}/library_hero.jpg` : null),
            logoUrl: matchedGame?.logoUrl ?? (base ? `${base}/logo.png` : null),
            sourceCount: 1,
            sourceNames: [item.sourceName],
            releaseCount: 1,
            latestUploadDate: item.uploadDate ?? null,
            sizeLabel: item.sizeLabel ?? null,
            sizeBytes: item.sizeBytes ?? null,
            hasHttps,
            hasTorrent,
          });
        } else {
          if (!existing.sourceNames.includes(item.sourceName)) {
            existing.sourceNames.push(item.sourceName);
            existing.sourceCount = existing.sourceNames.length;
          }
          existing.releaseCount += 1;
          existing.hasHttps = existing.hasHttps || hasHttps;
          existing.hasTorrent = existing.hasTorrent || hasTorrent;
          if ((item.uploadDate ?? "") > (existing.latestUploadDate ?? "")) {
            existing.latestUploadDate = item.uploadDate ?? null;
          }
        }
      }
      const list = Array.from(grouped.values());
      const offset = args.offset ?? 0;
      const limit = args.limit ?? 60;
      return { games: list.slice(offset, offset + limit), total: list.length };
    }
    return invoke<StoreCatalogResponse>("browse_store_catalog", {
      query: args.query,
      sourceId: args.sourceId || null,
      sort: args.sort || "newest",
      limit: args.limit ?? 60,
      offset: args.offset ?? 0,
    });
  },

  async resolveStoreGameArtwork(
    normalizedTitle: string,
    displayTitle: string,
    steamAppId?: number | null
  ): Promise<ResolvedStoreArt> {
    if (!isTauriRuntime()) {
      const bundle = getRealSteamBundle();
      if (steamAppId) {
        return fetchSteamcmdPicsBrowser(steamAppId, displayTitle);
      }
      const hit = (bundle.games ?? []).find(
        (g) =>
          g.title.toLowerCase().includes(normalizedTitle) ||
          normalizedTitle.includes(g.title.toLowerCase())
      );
      if (hit?.steamAppId) {
        return fetchSteamcmdPicsBrowser(hit.steamAppId, hit.title);
      }
      return {
        normalizedTitle,
        canonicalTitle: cleanPreviewDisplayTitle(displayTitle),
        steamAppId: null,
      };
    }
    return invoke<ResolvedStoreArt>("resolve_store_game_artwork", {
      normalizedTitle,
      displayTitle,
      steamAppId: steamAppId ?? null,
    });
  },

  async fetchSteamFeaturedCatalog(): Promise<SteamFeaturedSection[]> {
    if (!isTauriRuntime()) {
      return getRealSteamBundle().featured ?? [];
    }
    return invoke<SteamFeaturedSection[]>("fetch_steam_featured_catalog");
  },

  async fetchSteamGameDetails(appId: number, fallbackTitle?: string): Promise<ResolvedStoreArt> {
    if (!isTauriRuntime()) {
      return fetchSteamcmdPicsBrowser(appId, fallbackTitle);
    }
    return invoke<ResolvedStoreArt>("fetch_steam_game_details", {
      appId,
      fallbackTitle: fallbackTitle ?? null,
    });
  },

  async deleteSourceFeed(sourceId: string): Promise<boolean> {
    if (!isTauriRuntime()) {
      previewSources = previewSources.filter((s) => s.id !== sourceId);
      previewCatalog = previewCatalog.filter((c) => c.sourceId !== sourceId);
      return true;
    }
    return invoke<boolean>("delete_source_feed", { sourceId });
  },

  async toggleSourceFeed(sourceId: string, enabled: boolean): Promise<SourceFeed> {
    if (!isTauriRuntime()) {
      previewSources = previewSources.map((s) => (s.id === sourceId ? { ...s, enabled } : s));
      const updated = previewSources.find((s) => s.id === sourceId);
      if (!updated) throw new Error(`Source "${sourceId}" not found`);
      return updated;
    }
    return invoke<SourceFeed>("toggle_source_feed", { sourceId, enabled });
  },

  async searchSourceCatalog(args: {
    query: string;
    sourceId?: string | null;
    limit?: number;
    offset?: number;
  }): Promise<CatalogSearchResponse> {
    if (!isTauriRuntime()) {
      const enabledIds = new Set(previewSources.filter((s) => s.enabled).map((s) => s.id));
      const q = args.query.trim().toLowerCase();
      const filtered = previewCatalog.filter((item) => {
        if (args.sourceId) {
          if (item.sourceId !== args.sourceId) return false;
        } else if (!enabledIds.has(item.sourceId)) {
          return false;
        }
        if (!q) return true;
        return item.title.toLowerCase().includes(q) || item.normalizedTitle.includes(q);
      });
      const offset = args.offset ?? 0;
      const limit = args.limit ?? 60;
      return { items: filtered.slice(offset, offset + limit), total: filtered.length };
    }
    return invoke<CatalogSearchResponse>("search_source_catalog", {
      query: args.query,
      sourceId: args.sourceId || null,
      limit: args.limit ?? 60,
      offset: args.offset ?? 0,
    });
  },

  async matchGameDownloadOptions(title: string, steamAppId?: number | null): Promise<SourceCatalogItem[]> {
    if (!isTauriRuntime()) {
      const enabledIds = new Set(previewSources.filter((s) => s.enabled).map((s) => s.id));
      const norm = normalizePreviewTitle(title);
      return previewCatalog.filter((item) => {
        if (!enabledIds.has(item.sourceId)) return false;
        if (steamAppId && item.steamAppId === steamAppId) return true;
        return Boolean(norm) && (item.normalizedTitle.includes(norm) || norm.includes(item.normalizedTitle));
      });
    }
    return invoke<SourceCatalogItem[]>("match_game_download_options", {
      title,
      steamAppId: steamAppId ?? null,
    });
  },

  async searchSteamStoreCatalog(query: string): Promise<SteamCatalogMatch[]> {
    if (!isTauriRuntime()) {
      const q = query.trim().toLowerCase();
      if (!q) return [];
      const bundle = getRealSteamBundle();
      const seen = new Set<number>();
      const out: SteamCatalogMatch[] = [];
      for (const sec of bundle.featured ?? []) {
        for (const item of sec.items) {
          if (item.title.toLowerCase().includes(q) && !seen.has(item.appId)) {
            seen.add(item.appId);
            out.push(item);
          }
        }
      }
      for (const g of bundle.games ?? []) {
        if (g.steamAppId && g.title.toLowerCase().includes(q) && !seen.has(g.steamAppId)) {
          seen.add(g.steamAppId);
          out.push({
            appId: g.steamAppId,
            title: g.title,
            tinyImage: g.headerUrl,
            coverUrl: g.coverUrl,
            heroUrl: g.heroUrl,
            headerUrl: g.headerUrl,
            logoUrl: g.logoUrl,
            metascore: g.metacriticScore ? String(g.metacriticScore) : null,
            priceLabel: null,
          });
        }
      }
      return out;
    }
    return invoke<SteamCatalogMatch[]>("search_steam_store_catalog", { query });
  },

  async addCatalogGameToLibrary(args: {
    title: string;
    steamAppId?: number | null;
    summary?: string | null;
    sizeLabel?: string | null;
    sizeBytes?: number | null;
  }): Promise<Game> {
    if (!isTauriRuntime()) {
      const slug = args.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "game";
      const det = args.steamAppId ? await fetchSteamcmdPicsBrowser(args.steamAppId, args.title) : null;
      const base = args.steamAppId
        ? `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${args.steamAppId}`
        : "";
      return {
        id: args.steamAppId ? `steam-${args.steamAppId}` : `cat-${slug}`,
        dedupKey: args.steamAppId ? `steam:${args.steamAppId}` : `title:${slug}`,
        title: det?.canonicalTitle ?? args.title,
        steamAppId: args.steamAppId ?? undefined,
        developer: det?.developer ?? "Steam",
        releaseYear: det?.releaseYear ?? undefined,
        summary: det?.summary ?? args.summary ?? "",
        genres: det?.genres?.length ? det.genres : ["Game"],
        origin: "Steam",
        installed: false,
        favorite: false,
        hidden: false,
        playtimeSeconds: 0,
        lastPlayedLabel: "Never",
        sizeBytes: args.sizeBytes ?? det?.depotSizeBytes ?? 0,
        sizeLabel: args.sizeLabel ?? (det?.depotSizeBytes ? `${(det.depotSizeBytes / 1_073_741_824).toFixed(1)} GB` : "Unknown"),
        achievementsUnlocked: 0,
        achievementsTotal: det?.achievementsTotal ?? 0,
        protonTier: det?.protonTier ?? "Unrated",
        hltbMain: "-",
        hltbExtras: "-",
        hltbComplete: "-",
        coverUrl: det?.coverUrl ?? (base ? `${base}/library_600x900.jpg` : ""),
        heroUrl: det?.heroUrl ?? (base ? `${base}/library_hero.jpg` : ""),
        logoUrl: det?.logoUrl ?? (base ? `${base}/logo.png` : ""),
        headerUrl: det?.headerUrl ?? (base ? `${base}/header.jpg` : ""),
        palette: { accent: "#5e90e4", accentSecondary: "#8c82e8", accentInk: "#0c0e14", ambientRgb: "94, 144, 228" },
        screenshots: det?.screenshots ?? [],
        reviewPercentage: det?.reviewPercentage ?? null,
        metacriticScore: det?.metascore ? Number(det.metascore) : null,
        buildId: det?.buildId ?? null,
        platforms: det?.platforms ?? [],
        steamDeckCategory: det?.steamDeckCategory ?? null,
      };
    }
    return invoke<Game>("add_catalog_game_to_library", {
      title: args.title,
      steamAppId: args.steamAppId ?? null,
      summary: args.summary ?? null,
      sizeLabel: args.sizeLabel ?? null,
      sizeBytes: args.sizeBytes ?? null,
    });
  },

  async getBoostStatus(): Promise<{ enabled: boolean; active: boolean; note: string }> {
    if (!isTauriRuntime()) return { enabled: true, active: false, note: "Armed (browser preview)" };
    return invoke<{ enabled: boolean; active: boolean; note: string }>("get_boost_status");
  },

  async setBoostEnabled(enabled: boolean): Promise<{ enabled: boolean; active: boolean; note: string }> {
    if (!isTauriRuntime()) return { enabled, active: false, note: enabled ? "Armed" : "Disabled" };
    return invoke<{ enabled: boolean; active: boolean; note: string }>("set_boost_enabled", { enabled });
  },

  async startHttpDownload(args: {
    id: string;
    gameId: string;
    title: string;
    url: string;
    expectedSha256?: string | null;
  }): Promise<RustTransferSnapshot> {
    if (!isTauriRuntime()) {
      return {
        id: args.id,
        gameId: args.gameId,
        title: args.title,
        protocol: "https",
        state: "downloading",
        downloadedBytes: 0,
        totalBytes: null,
        progressPct: 4,
        speedBytesPerSec: 38_000_000,
        destinationDir: `games/${args.gameId}`,
        error: null,
      };
    }
    return invoke<RustTransferSnapshot>("start_http_download", {
      id: args.id,
      gameId: args.gameId,
      title: args.title,
      url: args.url,
      expectedSha256: args.expectedSha256 || null,
    });
  },

  async startTorrentDownload(args: {
    id: string;
    gameId: string;
    title: string;
    magnetUri: string;
    rpcEndpoint?: string | null;
    rpcSecret?: string | null;
  }): Promise<RustTransferSnapshot> {
    if (!isTauriRuntime()) {
      return {
        id: args.id,
        gameId: args.gameId,
        title: args.title,
        protocol: "torrent",
        state: "downloading",
        downloadedBytes: 0,
        totalBytes: null,
        progressPct: 2,
        speedBytesPerSec: 18_500_000,
        destinationDir: `games/${args.gameId}`,
        error: null,
      };
    }
    return invoke<RustTransferSnapshot>("start_torrent_download", {
      id: args.id,
      gameId: args.gameId,
      title: args.title,
      magnetUri: args.magnetUri,
      rpcEndpoint: args.rpcEndpoint || null,
      rpcSecret: args.rpcSecret || null,
    });
  },

  async checkAria2Status(rpcEndpoint?: string | null, rpcSecret?: string | null): Promise<Aria2StatusReport> {
    if (!isTauriRuntime()) {
      return { available: false, version: null, message: "aria2c RPC ready in desktop runtime" };
    }
    return invoke<Aria2StatusReport>("check_aria2_status", {
      rpcEndpoint: rpcEndpoint || null,
      rpcSecret: rpcSecret || null,
    });
  },

  async pauseTransfer(id: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("pause_transfer", { id });
  },

  async resumeTransfer(id: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("resume_transfer", { id });
  },

  async cancelTransfer(id: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("cancel_transfer", { id });
  },

  async getGameLaunchConfig(gameId: string): Promise<GameLaunchConfig> {
    if (!isTauriRuntime()) {
      return { gameId, executablePath: "", launchArgs: "", runner: "auto", boostEnabled: true };
    }
    return invoke<GameLaunchConfig>("get_game_launch_config", { gameId });
  },

  async saveGameLaunchConfig(config: GameLaunchConfig): Promise<GameLaunchConfig> {
    if (!isTauriRuntime()) return config;
    return invoke<GameLaunchConfig>("save_game_launch_config", { config });
  },

  async listTransfers(): Promise<RustTransferSnapshot[]> {
    if (!isTauriRuntime()) return [];
    return invoke<RustTransferSnapshot[]>("list_transfers");
  },

  async launchGameProcess(args: {
    gameId: string;
    executable: string;
    args: string[];
    runner?: string;
    boost?: boolean;
  }): Promise<number> {
    if (!isTauriRuntime()) return 0;
    return invoke<number>("launch_game_process", args);
  },

  async stopGameProcess(gameId: string): Promise<number> {
    if (!isTauriRuntime()) return 0;
    return invoke<number>("stop_game_process", { gameId });
  },

  async safeUninstallGame(gameId: string): Promise<boolean> {
    if (!isTauriRuntime()) return true;
    return invoke<boolean>("safe_uninstall_game", { gameId });
  },

  async saveProviderSecret(provider: "steamgriddb" | "igdb_client_id" | "igdb_access_token", secret: string): Promise<ProviderKeyStatus> {
    if (!isTauriRuntime()) {
      const hasVal = secret.trim().length > 0;
      if (provider === "steamgriddb") previewKeyStatus = { ...previewKeyStatus, hasSteamgriddb: hasVal };
      if (provider === "igdb_client_id") previewKeyStatus = { ...previewKeyStatus, hasIgdbClientId: hasVal };
      if (provider === "igdb_access_token") previewKeyStatus = { ...previewKeyStatus, hasIgdbAccessToken: hasVal };
      return previewKeyStatus;
    }
    return invoke<ProviderKeyStatus>("save_provider_secret", { provider, secret });
  },

  async getProviderKeyStatus(): Promise<ProviderKeyStatus> {
    if (!isTauriRuntime()) return previewKeyStatus;
    return invoke<ProviderKeyStatus>("get_provider_key_status");
  },

  subscribeRuntimeEvents(handlers: {
    onDownloadProgress: (snap: RustTransferSnapshot) => void;
    onGameExited: (ev: GameExitedPayload) => void;
    onSourcesUpdated?: () => void;
  }): () => void {
    if (!isTauriRuntime()) return () => {};
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    void listen<RustTransferSnapshot>("atlas://download-progress", (e) => {
      if (!disposed) handlers.onDownloadProgress(e.payload);
    }).then((u) => {
      if (disposed) u();
      else unlisteners.push(u);
    });
    void listen<GameExitedPayload>("atlas://game-exited", (e) => {
      if (!disposed) handlers.onGameExited(e.payload);
    }).then((u) => {
      if (disposed) u();
      else unlisteners.push(u);
    });
    if (handlers.onSourcesUpdated) {
      const cb = handlers.onSourcesUpdated;
      void listen<boolean>("atlas://sources-updated", () => {
        if (!disposed) cb();
      }).then((u) => {
        if (disposed) u();
        else unlisteners.push(u);
      });
    }
    return () => {
      disposed = true;
      for (const u of unlisteners) u();
    };
  },
};
