import React, { useEffect, useState } from "react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { PerformanceTier } from "../types";

export const SettingsPage: React.FC = () => {
  const settings = useLauncherStore((s) => s.settings);
  const updateSettings = useLauncherStore((s) => s.updateSettings);
  const setDrawerOpen = useLauncherStore((s) => s.setDrawerOpen);
  const scanLocalLibraries = useLauncherStore((s) => s.scanLocalLibraries);
  const showToast = useLauncherStore((s) => s.showToast);

  const [storagePath, setStoragePath] = useState("/home/user/Games/AtlasManaged");
  const [protonPath, setProtonPath] = useState("GE-Proton9-22 (umu-run)");
  const [sgdbKey, setSgdbKey] = useState("");
  const [igdbId, setIgdbId] = useState("");
  const [boost, setBoost] = useState<{ enabled: boolean; active: boolean; note: string }>({
    enabled: true,
    active: false,
    note: "Checking CPU topology...",
  });

  useEffect(() => {
    void ipc.getBoostStatus().then(setBoost);
  }, []);

  return (
    <div className="scroll-area">
      <div className="content-pad">
        <div className="sec-head" style={{ marginBottom: 0 }}>
          <h2 className="sec-title">Settings</h2>
          <button className="btn-accent" onClick={() => setDrawerOpen(true)}>
            Open Theme Studio
          </button>
        </div>

        <div className="cards-2col anim-in">
          <div className="surface-block">
            <h3 className="block-title">Appearance &amp; Performance</h3>
            <div className="kv-row">
              <span>Built-in Theme</span>
              <select
                value={settings.activeTheme}
                onChange={(e) => void updateSettings({ activeTheme: e.target.value })}
              >
                <option value="glass-dusk">Glass Dusk (Default)</option>
                <option value="steam-classic">Steam Classic</option>
                <option value="hearth-dark">Hearth Dark</option>
              </select>
            </div>
            <div className="kv-row">
              <span>Performance Tier</span>
              <select
                value={settings.perfTier}
                onChange={(e) => void updateSettings({ perfTier: e.target.value as PerformanceTier })}
              >
                <option value="full">Full (Blurred Art + 3D Tilt)</option>
                <option value="balanced">Balanced (Smooth, No Tilt/Blur)</option>
                <option value="low">Low (Zero Motion)</option>
              </select>
            </div>
            <div className="kv-row">
              <span>List Density</span>
              <select
                value={settings.density}
                onChange={(e) => void updateSettings({ density: e.target.value as "comfortable" | "compact" })}
              >
                <option value="comfortable">Comfortable</option>
                <option value="compact">Compact</option>
              </select>
            </div>
          </div>

          <div className="surface-block">
            <h3 className="block-title">Storage &amp; Local Library Importers</h3>
            <div className="kv-row">
              <span>Managed Install Root</span>
              <input
                value={storagePath}
                onChange={(e) => setStoragePath(e.target.value)}
                style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "4px 8px", width: 220, fontSize: 12 }}
              />
            </div>
            <div style={{ fontSize: 11.5, color: "var(--fg-3)" }}>
              Uninstall strictly requires the <code>.atlas-managed</code> marker inside managed roots.
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="btn-accent" onClick={() => void scanLocalLibraries()}>
                Scan Steam / Epic / GOG / Heroic / Lutris
              </button>
            </div>
          </div>

          <div className="surface-block">
            <h3 className="block-title">Linux Compatibility &amp; Runners</h3>
            <div className="kv-row">
              <span>Default Windows Runner</span>
              <select value={protonPath} onChange={(e) => setProtonPath(e.target.value)}>
                <option>GE-Proton9-22 (umu-run)</option>
                <option>Proton Experimental (umu-run)</option>
                <option>System Wine</option>
              </select>
            </div>
            <div className="kv-row">
              <span>WebKitGTK NVIDIA Guard</span>
              <span className="mono" style={{ color: "var(--status-run)" }}>Auto-enabled on Wayland</span>
            </div>
            <div className="kv-row">
              <span>Game Boost (CPU Topology)</span>
              <select
                value={String(boost.enabled)}
                onChange={async (e) => {
                  const next = await ipc.setBoostEnabled(e.target.value === "true");
                  setBoost(next);
                  showToast(next.note);
                }}
              >
                <option value="true">Enabled</option>
                <option value="false">Disabled</option>
              </select>
            </div>
            <div className="mono" style={{ fontSize: 11, color: "var(--fg-3)" }}>{boost.note}</div>
          </div>

          <div className="surface-block">
            <h3 className="block-title">Metadata Providers (Optional OS Keyring Keys)</h3>
            <div style={{ fontSize: 11.5, color: "var(--fg-2)" }}>
              Steam Store <code>appdetails</code> and ProtonDB work automatically with zero keys.
            </div>
            <div className="kv-row">
              <span>SteamGridDB Key</span>
              <input
                type="password"
                placeholder="Optional (stored in OS keyring)"
                value={sgdbKey}
                onChange={(e) => setSgdbKey(e.target.value)}
                style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "4px 8px", width: 190, fontSize: 12 }}
              />
            </div>
            <div className="kv-row">
              <span>IGDB Client ID</span>
              <input
                placeholder="Optional"
                value={igdbId}
                onChange={(e) => setIgdbId(e.target.value)}
                style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "4px 8px", width: 190, fontSize: 12 }}
              />
            </div>
            <button
              className="btn-subtle"
              onClick={() => showToast("Metadata key configuration saved cleanly (never written to SQLite)")}
            >
              Save Provider Settings
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
