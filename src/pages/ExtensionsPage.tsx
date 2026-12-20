import React, { useState } from "react";
import { PackagePlus, ShieldCheck } from "lucide-react";
import { SandboxedPluginFrame } from "../components/SandboxedPluginFrame";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { PluginCapability } from "../types";

function formatCap(c: PluginCapability): string {
  if (c.kind === "libraryRead") return "library.read";
  if (c.kind === "storageKv") return "storage.kv";
  if (c.kind === "networkDomain") return `network (${c.host})`;
  return `ui.slot (${c.slot})`;
}

export const ExtensionsPage: React.FC = () => {
  const themes = useLauncherStore((s) => s.themes);
  const plugins = useLauncherStore((s) => s.plugins);
  const activeTheme = useLauncherStore((s) => s.settings.activeTheme);
  const updateSettings = useLauncherStore((s) => s.updateSettings);
  const setDrawerOpen = useLauncherStore((s) => s.setDrawerOpen);
  const scanLocalLibraries = useLauncherStore((s) => s.scanLocalLibraries);
  const installLpkgPlugin = useLauncherStore((s) => s.installLpkgPlugin);
  const showToast = useLauncherStore((s) => s.showToast);

  const [sandboxStatus, setSandboxStatus] = useState<string | null>(null);

  const runSelfTest = async () => {
    try {
      const res = await ipc.verifyPluginSandbox();
      const msg = `Wasmtime OK: module returned ${res.wasmResult}; infinite loop trapped=${res.infiniteLoopTrapped}`;
      setSandboxStatus(msg);
      showToast(msg);
    } catch (e) {
      setSandboxStatus(String(e));
    }
  };

  const handleInstallLpkg = async () => {
    const picked = await ipc.pickFile({
      title: "Select .lpkg Sandboxed Plugin Bundle",
      filters: [{ name: "Atlas Plugin Bundles", extensions: ["lpkg", "zip"] }],
    });
    if (!picked) return;
    try {
      await installLpkgPlugin(picked);
    } catch (err) {
      showToast(String(err));
    }
  };

  return (
    <div className="scroll-area">
      <div className="content-pad">
        <section className="anim-in">
          <div className="sec-head">
            <h2 className="sec-title">Built-in Zero-JS Themes</h2>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="btn-subtle" onClick={() => void scanLocalLibraries()}>
                Scan Local Libraries
              </button>
              <button className="btn-accent" onClick={() => setDrawerOpen(true)}>
                Open Theme Studio
              </button>
            </div>
          </div>
          <div className="cards-2col">
            {themes.map((t) => {
              const isActive = activeTheme === t.id;
              return (
                <div
                  key={t.id}
                  className="surface-block"
                  style={{ border: `1px solid ${isActive ? "var(--accent)" : "var(--line-1)"}` }}
                >
                  <div className="block-title">
                    <strong style={{ color: "var(--fg-1)", fontSize: 14 }}>{t.name}</strong>
                    <span style={{ color: "var(--accent)", fontSize: 11.5 }}>
                      {isActive ? "Active" : t.isDefault ? "Default" : "Built-in"}
                    </span>
                  </div>
                  <p style={{ margin: 0, color: "var(--fg-2)", fontSize: 12.5 }}>{t.description}</p>
                  <div style={{ display: "flex", gap: 8 }}>
                    <button className="btn-accent" onClick={() => void updateSettings({ activeTheme: t.id })}>
                      Use Theme
                    </button>
                    <button
                      className="btn-subtle"
                      onClick={() => {
                        void updateSettings({ activeTheme: t.id });
                        setDrawerOpen(true);
                      }}
                    >
                      Customize
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        <section className="anim-in" style={{ ["--stagger" as string]: 2 }}>
          <div className="sec-head">
            <h2 className="sec-title">
              Sandboxed Plugins (Wasmtime WIT) <span className="sec-count">{plugins.length}</span>
            </h2>
            <div style={{ display: "flex", gap: 8 }}>
              {ipc.isDesktopRuntime() && (
                <button
                  className="btn-accent"
                  style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                  onClick={() => void handleInstallLpkg()}
                >
                  <PackagePlus size={14} /> Install .lpkg Plugin...
                </button>
              )}
              <button
                className="btn-subtle"
                style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                onClick={() => void runSelfTest()}
              >
                <ShieldCheck size={14} /> Verify Wasmtime Sandbox
              </button>
            </div>
          </div>
          {sandboxStatus && (
            <div className="san-msg" style={{ marginBottom: 12 }}>
              {sandboxStatus}
            </div>
          )}
          <div className="cards-2col">
            {plugins.map((p) => (
              <div key={p.id} className="surface-block">
                <div className="block-title">
                  <strong style={{ color: "var(--fg-1)", fontSize: 13.5 }}>{p.name}</strong>
                  <span style={{ color: "var(--status-run)", fontSize: 11.5 }}>
                    v{p.version} · Sandboxed
                  </span>
                </div>
                <p style={{ margin: 0, color: "var(--fg-2)", fontSize: 12.5 }}>{p.description}</p>
                <div className="mono" style={{ color: "var(--fg-3)" }}>
                  Permissions: {p.capabilities.map(formatCap).join(" · ")}
                </div>
              </div>
            ))}
          </div>
        </section>

        <section className="anim-in" style={{ ["--stagger" as string]: 3 }}>
          <div className="sec-head">
            <h2 className="sec-title">Tier-2 Sandboxed UI Plugin Preview</h2>
          </div>
          <div className="surface-block">
            <SandboxedPluginFrame
              pluginId="atlas.hltb"
              title="HowLongToBeat Sandboxed Widget"
              payload={{ mainHours: 27, extraHours: 42, completeHours: 64 }}
            />
          </div>
        </section>
      </div>
    </div>
  );
};
