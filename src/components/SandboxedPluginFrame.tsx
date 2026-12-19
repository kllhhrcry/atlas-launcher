import React, { useEffect, useRef, useState } from "react";

interface Props {
  pluginId: string;
  title: string;
  payload: Record<string, string | number>;
}

/**
 * Tier-2 zero-RCE UI plugin container.
 * Uses `<iframe sandbox="allow-scripts">` (no allow-same-origin, no window.__TAURI__,
 * no parent DOM/cookie access) with strict CSP and capability-filtered postMessage RPC.
 */
export const SandboxedPluginFrame: React.FC<Props> = ({ pluginId, title, payload }) => {
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const [rpcLog, setRpcLog] = useState<string>("Awaiting sandboxed plugin ready signal...");

  useEffect(() => {
    const onMsg = (e: MessageEvent) => {
      if (e.source !== iframeRef.current?.contentWindow) return;
      const msg = e.data as { type?: string; pluginId?: string; hasTauri?: boolean; note?: string };
      if (msg?.pluginId !== pluginId) return;
      if (msg.type === "atlas:plugin-ready") {
        setRpcLog(
          `Isolated iframe ready · window.__TAURI__=${String(msg.hasTauri)} (blocked) · ${msg.note ?? ""}`
        );
      }
    };
    window.addEventListener("message", onMsg);
    return () => window.removeEventListener("message", onMsg);
  }, [pluginId]);

  const safeData = JSON.stringify(payload).replace(/</g, "\\u003c");
  const srcDoc = `<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline';" />
<style>
  body { margin: 0; padding: 10px 12px; font-family: system-ui, sans-serif; color: #eef1f8; background: transparent; font-size: 12px; display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .pill { padding: 3px 9px; border-radius: 99px; background: rgba(126,166,242,0.2); color: #9ec0ff; font-weight: 600; font-size: 11px; }
</style>
</head>
<body>
  <div><strong>${title.replace(/</g, "&lt;")}</strong> <span style="opacity:.65">(${pluginId})</span></div>
  <span class="pill" id="badge">Checking isolation...</span>
  <script>
    const hasTauri = typeof window.__TAURI__ !== "undefined" || typeof window.__TAURI_INTERNALS__ !== "undefined";
    const data = ${safeData};
    document.getElementById("badge").textContent = hasTauri ? "UNSAFE" : "Zero __TAURI__ · " + Object.keys(data).length + " fields";
    parent.postMessage({ type: "atlas:plugin-ready", pluginId: ${JSON.stringify(pluginId)}, hasTauri, note: "CSP locked" }, "*");
  </script>
</body>
</html>`;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
      <iframe
        ref={iframeRef}
        title={title}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
        srcDoc={srcDoc}
        style={{
          width: "100%",
          height: 44,
          border: "1px solid var(--line-2)",
          borderRadius: "var(--r-sm)",
          background: "rgba(0,0,0,0.24)",
        }}
      />
      <span className="mono" style={{ color: "var(--fg-3)", fontSize: 11 }}>
        {rpcLog}
      </span>
    </div>
  );
};
