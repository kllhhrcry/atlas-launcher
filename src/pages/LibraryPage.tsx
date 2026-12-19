import React, { useState } from "react";
import { Calendar, Clock, Download, Home, Info, LayoutGrid, Play, Search, Settings, Square, Star, Trophy } from "lucide-react";
import { GamePropertiesModal } from "../components/GamePropertiesModal";
import { PosterCard } from "../components/PosterCard";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { Game } from "../types";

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
  const queueDownload = useLauncherStore((s) => s.queueDownload);
  const refreshGameMetadata = useLauncherStore((s) => s.refreshGameMetadata);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const showToast = useLauncherStore((s) => s.showToast);

  const [sbMode, setSbMode] = useState<"all" | "installed" | "favorites">("all");
  const [sbQuery, setSbQuery] = useState("");
  const [propsGame, setPropsGame] = useState<Game | null>(null);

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
                <span className="gd-stat-sub">≈ {Math.max(1, Math.round(totalGb / 12))} films</span>
              </div>
            </div>
          </div>

          <div className="gd-seg-wrap anim-in" style={{ ["--stagger" as string]: 1 }}>
            <div className="gd-seg-bar">
              {topSegs.map((g) => (
                <div
                  key={g.id}
                  className="gd-seg"
                  style={{ flex: g.playtimeSeconds, background: g.palette.accent }}
                  title={`${g.title} (${(g.playtimeSeconds / 3600).toFixed(1)} h)`}
                />
              ))}
            </div>
            <span className="gd-seg-cap">
              {topHours} h in top 6 · {totalHours} h across {games.length} games
            </span>
          </div>

          <div className="gd-continue anim-in" style={{ ["--stagger" as string]: 2 }} onClick={() => openGame(heroGame.id)}>
            <img className="bg" src={heroGame.heroUrl} alt={heroGame.title} />
            <div className="gd-continue-scrim" />
            <div className="gd-continue-body">
              <span className="gd-eyebrow">Continue</span>
              <img className="gd-continue-logo" src={heroGame.logoUrl} alt={heroGame.title} />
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
                  <img src={g.headerUrl} alt={g.title} loading="lazy" />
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
                <img src={g.headerUrl} alt={g.title} />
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
          <img className="hero-img" src={g.heroUrl} alt={g.title} />
          <div className="detail-hero-scrim" />
          <div data-slot="game-hero-logo">
            <img src={g.logoUrl} alt={g.title} />
          </div>
        </section>

        <section data-slot="game-action-bar">
          <button
            data-slot="game-play-cta"
            data-state={ctaState}
            onClick={() => {
              if (!g.installed) void queueDownload(g.id, "HTTPS");
              else toggleRun(g.id);
            }}
          >
            {running ? <Square size={14} fill="currentColor" /> : g.installed ? <Play size={15} fill="currentColor" /> : <Download size={15} />}
            <span>{running ? "Stop" : g.installed ? "Play" : "Install"}</span>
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
          <button onClick={() => setRoute("sources")}>Source Page</button>
          <button onClick={() => void refreshGameMetadata(g.id)}>Refresh Metadata</button>
          <button onClick={() => showToast(`Compatibility: ${g.protonTier}`)}>Compatibility ({g.protonTier})</button>
          <button onClick={() => showToast("Opened install directory")}>Browse Local Files</button>
        </div>

        <div className="detail-cols">
          <div className="col-stack">
            <div className="surface-block anim-in" style={{ ["--stagger" as string]: 1 }}>
              <h3 className="block-title">Activity &amp; Overview</h3>
              <p style={{ margin: 0, color: "var(--fg-2)", lineHeight: 1.6 }}>{g.summary}</p>
            </div>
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
      <img className="sb-ico" src={g.coverUrl} alt="" loading="lazy" />
      <span className="sb-title">{g.title}</span>
      {runningIds[g.id] && <span className="run-dot" />}
    </button>
  );

  return (
    <>
      <div className="lib-toolbar">
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <strong style={{ fontSize: 15 }}>Library</strong>
          <div className="filter-strip">
            <button className={`chip ${sbMode === "all" ? "active" : ""}`} onClick={() => setSbMode("all")}>All ({games.length})</button>
            <button className={`chip ${sbMode === "installed" ? "active" : ""}`} onClick={() => setSbMode("installed")}>Installed</button>
            <button className={`chip ${sbMode === "favorites" ? "active" : ""}`} onClick={() => setSbMode("favorites")}>Favorites</button>
          </div>
        </div>
        <div data-slot="view-switcher">
          <button className={`vs-btn ${libraryView === "pane" ? "active" : ""}`} onClick={() => setLibraryView("pane")}>2-Pane</button>
          <button className={`vs-btn ${libraryView === "grid" ? "active" : ""}`} onClick={() => setLibraryView("grid")}>Cover Grid</button>
          <button className={`vs-btn ${libraryView === "list" ? "active" : ""}`} onClick={() => setLibraryView("list")}>List</button>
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
                    <img className="sb-ico" style={{ width: 22, height: 22 }} src={g.coverUrl} alt="" />{g.title}
                  </td>
                  <td>{g.origin}</td><td>{g.protonTier}</td>
                  <td className="mono">{g.installed ? g.sizeLabel : "—"}</td>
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
    </>
  );
};
