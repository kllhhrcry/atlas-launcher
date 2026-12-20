import React, { useEffect, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Cpu,
  FileJson,
  FolderOpen,
  Globe,
  HardDrive,
  KeyRound,
  Link2,
  Palette,
  RefreshCw,
  Trash2,
  Upload,
} from "lucide-react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { PerformanceTier, ProviderKeyStatus } from "../types";

const SAMPLE_FEED_JSON = `{
  "name": "My Local Archive Feed",
  "downloads": [
    {
      "title": "Veloren v0.16 Open-Source Voxel RPG",
      "uris": [
        "https://nas.local/veloren-0.16.zip",
        "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"
      ],
      "uploadDate": "2026-03-01",
      "fileSize": "1.5 GB"
    }
  ]
}`;

export const SettingsPage: React.FC = () => {
  const settings = useLauncherStore((s) => s.settings);
  const themes = useLauncherStore((s) => s.themes);
  const sources = useLauncherStore((s) => s.sources);
  const settingsTab = useLauncherStore((s) => s.settingsTab);
  const openSettingsTab = useLauncherStore((s) => s.openSettingsTab);
  const updateSettings = useLauncherStore((s) => s.updateSettings);
  const setDrawerOpen = useLauncherStore((s) => s.setDrawerOpen);
  const scanLocalLibraries = useLauncherStore((s) => s.scanLocalLibraries);
  const scanCustomFolder = useLauncherStore((s) => s.scanCustomFolder);
  const loadDemoLibrary = useLauncherStore((s) => s.loadDemoLibrary);
  const clearDemoGames = useLauncherStore((s) => s.clearDemoGames);
  const fetchSourceManifestUrls = useLauncherStore((s) => s.fetchSourceManifestUrls);
  const importSourceManifest = useLauncherStore((s) => s.importSourceManifest);
  const importSourceManifestFiles = useLauncherStore((s) => s.importSourceManifestFiles);
  const refreshSourceFeed = useLauncherStore((s) => s.refreshSourceFeed);
  const refreshAllSourceFeeds = useLauncherStore((s) => s.refreshAllSourceFeeds);
  const toggleSourceFeed = useLauncherStore((s) => s.toggleSourceFeed);
  const deleteSourceFeed = useLauncherStore((s) => s.deleteSourceFeed);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const showToast = useLauncherStore((s) => s.showToast);

  // Game Sources tab state
  const [urlInput, setUrlInput] = useState("");
  const [showRawJson, setShowRawJson] = useState(false);
  const [rawJson, setRawJson] = useState(SAMPLE_FEED_JSON);
  const [sourceBusy, setSourceBusy] = useState(false);
  const [sourceErr, setSourceErr] = useState<string | null>(null);
  const [refreshingId, setRefreshingId] = useState<string | null>(null);
  const [syncingAll, setSyncingAll] = useState(false);
  const [dragActive, setDragActive] = useState(false);

  // Storage / Runners / Keys state
  const [storagePath, setStoragePath] = useState("/home/user/Games/AtlasManaged");
  const [protonPath, setProtonPath] = useState("GE-Proton9-22 (umu-run)");
  const [sgdbKey, setSgdbKey] = useState("");
  const [igdbId, setIgdbId] = useState("");
  const [igdbToken, setIgdbToken] = useState("");
  const [keyStatus, setKeyStatus] = useState<ProviderKeyStatus>({
    hasSteamgriddb: false,
    hasIgdbClientId: false,
    hasIgdbAccessToken: false,
  });
  const [boost, setBoost] = useState<{ enabled: boolean; active: boolean; note: string }>({
    enabled: true,
    active: false,
    note: "Checking CPU topology...",
  });

  useEffect(() => {
    void ipc.getBoostStatus().then(setBoost);
    void ipc.getProviderKeyStatus().then(setKeyStatus);
  }, []);

  const handleFetchUrls = async () => {
    const trimmed = urlInput.trim();
    if (!trimmed) return;
    setSourceBusy(true);
    setSourceErr(null);
    try {
      const res = await fetchSourceManifestUrls(trimmed);
      if (res.errors.length > 0 && res.importedCount === 0) {
        setSourceErr(res.errors.join(" | "));
      } else {
        setUrlInput("");
      }
    } catch (err) {
      setSourceErr(String(err));
    } finally {
      setSourceBusy(false);
    }
  };

  const handleNativeJsonFiles = async () => {
    setSourceErr(null);
    const paths = await ipc.pickFiles({
      title: "Select .json Source Feed File(s)",
      filters: [{ name: "JSON Source Feeds", extensions: ["json"] }],
    });
    if (!paths.length) return;
    setSourceBusy(true);
    try {
      await importSourceManifestFiles(paths);
    } catch (err) {
      setSourceErr(String(err));
    } finally {
      setSourceBusy(false);
    }
  };

  const handleBrowserJsonFiles = async (filesInput: FileList | File[]) => {
    const files = Array.from(filesInput).filter((f) => f.name.toLowerCase().endsWith(".json"));
    if (!files.length) {
      setSourceErr("Select or drop .json source files.");
      return;
    }
    setSourceBusy(true);
    setSourceErr(null);
    const errs: string[] = [];
    for (const file of files) {
      try {
        const text = await file.text();
        await importSourceManifest(text, `file://${file.name}`);
      } catch (err) {
        errs.push(`${file.name}: ${String(err)}`);
      }
    }
    setSourceBusy(false);
    if (errs.length) setSourceErr(errs.join(" | "));
  };

  const handleRawJsonImport = async () => {
    if (!rawJson.trim()) return;
    setSourceBusy(true);
    setSourceErr(null);
    try {
      await importSourceManifest(rawJson, "manual://pasted-json");
      setShowRawJson(false);
    } catch (err) {
      setSourceErr(String(err));
    } finally {
      setSourceBusy(false);
    }
  };

  const handleRefreshAll = async () => {
    setSyncingAll(true);
    setSourceErr(null);
    try {
      await refreshAllSourceFeeds();
    } catch (err) {
      setSourceErr(String(err));
    } finally {
      setSyncingAll(false);
    }
  };

  const browseStorageRoot = async () => {
    const folder = await ipc.pickFolder("Select Managed Game Install Folder");
    if (folder) {
      setStoragePath(folder);
      showToast(`Set managed storage path to ${folder}`);
    }
  };

  const handleScanCustomFolder = async () => {
    const folder = await ipc.pickFolder("Select Folder Containing Installed Games");
    if (folder) {
      try {
        await scanCustomFolder(folder);
      } catch (err) {
        showToast(String(err));
      }
    }
  };

  const handleSaveProviderKeys = async () => {
    try {
      let latest = keyStatus;
      if (sgdbKey.trim()) {
        latest = await ipc.saveProviderSecret("steamgriddb", sgdbKey.trim());
        setSgdbKey("");
      }
      if (igdbId.trim()) {
        latest = await ipc.saveProviderSecret("igdb_client_id", igdbId.trim());
        setIgdbId("");
      }
      if (igdbToken.trim()) {
        latest = await ipc.saveProviderSecret("igdb_access_token", igdbToken.trim());
        setIgdbToken("");
      }
      setKeyStatus(latest);
      showToast("Saved credentials to OS keyring");
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleClearProviderKeys = async () => {
    try {
      await ipc.saveProviderSecret("steamgriddb", "");
      await ipc.saveProviderSecret("igdb_client_id", "");
      const latest = await ipc.saveProviderSecret("igdb_access_token", "");
      setKeyStatus(latest);
      showToast("Cleared saved provider keys");
    } catch (err) {
      showToast(String(err));
    }
  };

  const tabs: Array<{
    id: "sources" | "appearance" | "library" | "runners" | "metadata";
    label: string;
    icon: React.ReactNode;
    badge?: string;
  }> = [
    { id: "sources", label: "Game Sources", icon: <Globe size={15} />, badge: sources.length ? String(sources.length) : undefined },
    { id: "appearance", label: "Appearance & Themes", icon: <Palette size={15} /> },
    { id: "library", label: "Library & Storage", icon: <HardDrive size={15} /> },
    { id: "runners", label: "Runners & Boost", icon: <Cpu size={15} /> },
    { id: "metadata", label: "Metadata Keys", icon: <KeyRound size={15} /> },
  ];

  return (
    <div className="scroll-area">
      <div className="content-pad">
        <div className="atlas-settings-shell anim-in">
          <aside className="atlas-settings-nav" aria-label="Settings sections">
            <h2 style={{ margin: "0 0 10px 8px", fontSize: 16, fontWeight: 600 }}>Settings</h2>
            {tabs.map((t) => (
              <button
                key={t.id}
                className={`atlas-settings-nav-item ${settingsTab === t.id ? "active" : ""}`}
                onClick={() => openSettingsTab(t.id)}
              >
                {t.icon}
                <span style={{ flex: 1, textAlign: "left" }}>{t.label}</span>
                {t.badge && <span className="atlas-nav-pill">{t.badge}</span>}
              </button>
            ))}
          </aside>

          <div className="atlas-settings-pane">
            {/* TAB 1: GAME SOURCES (.json files + link auto-fetch) */}
            {settingsTab === "sources" && (
              <div
                className={`atlas-settings-section ${dragActive ? "atlas-drop-active" : ""}`}
                onDragOver={(e) => {
                  e.preventDefault();
                  setDragActive(true);
                }}
                onDragLeave={(e) => {
                  if (e.currentTarget === e.target) setDragActive(false);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  setDragActive(false);
                  if (e.dataTransfer.files?.length) void handleBrowserJsonFiles(e.dataTransfer.files);
                }}
              >
                <div className="atlas-settings-head">
                  <div>
                    <h3>Game Sources</h3>
                    <p>
                      Add user-supplied <code>.json</code> source files or HTTP(S) feed links. Linked feeds auto-sync on startup and appear cleanly in your Store page.
                    </p>
                  </div>
                  <button className="btn-subtle" onClick={() => setRoute("sources")}>
                    Open Store
                  </button>
                </div>

                {sourceErr && (
                  <div className="san-msg warn" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <AlertCircle size={14} style={{ flexShrink: 0 }} />
                    <span>{sourceErr}</span>
                  </div>
                )}

                <div className="surface-block" style={{ gap: 12 }}>
                  <div className="block-title">
                    <strong style={{ color: "var(--fg-1)" }}>Add Source by Link or .json File</strong>
                    <span className="mono" style={{ fontSize: 11, color: "var(--fg-3)" }}>
                      Atlas v1 &amp; flat {`{ name, downloads[] }`}
                    </span>
                  </div>

                  <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                    <div className="sb-search" style={{ flex: 1, minWidth: 260 }}>
                      <Link2 size={13} />
                      <input
                        value={urlInput}
                        onChange={(e) => setUrlInput(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") void handleFetchUrls();
                        }}
                        placeholder="https://example.org/source.json (or ?urls=... link)"
                      />
                    </div>
                    <button
                      className="btn-accent"
                      disabled={sourceBusy || !urlInput.trim()}
                      onClick={() => void handleFetchUrls()}
                    >
                      {sourceBusy ? "Fetching..." : "Add & Auto-Fetch"}
                    </button>
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    {ipc.isDesktopRuntime() ? (
                      <button
                        className="btn-subtle"
                        disabled={sourceBusy}
                        style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                        onClick={() => void handleNativeJsonFiles()}
                      >
                        <FileJson size={13} /> Import .json File(s)...
                      </button>
                    ) : (
                      <label
                        className="btn-subtle"
                        style={{ display: "inline-flex", alignItems: "center", gap: 6, cursor: "pointer" }}
                      >
                        <Upload size={13} /> Import .json File(s)...
                        <input
                          type="file"
                          accept=".json,application/json"
                          multiple
                          style={{ display: "none" }}
                          onChange={(e) => {
                            if (e.target.files?.length) void handleBrowserJsonFiles(e.target.files);
                            e.target.value = "";
                          }}
                        />
                      </label>
                    )}

                    <button
                      className="btn-subtle"
                      onClick={() => setShowRawJson((v) => !v)}
                    >
                      {showRawJson ? "Hide Raw JSON" : "Paste Raw JSON"}
                    </button>

                    <span style={{ fontSize: 11.5, color: "var(--fg-3)", marginLeft: "auto" }}>
                      Tip: drag &amp; drop .json files anywhere here
                    </span>
                  </div>

                  {showRawJson && (
                    <div style={{ display: "flex", flexDirection: "column", gap: 8, paddingTop: 6 }}>
                      <textarea
                        className="css-box"
                        style={{ height: 150 }}
                        spellCheck={false}
                        value={rawJson}
                        onChange={(e) => setRawJson(e.target.value)}
                      />
                      <div style={{ display: "flex", justifyContent: "flex-end" }}>
                        <button className="btn-accent" disabled={sourceBusy} onClick={() => void handleRawJsonImport()}>
                          Validate &amp; Index JSON
                        </button>
                      </div>
                    </div>
                  )}
                </div>

                <div className="surface-block" style={{ gap: 10 }}>
                  <div className="block-title">
                    <strong style={{ color: "var(--fg-1)" }}>Configured Sources ({sources.length})</strong>
                    <button
                      className="btn-subtle"
                      disabled={syncingAll || sources.length === 0}
                      style={{ display: "inline-flex", alignItems: "center", gap: 5, padding: "4px 10px", fontSize: 11.5 }}
                      onClick={() => void handleRefreshAll()}
                    >
                      <RefreshCw size={12} />
                      {syncingAll ? "Syncing..." : "Refresh All"}
                    </button>
                  </div>

                  {sources.length === 0 ? (
                    <div style={{ padding: "18px 0", textAlign: "center", color: "var(--fg-3)", fontSize: 12.5 }}>
                      No sources added yet. Paste a .json feed link or import a .json file above.
                    </div>
                  ) : (
                    <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                      {sources.map((src) => {
                        const isRefreshing = refreshingId === src.id;
                        return (
                          <div key={src.id} className="atlas-feed-row">
                            <div style={{ minWidth: 0, flex: 1 }}>
                              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                                <strong style={{ fontSize: 13 }}>{src.name}</strong>
                                <span className="mono" style={{ fontSize: 11, color: "var(--fg-2)" }}>
                                  {src.itemCount} items
                                </span>
                                <span
                                  className="mono"
                                  style={{ fontSize: 10.5, color: src.enabled ? "var(--status-run)" : "var(--fg-3)" }}
                                >
                                  {src.enabled ? "Enabled" : "Disabled"}
                                </span>
                              </div>
                              <div
                                className="mono"
                                style={{
                                  fontSize: 11,
                                  color: "var(--fg-3)",
                                  overflow: "hidden",
                                  textOverflow: "ellipsis",
                                  whiteSpace: "nowrap",
                                  marginTop: 2,
                                }}
                              >
                                {src.manifestUrl}
                              </div>
                              {src.lastError && (
                                <div style={{ fontSize: 11.5, color: "#ff9b9b", marginTop: 2 }}>
                                  Last error: {src.lastError}
                                </div>
                              )}
                            </div>

                            <div style={{ display: "flex", gap: 6, alignItems: "center", flexShrink: 0 }}>
                              <button
                                className="btn-subtle"
                                style={{ fontSize: 11.5, padding: "5px 9px" }}
                                onClick={() => void toggleSourceFeed(src.id, !src.enabled)}
                              >
                                {src.enabled ? "Disable" : "Enable"}
                              </button>
                              <button
                                className="sq-btn"
                                title="Refresh feed"
                                disabled={isRefreshing}
                                onClick={async () => {
                                  setRefreshingId(src.id);
                                  try {
                                    await refreshSourceFeed(src.id);
                                  } catch (err) {
                                    showToast(String(err));
                                  } finally {
                                    setRefreshingId(null);
                                  }
                                }}
                              >
                                <RefreshCw size={13} />
                              </button>
                              <button
                                className="sq-btn"
                                title="Remove feed"
                                style={{ color: "#ff9b9b" }}
                                onClick={() => void deleteSourceFeed(src.id)}
                              >
                                <Trash2 size={13} />
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              </div>
            )}

            {/* TAB 2: APPEARANCE & THEMES */}
            {settingsTab === "appearance" && (
              <div className="atlas-settings-section">
                <div className="atlas-settings-head">
                  <div>
                    <h3>Appearance &amp; Themes</h3>
                    <p>Switch between built-in zero-JS layouts or fine-tune tokens and custom CSS in Theme Studio.</p>
                  </div>
                  <button className="btn-accent" onClick={() => setDrawerOpen(true)}>
                    Open Theme Studio
                  </button>
                </div>

                <div className="atlas-theme-grid">
                  {themes.map((t) => {
                    const active = settings.activeTheme === t.id;
                    return (
                      <button
                        key={t.id}
                        className={`atlas-theme-card ${active ? "active" : ""}`}
                        onClick={() => void updateSettings({ activeTheme: t.id })}
                      >
                        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", width: "100%" }}>
                          <strong style={{ fontSize: 13.5 }}>{t.name}</strong>
                          {active && (
                            <span className="atlas-feed-pill" style={{ gap: 4 }}>
                              <Check size={11} /> Active
                            </span>
                          )}
                        </div>
                        <span style={{ fontSize: 12, color: "var(--fg-2)", lineHeight: 1.45, textAlign: "left" }}>
                          {t.description}
                        </span>
                      </button>
                    );
                  })}
                </div>

                <div className="surface-block" style={{ gap: 10 }}>
                  <h4 className="block-title">Layout &amp; Performance</h4>
                  <div className="kv-row">
                    <span>Performance Tier</span>
                    <select
                      value={settings.perfTier}
                      onChange={(e) => void updateSettings({ perfTier: e.target.value as PerformanceTier })}
                    >
                      <option value="full">Full (Blurred Art + 3D Tilt)</option>
                      <option value="balanced">Balanced (Smooth, No Tilt/Blur)</option>
                      <option value="low">Low (Zero Motion &amp; Opaque Glass)</option>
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
                  {settings.activeTheme === "glass-dusk" && (
                    <>
                      <div className="kv-row">
                        <span>Glass Dusk Sidebar Side</span>
                        <select
                          value={settings.glassDuskSidebar}
                          onChange={(e) => void updateSettings({ glassDuskSidebar: e.target.value as "right" | "left" })}
                        >
                          <option value="right">Right (Default)</option>
                          <option value="left">Left</option>
                        </select>
                      </div>
                      <div className="kv-row">
                        <span>Glass Dusk Background</span>
                        <select
                          value={settings.glassDuskBackground}
                          onChange={(e) => void updateSettings({ glassDuskBackground: e.target.value as "art" | "midnight" })}
                        >
                          <option value="art">Blurred Game Art</option>
                          <option value="midnight">Midnight Solid</option>
                        </select>
                      </div>
                    </>
                  )}
                  {settings.activeTheme === "hearth-dark" && (
                    <div className="kv-row">
                      <span>Hearth Accent Preset</span>
                      <select
                        value={settings.hearthPreset}
                        onChange={(e) =>
                          void updateSettings({ hearthPreset: e.target.value as "amber" | "moss" | "steel" | "rose" })
                        }
                      >
                        <option value="amber">Warm Amber</option>
                        <option value="moss">Moss</option>
                        <option value="steel">Steel</option>
                        <option value="rose">Rose Clay</option>
                      </select>
                    </div>
                  )}
                </div>
              </div>
            )}

            {/* TAB 3: LIBRARY & STORAGE */}
            {settingsTab === "library" && (
              <div className="atlas-settings-section">
                <div className="atlas-settings-head">
                  <div>
                    <h3>Library &amp; Storage</h3>
                    <p>Manage local install directories, scan existing game stores, or toggle sample demo data.</p>
                  </div>
                </div>

                <div className="surface-block" style={{ gap: 12 }}>
                  <div className="kv-row" style={{ gap: 8 }}>
                    <span>Managed Install Root</span>
                    <div style={{ display: "flex", gap: 6 }}>
                      <input
                        value={storagePath}
                        onChange={(e) => setStoragePath(e.target.value)}
                        style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 240, fontSize: 12 }}
                      />
                      {ipc.isDesktopRuntime() && (
                        <button
                          className="btn-subtle"
                          style={{ display: "inline-flex", alignItems: "center", gap: 4, padding: "5px 9px", fontSize: 11.5 }}
                          onClick={() => void browseStorageRoot()}
                        >
                          <FolderOpen size={13} /> Browse
                        </button>
                      )}
                    </div>
                  </div>
                  <div style={{ fontSize: 12, color: "var(--fg-3)" }}>
                    Safe Uninstall only deletes folders strictly inside managed roots carrying an <code>.atlas-managed</code> marker.
                  </div>
                  <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                    <button className="btn-accent" onClick={() => void scanLocalLibraries()}>
                      Scan Steam / Epic / GOG / Heroic / Lutris
                    </button>
                    {ipc.isDesktopRuntime() && (
                      <button className="btn-subtle" onClick={() => void handleScanCustomFolder()}>
                        Scan Custom Folder...
                      </button>
                    )}
                  </div>
                </div>

                <div className="surface-block" style={{ gap: 10 }}>
                  <h4 className="block-title">Sample Demo Library</h4>
                  <span style={{ fontSize: 12, color: "var(--fg-2)" }}>
                    Load or remove the 12 built-in demo games and sample feeds without affecting your own imported games.
                  </span>
                  <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                    <button className="btn-subtle" onClick={() => void loadDemoLibrary()}>
                      Load Sample Demo Library
                    </button>
                    <button
                      className="btn-subtle"
                      style={{ color: "#ff9b9b", display: "inline-flex", alignItems: "center", gap: 5 }}
                      onClick={() => void clearDemoGames()}
                    >
                      <Trash2 size={13} /> Clear Demo Games
                    </button>
                  </div>
                </div>
              </div>
            )}

            {/* TAB 4: RUNNERS & BOOST */}
            {settingsTab === "runners" && (
              <div className="atlas-settings-section">
                <div className="atlas-settings-head">
                  <div>
                    <h3>Runners &amp; Game Boost</h3>
                    <p>Configure default Proton/Wine runners and reversible CPU priority containment.</p>
                  </div>
                </div>

                <div className="surface-block" style={{ gap: 12 }}>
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
                  <div className="mono" style={{ fontSize: 11.5, color: "var(--fg-3)" }}>{boost.note}</div>
                </div>
              </div>
            )}

            {/* TAB 5: METADATA KEYS */}
            {settingsTab === "metadata" && (
              <div className="atlas-settings-section">
                <div className="atlas-settings-head">
                  <div>
                    <h3>Metadata Providers (OS Keyring)</h3>
                    <p>
                      Steam Store <code>appdetails</code> and ProtonDB work automatically with zero keys. Optional keys are stored securely in your OS Credential Manager / Secret Service.
                    </p>
                  </div>
                </div>

                <div className="surface-block" style={{ gap: 12 }}>
                  <div className="kv-row">
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                      SteamGridDB Key
                      {keyStatus.hasSteamgriddb && <CheckCircle2 size={13} style={{ color: "var(--status-run)" }} />}
                    </span>
                    <input
                      type="password"
                      placeholder={keyStatus.hasSteamgriddb ? "Stored in OS Keyring (paste to replace)" : "Optional API key"}
                      value={sgdbKey}
                      onChange={(e) => setSgdbKey(e.target.value)}
                      style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 240, fontSize: 12 }}
                    />
                  </div>
                  <div className="kv-row">
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                      IGDB Client ID
                      {keyStatus.hasIgdbClientId && <CheckCircle2 size={13} style={{ color: "var(--status-run)" }} />}
                    </span>
                    <input
                      placeholder={keyStatus.hasIgdbClientId ? "Stored in OS Keyring" : "Optional"}
                      value={igdbId}
                      onChange={(e) => setIgdbId(e.target.value)}
                      style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 240, fontSize: 12 }}
                    />
                  </div>
                  <div className="kv-row">
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                      IGDB Access Token
                      {keyStatus.hasIgdbAccessToken && <CheckCircle2 size={13} style={{ color: "var(--status-run)" }} />}
                    </span>
                    <input
                      type="password"
                      placeholder={keyStatus.hasIgdbAccessToken ? "Stored in OS Keyring" : "Optional"}
                      value={igdbToken}
                      onChange={(e) => setIgdbToken(e.target.value)}
                      style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "5px 8px", width: 240, fontSize: 12 }}
                    />
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    <button className="btn-accent" onClick={() => void handleSaveProviderKeys()}>
                      Save to OS Keyring
                    </button>
                    {(keyStatus.hasSteamgriddb || keyStatus.hasIgdbClientId || keyStatus.hasIgdbAccessToken) && (
                      <button className="btn-subtle" onClick={() => void handleClearProviderKeys()}>
                        Clear Saved Keys
                      </button>
                    )}
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
