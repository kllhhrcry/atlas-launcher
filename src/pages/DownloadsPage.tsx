import React, { useEffect, useRef, useState } from "react";
import { useLauncherStore } from "../stores/useLauncherStore";

export const DownloadsPage: React.FC = () => {
  const downloads = useLauncherStore((s) => s.downloads);
  const games = useLauncherStore((s) => s.games);
  const toggleDownload = useLauncherStore((s) => s.toggleDownload);
  const startRealDownload = useLauncherStore((s) => s.startRealDownload);
  const showToast = useLauncherStore((s) => s.showToast);
  const [urlInput, setUrlInput] = useState("");
  const [shaInput, setShaInput] = useState("");
  const [targetGameId, setTargetGameId] = useState("hollow-knight");
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const netRef = useRef<number[]>(Array.from({ length: 42 }, (_, i) => 22 + Math.sin(i * 0.35) * 9));
  const diskRef = useRef<number[]>(Array.from({ length: 42 }, (_, i) => 30 + Math.cos(i * 0.28) * 10));

  const active = downloads.find((d) => d.status === "downloading");
  const netSpd = active ? active.speedMbps : 0;
  const diskSpd = active ? active.speedMbps * 1.24 : 0;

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
    const maxV = 65;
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

  return (
    <div className="scroll-area">
      <div className="content-pad">
        <div className="dl-graph-panel anim-in">
          <div className="dl-stats-bar">
            <div><span className="dl-stat-lbl">Network</span><span className="dl-stat-num" style={{ color: "var(--accent)" }}>{netSpd.toFixed(1)} MB/s</span></div>
            <div><span className="dl-stat-lbl">Disk Usage</span><span className="dl-stat-num" style={{ color: "#5fd171" }}>{diskSpd.toFixed(1)} MB/s</span></div>
            <div><span className="dl-stat-lbl">Peak</span><span className="dl-stat-num">48.2 MB/s</span></div>
            <div style={{ marginLeft: "auto", textAlign: "right" }}>
              <span className="dl-stat-lbl">Storage Drive</span>
              <span className="mono" style={{ color: "var(--fg-2)" }}>Games · 412 GB free</span>
            </div>
          </div>
          <canvas id="dl-canvas" ref={canvasRef} />
        </div>

        <div className="surface-block anim-in" style={{ marginBottom: 14, gap: 8 }}>
          <div className="block-title">
            <strong style={{ color: "var(--fg-1)" }}>Direct Background HTTPS / .zip Worker</strong>
            <span className="mono" style={{ fontSize: 11, color: "var(--fg-3)" }}>
              HTTP Range resume · SHA-256 verify · Zip-Slip safe extract
            </span>
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <select
              value={targetGameId}
              onChange={(e) => setTargetGameId(e.target.value)}
              style={{ background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 8px", fontSize: 12 }}
            >
              {games.map((g) => (
                <option key={g.id} value={g.id}>{g.title}</option>
              ))}
            </select>
            <input
              value={urlInput}
              onChange={(e) => setUrlInput(e.target.value)}
              placeholder="https://example.org/release.zip"
              style={{ flex: 1, minWidth: 220, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
            />
            <input
              value={shaInput}
              onChange={(e) => setShaInput(e.target.value)}
              placeholder="Optional SHA-256 hex"
              style={{ width: 180, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
            />
            <button
              className="btn-accent"
              onClick={async () => {
                const url = urlInput.trim();
                if (!url) return showToast("Enter an http:// or https:// URL first");
                const g = games.find((x) => x.id === targetGameId);
                try {
                  await startRealDownload(targetGameId, g?.title ?? targetGameId, url, shaInput);
                  setUrlInput("");
                  setShaInput("");
                } catch (e) {
                  showToast(String(e));
                }
              }}
            >
              Start Download
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          {downloads.map((d, i) => {
            const g = games.find((x) => x.id === d.gameId) ?? games[0];
            return (
              <div key={d.id} className="dl-card anim-in" style={{ ["--stagger" as string]: i + 1 }}>
                {g && <img className="dl-art" src={g.headerUrl} alt="" />}
                <div className="dl-info">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline", gap: 10 }}>
                    <strong>{d.title}</strong>
                    <span className="mono" style={{ color: "var(--fg-2)" }}>
                      {d.progress}% · {d.status === "downloading" ? `${d.speedMbps.toFixed(1)} MB/s` : "Paused"}
                    </span>
                  </div>
                  <div className="dl-bar"><div className="dl-fill" style={{ width: `${d.progress}%` }} /></div>
                  <span style={{ fontSize: 11.5, color: "var(--fg-3)" }}>{d.subtitle}</span>
                </div>
                <button className="btn-subtle" onClick={() => toggleDownload(d.id)}>
                  {d.status === "downloading" ? "Pause" : "Resume"}
                </button>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
};
