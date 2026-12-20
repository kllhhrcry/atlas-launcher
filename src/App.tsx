import React, { useEffect } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  Gamepad2,
  Globe,
  Home,
  LayoutGrid,
  PanelLeft,
  Search,
  Settings,
  Sparkles,
} from "lucide-react";
import { BigPictureOverlay } from "./components/BigPictureOverlay";
import { CommandPalette } from "./components/CommandPalette";
import { ThemeStudioDrawer } from "./components/ThemeStudioDrawer";
import { DownloadsPage } from "./pages/DownloadsPage";
import { ExtensionsPage } from "./pages/ExtensionsPage";
import { HomePage } from "./pages/HomePage";
import { LibraryPage } from "./pages/LibraryPage";
import { SettingsPage } from "./pages/SettingsPage";
import { SourcesPage } from "./pages/SourcesPage";
import { ipc } from "./lib/ipc";
import { installSmoothWheelScroll } from "./lib/smoothScroll";
import { useLauncherStore } from "./stores/useLauncherStore";

export const App: React.FC = () => {
  const games = useLauncherStore((s) => s.games);
  const runningIds = useLauncherStore((s) => s.runningIds);
  const downloads = useLauncherStore((s) => s.downloads);
  const settings = useLauncherStore((s) => s.settings);
  const route = useLauncherStore((s) => s.route);
  const selectedGameId = useLauncherStore((s) => s.selectedGameId);
  const selectedStoreGameId = useLauncherStore((s) => s.selectedStoreGameId);
  const navCollapsed = useLauncherStore((s) => s.navCollapsed);
  const bpOpen = useLauncherStore((s) => s.bpOpen);
  const toastText = useLauncherStore((s) => s.toastText);

  const hydrate = useLauncherStore((s) => s.hydrate);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const openGame = useLauncherStore((s) => s.openGame);
  const toggleNavCollapsed = useLauncherStore((s) => s.toggleNavCollapsed);
  const setCmdOpen = useLauncherStore((s) => s.setCmdOpen);
  const setBpOpen = useLauncherStore((s) => s.setBpOpen);
  const tickDownloads = useLauncherStore((s) => s.tickDownloads);
  const applyTransferEvent = useLauncherStore((s) => s.applyTransferEvent);
  const handleGameExited = useLauncherStore((s) => s.handleGameExited);
  const reloadSources = useLauncherStore((s) => s.reloadSources);
  const scanLocalLibraries = useLauncherStore((s) => s.scanLocalLibraries);
  const showToast = useLauncherStore((s) => s.showToast);

  useEffect(() => {
    void hydrate();
    const cleanup = ipc.subscribeRuntimeEvents({
      onDownloadProgress: applyTransferEvent,
      onGameExited: (ev) => handleGameExited(ev.gameId, ev.elapsedSeconds),
      onSourcesUpdated: () => void reloadSources(),
    });
    return () => cleanup();
  }, [hydrate, applyTransferEvent, handleGameExited, reloadSources]);

  useEffect(() => {
    const id = setInterval(tickDownloads, 1000);
    return () => clearInterval(id);
  }, [tickDownloads]);

  useEffect(() => {
    return installSmoothWheelScroll(settings.perfTier !== "low");
  }, [settings.perfTier]);

  // Synchronize semantic data-* theme attributes & Glass Dusk live per-game artwork palette
  const activeArtGame =
    games.find((g) => g.id === (route === "sources" && selectedStoreGameId ? selectedStoreGameId : selectedGameId)) ??
    games[0];

  useEffect(() => {
    const r = document.documentElement;
    r.dataset.theme = settings.activeTheme;
    r.dataset.preset = settings.hearthPreset;
    r.dataset.perf = settings.perfTier;
    r.dataset.density = settings.density;
    r.dataset.compactHeader = String(settings.steamCompactHeader);
    r.dataset.navAlign = settings.steamNavAlign;
    r.dataset.hideSbIcons = String(settings.steamHideSidebarIcons);
    r.dataset.showStatusbar = String(settings.activeTheme === "hearth-dark" ? false : settings.steamShowStatusBar);
    r.dataset.gdAccentMode = settings.glassDuskAccentMode;
    r.dataset.gdSidebar = settings.glassDuskSidebar;
    r.dataset.gdBg = settings.glassDuskBackground;
    r.dataset.gdGrain = String(settings.glassDuskGrain);

    if (activeArtGame) {
      r.style.setProperty("--game-ambient", activeArtGame.palette.ambientRgb);
      r.style.setProperty("--gd-accent", activeArtGame.palette.accent);
      r.style.setProperty("--gd-accent-2", activeArtGame.palette.accentSecondary);
      r.style.setProperty("--gd-accent-ink", activeArtGame.palette.accentInk);
    }
  }, [settings, activeArtGame]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen(!useLauncherStore.getState().cmdOpen);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        toggleNavCollapsed();
      } else if (e.key === "Escape" && useLauncherStore.getState().cmdOpen) {
        setCmdOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setCmdOpen, toggleNavCollapsed]);

  const installedGames = games.filter((g) => g.installed);
  const activeDl = downloads.find((d) => d.status === "downloading") ?? downloads[0];

  return (
    <>
      <div
        id="gd-art"
        style={activeArtGame ? { backgroundImage: `url("${activeArtGame.heroUrl}")` } : undefined}
      />
      <div id="gd-grain" />

      <div data-slot="app-shell" data-route={route} data-nav-collapsed={navCollapsed}>
        <header data-slot="title-bar">
          <div className="tb-left">
            <span className="brand-lockup hearth-only">
              <span className="brand-dot">A</span>
              <span>Atlas</span>
            </span>
            <div className="steam-menus">
              <button className="s-menu-btn">Atlas</button>
              <button className="s-menu-btn">View</button>
              <button className="s-menu-btn" onClick={() => setRoute("library")}>Games</button>
              <button className="s-menu-btn" onClick={() => setRoute("downloads")}>Downloads</button>
              <button className="s-menu-btn" onClick={() => showToast("Atlas Launcher v0.1.0 · Tauri 2 + Rust")}>Help</button>
            </div>
          </div>

          <div className="tb-center hearth-only">
            <button className="tb-search-trigger" onClick={() => setCmdOpen(true)}>
              <Search size={13} />
              <span>Jump to game or command...</span>
              <kbd>Ctrl K</kbd>
            </button>
          </div>

          <div className="tb-right">
            <button
              className="tb-btn"
              title="Quick Search (Ctrl+K)"
              onClick={() => setCmdOpen(true)}
            >
              <Search size={14} />
            </button>
            <button
              className={`tb-btn ${bpOpen ? "active" : ""}`}
              title="Big Picture Mode"
              onClick={() => setBpOpen(!bpOpen)}
            >
              <Gamepad2 size={15} />
            </button>
            <button
              className={`tb-btn ${route === "settings" ? "active" : ""}`}
              title="Settings"
              onClick={() => setRoute("settings")}
            >
              <Settings size={14} />
            </button>
          </div>
        </header>

        <nav data-slot="primary-nav" aria-label="Main navigation">
          <div className="nav-section">
            <div className="steam-arrows">
              <button className="win-btn" title="Back"><ChevronLeft size={14} /></button>
              <button className="win-btn" title="Forward"><ChevronRight size={14} /></button>
            </div>
            <button
              data-slot="primary-nav-item"
              data-nav="home"
              data-state={route === "home" ? "active" : "idle"}
              onClick={() => setRoute("home")}
            >
              <Home size={16} />
              <span className="nav-label">Home</span>
            </button>
            <button
              data-slot="primary-nav-item"
              data-nav="library"
              data-state={route === "library" ? "active" : "idle"}
              onClick={() => setRoute("library")}
            >
              <LayoutGrid size={16} />
              <span className="nav-label">Library</span>
            </button>
            <button
              data-slot="primary-nav-item"
              data-nav="sources"
              data-state={route === "sources" ? "active" : "idle"}
              onClick={() => setRoute("sources")}
            >
              <Globe size={16} />
              <span className="nav-label">{settings.activeTheme === "hearth-dark" ? "Sources" : "Store"}</span>
            </button>
            <button
              data-slot="primary-nav-item"
              data-nav="downloads"
              data-state={route === "downloads" ? "active" : "idle"}
              onClick={() => setRoute("downloads")}
            >
              <Download size={16} />
              <span className="nav-label">Downloads</span>
              <span className="nav-count">{downloads.length}</span>
            </button>
            <button
              data-slot="primary-nav-item"
              data-nav="extensions"
              data-state={route === "extensions" ? "active" : "idle"}
              onClick={() => setRoute("extensions")}
            >
              <Sparkles size={16} />
              <span className="nav-label">Mods</span>
            </button>
          </div>

          <div className="nav-sep" />

          <div className="quick-list-wrap">
            <div className="quick-list-head">
              <span>Installed</span>
              <span>{installedGames.length}</span>
            </div>
            <div className="quick-list">
              {installedGames.map((g) => (
                <button
                  key={g.id}
                  className={`quick-item ${route === "library" && selectedGameId === g.id ? "active" : ""}`}
                  onClick={() => openGame(g.id)}
                >
                  <img className="quick-thumb" src={g.coverUrl} alt="" loading="lazy" />
                  <span className="quick-name">{g.title}</span>
                  {runningIds[g.id] && <span className="run-dot" />}
                </button>
              ))}
            </div>
          </div>

          <div className="disk-box">
            <div className="disk-meta">
              <span>Games</span>
              <span className="mono">412 GB free</span>
            </div>
            <div className="disk-track"><div className="disk-fill" /></div>
          </div>

          <div className="nav-section nav-bottom">
            <button data-slot="primary-nav-item" onClick={toggleNavCollapsed} title="Toggle sidebar (Ctrl+B)">
              <PanelLeft size={16} />
              <span className="nav-label">{navCollapsed ? "Expand" : "Collapse"}</span>
            </button>
          </div>
        </nav>

        <main data-slot="main-content">
          {settings.activeTheme === "glass-dusk" && route !== "library" ? (
            <div className={`gd-with-left-rail ${settings.glassDuskSidebar === "right" ? "is-right" : ""}`}>
              <aside className="gd-left-games-bar" aria-label="Your Games">
                <div className="gd-rail-head">
                  <button
                    className="sb-home-btn"
                    style={{ width: "100%" }}
                    onClick={() => setRoute("library")}
                  >
                    <LayoutGrid size={13} />
                    <span>Your Games</span>
                    <span className="mono" style={{ marginLeft: "auto", fontSize: 11, color: "var(--fg-3)" }}>
                      {games.length}
                    </span>
                  </button>
                </div>
                <div className="gd-rail-rows">
                  {games.length === 0 ? (
                    <div className="gd-rail-empty">
                      <span>No games in library yet</span>
                      <button
                        className="btn-subtle"
                        style={{ fontSize: 11.5, padding: "5px 10px" }}
                        onClick={() => void scanLocalLibraries()}
                      >
                        Scan PC Games
                      </button>
                    </div>
                  ) : (
                    games.map((g) => (
                      <button
                        key={g.id}
                        data-slot="library-row"
                        data-installed={g.installed}
                        data-running={Boolean(runningIds[g.id])}
                        data-state={selectedGameId === g.id ? "selected" : "idle"}
                        onClick={() => openGame(g.id)}
                      >
                        <img className="sb-ico" src={g.coverUrl || g.headerUrl} alt="" loading="lazy" />
                        <span className="sb-name">{g.title}</span>
                        {runningIds[g.id] && <span className="run-dot" />}
                      </button>
                    ))
                  )}
                </div>
              </aside>
              <div className="gd-main-pane">
                {route === "home" && <HomePage />}
                {route === "sources" && <SourcesPage />}
                {route === "downloads" && <DownloadsPage />}
                {route === "extensions" && <ExtensionsPage />}
                {route === "settings" && <SettingsPage />}
              </div>
            </div>
          ) : (
            <>
              {route === "home" && <HomePage />}
              {route === "library" && <LibraryPage />}
              {route === "sources" && <SourcesPage />}
              {route === "downloads" && <DownloadsPage />}
              {route === "extensions" && <ExtensionsPage />}
              {route === "settings" && <SettingsPage />}
            </>
          )}
        </main>

        <footer data-slot="status-bar">
          <button className="s-menu-btn" onClick={() => void scanLocalLibraries()}>
            + Scan Local Libraries
          </button>
          {activeDl && (
            <button className="status-dl-btn" onClick={() => setRoute("downloads")}>
              <span>
                MANAGE DOWNLOADS · {activeDl.title} ({activeDl.progress}% ·{" "}
                {activeDl.status === "downloading" ? `${activeDl.speedMbps.toFixed(1)} MB/s` : "Paused"})
              </span>
              <span className="status-track">
                <span className="status-fill" style={{ width: `${activeDl.progress}%` }} />
              </span>
            </button>
          )}
          <span style={{ fontSize: 11, color: "var(--fg-3)" }}>2 Mods Active</span>
        </footer>
      </div>

      <CommandPalette />
      <ThemeStudioDrawer />
      <BigPictureOverlay />

      <div data-slot="toast" className={toastText ? "show" : ""}>
        <span>{toastText ?? ""}</span>
        <div className="toast-bar" />
      </div>
    </>
  );
};
