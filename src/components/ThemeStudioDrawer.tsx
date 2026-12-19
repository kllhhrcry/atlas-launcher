import React, { useEffect, useState } from "react";
import { X } from "lucide-react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { PerformanceTier } from "../types";

function hexRgb(hex: string): [number, number, number] {
  const s = hex.replace("#", "").trim();
  if (s.length !== 6) return [16, 19, 30];
  return [parseInt(s.slice(0, 2), 16), parseInt(s.slice(2, 4), 16), parseInt(s.slice(4, 6), 16)];
}

function contrastRatio(a: string, b: string): number {
  const lum = (rgb: [number, number, number]) => {
    const [r, g, bl] = rgb.map((v) => {
      const x = v / 255;
      return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const l1 = lum(hexRgb(a));
  const l2 = lum(hexRgb(b));
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

export const ThemeStudioDrawer: React.FC = () => {
  const open = useLauncherStore((s) => s.drawerOpen);
  const setOpen = useLauncherStore((s) => s.setDrawerOpen);
  const settings = useLauncherStore((s) => s.settings);
  const updateSettings = useLauncherStore((s) => s.updateSettings);

  const [tab, setTab] = useState<"options" | "tokens" | "css">("options");
  const [cssDraft, setCssDraft] = useState(settings.customCss);
  const [cssWarnings, setCssWarnings] = useState<string[]>([]);
  const [colors, setColors] = useState({ canvas: "#0b0d14", surface: "#10131e", accent: "#7ea6f2", fg: "#eef1f8" });

  useEffect(() => {
    setCssDraft(settings.customCss);
  }, [settings.customCss]);

  const handleCssChange = async (next: string) => {
    setCssDraft(next);
    const res = await ipc.sanitizeThemeCss(next);
    setCssWarnings(res.warnings);
    let styleTag = document.getElementById("atlas-custom-css");
    if (!styleTag) {
      styleTag = document.createElement("style");
      styleTag.id = "atlas-custom-css";
      document.head.appendChild(styleTag);
    }
    styleTag.textContent = res.css;
    await updateSettings({ customCss: next });
  };

  const setToken = (key: "--bg-canvas" | "--bg-surface" | "--accent" | "--fg-1", field: keyof typeof colors, val: string) => {
    document.documentElement.style.setProperty(key, val);
    setColors((c) => ({ ...c, [field]: val }));
  };

  const resetColors = () => {
    ["--bg-canvas", "--bg-surface", "--accent", "--fg-1"].forEach((k) => document.documentElement.style.removeProperty(k));
  };

  const rTxt = contrastRatio(colors.fg, colors.canvas);
  const rAcc = contrastRatio(colors.accent, colors.surface);

  return (
    <aside data-slot="theme-editor-drawer" data-state={open ? "open" : "closed"}>
      <div className="ed-head">
        <strong style={{ fontSize: 13.5 }}>Theme Studio</strong>
        <button className="win-btn" onClick={() => setOpen(false)} title="Close Theme Studio">
          <X size={14} />
        </button>
      </div>
      <div className="ed-tabs">
        <button className={`ed-tab ${tab === "options" ? "active" : ""}`} onClick={() => setTab("options")}>Options</button>
        <button className={`ed-tab ${tab === "tokens" ? "active" : ""}`} onClick={() => setTab("tokens")}>Colors</button>
        <button className={`ed-tab ${tab === "css" ? "active" : ""}`} onClick={() => setTab("css")}>Custom CSS</button>
      </div>
      <div className="ed-body">
        {tab === "options" && (
          <>
            <div className="surface-block">
              <h3 className="block-title">Appearance</h3>
              <div className="kv-row">
                <span>Active Theme</span>
                <select
                  value={settings.activeTheme}
                  onChange={(e) => {
                    resetColors();
                    void updateSettings({ activeTheme: e.target.value });
                  }}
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
                  <option value="full">Full (3D Tilt + Blurred Art)</option>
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

            {settings.activeTheme === "glass-dusk" && (
              <div className="surface-block">
                <h3 className="block-title">Glass Dusk Options</h3>
                <div className="kv-row">
                  <span>Accent Style</span>
                  <select
                    value={settings.glassDuskAccentMode}
                    onChange={(e) => void updateSettings({ glassDuskAccentMode: e.target.value as "two-tone" | "solid" })}
                  >
                    <option value="two-tone">Two-tone (From Art)</option>
                    <option value="solid">Solid</option>
                  </select>
                </div>
                <div className="kv-row">
                  <span>Sidebar Side</span>
                  <select
                    value={settings.glassDuskSidebar}
                    onChange={(e) => void updateSettings({ glassDuskSidebar: e.target.value as "right" | "left" })}
                  >
                    <option value="right">Right (Default)</option>
                    <option value="left">Left</option>
                  </select>
                </div>
                <div className="kv-row">
                  <span>Background</span>
                  <select
                    value={settings.glassDuskBackground}
                    onChange={(e) => void updateSettings({ glassDuskBackground: e.target.value as "art" | "midnight" })}
                  >
                    <option value="art">Game Art (Blurred)</option>
                    <option value="midnight">Midnight</option>
                  </select>
                </div>
                <div className="kv-row">
                  <span>Film Grain</span>
                  <select
                    value={String(settings.glassDuskGrain)}
                    onChange={(e) => void updateSettings({ glassDuskGrain: e.target.value === "true" })}
                  >
                    <option value="true">On</option>
                    <option value="false">Off</option>
                  </select>
                </div>
              </div>
            )}

            {settings.activeTheme === "steam-classic" && (
              <div className="surface-block">
                <h3 className="block-title">Steam Classic Options</h3>
                <div className="kv-row">
                  <span>Header Style</span>
                  <select
                    value={String(settings.steamCompactHeader)}
                    onChange={(e) => void updateSettings({ steamCompactHeader: e.target.value === "true" })}
                  >
                    <option value="false">Classic 2-Row</option>
                    <option value="true">Single-Row Compact</option>
                  </select>
                </div>
                <div className="kv-row">
                  <span>Tab Alignment</span>
                  <select
                    value={settings.steamNavAlign}
                    onChange={(e) => void updateSettings({ steamNavAlign: e.target.value as "left" | "center" })}
                  >
                    <option value="left">Left</option>
                    <option value="center">Centered</option>
                  </select>
                </div>
                <div className="kv-row">
                  <span>Sidebar Icons</span>
                  <select
                    value={String(settings.steamHideSidebarIcons)}
                    onChange={(e) => void updateSettings({ steamHideSidebarIcons: e.target.value === "true" })}
                  >
                    <option value="false">Visible</option>
                    <option value="true">Text Only</option>
                  </select>
                </div>
              </div>
            )}

            {settings.activeTheme === "hearth-dark" && (
              <div className="surface-block">
                <h3 className="block-title">Hearth Dark Options</h3>
                <div className="kv-row">
                  <span>Accent Preset</span>
                  <select
                    value={settings.hearthPreset}
                    onChange={(e) => {
                      resetColors();
                      void updateSettings({ hearthPreset: e.target.value as "amber" | "moss" | "steel" | "rose" });
                    }}
                  >
                    <option value="amber">Warm Amber</option>
                    <option value="moss">Moss</option>
                    <option value="steel">Steel</option>
                    <option value="rose">Rose Clay</option>
                  </select>
                </div>
              </div>
            )}
          </>
        )}

        {tab === "tokens" && (
          <>
            <div className="token-row">
              <span className="mono">--bg-canvas</span>
              <input type="color" value={colors.canvas} onChange={(e) => setToken("--bg-canvas", "canvas", e.target.value)} />
            </div>
            <div className="token-row">
              <span className="mono">--bg-surface</span>
              <input type="color" value={colors.surface} onChange={(e) => setToken("--bg-surface", "surface", e.target.value)} />
            </div>
            <div className="token-row">
              <span className="mono">--accent</span>
              <span className={`wcag ${rAcc >= 3 ? "ok" : "low"}`}>{rAcc.toFixed(1)}:1</span>
              <input type="color" value={colors.accent} onChange={(e) => setToken("--accent", "accent", e.target.value)} />
            </div>
            <div className="token-row">
              <span className="mono">--fg-1</span>
              <span className={`wcag ${rTxt >= 4.5 ? "ok" : "low"}`}>
                {rTxt.toFixed(1)}:1 {rTxt >= 4.5 ? "AA" : "LOW"}
              </span>
              <input type="color" value={colors.fg} onChange={(e) => setToken("--fg-1", "fg", e.target.value)} />
            </div>
            <button className="btn-subtle" onClick={resetColors}>Reset Colors</button>
          </>
        )}

        {tab === "css" && (
          <>
            <textarea
              className="css-box"
              spellCheck={false}
              value={cssDraft}
              onChange={(e) => void handleCssChange(e.target.value)}
            />
            <div className={`san-msg ${cssWarnings.length ? "warn" : ""}`}>
              {cssWarnings.length
                ? cssWarnings.join(" ")
                : "Rust CSS sanitizer active. Remote @import and external url() are blocked."}
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <button
                className="btn-accent"
                onClick={async () => {
                  const bytes = await ipc.exportLthemeBundle(
                    {
                      id: `${settings.activeTheme}-custom`,
                      name: `${settings.activeTheme} Custom`,
                      version: "1.0.0",
                      author: "Local User",
                      description: "Exported zero-JS .ltheme bundle",
                      builtIn: false,
                      isDefault: false,
                    },
                    cssDraft
                  );
                  const blob = new Blob([new Uint8Array(bytes)], { type: "application/zip" });
                  const url = URL.createObjectURL(blob);
                  const a = document.createElement("a");
                  a.href = url;
                  a.download = `${settings.activeTheme}-custom.ltheme`;
                  a.click();
                  URL.revokeObjectURL(url);
                }}
              >
                Export .ltheme
              </button>
              <label className="btn-subtle" style={{ cursor: "pointer" }}>
                Import .ltheme
                <input
                  type="file"
                  accept=".ltheme,.zip"
                  style={{ display: "none" }}
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    if (!file) return;
                    try {
                      const buf = new Uint8Array(await file.arrayBuffer());
                      const loaded = await ipc.importLthemeBundle(buf);
                      await handleCssChange(loaded.sanitizedCss.css);
                    } catch (err) {
                      setCssWarnings([String(err)]);
                    }
                  }}
                />
              </label>
            </div>
          </>
        )}
      </div>
    </aside>
  );
};
