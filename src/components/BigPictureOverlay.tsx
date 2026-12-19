import React, { useEffect, useState } from "react";
import { useLauncherStore } from "../stores/useLauncherStore";

export const BigPictureOverlay: React.FC = () => {
  const open = useLauncherStore((s) => s.bpOpen);
  const setOpen = useLauncherStore((s) => s.setBpOpen);
  const games = useLauncherStore((s) => s.games);
  const openGame = useLauncherStore((s) => s.openGame);
  const [idx, setIdx] = useState(0);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
      else if (e.key === "ArrowRight") setIdx((i) => (i + 1) % games.length);
      else if (e.key === "ArrowLeft") setIdx((i) => (i - 1 + games.length) % games.length);
      else if (e.key === "ArrowDown") setIdx((i) => Math.min(games.length - 1, i + 6));
      else if (e.key === "ArrowUp") setIdx((i) => Math.max(0, i - 6));
      else if (e.key === "Enter" && games[idx]) {
        openGame(games[idx].id);
        setOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, games, idx, openGame, setOpen]);

  return (
    <div className={`bp-view ${open ? "open" : ""}`}>
      <div className="bp-top">
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <span className="brand-dot" style={{ width: 26, height: 26 }}>A</span>
          <strong style={{ fontSize: 19 }}>Big Picture Library</strong>
        </div>
        <button className="btn-subtle" onClick={() => setOpen(false)}>Exit Big Picture (Esc)</button>
      </div>
      <div className="bp-content">
        <div className="bp-posters">
          {games.map((g, i) => (
            <div
              key={g.id}
              className={`bp-tile ${i === idx ? "focused" : ""}`}
              onClick={() => {
                openGame(g.id);
                setOpen(false);
              }}
            >
              <img src={g.coverUrl} alt={g.title} />
            </div>
          ))}
        </div>
      </div>
      <div className="bp-foot">
        <span><span className="pad-key">A</span> Play / Details</span>
        <span><span className="pad-key">B</span> Back</span>
        <span style={{ marginLeft: "auto", color: "var(--fg-3)" }}>Arrow keys + Enter</span>
      </div>
    </div>
  );
};
