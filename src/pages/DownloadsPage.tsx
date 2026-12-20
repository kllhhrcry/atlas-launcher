import React, { useEffect, useRef, useState } from "react";
import { Download, Globe, Magnet, Pause, Play, Trash2 } from "lucide-react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { Aria2StatusReport } from "../types";

export const DownloadsPage: React.FC = () => {
  const downloads = useLauncherStore((s) => s.downloads);
  const games = useLauncherStore((s) => s.games);
  const toggleDownload = useLauncherStore((s) => s.toggleDownload);
  const cancelDownload = useLauncherStore((s) => s.cancelDownload);
  const startRealDownload = useLauncherStore((s) => s.startRealDownload);
  const startTorrentDownload = useLauncherStore((s) => s.startTorrentDownload);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const showToast = useLauncherStore((s) => s.showToast);

  const [protocolTab, setProtocolTab] = useState<"https" | "torrent">("https");
  const [urlInput, setUrlInput] = useState("");
  const [shaInput, setShaInput] = useState("");
  const [rpcEndpoint, setRpcEndpoint] = useState("http://127.0.0.1:6800/jsonrpc");
  const [targetGameId, setTargetGameId] = useState(games[0]?.id ?? "custom-game");
  const [aria2Status, setAria2Status] = useState<Aria2StatusReport | null>(null);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const netRef = useRef<number[]>(Array.from({ length: 42 }, () => 0));
  const diskRef = useRef<number[]>(Array.from({ length: 42 }, () => 0));
  const peakRef = useRef<number>(0);

  const active = downloads.find((d) => d.status === "downloading");
  const netSpd = active ? active.speedMbps : 0;
  const diskSpd = active ? active.speedMbps * 1.2 : 0;
  if (netSpd > peakRef.current) peakRef.current = netSpd;

  useEffect(() => {
    if (games.length > 0 && !games.some((g) => g.id === targetGameId)) {
      setTargetGameId(games[0].id);
    }
  }, [games, targetGameId]);

  useEffect(() => {
    void ipc.checkAria2Status(rpcEndpoint).then(setAria2Status);
  }, [rpcEndpoint]);

  useEffect(() => {
    netRef.current.push(netSpd);
    netRef.current.shift();
    diskRef.current.push(diskSpd);
    diskRef.current.shift();

    const c = canvasRef.current;
    if (!c) return;
    const dpr = window.devicePixelRatio || 1;
    const rect = c.getBoundingClientRect();
    if (!rect.width) return;
    c.width = rect.width * dpr;
    c.height = rect.height * dpr;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.scale(dpr, dpr);
    const w = rect.width;
    const h = rect.height;
    ctx.clearRect(0, 0, w, h);

    ctx.strokeStyle = "rgba(255,255,255,0.06)";
    ctx.lineWidth = 1;
    for (let i = 1; i <= 3; i++) {
      const y = (h / 4) * i;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#7ea6f2";
    const maxV = Math.max(65, peakRef.current * 1.15);
    const n = netRef.current.length;
    const barW = Math.max(4, w / n - 3);
    for (let i = 0; i < n; i++) {
      const bh = Math.max(2, (netRef.current[i] / maxV) * (h - 14));
      ctx.fillStyle = accent;
      ctx.globalAlpha = 0.25 + (i / n) * 0.68;
      ctx.fillRect((i / n) * w, h - bh, barW, bh);
    }
    ctx.globalAlpha = 1;
    ctx.beginPath();
    ctx.strokeStyle = "#5fd171";
    ctx.lineWidth = 2;
    for (let i = 0; i < n; i++) {
      const x = (i / (n - 1)) * w;
      const y = h - Math.max(4, (diskRef.current[i] / maxV) * (h - 14));
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }, [netSpd, diskSpd]);

  const handleStartTransfer = async () => {
    const uri = urlInput.trim();
    if (!uri) {
      showToast(protocolTab === "https" ? "Enter an http:// or https:// archive URL" : "Enter a magnet:? URI");
      return;
    }
    const g = games.find((x) => x.id === targetGameId);
    const title = g?.title ?? targetGameId;
    try {
      if (protocolTab === "torrent" || uri.startsWith("magnet:?")) {
        await startTorrentDownload(targetGameId, title, uri, rpcEndpoint);
      } else {
        await startRealDownload(targetGameId, title, uri, shaInput);
      }
      setUrlInput("");
      setShaInput("");
    } catch (e) {
      showToast(String(e));
    }
  };

  return (
    <div className="scroll-area">
      <div className="content-pad" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="dl-graph-panel anim-in">
          <div className="dl-stats-bar">
            <div><span className="dl-stat-lbl">Network</span><span className="dl-stat-num" style={{ color: "var(--accent)" }}>{netSpd.toFixed(1)} MB/s</span></div>
            <div><span className="dl-stat-lbl">Disk Usage</span><span className="dl-stat-num" style={{ color: "#5fd171" }}>{diskSpd.toFixed(1)} MB/s</span></div>
            <div><span className="dl-stat-lbl">Peak</span><span className="dl-stat-num">{peakRef.current.toFixed(1)} MB/s</span></div>
            <div style={{ marginLeft: "auto", textAlign: "right" }}>
              <span className="dl-stat-lbl">BitTorrent Engine</span>
              <span className="mono" style={{ color: aria2Status?.available ? "var(--status-run)" : "var(--fg-2)", fontSize: 11.5 }}>
                {aria2Status?.message ?? "Checking aria2c RPC..."}
              </span>
            </div>
          </div>
          <canvas id="dl-canvas" ref={canvasRef} />
        </div>

        <div className="surface-block anim-in" style={{ gap: 10 }}>
          <div className="block-title" style={{ flexWrap: "wrap", gap: 8 }}>
            <div data-slot="view-switcher">
              <button className={`vs-btn ${protocolTab === "https" ? "active" : ""}`} onClick={() => setProtocolTab("https")}>
                Direct HTTPS / Archive
              </button>
              <button className={`vs-btn ${protocolTab === "torrent" ? "active" : ""}`} onClick={() => setProtocolTab("torrent")}>
                BitTorrent / Magnet (aria2c)
              </button>
            </div>
            <span className="mono" style={{ fontSize: 11, color: "var(--fg-3)" }}>
              {protocolTab === "https"
                ? "Range resume · SHA-256 · .zip / .7z / .tar.gz / .tar.zst"
                : "aria2c JSON-RPC · auto-spawn · magnet followedBy handoff"}
            </span>
          </div>

          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <select
              value={targetGameId}
              onChange={(e) => setTargetGameId(e.target.value)}
              style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 8px", fontSize: 12 }}
            >
              {games.length === 0 ? (
                <option value="custom-game">Custom Download</option>
              ) : (
                games.map((g) => (
                  <option key={g.id} value={g.id}>{g.title}</option>
                ))
              )}
            </select>
            <input
              value={urlInput}
              onChange={(e) => setUrlInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void handleStartTransfer();
              }}
              placeholder={
                protocolTab === "https"
                  ? "https://example.org/release.zip (.7z, .tar.gz, .tar.zst)"
                  : "magnet:?xt=urn:btih:..."
              }
              style={{ flex: 1, minWidth: 240, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
            />
            {protocolTab === "https" ? (
              <input
                value={shaInput}
                onChange={(e) => setShaInput(e.target.value)}
                placeholder="Optional SHA-256 hex"
                style={{ width: 180, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
              />
            ) : (
              <input
                value={rpcEndpoint}
                onChange={(e) => setRpcEndpoint(e.target.value)}
                placeholder="http://127.0.0.1:6800/jsonrpc"
                style={{ width: 210, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
              />
            )}
            <button
              className="btn-accent"
              style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
              onClick={() => void handleStartTransfer()}
            >
              {protocolTab === "torrent" ? <Magnet size={13} /> : <Download size={13} />}
              Start Transfer
            </button>
          </div>
        </div>

        {downloads.length === 0 ? (
          <div className="atlas-empty-box anim-in">
            <Download size={22} style={{ color: "var(--fg-3)" }} />
            <strong style={{ fontSize: 14 }}>No active transfers</strong>
            <span style={{ fontSize: 12, color: "var(--fg-2)", maxWidth: 420 }}>
              Browse your indexed JSON feeds in Sources or paste a direct HTTPS archive URL or magnet link above to begin downloading.
            </span>
            <button
              className="btn-subtle"
              style={{ display: "inline-flex", alignItems: "center", gap: 6, marginTop: 4 }}
              onClick={() => setRoute("sources")}
            >
              <Globe size={13} /> Browse Sources
            </button>
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            {downloads.map((d, i) => {
              const g = games.find((x) => x.id === d.gameId);
              const isDone = d.status === "completed";
              const isFailed = d.status === "failed";
              return (
                <div key={d.id} className="dl-card anim-in" style={{ ["--stagger" as string]: i + 1 }}>
                  {g?.headerUrl ? (
                    <img className="dl-art" src={g.headerUrl} alt="" />
                  ) : (
                    <div className="dl-art" style={{ display: "flex", alignItems: "center", justifyContent: "center", background: "var(--bg-elevated)", color: "var(--fg-3)" }}>
                      {d.protocol === "Torrent" ? <Magnet size={18} /> : <Download size={18} />}
                    </div>
                  )}
                  <div className="dl-info">
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline", gap: 10 }}>
                      <strong>{d.title}</strong>
                      <span
                        className="mono"
                        style={{
                          color: isFailed ? "#ff9b9b" : isDone ? "var(--status-run)" : "var(--fg-2)",
                          fontSize: 11.5,
                        }}
                      >
                        {d.progress}% ·{" "}
                        {d.status === "downloading"
                          ? `${d.speedMbps.toFixed(1)} MB/s`
                          : d.status === "extracting"
                          ? "Extracting..."
                          : d.status.charAt(0).toUpperCase() + d.status.slice(1)}
                      </span>
                    </div>
                    <div className="dl-bar"><div className="dl-fill" style={{ width: `${d.progress}%` }} /></div>
                    <span style={{ fontSize: 11.5, color: isFailed ? "#ff9b9b" : "var(--fg-3)" }}>{d.subtitle}</span>
                  </div>
                  <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
                    {!isDone && !isFailed && (
                      <button
                        className="btn-subtle"
                        style={{ display: "inline-flex", alignItems: "center", gap: 5 }}
                        onClick={() => toggleDownload(d.id)}
                      >
                        {d.status === "downloading" ? <Pause size={13} /> : <Play size={13} />}
                        {d.status === "downloading" ? "Pause" : "Resume"}
                      </button>
                    )}
                    <button
                      className="sq-btn"
                      title="Remove transfer"
                      onClick={() => void cancelDownload(d.id)}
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
  );
};
