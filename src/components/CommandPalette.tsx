import React, { useEffect, useRef, useState } from "react";
import { Search } from "lucide-react";
import { useLauncherStore } from "../stores/useLauncherStore";

export const CommandPalette: React.FC = () => {
  const open = useLauncherStore((s) => s.cmdOpen);
  const setOpen = useLauncherStore((s) => s.setCmdOpen);
  const games = useLauncherStore((s) => s.games);
  const openGame = useLauncherStore((s) => s.openGame);
  const updateSettings = useLauncherStore((s) => s.updateSettings);
  const setDrawerOpen = useLauncherStore((s) => s.setDrawerOpen);
  const setBpOpen = useLauncherStore((s) => s.setBpOpen);

  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setTimeout(() => inputRef.current?.focus(), 30);
    }
  }, [open]);

  const q = query.toLowerCase();
  const matchedGames = games.filter((g) => !q || g.title.toLowerCase().includes(q)).slice(0, 6);

  const actions = [
    { label: "Switch Theme: Glass Dusk (Default)", run: () => void updateSettings({ activeTheme: "glass-dusk" }) },
    { label: "Switch Theme: Steam Classic", run: () => void updateSettings({ activeTheme: "steam-classic" }) },
    { label: "Switch Theme: Hearth Dark", run: () => void updateSettings({ activeTheme: "hearth-dark" }) },
    { label: "Open Theme Studio", run: () => setDrawerOpen(true) },
    { label: "Enter Big Picture Mode", run: () => setBpOpen(true) },
  ].filter((a) => !q || a.label.toLowerCase().includes(q));

  return (
    <div
      className={`cmd-backdrop ${open ? "open" : ""}`}
      onClick={(e) => {
        if (e.target === e.currentTarget) setOpen(false);
      }}
    >
      <div className="cmd-modal" role="dialog" aria-label="Quick Switcher">
        <div className="cmd-input-row">
          <Search size={15} />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search games, switch theme, open Big Picture..."
          />
          <kbd style={{ fontFamily: "var(--font-mono)", fontSize: 10, color: "var(--fg-3)" }}>ESC</kbd>
        </div>
        <div className="cmd-results">
          {matchedGames.map((g) => (
            <button
              key={g.id}
              className="cmd-item"
              onClick={() => {
                openGame(g.id);
                setOpen(false);
              }}
            >
              <img src={g.coverUrl} alt="" />
              <span>{g.title}</span>
              <span style={{ marginLeft: "auto", fontSize: 11, color: "var(--fg-3)" }}>
                {Math.round(g.playtimeSeconds / 3600)}h
              </span>
            </button>
          ))}
          {actions.map((a) => (
            <button
              key={a.label}
              className="cmd-item"
              onClick={() => {
                a.run();
                setOpen(false);
              }}
            >
              <span>{a.label}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
