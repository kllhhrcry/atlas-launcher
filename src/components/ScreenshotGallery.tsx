import React, { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, X } from "lucide-react";
import type { SteamScreenshot } from "../types";

interface Props {
  screenshots?: SteamScreenshot[] | null;
  title?: string;
}

export const ScreenshotGallery: React.FC<Props> = ({ screenshots, title }) => {
  const list = screenshots ?? [];
  const [activeIdx, setActiveIdx] = useState<number | null>(null);

  useEffect(() => {
    if (activeIdx === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setActiveIdx(null);
      else if (e.key === "ArrowRight") setActiveIdx((i) => (i === null ? null : (i + 1) % list.length));
      else if (e.key === "ArrowLeft") setActiveIdx((i) => (i === null ? null : (i - 1 + list.length) % list.length));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [activeIdx, list.length]);

  if (list.length === 0) return null;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <strong style={{ fontSize: 13.5 }}>Store Screenshots ({list.length})</strong>
        <span style={{ fontSize: 11.5, color: "var(--fg-3)" }}>Click any picture to view full resolution</span>
      </div>

      <div className="atlas-shot-strip">
        {list.map((shot, idx) => (
          <button
            key={`${shot.id}-${idx}`}
            className="atlas-shot-thumb"
            onClick={() => setActiveIdx(idx)}
            title={`View screenshot ${idx + 1} of ${list.length}`}
          >
            <img src={shot.thumbnailUrl} alt={`${title ?? "Game"} screenshot ${idx + 1}`} loading="lazy" />
          </button>
        ))}
      </div>

      {activeIdx !== null && list[activeIdx] && (
        <div className="atlas-lightbox" onClick={() => setActiveIdx(null)}>
          <button
            className="atlas-lightbox-close"
            onClick={(e) => {
              e.stopPropagation();
              setActiveIdx(null);
            }}
            aria-label="Close screenshot"
          >
            <X size={18} />
          </button>

          {list.length > 1 && (
            <button
              className="atlas-lightbox-nav left"
              onClick={(e) => {
                e.stopPropagation();
                setActiveIdx((activeIdx - 1 + list.length) % list.length);
              }}
              aria-label="Previous screenshot"
            >
              <ChevronLeft size={22} />
            </button>
          )}

          <img
            src={list[activeIdx].fullUrl}
            alt={`${title ?? "Game"} screenshot ${activeIdx + 1}`}
            className="atlas-lightbox-img"
            onClick={(e) => e.stopPropagation()}
          />

          {list.length > 1 && (
            <button
              className="atlas-lightbox-nav right"
              onClick={(e) => {
                e.stopPropagation();
                setActiveIdx((activeIdx + 1) % list.length);
              }}
              aria-label="Next screenshot"
            >
              <ChevronRight size={22} />
            </button>
          )}

          <div className="atlas-lightbox-count">
            {activeIdx + 1} / {list.length}
          </div>
        </div>
      )}
    </div>
  );
};
