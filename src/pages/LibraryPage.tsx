import React, { useState } from "react";
import {
  Calendar,
  Clock,
  Download,
  FolderPlus,
  Gamepad2,
  Globe,
  HardDrive,
  Home,
  Image as ImageIcon,
  Info,
  LayoutGrid,
  Play,
  Plus,
  Search,
  Settings,
  Square,
  Star,
  Trophy,
} from "lucide-react";
import { DownloadOptionsModal, type DownloadTarget } from "../components/DownloadOptionsModal";
import { GamePropertiesModal } from "../components/GamePropertiesModal";
import { PosterCard } from "../components/PosterCard";
import { ScreenshotGallery } from "../components/ScreenshotGallery";
import { SteamPicsStrip } from "../components/SteamPicsStrip";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { Game, ResolvedStoreArt } from "../types";

export const LibraryPage: React.FC = () => {
  const games = useLauncherStore((s) => s.games);
  const runningIds = useLauncherStore((s) => s.runningIds);
  const theme = useLauncherStore((s) => s.settings.activeTheme);
  const selectedGameId = useLauncherStore((s) => s.selectedGameId);
  const libraryHome = useLauncherStore((s) => s.libraryHome);
  const libraryView = useLauncherStore((s) => s.libraryView);

  const openGame = useLauncherStore((s) => s.openGame);
  const setLibraryHome = useLauncherStore((s) => s.setLibraryHome);
  const setLibraryView = useLauncherStore((s) => s.setLibraryView);
  const toggleRun = useLauncherStore((s) => s.toggleRun);
  const toggleFavorite = useLauncherStore((s) => s.toggleFavorite);
  const refreshGameMetadata = useLauncherStore((s) => s.refreshGameMetadata);
  const cacheGameArtwork = useLauncherStore((s) => s.cacheGameArtwork);
  const scanLocalLibraries = useLauncherStore((s) => s.scanLocalLibraries);
  const scanCustomFolder = useLauncherStore((s) => s.scanCustomFolder);
  const addLocalGame = useLauncherStore((s) => s.addLocalGame);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const showToast = useLauncherStore((s) => s.showToast);

  const [sbMode, setSbMode] = useState<"all" | "installed" | "favorites">("all");
  const [sbQuery, setSbQuery] = useState("");
  const [propsGame, setPropsGame] = useState<Game | null>(null);
  const [dlTarget, setDlTarget] = useState<DownloadTarget | null>(null);
  const [liveDetails, setLiveDetails] = useState<Record<string, ResolvedStoreArt>>({});

  const selectedGame = games.find((x) => x.id === selectedGameId) ?? games[0] ?? null;

  React.useEffect(() => {
    if (!selectedGame || libraryHome || !selectedGame.steamAppId) return;
    if (liveDetails[selectedGame.id]) return;
    if ((selectedGame.screenshots?.length ?? 0) > 0 && selectedGame.buildId) return;
    let active = true;
    void ipc
      .fetchSteamGameDetails(selectedGame.steamAppId, selectedGame.title)
      .then((det) => {
        if (active) setLiveDetails((prev) => ({ ...prev, [selectedGame.id]: det }));
      })
      .catch(() => {
        // Non-fatal offline fallback
      });
    return () => {
      active = false;
    };
  }, [selectedGame, libraryHome, liveDetails]);

  const handleScanCustomFolder = async () => {
    const folder = await ipc.pickFolder("Select Folder Containing Installed Games");
    if (!folder) return;
    try {
      await scanCustomFolder(folder);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleAddLocalExe = async () => {
    const picked = await ipc.pickFile({
      title: "Select Local Game Executable",
      filters: [{ name: "Executables", extensions: ["exe", "sh", "x86_64", "AppImage", "bin"] }],
    });
    if (!picked) return;
    const base = picked.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") || "Local Game";
    try {
      await addLocalGame(base, picked);
    } catch (err) {
      showToast(String(err));
    }
  };

  // First-Run Clean Library Onboarding when the user has 0 games yet
  if (games.length === 0) {
    return (
      <div className="scroll-area">
        <div className="content-pad" style={{ display: "flex", alignItems: "center", justifyContent: "center", minHeight: "74vh" }}>
          <div className="atlas-onboarding anim-in">
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <Gamepad2 size={24} style={{ color: "var(--accent)" }} />
              <h1 style={{ margin: 0, fontSize: 22, letterSpacing: "-0.02em" }}>Welcome to Atlas Launcher</h1>
            </div>
            <p style={{ margin: 0, color: "var(--fg-2)", fontSize: 13.5, lineHeight: 1.55, maxWidth: 520 }}>
              Your library is clean and ready. Import games already installed on your PC, point Atlas at a local game folder, or add a JSON source feed.
            </p>

            <div className="atlas-onboarding-actions">
              <button
                className="atlas-onboard-card"
                onClick={() => void scanLocalLibraries()}
              >
                <HardDrive size={18} style={{ color: "var(--accent)" }} />
                <strong>Scan Installed PC Games</strong>
                <span>Auto-detect Steam, Epic, GOG, Heroic, and Lutris libraries with executable discovery.</span>
              </button>

              <button
                className="atlas-onboard-card"
                onClick={() =>
                  ipc.isDesktopRuntime()
                    ? void handleAddLocalExe()
                    : showToast("Native file picker is available in the desktop Tauri app")
                }
              >
                <FolderPlus size={18} style={{ color: "var(--accent)" }} />
                <strong>Add Local Game or Folder</strong>
                <span>Pick any standalone game executable directly so Play works immediately.</span>
              </button>

              <button
                className="atlas-onboard-card"
                onClick={() => setRoute("sources")}
              >
                <Globe size={18} style={{ color: "var(--accent)" }} />
                <strong>Add a JSON Source Feed</strong>
                <span>Index Atlas v1 or flat community JSON feeds in SQLite FTS5 and browse mirrors.</span>
              </button>
            </div>

            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, paddingTop: 6, borderTop: "1px solid var(--line-1)", width: "100%" }}>
              {ipc.isDesktopRuntime() ? (
                <button className="btn-subtle" onClick={() => void handleScanCustomFolder()}>
                  Scan Custom Folder...
                </button>
              ) : (
                <span style={{ fontSize: 12, color: "var(--fg-3)" }}>Desktop pickers activate in Tauri runtime</span>
              )}
              <button
                className="btn-accent"
                style={{ fontSize: 12.5, padding: "7px 14px" }}
                onClick={() => setRoute("sources")}
              >
                Browse Live Steam Store
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  const filtered = games.filter((g) => {
    if (sbMode === "installed" && !g.installed) return false;
    if (sbMode === "favorites" && !g.favorite) return false;
    if (sbQuery && !g.title.toLowerCase().includes(sbQuery.toLowerCase())) return false;
    return true;
  });

  const favs = filtered.filter((g) => g.favorite);
  const rest = filtered.filter((g) => !g.favorite);
  const selected = games.find((g) => g.id === selectedGameId) ?? games[0];
  const mode = theme === "hearth-dark" ? libraryView : "pane";

  const renderGlassDuskHome = () => {
    const heroGame = selected;
    const totalHours = Math.round(games.reduce((a, g) => a + g.playtimeSeconds / 3600, 0));
    const installed = games.filter((g) => g.installed);
    const totalGb = Math.round(installed.reduce((a, g) => a + g.sizeBytes, 0) / 1_000_000_000);
    const topSegs = [...games].sort((a, b) => b.playtimeSeconds - a.playtimeSeconds).slice(0, 6);
    const topHours = Math.round(topSegs.reduce((a, g) => a + g.playtimeSeconds / 3600, 0));
    const achPct = Math.round((heroGame.achievementsUnlocked / Math.max(1, heroGame.achievementsTotal)) * 100);
    const running = Boolean(runningIds[heroGame.id]);

    return (
      <div className="detail-pane">
        <div className="gd-home-pad">
          <div className="gd-greet-row anim-in" style={{ ["--stagger" as string]: 0 }}>
            <div>
              <div className="gd-greet-small">Good evening,</div>
              <h1 className="gd-greet-name">Atlas</h1>
            </div>
            <div className="gd-stats">
              <div className="gd-stat">
                <span className="gd-stat-k">Games</span>
                <span className="gd-stat-v">{games.length}</span>
                <span className="gd-stat-sub">{installed.length} installed</span>
              </div>
              <div className="gd-stat">
                <span className="gd-stat-k">Hours Played</span>
                <span className="gd-stat-v">{totalHours}</span>
                <span className="gd-stat-sub">in {games.length} games</span>
              </div>
              <div className="gd-stat">
                <span className="gd-stat-k">On Disk, GB</span>
                <span className="gd-stat-v">{totalGb}</span>
                <span className="gd-stat-sub">{installed.length} local installs</span>
              </div>
            </div>
          </div>

          <div className="gd-seg-wrap anim-in" style={{ ["--stagger" as string]: 1 }}>
            <div className="gd-seg-bar">
              {topSegs.map((g) => (
                <div
                  key={g.id}
                  className="gd-seg"
                  style={{ flex: Math.max(1, g.playtimeSeconds), background: g.palette.accent }}
                  title={`${g.title} (${(g.playtimeSeconds / 3600).toFixed(1)} h)`}
                />
              ))}
            </div>
            <span className="gd-seg-cap">
              {topHours} h in top {topSegs.length} · {totalHours} h across {games.length} games
            </span>
          </div>

          <div className="gd-continue anim-in" style={{ ["--stagger" as string]: 2 }} onClick={() => openGame(heroGame.id)}>
            {heroGame.heroUrl && <img className="bg" src={heroGame.heroUrl} alt={heroGame.title} />}
            <div className="gd-continue-scrim" />
            <div className="gd-continue-body">
              <span className="gd-eyebrow">Continue</span>
              {heroGame.logoUrl ? (
                <img className="gd-continue-logo" src={heroGame.logoUrl} alt={heroGame.title} />
              ) : (
                <h2 style={{ margin: 0, fontSize: 28 }}>{heroGame.title}</h2>
              )}
              <span className="gd-continue-meta">
                {heroGame.lastPlayedLabel} · {(heroGame.playtimeSeconds / 3600).toFixed(1)} h played
              </span>
              <div className="gd-continue-ach">
                <div className="gd-continue-ach-bar">
                  <div className="gd-continue-ach-fill" style={{ width: `${achPct}%` }} />
                </div>
                <span>
                  {heroGame.achievementsUnlocked} of {heroGame.achievementsTotal} achievements
                </span>
              </div>
              <button
                className="gd-pill-play"
                onClick={(e) => {
                  e.stopPropagation();
                  toggleRun(heroGame.id);
                }}
              >
                {running ? <Square size={12} fill="currentColor" /> : <Play size={13} fill="currentColor" />}
                {running ? "Stop" : "Play"}
              </button>
            </div>
          </div>

          <section className="anim-in" style={{ ["--stagger" as string]: 3 }}>
            <div className="sec-head" style={{ marginBottom: 10 }}>
              <span className="gd-eyebrow">Recently Played</span>
            </div>
            <div className="gd-recent-strip">
              {games.slice(0, 8).map((g, i) => (
                <div key={g.id} className="gd-recent-item">
                  <PosterCard game={g} stagger={i} />
                  <span className="gd-recent-date">{g.lastPlayedLabel}</span>
                </div>
              ))}
            </div>
          </section>

          <section className="anim-in" style={{ ["--stagger" as string]: 4 }}>
            <div className="sec-head" style={{ marginBottom: 10 }}>
              <span className="gd-eyebrow">Installed · {installed.length} Games</span>
            </div>
            <div className="wide-row">
              {installed.slice(0, 4).map((g, i) => (
                <button
                  key={g.id}
                  className="wide-card tilt-card anim-in"
                  style={{ ["--stagger" as string]: i }}
                  onClick={() => openGame(g.id)}
                >
                  <div className="tilt-glare" />
                  {g.headerUrl ? (
                    <img src={g.headerUrl} alt={g.title} loading="lazy" />
                  ) : (
                    <div style={{ width: "100%", height: "100%", background: "var(--bg-elevated)" }} />
                  )}
                  <div className="wide-overlay">
                    <span className="wide-name">{g.title}</span>
                    <span className="wide-sub">
                      {g.sizeLabel} · {(g.playtimeSeconds / 3600).toFixed(1)} h
                    </span>
                  </div>
                </button>
              ))}
            </div>
          </section>
        </div>
      </div>
    );
  };

  const renderSteamHome = () => (
    <div className="detail-pane">
      <div className="content-pad">
        <section className="anim-in">
          <div className="sec-head"><h2 className="sec-title">Recent Games</h2></div>
          <div className="wide-row">
            {games.filter((g) => g.installed).slice(0, 4).map((g, i) => (
              <button key={g.id} className="wide-card tilt-card anim-in" style={{ ["--stagger" as string]: i }} onClick={() => openGame(g.id)}>
                <div className="tilt-glare" />
                {g.headerUrl ? (
                  <img src={g.headerUrl} alt={g.title} />
                ) : (
                  <div style={{ width: "100%", height: "100%", background: "var(--bg-elevated)" }} />
                )}
                <div className="wide-overlay">
                  <span className="wide-name">{g.title}</span>
                  <span className="wide-sub">{g.lastPlayedLabel} · {(g.playtimeSeconds / 3600).toFixed(1)} hrs</span>
                </div>
              </button>
            ))}
          </div>
        </section>
        <section className="anim-in" style={{ ["--stagger" as string]: 2 }}>
          <div className="sec-head"><h2 className="sec-title">All Games <span className="sec-count">{games.length}</span></h2></div>
          <div className="poster-grid">{games.map((g, i) => <PosterCard key={g.id} game={g} stagger={i} />)}</div>
        </section>
      </div>
    </div>
  );

  const renderDetail = (g: Game) => {
    const running = Boolean(runningIds[g.id]);
    const ctaState = running ? "stop" : g.installed ? "play" : "install";
    const achPct = Math.round((g.achievementsUnlocked / Math.max(1, g.achievementsTotal)) * 100);
    return (
      <div className="detail-pane">
        <section data-slot="game-hero">
          {g.heroUrl ? (
            <img className="hero-img" src={g.heroUrl} alt={g.title} />
          ) : (
            <div className="hero-img" style={{ background: "linear-gradient(135deg, var(--bg-surface), var(--bg-elevated))" }} />
          )}
          <div className="detail-hero-scrim" />
          <div data-slot="game-hero-logo">
            {g.logoUrl ? (
              <img src={g.logoUrl} alt={g.title} />
            ) : (
              <h1 style={{ margin: 0, fontSize: 34, fontWeight: 700, letterSpacing: "-0.02em" }}>{g.title}</h1>
            )}
          </div>
        </section>

        <section data-slot="game-action-bar">
          <button
            data-slot="game-play-cta"
            data-state={ctaState}
            onClick={() => {
              if (!g.installed) {
                setDlTarget({
                  title: g.title,
                  steamAppId: g.steamAppId,
                  coverUrl: g.coverUrl,
                  summary: g.summary,
                });
              } else {
                toggleRun(g.id);
              }
            }}
          >
            {running ? <Square size={14} fill="currentColor" /> : g.installed ? <Play size={15} fill="currentColor" /> : <Download size={15} />}
            <span>{running ? "Stop" : g.installed ? "Play" : "Download Options"}</span>
          </button>

          <div className="meta-stat">
            <Calendar size={15} />
            <div className="meta-stat-text">
              <span className="meta-k">Last Played</span>
              <span className="meta-v">{g.lastPlayedLabel}</span>
            </div>
          </div>
          <div className="meta-stat">
            <Clock size={15} />
            <div className="meta-stat-text">
              <span className="meta-k">Play Time</span>
              <span className="meta-v">{(g.playtimeSeconds / 3600).toFixed(1)} hours</span>
            </div>
          </div>
          <div className="meta-stat">
            <Trophy size={15} />
            <div className="meta-stat-text">
              <span className="meta-k">Achievements</span>
              <span className="meta-v">{g.achievementsUnlocked}/{g.achievementsTotal}</span>
              <div className="ach-mini-bar"><div className="ach-mini-fill" style={{ width: `${achPct}%` }} /></div>
            </div>
          </div>

          <div className="action-tools">
            <button className="sq-btn" title="Properties" onClick={() => setPropsGame(g)}>
              <Settings size={15} />
            </button>
            <button className="sq-btn" title="Game Info" onClick={() => showToast(`${g.developer} · ${g.protonTier}`)}>
              <Info size={15} />
            </button>
            <button className={`sq-btn ${g.favorite ? "fav" : ""}`} title="Favorite" onClick={() => void toggleFavorite(g.id)}>
              <Star size={15} fill={g.favorite ? "currentColor" : "none"} />
            </button>
          </div>
        </section>

        <div className="sub-links">
          <button
            onClick={() =>
              setDlTarget({
                title: g.title,
                steamAppId: g.steamAppId,
                coverUrl: g.coverUrl,
                summary: g.summary,
              })
            }
          >
            Download Options
          </button>
          <button onClick={() => void refreshGameMetadata(g.id)}>Refresh Metadata</button>
          <button
            onClick={() => void cacheGameArtwork(g.id).catch((err) => showToast(String(err)))}
            style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
          >
            <ImageIcon size={12} /> Cache Art Offline
          </button>
          <button onClick={() => setPropsGame(g)}>Launch Properties</button>
        </div>

        <div className="detail-cols">
          <div className="col-stack">
            <div className="surface-block anim-in" style={{ ["--stagger" as string]: 1 }}>
              <h3 className="block-title">Activity &amp; Overview</h3>
              <p style={{ margin: 0, color: "var(--fg-2)", lineHeight: 1.6 }}>
                {liveDetails[g.id]?.summary || g.summary}
              </p>
            </div>

            {((g.screenshots?.length ?? 0) > 0 || (liveDetails[g.id]?.screenshots?.length ?? 0) > 0) && (
              <div className="surface-block anim-in" style={{ ["--stagger" as string]: 2 }}>
                <ScreenshotGallery
                  screenshots={liveDetails[g.id]?.screenshots?.length ? liveDetails[g.id].screenshots : g.screenshots}
                  title={g.title}
                />
              </div>
            )}

            {(g.steamAppId || liveDetails[g.id]) && (
              <div className="surface-block anim-in" style={{ ["--stagger" as string]: 3 }}>
                <h3 className="block-title">SteamCMD PICS &amp; Store Info</h3>
                <SteamPicsStrip
                  steamAppId={g.steamAppId}
                  reviewPercentage={liveDetails[g.id]?.reviewPercentage ?? g.reviewPercentage}
                  recommendations={liveDetails[g.id]?.recommendations}
                  metascore={liveDetails[g.id]?.metascore ?? g.metacriticScore}
                  steamDeckCategory={liveDetails[g.id]?.steamDeckCategory ?? g.steamDeckCategory}
                  protonTier={liveDetails[g.id]?.protonTier ?? g.protonTier}
                  platforms={liveDetails[g.id]?.platforms?.length ? liveDetails[g.id].platforms : g.platforms}
                  buildId={liveDetails[g.id]?.buildId ?? g.buildId}
                  installDir={liveDetails[g.id]?.installDir}
                  depotSizeBytes={liveDetails[g.id]?.depotSizeBytes}
                  achievementsTotal={liveDetails[g.id]?.achievementsTotal ?? g.achievementsTotal}
                  publisher={liveDetails[g.id]?.publisher}
                  launchExecutables={liveDetails[g.id]?.launchExecutables}
                />
              </div>
            )}
          </div>
          <div className="col-stack">
            <div className="surface-block anim-in" style={{ ["--stagger" as string]: 2 }}>
              <h3 className="block-title"><span>Achievements</span><span style={{ color: "var(--fg-3)" }}>{achPct}%</span></h3>
              <div className="dl-bar"><div className="dl-fill" style={{ width: `${achPct}%` }} /></div>
            </div>
            <div className="surface-block anim-in" style={{ ["--stagger" as string]: 3 }} data-slot="plugin-slot">
              <h3 className="block-title"><span>HowLongToBeat</span></h3>
              <div className="hltb-strip">
                <div className="hltb-box"><strong>{g.hltbMain}</strong><span>Main</span></div>
                <div className="hltb-box"><strong>{g.hltbExtras}</strong><span>+ Extras</span></div>
                <div className="hltb-box"><strong>{g.hltbComplete}</strong><span>100%</span></div>
              </div>
            </div>
            <div className="surface-block anim-in" style={{ ["--stagger" as string]: 4 }}>
              <h3 className="block-title">Details</h3>
              <div className="kv-row"><span>Developer</span><span>{g.developer}</span></div>
              <div className="kv-row"><span>Released</span><span>{g.releaseYear ?? "-"}</span></div>
              <div className="kv-row"><span>Disk Usage</span><span className="mono">{g.installed ? g.sizeLabel : "Not installed"}</span></div>
              <div className="kv-row"><span>Runner</span><span>{g.protonTier}</span></div>
            </div>
          </div>
        </div>
      </div>
    );
  };

  const renderRow = (g: Game) => (
    <button
      key={g.id}
      data-slot="library-row"
      data-installed={g.installed}
      data-running={Boolean(runningIds[g.id])}
      data-state={!libraryHome && selectedGameId === g.id ? "selected" : "idle"}
      onClick={() => openGame(g.id)}
    >
      {g.coverUrl ? (
        <img className="sb-ico" src={g.coverUrl} alt="" loading="lazy" />
      ) : (
        <span className="sb-ico" style={{ display: "inline-flex", alignItems: "center", justifyContent: "center", background: "var(--bg-elevated)", fontSize: 10 }}>
          {g.title.slice(0, 1).toUpperCase()}
        </span>
      )}
      <span className="sb-title">{g.title}</span>
      {runningIds[g.id] && <span className="run-dot" />}
    </button>
  );

  return (
    <>
      <div className="lib-toolbar">
        <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
          <strong style={{ fontSize: 15 }}>Library</strong>
          <div className="filter-strip">
            <button className={`chip ${sbMode === "all" ? "active" : ""}`} onClick={() => setSbMode("all")}>All ({games.length})</button>
            <button className={`chip ${sbMode === "installed" ? "active" : ""}`} onClick={() => setSbMode("installed")}>Installed</button>
            <button className={`chip ${sbMode === "favorites" ? "active" : ""}`} onClick={() => setSbMode("favorites")}>Favorites</button>
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          {ipc.isDesktopRuntime() && (
            <>
              <button
                className="btn-subtle"
                style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 11.5, padding: "5px 9px" }}
                onClick={() => void handleAddLocalExe()}
              >
                <Plus size={13} /> Add Game
              </button>
              <button
                className="btn-subtle"
                style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 11.5, padding: "5px 9px" }}
                onClick={() => void handleScanCustomFolder()}
              >
                <FolderPlus size={13} /> Scan Folder
              </button>
            </>
          )}
          <div data-slot="view-switcher">
            <button className={`vs-btn ${libraryView === "pane" ? "active" : ""}`} onClick={() => setLibraryView("pane")}>2-Pane</button>
            <button className={`vs-btn ${libraryView === "grid" ? "active" : ""}`} onClick={() => setLibraryView("grid")}>Cover Grid</button>
            <button className={`vs-btn ${libraryView === "list" ? "active" : ""}`} onClick={() => setLibraryView("list")}>List</button>
          </div>
        </div>
      </div>

      {mode === "grid" ? (
        <div className="scroll-area"><div className="content-pad"><div className="poster-grid">{filtered.map((g, i) => <PosterCard key={g.id} game={g} stagger={i} />)}</div></div></div>
      ) : mode === "list" ? (
        <div className="scroll-area"><div className="content-pad">
          <table className="list-table anim-in">
            <thead><tr><th>Game</th><th>Source</th><th>Compatibility</th><th>Size</th><th>Play Time</th><th>Last Played</th></tr></thead>
            <tbody>
              {filtered.map((g) => (
                <tr key={g.id} onClick={() => openGame(g.id)}>
                  <td style={{ color: "var(--fg-1)", fontWeight: 600, display: "flex", alignItems: "center", gap: 10 }}>
                    {g.coverUrl && <img className="sb-ico" style={{ width: 22, height: 22 }} src={g.coverUrl} alt="" />}{g.title}
                  </td>
                  <td>{g.origin}</td><td>{g.protonTier}</td>
                  <td className="mono">{g.installed ? g.sizeLabel : "-"}</td>
                  <td className="mono">{(g.playtimeSeconds / 3600).toFixed(1)}h</td>
                  <td>{g.lastPlayedLabel}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div></div>
      ) : (
        <div className="lib-split">
          <aside data-slot="library-sidebar">
            <div className="sb-head">
              <div className="sb-home-bar">
                <button className={`sb-home-btn ${libraryHome ? "active" : ""}`} onClick={() => setLibraryHome(true)}>
                  <Home size={14} /> Home
                </button>
                <button
                  className={`sb-grid-btn ${sbMode === "favorites" ? "active" : ""}`}
                  title="Favorites"
                  onClick={() => {
                    setLibraryHome(true);
                    setSbMode((m) => (m === "favorites" ? "all" : "favorites"));
                  }}
                >
                  <LayoutGrid size={14} />
                </button>
              </div>
              <select className="sb-select" value={sbMode} onChange={(e) => setSbMode(e.target.value as "all" | "installed" | "favorites")}>
                <option value="all">All Games ({games.length})</option>
                <option value="installed">Ready to Play ({games.filter((g) => g.installed).length})</option>
                <option value="favorites">Favorites ({games.filter((g) => g.favorite).length})</option>
              </select>
              <div className="sb-search">
                <Search size={13} />
                <input value={sbQuery} onChange={(e) => setSbQuery(e.target.value)} placeholder="Search by Name" />
              </div>
            </div>
            <div className="sb-rows">
              {favs.length > 0 && (<><div data-slot="library-group"><span>Favorites</span><span>{favs.length}</span></div>{favs.map(renderRow)}</>)}
              {rest.length > 0 && (<><div data-slot="library-group"><span>Games</span><span>{rest.length}</span></div>{rest.map(renderRow)}</>)}
            </div>
          </aside>
          {libraryHome ? (theme === "glass-dusk" ? renderGlassDuskHome() : renderSteamHome()) : renderDetail(selected)}
        </div>
      )}
      <GamePropertiesModal game={propsGame} onClose={() => setPropsGame(null)} />
      <DownloadOptionsModal target={dlTarget} onClose={() => setDlTarget(null)} />
    </>
  );
};
