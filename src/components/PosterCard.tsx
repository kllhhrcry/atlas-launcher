import React from "react";
import { Play, Square } from "lucide-react";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { Game } from "../types";

interface Props {
  game: Game;
  stagger?: number;
}

export const PosterCard: React.FC<Props> = ({ game, stagger = 0 }) => {
  const perf = useLauncherStore((s) => s.settings.perfTier);
  const running = useLauncherStore((s) => Boolean(s.runningIds[game.id]));
  const openGame = useLauncherStore((s) => s.openGame);
  const toggleRun = useLauncherStore((s) => s.toggleRun);

  const onMouseMove = (e: React.MouseEvent<HTMLButtonElement>) => {
    if (perf !== "full") return;
    const el = e.currentTarget;
    const r = el.getBoundingClientRect();
    const px = (e.clientX - r.left) / r.width;
    const py = (e.clientY - r.top) / r.height;
    const rx = (0.5 - py) * 11;
    const ry = (px - 0.5) * 13;
    el.style.transform = `perspective(850px) rotateX(${rx.toFixed(2)}deg) rotateY(${ry.toFixed(2)}deg) scale3d(1.03, 1.03, 1.03)`;
    el.style.setProperty("--gx", `${(px * 100).toFixed(1)}%`);
    el.style.setProperty("--gy", `${(py * 100).toFixed(1)}%`);
  };

  const onMouseLeave = (e: React.MouseEvent<HTMLButtonElement>) => {
    e.currentTarget.style.transform = "";
  };

  const hours = (game.playtimeSeconds / 3600).toFixed(1);

  return (
    <button
      className="tilt-card anim-in"
      style={{ ["--stagger" as string]: Math.min(stagger, 10) }}
      data-slot="game-card"
      data-running={running}
      onMouseMove={onMouseMove}
      onMouseLeave={onMouseLeave}
      onClick={() => openGame(game.id)}
    >
      <div className="tilt-glare" />
      <img src={game.coverUrl} alt={game.title} loading="lazy" />
      {running && (
        <span className="poster-run-tag">
          <span className="run-dot" style={{ background: "#071409" }} /> Running
        </span>
      )}
      <div className="poster-hover">
        <span className="poster-title">{game.title}</span>
        <div className="poster-bottom">
          <span className="poster-hrs">{hours} hrs</span>
          <span
            className="poster-play-fab"
            title={running ? "Stop" : "Play"}
            onClick={(e) => {
              e.stopPropagation();
              toggleRun(game.id);
            }}
          >
            {running ? <Square size={12} fill="currentColor" /> : <Play size={13} fill="currentColor" />}
          </span>
        </div>
      </div>
    </button>
  );
};
