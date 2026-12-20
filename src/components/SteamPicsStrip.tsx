import React from "react";
import type { SteamLaunchEntry } from "../types";

interface Props {
  steamAppId?: number | null;
  reviewPercentage?: number | null;
  recommendations?: number | null;
  metascore?: string | number | null;
  steamDeckCategory?: string | null;
  protonTier?: string | null;
  platforms?: string[];
  buildId?: string | null;
  installDir?: string | null;
  depotSizeBytes?: number | null;
  achievementsTotal?: number | null;
  publisher?: string | null;
  launchExecutables?: SteamLaunchEntry[];
}

function fmtBytes(bytes?: number | null): string | null {
  if (!bytes || bytes <= 0) return null;
  const gb = bytes / 1_073_741_824;
  if (gb >= 1) return `${gb.toFixed(1)} GB`;
  return `${Math.round(bytes / 1_048_576)} MB`;
}

export const SteamPicsStrip: React.FC<Props> = ({
  steamAppId,
  reviewPercentage,
  recommendations,
  metascore,
  steamDeckCategory,
  protonTier,
  platforms,
  buildId,
  installDir,
  depotSizeBytes,
  achievementsTotal,
  publisher,
  launchExecutables,
}) => {
  const items: Array<{ label: string; value: string }> = [];

  if (reviewPercentage) {
    const rec = recommendations ? ` (${recommendations.toLocaleString()})` : "";
    items.push({ label: "Steam Reviews", value: `${reviewPercentage}% Positive${rec}` });
  }
  if (metascore) {
    items.push({ label: "Metacritic", value: String(metascore) });
  }
  if (steamDeckCategory) {
    items.push({ label: "Steam Deck", value: steamDeckCategory });
  }
  if (protonTier && protonTier !== "Unrated" && protonTier !== "Unchecked") {
    items.push({ label: "Linux / ProtonDB", value: protonTier });
  }
  if (platforms && platforms.length > 0) {
    items.push({ label: "Platforms", value: platforms.join(" · ") });
  }
  if (buildId) {
    items.push({ label: "SteamCMD Build", value: `#${buildId}` });
  }
  if (installDir) {
    const sz = fmtBytes(depotSizeBytes);
    items.push({ label: "PICS Install Dir", value: sz ? `${installDir} (${sz})` : installDir });
  } else if (depotSizeBytes) {
    const sz = fmtBytes(depotSizeBytes);
    if (sz) items.push({ label: "Depot Size", value: sz });
  }
  if (achievementsTotal && achievementsTotal > 0) {
    items.push({ label: "Achievements", value: String(achievementsTotal) });
  }
  if (publisher) {
    items.push({ label: "Publisher", value: publisher });
  }
  if (steamAppId) {
    items.push({ label: "Steam AppID", value: String(steamAppId) });
  }
  if (launchExecutables && launchExecutables.length > 0) {
    const exes = Array.from(new Set(launchExecutables.map((l) => l.executable))).slice(0, 3);
    items.push({ label: "PICS Executables", value: exes.join(" · ") });
  }

  if (items.length === 0) return null;

  return (
    <div className="atlas-pics-grid">
      {items.map((it) => (
        <div key={it.label} className="atlas-pics-cell">
          <span>{it.label}</span>
          <strong>{it.value}</strong>
        </div>
      ))}
    </div>
  );
};
