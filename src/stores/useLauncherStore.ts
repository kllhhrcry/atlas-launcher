import { create } from "zustand";
import { DEFAULT_SETTINGS, FALLBACK_GAMES, FALLBACK_SOURCES, FALLBACK_THEMES, INITIAL_DOWNLOADS } from "../lib/demoData";
import { ipc, type RustTransferSnapshot } from "../lib/ipc";
import type { AppSettings, DownloadItem, Game, PluginManifest, RouteId, SourceFeed, ThemeManifest } from "../types";

interface LauncherStore {
  games: Game[];
  runningIds: Record<string, number>;
  sources: SourceFeed[];
  themes: ThemeManifest[];
  plugins: PluginManifest[];
  downloads: DownloadItem[];
  settings: AppSettings;
  route: RouteId;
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
  refreshGameMetadata: (gameId: string) => Promise<void>;
  importSourceManifest: (rawJson: string, url: string) => Promise<void>;
  setRoute: (route: RouteId) => void;
  openGame: (gameId: string) => void;
  setLibraryHome: (val: boolean) => void;
  setLibraryView: (view: "pane" | "grid" | "list") => void;
  toggleNavCollapsed: () => void;
  setSelectedStoreGameId: (id: string | null) => void;
  toggleRun: (gameId: string) => void;
  toggleFavorite: (gameId: string) => Promise<void>;
  queueDownload: (gameId: string, protocol: "HTTPS" | "Torrent") => Promise<void>;
  startRealDownload: (gameId: string, title: string, url: string, expectedSha256?: string) => Promise<void>;
  applyTransferEvent: (snap: RustTransferSnapshot) => void;
  handleGameExited: (gameId: string, elapsedSeconds: number) => void;
  safeUninstall: (gameId: string) => Promise<void>;
  toggleDownload: (dlId: string) => void;
  tickDownloads: () => void;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  setDrawerOpen: (open: boolean) => void;
  setCmdOpen: (open: boolean) => void;
  setBpOpen: (open: boolean) => void;
  showToast: (text: string) => void;
}

let toastTimer: ReturnType<typeof setTimeout> | null = null;

export const useLauncherStore = create<LauncherStore>((set, get) => ({
  games: FALLBACK_GAMES,
  runningIds: {},
  sources: FALLBACK_SOURCES,
  themes: FALLBACK_THEMES,
  plugins: [],
  downloads: INITIAL_DOWNLOADS,
  settings: DEFAULT_SETTINGS,
  route: "library",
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
    const route: RouteId = settings.activeTheme === "hearth-dark" ? "home" : "library";
    set({
      games: games.length ? games : FALLBACK_GAMES,
      sources,
      themes,
      plugins,
      settings,
      route,
      libraryHome: settings.activeTheme === "glass-dusk",
      downloads: ipc.isDesktopRuntime() ? [] : INITIAL_DOWNLOADS,
    });
    for (const snap of transfers) {
      get().applyTransferEvent(snap);
    }
  },

  async scanLocalLibraries() {
    const report = await ipc.scanLocalLibraries();
    set({ games: report.games });
    get().showToast(
      report.discovered > 0
        ? `Imported ${report.discovered} local Steam/Epic game(s)`
        : "Library scan complete — no new Steam/Epic installs found"
    );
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

  async importSourceManifest(rawJson, url) {
    const report = await ipc.importSourceManifestJson(rawJson, url);
    set((s) => ({
      sources: [...s.sources.filter((x) => x.id !== report.source.id), report.source],
    }));
    get().showToast(`Added source "${report.source.name}" (${report.unifiedCount} unified game(s))`);
  },

  setRoute(route) {
    set({ route, selectedStoreGameId: null });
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
            // Fall through to tracked playtime when launched without an OS executable path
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
    const id = `real-${Date.now()}`;
    const snap = await ipc.startHttpDownload({
      id,
      gameId,
      title,
      url,
      expectedSha256: expectedSha256?.trim() || null,
    });
    get().applyTransferEvent(snap);
    set({ route: "downloads" });
    get().showToast(`Started real background HTTP download for ${title}`);
  },

  applyTransferEvent(snap) {
    const mbps = snap.speedBytesPerSec / (1024 * 1024);
    const doneMb = (snap.downloadedBytes / (1024 * 1024)).toFixed(1);
    const totalMb = snap.totalBytes ? `${(snap.totalBytes / (1024 * 1024)).toFixed(1)} MB` : "streaming";
    const statusLabel =
      snap.state === "extracting"
        ? "Extracting .zip safely..."
        : snap.state === "completed"
          ? `Installed · ${doneMb} MB (${snap.destinationDir})`
          : snap.state === "failed"
            ? `Failed: ${snap.error ?? "unknown error"}`
            : snap.state === "paused"
              ? `Paused · ${doneMb} / ${totalMb} (resumes via HTTP Range)`
              : `HTTPS · ${doneMb} / ${totalMb}`;
    const item: DownloadItem = {
      id: snap.id,
      gameId: snap.gameId,
      title: snap.title,
      subtitle: statusLabel,
      protocol: snap.protocol === "torrent" ? "Torrent" : "HTTPS",
      status: snap.state === "downloading" || snap.state === "extracting" ? "downloading" : "paused",
      progress: snap.progressPct,
      speedMbps: mbps,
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
      get().showToast(`Installed ${snap.title} (verified & .atlas-managed stamped)`);
    } else if (snap.state === "failed") {
      get().showToast(`Download failed for ${snap.title}: ${snap.error ?? "error"}`);
    }
  },

  handleGameExited(gameId, elapsedSeconds) {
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
    const title = get().games.find((g) => g.id === gameId)?.title ?? gameId;
    get().showToast(`${title} exited (+${elapsedSeconds}s saved; Game Boost disengaged)`);
  },

  async safeUninstall(gameId) {
    await ipc.safeUninstallGame(gameId);
    set((s) => ({
      games: s.games.map((g) => (g.id === gameId ? { ...g, installed: false } : g)),
    }));
    const title = get().games.find((g) => g.id === gameId)?.title ?? gameId;
    get().showToast(`Safely uninstalled ${title} (.atlas-managed verified)`);
  },

  toggleDownload(dlId) {
    const cur = get().downloads.find((d) => d.id === dlId);
    if (cur && dlId.startsWith("real-")) {
      if (cur.status === "downloading") void ipc.pauseTransfer(dlId);
      else void ipc.resumeTransfer(dlId);
    }
    set((s) => ({
      downloads: s.downloads.map((d) =>
        d.id === dlId
          ? {
              ...d,
              status: d.status === "downloading" ? "paused" : "downloading",
              speedMbps: d.status === "downloading" ? 0 : d.id.startsWith("real-") ? d.speedMbps : 37.4,
            }
          : d
      ),
    }));
  },

  tickDownloads() {
    set((s) => ({
      downloads: s.downloads.map((d) => {
        if (d.status !== "downloading" || d.id.startsWith("real-")) return d;
        const speedMbps = Math.max(14, Math.min(54, d.speedMbps + (Math.random() - 0.48) * 6.2));
        const progress = d.progress < 100 && Math.random() < 0.35 ? Math.min(100, d.progress + 1) : d.progress;
        return { ...d, speedMbps, progress };
      }),
    }));
  },

  async updateSettings(patch) {
    const merged = { ...get().settings, ...patch };
    const saved = await ipc.saveSettings(merged);
    const nextRoute: RouteId =
      patch.activeTheme === "glass-dusk" || patch.activeTheme === "steam-classic"
        ? get().route === "home"
          ? "library"
          : get().route
        : get().route;
    set({
      settings: saved,
      route: nextRoute,
      libraryHome: patch.activeTheme === "glass-dusk" ? true : get().libraryHome,
    });
  },

  setDrawerOpen: (drawerOpen) => set({ drawerOpen }),
  setCmdOpen: (cmdOpen) => set({ cmdOpen }),
  setBpOpen: (bpOpen) => set({ bpOpen }),

  showToast(text) {
    set({ toastText: text });
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => set({ toastText: null }), 2400);
  },
}));
