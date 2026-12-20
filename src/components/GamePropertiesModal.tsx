import React, { useEffect, useState } from "react";
import { FolderOpen, X } from "lucide-react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { Game } from "../types";

interface Props {
  game: Game | null;
  onClose: () => void;
}

export const GamePropertiesModal: React.FC<Props> = ({ game, onClose }) => {
  const showToast = useLauncherStore((s) => s.showToast);
  const safeUninstall = useLauncherStore((s) => s.safeUninstall);
  const [exePath, setExePath] = useState("");
  const [launchArgs, setLaunchArgs] = useState("");
  const [runner, setRunner] = useState("auto");
  const [boostOnLaunch, setBoostOnLaunch] = useState(true);

  useEffect(() => {
    if (!game) return;
    void ipc.getGameLaunchConfig(game.id).then((cfg) => {
      setExePath(cfg.executablePath);
      setLaunchArgs(cfg.launchArgs);
      setRunner(cfg.runner || "auto");
      setBoostOnLaunch(cfg.boostEnabled);
    });
  }, [game]);

  if (!game) return null;

  const persistConfig = async () => {
    await ipc.saveGameLaunchConfig({
      gameId: game.id,
      executablePath: exePath.trim(),
      launchArgs: launchArgs.trim(),
      runner,
      boostEnabled: boostOnLaunch,
    });
  };

  const browseExecutable = async () => {
    const picked = await ipc.pickFile({
      title: `Select executable for ${game.title}`,
      filters: [{ name: "Executables", extensions: ["exe", "sh", "x86_64", "AppImage", "bin"] }],
    });
    if (picked) setExePath(picked);
  };

  return (
    <div
      className="cmd-backdrop open"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="cmd-modal" role="dialog" aria-label={`Properties for ${game.title}`} style={{ width: 560, maxWidth: "92vw" }}>
        <div className="ed-head">
          <strong style={{ fontSize: 14 }}>Properties · {game.title}</strong>
          <button className="win-btn" onClick={onClose} title="Close">
            <X size={14} />
          </button>
        </div>

        <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="kv-row" style={{ gap: 8 }}>
            <span>Custom Executable</span>
            <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <input
                value={exePath}
                onChange={(e) => setExePath(e.target.value)}
                placeholder={`Auto-detected (${game.origin})`}
                style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 225, fontSize: 12 }}
              />
              {ipc.isDesktopRuntime() && (
                <button
                  className="btn-subtle"
                  style={{ display: "inline-flex", alignItems: "center", gap: 4, padding: "5px 8px", fontSize: 11.5 }}
                  onClick={() => void browseExecutable()}
                  title="Browse for game executable"
                >
                  <FolderOpen size={13} /> Browse
                </button>
              )}
            </div>
          </div>
          <div className="kv-row">
            <span>Launch Arguments</span>
            <input
              value={launchArgs}
              onChange={(e) => setLaunchArgs(e.target.value)}
              placeholder="e.g. -vulkan -skipintro"
              style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 260, fontSize: 12 }}
            />
          </div>
          <div className="kv-row">
            <span>Compatibility Runner</span>
            <select value={runner} onChange={(e) => setRunner(e.target.value)}>
              <option value="auto">Auto ({game.protonTier})</option>
              <option value="native">Native OS Executable</option>
              <option value="umu-proton">GE-Proton 9-22 (umu-run)</option>
              <option value="wine">System Wine</option>
            </select>
          </div>
          <div className="kv-row">
            <span>Engage Game Boost on Launch</span>
            <select value={String(boostOnLaunch)} onChange={(e) => setBoostOnLaunch(e.target.value === "true")}>
              <option value="true">Enabled (P-core priority, skips anti-cheat)</option>
              <option value="false">Disabled</option>
            </select>
          </div>

          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: 8 }}>
            <button
              className="btn-subtle"
              style={{ color: "#ff9b9b", borderColor: "rgba(222,86,86,0.4)" }}
              onClick={async () => {
                try {
                  await safeUninstall(game.id);
                  onClose();
                } catch (e) {
                  showToast(String(e));
                }
              }}
            >
              Safe Uninstall
            </button>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="btn-subtle" onClick={onClose}>Cancel</button>
              {exePath.trim() && (
                <button
                  className="btn-subtle"
                  onClick={async () => {
                    try {
                      await persistConfig();
                      const args = launchArgs.trim() ? launchArgs.trim().split(/\s+/) : [];
                      const pid = await ipc.launchGameProcess({
                        gameId: game.id,
                        executable: exePath.trim(),
                        args,
                        runner,
                        boost: boostOnLaunch,
                      });
                      showToast(`Spawned ${game.title} (PID ${pid}) with Game Boost ${boostOnLaunch ? "ON" : "OFF"}`);
                      onClose();
                    } catch (e) {
                      showToast(String(e));
                    }
                  }}
                >
                  Launch Now
                </button>
              )}
              <button
                className="btn-accent"
                onClick={async () => {
                  try {
                    await persistConfig();
                    showToast(`Saved launch properties for ${game.title} to SQLite`);
                    onClose();
                  } catch (e) {
                    showToast(String(e));
                  }
                }}
              >
                Save Changes
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
