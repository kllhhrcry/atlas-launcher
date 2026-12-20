import { create } from "zustand";
import { DEFAULT_SETTINGS, FALLBACK_GAMES, FALLBACK_SOURCES, FALLBACK_THEMES, INITIAL_DOWNLOADS } from "../lib/demoData";
import { ipc, type RustTransferSnapshot } from "../lib/ipc";
import type { AppSettings, DownloadItem, Game, PluginManifest, RouteId, SourceFeed, ThemeManifest } from "../types";

interface LauncherStore {
  games: Game[];
  runningIds: Record<string, number>;
  sources: SourceFeed[];
  sourcesRevision: number;
  themes: ThemeManifest[];
  plugins: PluginManifest[];
  downloads: DownloadItem[];
  settings: AppSettings;
  route: RouteId;
  settingsTab: "sources" | "appearance" | "library" | "runners" | "metadata";
  selectedGameId: string;
  libraryHome: boolean;
  libraryView: "pane" | "grid" | "list";
  navCollapsed: boolean;
  selectedStoreGameId: string | null;
  drawerOpen: boolean;
  cmdOpen: boolean;
  bpOpen: boolean;
  toastText: string | null;

  hydrate: () => Promise<void>;
  scanLocalLibraries: () => Promise<void>;
  scanCustomFolder: (folderPath: string) => Promise<void>;
  addLocalGame: (title: string, executablePath: string) => Promise<void>;
  loadDemoLibrary: () => Promise<void>;
  clearDemoGames: () => Promise<void>;
  refreshGameMetadata: (gameId: string) => Promise<void>;
  cacheGameArtwork: (gameId: string) => Promise<void>;
  importSourceManifest: (rawJson: string, url: string) => Promise<number>;
  importSourceManifestFile: (path: string) => Promise<number>;
  importSourceManifestFiles: (paths: string[]) => Promise<{ importedCount: number; totalItems: number; errors: string[] }>;
  fetchSourceManifestUrl: (url: string) => Promise<number>;
  fetchSourceManifestUrls: (rawInput: string) => Promise<{ importedCount: number; totalItems: number; errors: string[] }>;
  refreshSourceFeed: (sourceId: string) => Promise<void>;
  refreshAllSourceFeeds: () => Promise<{ importedCount: number; errors: string[] }>;
  reloadSources: () => Promise<void>;
  deleteSourceFeed: (sourceId: string) => Promise<void>;
  toggleSourceFeed: (sourceId: string, enabled: boolean) => Promise<void>;
  installLpkgPlugin: (path: string) => Promise<void>;
  setRoute: (route: RouteId) => void;
  openSettingsTab: (tab: "sources" | "appearance" | "library" | "runners" | "metadata") => void;
  openGame: (gameId: string) => void;
  setLibraryHome: (val: boolean) => void;
  setLibraryView: (view: "pane" | "grid" | "list") => void;
  toggleNavCollapsed: () => void;
  setSelectedStoreGameId: (id: string | null) => void;
  toggleRun: (gameId: string) => void;
  toggleFavorite: (gameId: string) => Promise<void>;
  queueDownload: (gameId: string, protocol: "HTTPS" | "Torrent") => Promise<void>;
  startRealDownload: (gameId: string, title: string, url: string, expectedSha256?: string) => Promise<void>;
  startTorrentDownload: (gameId: string, title: string, magnetUri: string, rpcEndpoint?: string, rpcSecret?: string) => Promise<void>;
  addCatalogGameAndDownload: (args: {
    title: string;
    steamAppId?: number | null;
    summary?: string | null;
    sizeLabel?: string | null;
    sizeBytes?: number | null;
    protocol: "https" | "torrent";
    uri: string;
    sha256?: string | null;
  }) => Promise<void>;
  applyTransferEvent: (snap: RustTransferSnapshot) => void;
  handleGameExited: (gameId: string, elapsedSeconds: number) => void;
  safeUninstall: (gameId: string) => Promise<void>;
  toggleDownload: (dlId: string) => void;
  cancelDownload: (dlId: string) => Promise<void>;
  tickDownloads: () => void;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  setDrawerOpen: (open: boolean) => void;
  setCmdOpen: (open: boolean) => void;
  setBpOpen: (open: boolean) => void;
  showToast: (text: string) => void;
}

let toastTimer: ReturnType<typeof setTimeout> | null = null;

export const useLauncherStore = create<LauncherStore>((set, get) => ({
  games: ipc.isDesktopRuntime() ? [] : FALLBACK_GAMES,
  runningIds: {},
  sources: ipc.isDesktopRuntime() ? [] : FALLBACK_SOURCES,
  sourcesRevision: 0,
  themes: FALLBACK_THEMES,
  plugins: [],
  downloads: ipc.isDesktopRuntime() ? [] : INITIAL_DOWNLOADS,
  settings: DEFAULT_SETTINGS,
  route: "library",
  settingsTab: "sources",
  selectedGameId: "hollow-knight",
  libraryHome: true,
  libraryView: "pane",
  navCollapsed: false,
  selectedStoreGameId: null,
  drawerOpen: false,
  cmdOpen: false,
  bpOpen: false,
  toastText: null,

  async hydrate() {
    const [games, sources, themes, plugins, settings, transfers] = await Promise.all([
      ipc.listGames(),
      ipc.listSources(),
      ipc.listThemes(),
      ipc.listPlugins(),
      ipc.getSettings(),
      ipc.listTransfers(),
    ]);
    const isDesktop = ipc.isDesktopRuntime();
    const previewCfg = !isDesktop
      ? ((window as unknown as { __ATLAS_PREVIEW__?: { theme?: string; route?: RouteId; libraryHome?: boolean; selectedGameId?: string } }).__ATLAS_PREVIEW__ ?? null)
      : null;
    const effectiveSettings = previewCfg?.theme
      ? { ...settings, activeTheme: previewCfg.theme as AppSettings["activeTheme"] }
      : settings;
    const resolvedGames = isDesktop ? games : games.length ? games : FALLBACK_GAMES;
    const route: RouteId = previewCfg?.route
      ? previewCfg.route
      : resolvedGames.length === 0
        ? "library"
        : effectiveSettings.activeTheme === "hearth-dark"
          ? "home"
          : "library";
    set({
      games: resolvedGames,
      selectedGameId: previewCfg?.selectedGameId ?? resolvedGames[0]?.id ?? "",
      sources,
      themes,
      plugins,
      settings: effectiveSettings,
      route,
      libraryHome: previewCfg?.libraryHome ?? effectiveSettings.activeTheme === "glass-dusk",
      downloads: isDesktop ? [] : INITIAL_DOWNLOADS,
    });
    for (const snap of transfers) {
      get().applyTransferEvent(snap);
    }
  },

  async scanLocalLibraries() {
    const report = await ipc.scanLocalLibraries();
    set({
      games: report.games,
      selectedGameId: report.games[0]?.id ?? get().selectedGameId,
    });
    get().showToast(
      report.discovered > 0
        ? `Imported ${report.discovered} local game(s) from Steam, Epic, GOG, Heroic, and Lutris`
        : "Library scan complete. No new installed games found."
    );
  },

  async scanCustomFolder(folderPath) {
    const report = await ipc.scanCustomFolder(folderPath);
    set({
      games: report.games,
      selectedGameId: report.games[0]?.id ?? get().selectedGameId,
    });
    get().showToast(
      report.discovered > 0
        ? `Imported ${report.discovered} game(s) from folder`
        : "No executable game folders detected in selected directory"
    );
  },

  async addLocalGame(title, executablePath) {
    const game = await ipc.addLocalGame(title, executablePath);
    set((s) => ({
      games: [game, ...s.games.filter((x) => x.id !== game.id)],
      selectedGameId: game.id,
      route: "library",
      libraryHome: false,
    }));
    get().showToast(`Added "${game.title}" with direct launch configured`);
  },

  async loadDemoLibrary() {
    const games = await ipc.loadDemoLibrary();
    const sources = await ipc.listSources();
    set({
      games,
      sources,
      selectedGameId: games[0]?.id ?? "",
      libraryHome: get().settings.activeTheme === "glass-dusk",
    });
    get().showToast(`Loaded ${games.length} sample demo games and sample feeds`);
  },

  async clearDemoGames() {
    const games = await ipc.clearDemoGames();
    const sources = await ipc.listSources();
    set({
      games,
      sources,
      selectedGameId: games[0]?.id ?? "",
    });
    get().showToast("Cleared sample demo library");
  },

  async refreshGameMetadata(gameId) {
    const cur = get().games.find((g) => g.id === gameId);
    if (!cur) return;
    const updated = await ipc.refreshGameMetadata(gameId, cur);
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? updated : g)),
    }));
    get().showToast(`Refreshed metadata for ${updated.title} (${updated.protonTier})`);
  },

  async cacheGameArtwork(gameId) {
    const cur = get().games.find((g) => g.id === gameId);
    if (!cur) return;
    const res = await ipc.cacheGameArtwork(gameId, cur);
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? { ...res.game, coverUrl: res.cachedThumbUrl || res.game.coverUrl } : g)),
    }));
    get().showToast(`Cached 360px offline cover & extracted two-tone palette for ${cur.title}`);
  },

  async importSourceManifest(rawJson, url) {
    const report = await ipc.importSourceManifestJson(rawJson, url);
    set((s) => ({
      sources: [...s.sources.filter((x) => x.id !== report.source.id), report.source],
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`Added feed "${report.source.name}" (${report.indexedCount} indexed entries)`);
    return report.indexedCount;
  },

  async importSourceManifestFile(path) {
    const report = await ipc.importSourceManifestFile(path);
    set((s) => ({
      sources: [...s.sources.filter((x) => x.id !== report.source.id), report.source],
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`Imported "${report.source.name}" (${report.indexedCount} indexed entries)`);
    return report.indexedCount;
  },

  async importSourceManifestFiles(paths) {
    const batch = await ipc.importSourceManifestFiles(paths);
    const sources = await ipc.listSources();
    const totalItems = batch.imported.reduce((sum, r) => sum + r.indexedCount, 0);
    set((s) => ({ sources, sourcesRevision: s.sourcesRevision + 1 }));
    get().showToast(
      `Imported ${batch.imported.length} feed(s) (${totalItems} indexed entries)` +
        (batch.errors.length ? ` · ${batch.errors.length} error(s)` : "")
    );
    return { importedCount: batch.imported.length, totalItems, errors: batch.errors };
  },

  async fetchSourceManifestUrl(url) {
    const report = await ipc.fetchSourceManifestUrl(url);
    set((s) => ({
      sources: [...s.sources.filter((x) => x.id !== report.source.id), report.source],
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`Fetched "${report.source.name}" (${report.indexedCount} indexed entries)`);
    return report.indexedCount;
  },

  async fetchSourceManifestUrls(rawInput) {
    const batch = await ipc.fetchSourceManifestUrls(rawInput);
    const sources = await ipc.listSources();
    const totalItems = batch.imported.reduce((sum, r) => sum + r.indexedCount, 0);
    set((s) => ({ sources, sourcesRevision: s.sourcesRevision + 1 }));
    get().showToast(
      `Auto-fetched ${batch.imported.length} source(s) (${totalItems} indexed entries)` +
        (batch.errors.length ? ` · ${batch.errors.length} failed` : "")
    );
    return { importedCount: batch.imported.length, totalItems, errors: batch.errors };
  },

  async refreshSourceFeed(sourceId) {
    const report = await ipc.refreshSourceFeed(sourceId);
    set((s) => ({
      sources: s.sources.map((x) => (x.id === report.source.id ? report.source : x)),
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`Refreshed "${report.source.name}" (${report.indexedCount} entries)`);
  },

  async refreshAllSourceFeeds() {
    const batch = await ipc.refreshAllSourceFeeds();
    const sources = await ipc.listSources();
    set((s) => ({ sources, sourcesRevision: s.sourcesRevision + 1 }));
    get().showToast(
      `Synced ${batch.imported.length} source feed(s)` +
        (batch.errors.length ? ` · ${batch.errors.length} failed` : "")
    );
    return { importedCount: batch.imported.length, errors: batch.errors };
  },

  async reloadSources() {
    const sources = await ipc.listSources();
    set((s) => ({ sources, sourcesRevision: s.sourcesRevision + 1 }));
  },

  async deleteSourceFeed(sourceId) {
    const target = get().sources.find((s) => s.id === sourceId);
    await ipc.deleteSourceFeed(sourceId);
    set((s) => ({
      sources: s.sources.filter((x) => x.id !== sourceId),
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`Removed source feed "${target?.name ?? sourceId}"`);
  },

  async toggleSourceFeed(sourceId, enabled) {
    const updated = await ipc.toggleSourceFeed(sourceId, enabled);
    set((s) => ({
      sources: s.sources.map((x) => (x.id === sourceId ? updated : x)),
      sourcesRevision: s.sourcesRevision + 1,
    }));
    get().showToast(`${enabled ? "Enabled" : "Disabled"} feed "${updated.name}"`);
  },

  async installLpkgPlugin(path) {
    const installed = await ipc.installLpkgPlugin(path);
    const plugins = await ipc.listPlugins();
    set({ plugins });
    get().showToast(`Installed sandboxed plugin "${installed.name}" v${installed.version}`);
  },

  setRoute(route) {
    set({ route, selectedStoreGameId: null });
  },

  openSettingsTab(settingsTab) {
    set({ route: "settings", settingsTab, selectedStoreGameId: null });
  },

  openGame(gameId) {
    set({
      selectedGameId: gameId,
      route: "library",
      libraryView: "pane",
      libraryHome: false,
    });
  },

  setLibraryHome(libraryHome) {
    set({ libraryHome });
  },

  setLibraryView(libraryView) {
    set({ libraryView });
  },

  toggleNavCollapsed() {
    set((s) => ({ navCollapsed: !s.navCollapsed }));
  },

  setSelectedStoreGameId(selectedStoreGameId) {
    set({ selectedStoreGameId });
  },

  toggleRun(gameId) {
    const game = get().games.find((g) => g.id === gameId);
    if (!game) return;
    const startedAt = get().runningIds[gameId];
    if (startedAt) {
      const elapsedSec = Math.max(1, Math.round((Date.now() - startedAt) / 1000));
      set((s) => {
        const next = { ...s.runningIds };
        delete next[gameId];
        return { runningIds: next };
      });
      void (async () => {
        if (ipc.isDesktopRuntime()) {
          try {
            const realSec = await ipc.stopGameProcess(gameId);
            const updated = await ipc.listGames();
            set({ games: updated });
            get().showToast(`Stopped ${game.title} (+${realSec}s recorded)`);
            return;
          } catch {
            // Fall through when game has no spawned OS child PID
          }
        }
        const total = await ipc.addPlaytimeSeconds(gameId, elapsedSec, game.playtimeSeconds);
        set((s) => ({
          games: s.games.map((g) =>
            g.id === gameId ? { ...g, playtimeSeconds: total, lastPlayedLabel: "Just now" } : g
          ),
        }));
        get().showToast(`Stopped ${game.title} (+${elapsedSec}s recorded)`);
      })();
    } else {
      void (async () => {
        if (ipc.isDesktopRuntime()) {
          const cfg = await ipc.getGameLaunchConfig(gameId);
          if (cfg.executablePath.trim()) {
            try {
              const args = cfg.launchArgs.trim() ? cfg.launchArgs.trim().split(/\s+/) : [];
              const pid = await ipc.launchGameProcess({
                gameId,
                executable: cfg.executablePath.trim(),
                args,
                runner: cfg.runner,
                boost: cfg.boostEnabled,
              });
              set((s) => ({ runningIds: { ...s.runningIds, [gameId]: Date.now() } }));
              get().showToast(`Launched ${game.title} (PID ${pid})`);
              return;
            } catch (e) {
              get().showToast(`Launch failed: ${String(e)}`);
              return;
            }
          }
        }
        set((s) => ({ runningIds: { ...s.runningIds, [gameId]: Date.now() } }));
        get().showToast(`Launching ${game.title}... (set executable in Properties for direct spawn)`);
      })();
    }
  },

  async toggleFavorite(gameId) {
    const cur = get().games.find((g) => g.id === gameId)?.favorite ?? false;
    const next = await ipc.toggleFavorite(gameId, cur);
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? { ...g, favorite: next } : g)),
    }));
  },

  async queueDownload(gameId, protocol) {
    const game = get().games.find((g) => g.id === gameId);
    if (!game) return;
    await ipc.setInstalled(gameId, true);
    const item: DownloadItem = {
      id: `dl-${Date.now()}`,
      gameId,
      title: game.title,
      subtitle: `${protocol} · SHA-256 verified archive`,
      protocol,
      status: "downloading",
      progress: 8,
      speedMbps: protocol === "HTTPS" ? 41.2 : 18.6,
    };
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? { ...g, installed: true } : g)),
      downloads: [item, ...s.downloads],
      route: "downloads",
    }));
    get().showToast(`Started ${protocol} download for ${game.title}`);
  },

  async startRealDownload(gameId, title, url, expectedSha256) {
    const id = `http-${Date.now()}`;
    const snap = await ipc.startHttpDownload({
      id,
      gameId,
      title,
      url,
      expectedSha256: expectedSha256?.trim() || null,
    });
    get().applyTransferEvent(snap);
    set({ route: "downloads" });
    get().showToast(`Started HTTP download for ${title}`);
  },

  async startTorrentDownload(gameId, title, magnetUri, rpcEndpoint, rpcSecret) {
    const id = `tor-${Date.now()}`;
    const snap = await ipc.startTorrentDownload({
      id,
      gameId,
      title,
      magnetUri,
      rpcEndpoint: rpcEndpoint?.trim() || null,
      rpcSecret: rpcSecret?.trim() || null,
    });
    get().applyTransferEvent(snap);
    set({ route: "downloads" });
    get().showToast(`Started BitTorrent transfer for ${title}`);
  },

  async addCatalogGameAndDownload(args) {
    const existing = get().games.find(
      (g) => (args.steamAppId && g.steamAppId === args.steamAppId) || g.title.toLowerCase() === args.title.toLowerCase()
    );
    const game =
      existing ??
      (await ipc.addCatalogGameToLibrary({
        title: args.title,
        steamAppId: args.steamAppId,
        summary: args.summary,
        sizeLabel: args.sizeLabel,
        sizeBytes: args.sizeBytes,
      }));
    if (!existing) {
      set((s) => ({ games: [game, ...s.games.filter((x) => x.id !== game.id)] }));
    }
    if (args.protocol === "torrent" || args.uri.startsWith("magnet:?")) {
      await get().startTorrentDownload(game.id, game.title, args.uri);
    } else {
      await get().startRealDownload(game.id, game.title, args.uri, args.sha256 ?? undefined);
    }
  },

  applyTransferEvent(snap) {
    const mbps = snap.speedBytesPerSec / 1_000_000;
    const label =
      snap.state === "completed"
        ? `Installed · ${snap.destinationDir}`
        : snap.state === "extracting"
        ? "Extracting archive safely..."
        : snap.state === "failed"
        ? `Failed: ${snap.error ?? "transfer error"}`
        : snap.state === "paused"
        ? `Paused · ${snap.destinationDir}`
        : `${snap.protocol.toUpperCase()} · ${snap.destinationDir}`;

    const item: DownloadItem = {
      id: snap.id,
      gameId: snap.gameId,
      title: snap.title,
      subtitle: label,
      protocol: snap.protocol === "https" ? "HTTPS" : "Torrent",
      status: snap.state,
      progress: snap.progressPct,
      speedMbps: snap.state === "downloading" ? mbps : 0,
      error: snap.error,
      destinationDir: snap.destinationDir,
    };

    set((s) => {
      const exists = s.downloads.some((d) => d.id === snap.id);
      const downloads = exists
        ? s.downloads.map((d) => (d.id === snap.id ? item : d))
        : [item, ...s.downloads];
      const games =
        snap.state === "completed"
          ? s.games.map((g) => (g.id === snap.gameId ? { ...g, installed: true } : g))
          : s.games;
      return { downloads, games };
    });

    if (snap.state === "completed") {
      get().showToast(`Finished installing ${snap.title}`);
    } else if (snap.state === "failed" && snap.error) {
      get().showToast(`Transfer failed for ${snap.title}: ${snap.error}`);
    }
  },

  handleGameExited(gameId, elapsedSeconds) {
    const game = get().games.find((g) => g.id === gameId);
    set((s) => {
      const next = { ...s.runningIds };
      delete next[gameId];
      return {
        runningIds: next,
        games: s.games.map((g) =>
          g.id === gameId
            ? { ...g, playtimeSeconds: g.playtimeSeconds + elapsedSeconds, lastPlayedLabel: "Just now" }
            : g
        ),
      };
    });
    if (game) {
      get().showToast(`${game.title} exited (+${elapsedSeconds}s recorded)`);
    }
  },

  async safeUninstall(gameId) {
    await ipc.safeUninstallGame(gameId);
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? { ...g, installed: false } : g)),
    }));
    get().showToast("Safely uninstalled managed game directory");
  },

  toggleDownload(dlId) {
    const target = get().downloads.find((d) => d.id === dlId);
    if (!target) return;
    if (target.status === "completed" || target.status === "failed") return;
    const pausing = target.status === "downloading";
    if (ipc.isDesktopRuntime()) {
      void (pausing ? ipc.pauseTransfer(dlId) : ipc.resumeTransfer(dlId));
    }
    set((s) => ({
      downloads: s.downloads.map((d) =>
        d.id === dlId
          ? {
              ...d,
              status: pausing ? "paused" : "downloading",
              speedMbps: pausing ? 0 : d.protocol === "HTTPS" ? 38.4 : 19.2,
            }
          : d
      ),
    }));
  },

  async cancelDownload(dlId) {
    if (ipc.isDesktopRuntime()) {
      try {
        await ipc.cancelTransfer(dlId);
      } catch {
        // Ignore if transfer already finished or removed
      }
    }
    set((s) => ({
      downloads: s.downloads.filter((d) => d.id !== dlId),
    }));
    get().showToast("Cancelled transfer");
  },

  tickDownloads() {
    if (ipc.isDesktopRuntime()) return;
    set((s) => ({
      downloads: s.downloads.map((d) => {
        if (d.status !== "downloading") return d;
        const nextP = d.progress >= 100 ? 100 : Math.min(100, d.progress + 1);
        const speed = nextP >= 100 ? 0 : Math.max(8, +(d.speedMbps + (Math.random() - 0.5) * 6).toFixed(1));
        return { ...d, progress: nextP, speedMbps: speed, status: nextP >= 100 ? "completed" : "downloading" };
      }),
    }));
  },

  async updateSettings(patch) {
    const merged = { ...get().settings, ...patch };
    set({ settings: merged });
    if (patch.activeTheme) {
      if (patch.activeTheme === "hearth-dark" && get().route === "library" && get().libraryHome) {
        set({ route: "home" });
      } else if (patch.activeTheme !== "hearth-dark" && get().route === "home") {
        set({ route: "library", libraryHome: patch.activeTheme === "glass-dusk" });
      }
    }
    try {
      const saved = await ipc.saveSettings(merged);
      set({ settings: saved });
    } catch (err) {
      get().showToast(String(err));
    }
  },

  setDrawerOpen(drawerOpen) {
    set({ drawerOpen });
  },

  setCmdOpen(cmdOpen) {
    set({ cmdOpen });
  },

  setBpOpen(bpOpen) {
    set({ bpOpen });
  },

  showToast(text) {
    set({ toastText: text });
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => set({ toastText: null }), 3200);
  },
}));
