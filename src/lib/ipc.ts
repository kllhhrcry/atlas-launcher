import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppSettings,
  Game,
  PluginManifest,
  SandboxSelfTestReport,
  SanitizedCss,
  SourceFeed,
  ThemeManifest,
} from "../types";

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
import { DEFAULT_SETTINGS, FALLBACK_GAMES, FALLBACK_SOURCES, FALLBACK_THEMES } from "./demoData";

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

export const ipc = {
  async listGames(): Promise<Game[]> {
    if (!isTauriRuntime()) return FALLBACK_GAMES;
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
    if (!isTauriRuntime()) return FALLBACK_SOURCES;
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

  async listPlugins(): Promise<PluginManifest[]> {
    if (!isTauriRuntime()) return FALLBACK_PLUGINS;
    return invoke<PluginManifest[]>("list_plugins");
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

  async importSourceManifestJson(rawJson: string, manifestUrl: string): Promise<{ source: SourceFeed; unifiedCount: number }> {
    if (!isTauriRuntime()) {
      const parsed = JSON.parse(rawJson) as { sourceId?: string; name?: string; games?: unknown[]; downloads?: unknown[] };
      const items = Array.isArray(parsed.games) ? parsed.games : Array.isArray(parsed.downloads) ? parsed.downloads : null;
      if (!parsed.name || !items) {
        throw new Error("Invalid JSON manifest: expected Atlas v1 (schemaVersion + games[]) or flat feed (name + downloads[])");
      }
      const id = parsed.sourceId || parsed.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      return {
        source: { id, name: parsed.name, manifestUrl, enabled: true, itemCount: items.length },
        unifiedCount: items.length,
      };
    }
    return invoke<{ source: SourceFeed; unifiedCount: number }>("import_source_manifest_json", {
      rawJson,
      manifestUrl,
    });
  },

  async fetchSourceManifestUrl(url: string): Promise<{ source: SourceFeed; unifiedCount: number }> {
    if (!isTauriRuntime()) {
      const resp = await fetch(url);
      const rawJson = await resp.text();
      return this.importSourceManifestJson(rawJson, url);
    }
    return invoke<{ source: SourceFeed; unifiedCount: number }>("fetch_source_manifest_url", { url });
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
        progressPct: 0,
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

  async pauseTransfer(id: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("pause_transfer", { id });
  },

  async resumeTransfer(id: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke("resume_transfer", { id });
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

  isDesktopRuntime(): boolean {
    return isTauriRuntime();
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

  subscribeRuntimeEvents(handlers: {
    onDownloadProgress: (snap: RustTransferSnapshot) => void;
    onGameExited: (ev: GameExitedPayload) => void;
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
    return () => {
      disposed = true;
      for (const u of unlisteners) u();
    };
  },
};
