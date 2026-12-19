import { create } from "zustand";
import { DEFAULT_SETTINGS, FALLBACK_GAMES, FALLBACK_SOURCES, FALLBACK_THEMES, INITIAL_DOWNLOADS } from "../lib/demoData";
import { ipc } from "../lib/ipc";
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
    const [games, sources, themes, plugins, settings] = await Promise.all([
      ipc.listGames(),
      ipc.listSources(),
      ipc.listThemes(),
      ipc.listPlugins(),
      ipc.getSettings(),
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
    });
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
      void ipc.addPlaytimeSeconds(gameId, elapsedSec, game.playtimeSeconds).then((total) => {
        set((s) => ({
          games: s.games.map((g) =>
            g.id === gameId ? { ...g, playtimeSeconds: total, lastPlayedLabel: "Just now" } : g
          ),
        }));
      });
      get().showToast(`Stopped ${game.title} (+${elapsedSec}s recorded)`);
    } else {
      set((s) => ({ runningIds: { ...s.runningIds, [gameId]: Date.now() } }));
      get().showToast(`Launching ${game.title}...`);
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

  toggleDownload(dlId) {
    set((s) => ({
      downloads: s.downloads.map((d) =>
        d.id === dlId
          ? {
              ...d,
              status: d.status === "downloading" ? "paused" : "downloading",
              speedMbps: d.status === "downloading" ? 0 : 37.4,
            }
          : d
      ),
    }));
  },

  tickDownloads() {
    set((s) => ({
      downloads: s.downloads.map((d) => {
        if (d.status !== "downloading") return d;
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
