import React, { useEffect, useState } from "react";
import { Play, Square } from "lucide-react";
import { PosterCard } from "../components/PosterCard";
import { useLauncherStore } from "../stores/useLauncherStore";

const HERO_IDS = ["hollow-knight", "cyberpunk", "elden-ring", "hades", "rdr2"];

export const HomePage: React.FC = () => {
  const games = useLauncherStore((s) => s.games);
  const runningIds = useLauncherStore((s) => s.runningIds);
  const perf = useLauncherStore((s) => s.settings.perfTier);
  const openGame = useLauncherStore((s) => s.openGame);
  const toggleRun = useLauncherStore((s) => s.toggleRun);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const [slideIdx, setSlideIdx] = useState(0);

  useEffect(() => {
    if (perf === "low") return;
    const t = setInterval(() => setSlideIdx((i) => (i + 1) % HERO_IDS.length), 7000);
    return () => clearInterval(t);
  }, [perf]);

  const byId = (id: string) => games.find((g) => g.id === id) ?? games[0];
  const feat = byId(HERO_IDS[slideIdx]);
  if (!feat) {
    return (
      <div className="scroll-area">
        <div className="content-pad">
          <div className="atlas-empty-box">
            <strong style={{ fontSize: 16 }}>No games in your library yet</strong>
            <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
              Open Library to scan installed PC games or add a local executable.
            </span>
            <button className="btn-accent" onClick={() => setRoute("library")}>Open Library Setup</button>
          </div>
        </div>
      </div>
    );
  }

  const stack = HERO_IDS.filter((id) => id !== feat.id).slice(0, 3).map(byId);
  const recent = ["celeste", "balatro", "stardew", "terraria"].map(byId);
  const running = Boolean(runningIds[feat.id]);

  return (
    <div className="scroll-area">
      <div className="content-pad">
        <div className="hero-split anim-in" style={{ ["--stagger" as string]: 0 }}>
          <div className="featured-hero" onClick={() => openGame(feat.id)}>
            <img className="hero-bg" src={feat.heroUrl} alt={feat.title} />
            <div className="featured-scrim" />
            <div className="featured-body">
              <img className="hero-logo-img" src={feat.logoUrl} alt={feat.title} />
              <p className="hero-desc">{feat.summary}</p>
              <div className="hero-cta-row">
                <button
                  className="btn-play-hero"
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleRun(feat.id);
                  }}
                >
                  {running ? <Square size={13} fill="currentColor" /> : <Play size={14} fill="currentColor" />}
                  {running ? "Stop" : "Play"}
                </button>
                <span style={{ fontSize: 12, color: "rgba(255,255,255,0.78)" }}>
                  {(feat.playtimeSeconds / 3600).toFixed(1)} hours played
                </span>
              </div>
            </div>
            <div className="hero-dots">
              {HERO_IDS.map((id, i) => (
                <button
                  key={id}
                  className={`hero-dot ${i === slideIdx ? "active" : ""}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    setSlideIdx(i);
                  }}
                  title={byId(id).title}
                />
              ))}
            </div>
          </div>

          <div className="recent-stack">
            {stack.map((g, i) => (
              <button
                key={g.id}
                className="stack-card anim-in"
                style={{ ["--stagger" as string]: i + 1 }}
                onClick={() => openGame(g.id)}
              >
                <img src={g.headerUrl} alt={g.title} />
                <div className="stack-scrim" />
                <div className="stack-info">
                  <span className="stack-title">{g.title}</span>
                  <span className="stack-meta">{g.lastPlayedLabel}</span>
                </div>
              </button>
            ))}
          </div>
        </div>

        <section className="anim-in" style={{ ["--stagger" as string]: 2 }}>
          <div className="sec-head">
            <h2 className="sec-title">Recently Played</h2>
            <button className="tb-btn" onClick={() => setRoute("library")}>Open full library</button>
          </div>
          <div className="wide-row">
            {recent.map((g, i) => (
              <button
                key={g.id}
                className="wide-card tilt-card anim-in"
                style={{ ["--stagger" as string]: i + 2 }}
                onClick={() => openGame(g.id)}
              >
                <div className="tilt-glare" />
                <img src={g.headerUrl} alt={g.title} loading="lazy" />
                <div className="wide-overlay">
                  <span className="wide-name">{g.title}</span>
                  <span className="wide-sub">
                    {(g.playtimeSeconds / 3600).toFixed(1)} hrs · {g.lastPlayedLabel}
                  </span>
                </div>
              </button>
            ))}
          </div>
        </section>

        <section className="anim-in" style={{ ["--stagger" as string]: 4 }}>
          <div className="sec-head">
            <h2 className="sec-title">
              All Games <span className="sec-count">{games.length}</span>
            </h2>
          </div>
          <div className="poster-grid">
            {games.map((g, i) => (
              <PosterCard key={g.id} game={g} stagger={i} />
            ))}
          </div>
        </section>
      </div>
    </div>
  );
};
