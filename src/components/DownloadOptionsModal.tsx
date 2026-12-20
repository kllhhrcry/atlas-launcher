import React, { useEffect, useState } from "react";
import { Download, ExternalLink, Magnet, Plus, Search, X } from "lucide-react";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { SourceCatalogItem } from "../types";

export interface DownloadTarget {
  title: string;
  steamAppId?: number | null;
  summary?: string | null;
  coverUrl?: string;
}

interface Props {
  target: DownloadTarget | null;
  onClose: () => void;
  onOpenAddFeed?: () => void;
}

export const DownloadOptionsModal: React.FC<Props> = ({ target, onClose, onOpenAddFeed }) => {
  const addCatalogGameAndDownload = useLauncherStore((s) => s.addCatalogGameAndDownload);
  const setRoute = useLauncherStore((s) => s.setRoute);
  const showToast = useLauncherStore((s) => s.showToast);

  const [matches, setMatches] = useState<SourceCatalogItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busyUri, setBusyUri] = useState<string | null>(null);

  useEffect(() => {
    if (!target) return;
    let active = true;
    setLoading(true);
    setError(null);
    void ipc
      .matchGameDownloadOptions(target.title, target.steamAppId ?? null)
      .then((rows) => {
        if (active) setMatches(rows);
      })
      .catch((err) => {
        if (active) setError(String(err));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [target]);

  if (!target) return null;

  const handleStart = async (item: SourceCatalogItem, protocol: "https" | "torrent", uri: string, sha256?: string | null) => {
    setBusyUri(uri);
    try {
      await addCatalogGameAndDownload({
        title: target.title,
        steamAppId: target.steamAppId ?? item.steamAppId,
        summary: target.summary,
        sizeLabel: item.sizeLabel,
        sizeBytes: item.sizeBytes,
        protocol,
        uri,
        sha256,
      });
      onClose();
    } catch (err) {
      showToast(String(err));
    } finally {
      setBusyUri(null);
    }
  };

  return (
    <div
      className="cmd-backdrop open"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="cmd-modal"
        role="dialog"
        aria-label={`Download options for ${target.title}`}
        style={{ width: 640, maxWidth: "92vw" }}
      >
        <div className="ed-head">
          <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
            {target.coverUrl && (
              <img
                src={target.coverUrl}
                alt=""
                style={{ width: 28, height: 42, objectFit: "cover", borderRadius: 4, flexShrink: 0 }}
              />
            )}
            <div style={{ minWidth: 0 }}>
              <strong style={{ fontSize: 14, display: "block", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                Download Options · {target.title}
              </strong>
              <span style={{ fontSize: 11.5, color: "var(--fg-3)" }}>
                {loading
                  ? "Searching enabled JSON feeds..."
                  : `${matches.length} matching release${matches.length === 1 ? "" : "s"} across enabled feeds`}
              </span>
            </div>
          </div>
          <button className="win-btn" onClick={onClose} title="Close">
            <X size={14} />
          </button>
        </div>

        <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 10, maxHeight: "65vh", overflowY: "auto" }}>
          {error && <div className="san-msg warn">{error}</div>}

          {!loading && matches.length === 0 && (
            <div className="atlas-empty-box">
              <Search size={20} style={{ color: "var(--fg-3)" }} />
              <strong style={{ fontSize: 13.5 }}>No matching releases in enabled feeds</strong>
              <span style={{ fontSize: 12, color: "var(--fg-2)", maxWidth: 420 }}>
                Add a user-supplied JSON source feed containing releases for this title, or enable an existing feed in Sources.
              </span>
              <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
                {onOpenAddFeed ? (
                  <button
                    className="btn-accent"
                    onClick={() => {
                      onClose();
                      onOpenAddFeed();
                    }}
                  >
                    <Plus size={13} /> Add Source Feed
                  </button>
                ) : (
                  <button
                    className="btn-accent"
                    onClick={() => {
                      onClose();
                      setRoute("sources");
                    }}
                  >
                    <ExternalLink size={13} /> Open Sources
                  </button>
                )}
              </div>
            </div>
          )}

          {matches.map((item) => (
            <div key={item.id} className="atlas-release-row">
              <div style={{ minWidth: 0, flex: 1, display: "flex", flexDirection: "column", gap: 3 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <span className="atlas-feed-pill">{item.sourceName}</span>
                  {item.sizeLabel && <span className="mono" style={{ fontSize: 11, color: "var(--fg-2)" }}>{item.sizeLabel}</span>}
                  {item.uploadDate && <span className="mono" style={{ fontSize: 11, color: "var(--fg-3)" }}>{item.uploadDate}</span>}
                </div>
                <strong style={{ fontSize: 13, color: "var(--fg-1)", wordBreak: "break-word" }}>{item.title}</strong>
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", justifyContent: "flex-end", flexShrink: 0 }}>
                {item.transfers.map((tr, idx) => {
                  const isTorrent = tr.protocol === "torrent" || tr.uri.startsWith("magnet:?");
                  const isBusy = busyUri === tr.uri;
                  return (
                    <button
                      key={`${item.id}-${idx}`}
                      className={isTorrent ? "btn-subtle" : "btn-accent"}
                      disabled={Boolean(busyUri)}
                      style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12, padding: "6px 10px" }}
                      onClick={() => void handleStart(item, isTorrent ? "torrent" : "https", tr.uri, tr.sha256)}
                    >
                      {isTorrent ? <Magnet size={13} /> : <Download size={13} />}
                      {isBusy ? "Starting..." : isTorrent ? "Magnet" : "HTTPS"}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
