import React, { useEffect, useState } from "react";
import {
  ArrowLeft,
  Download,
  Magnet,
  RefreshCw,
  Search,
  Settings,
  X,
} from "lucide-react";
import { DownloadOptionsModal, type DownloadTarget } from "../components/DownloadOptionsModal";
import { ScreenshotGallery } from "../components/ScreenshotGallery";
import { SteamPicsStrip } from "../components/SteamPicsStrip";
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type {
  ResolvedStoreArt,
  SourceCatalogItem,
  SteamCatalogMatch,
  SteamFeaturedSection,
  StoreGameCard,
} from "../types";

function steamHitToCard(hit: SteamCatalogMatch): StoreGameCard {
  return {
    dedupKey: `steam:${hit.appId}`,
    title: hit.title,
    normalizedTitle: hit.title.toLowerCase().replace(/[^a-z0-9]+/g, " ").trim(),
    steamAppId: hit.appId,
    metascore: hit.metascore ?? null,
    priceLabel: hit.priceLabel ?? null,
    coverUrl: hit.coverUrl,
    headerUrl: hit.headerUrl,
    heroUrl: hit.heroUrl,
    logoUrl: hit.logoUrl,
    sourceCount: 0,
    sourceNames: [],
    releaseCount: 0,
    hasHttps: false,
    hasTorrent: false,
  };
}

export const SourcesPage: React.FC = () => {
  const sources = useLauncherStore((s) => s.sources);
  const sourcesRevision = useLauncherStore((s) => s.sourcesRevision);
  const games = useLauncherStore((s) => s.games);
  const openSettingsTab = useLauncherStore((s) => s.openSettingsTab);
  const addCatalogGameAndDownload = useLauncherStore((s) => s.addCatalogGameAndDownload);
  const openGame = useLauncherStore((s) => s.openGame);
  const showToast = useLauncherStore((s) => s.showToast);

  const [query, setQuery] = useState("");
  const [activeTab, setActiveTab] = useState<string>("all");

  // Live Steam Store Featured + Search
  const [featuredSections, setFeaturedSections] = useState<SteamFeaturedSection[]>([]);
  const [featuredLoading, setFeaturedLoading] = useState(false);
  const [steamResults, setSteamResults] = useState<SteamCatalogMatch[]>([]);
  const [steamLoading, setSteamLoading] = useState(false);
  const [steamError, setSteamError] = useState<string | null>(null);

  // User JSON sources index (used strictly to enrich Steam Store cards with source counts & optional filter)
  const [sourceMatches, setSourceMatches] = useState<StoreGameCard[]>([]);

  // Unified in-page Store Game Detail view (SteamCMD PICS + Storepage Screenshots + Matched Download Options)
  const [selectedCard, setSelectedCard] = useState<StoreGameCard | null>(null);
  const [selectedDetails, setSelectedDetails] = useState<ResolvedStoreArt | null>(null);
  const [selectedDetailsLoading, setSelectedDetailsLoading] = useState(false);
  const [detailReleases, setDetailReleases] = useState<SourceCatalogItem[]>([]);
  const [detailLoading, setDetailLoading] = useState(false);
  const [downloadTarget, setDownloadTarget] = useState<DownloadTarget | null>(null);

  // 1. Load live Steam Featured Categories once on mount
  useEffect(() => {
    let active = true;
    setFeaturedLoading(true);
    void ipc
      .fetchSteamFeaturedCatalog()
      .then((sections) => {
        if (active) setFeaturedSections(sections);
      })
      .catch((err) => {
        if (active) setSteamError(String(err));
      })
      .finally(() => {
        if (active) setFeaturedLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  // 2. Load enabled JSON source summary quietly in the background (sources feed Download Options, not a separate Store)
  useEffect(() => {
    let active = true;
    if (sources.filter((s) => s.enabled).length === 0) {
      setSourceMatches([]);
      if (activeTab === "in_sources") setActiveTab("all");
      return;
    }
    void ipc
      .browseStoreCatalog({ query: "", sort: "sources", limit: 120, offset: 0 })
      .then((res) => {
        if (active) setSourceMatches(res.games);
      })
      .catch(() => {
        if (active) setSourceMatches([]);
      });
    return () => {
      active = false;
    };
  }, [sources, sourcesRevision, activeTab]);

  // 3. Live Steam Store search
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setSteamResults([]);
      setSteamError(null);
      return;
    }
    const t = setTimeout(() => {
      setSteamLoading(true);
      setSteamError(null);
      void ipc
        .searchSteamStoreCatalog(q)
        .then(setSteamResults)
        .catch((err) => setSteamError(String(err)))
        .finally(() => setSteamLoading(false));
    }, 260);
    return () => clearTimeout(t);
  }, [query]);

  // 4. Load live SteamCMD.net PICS + Storepage Screenshots + Matched Download Options when opening a game
  useEffect(() => {
    if (!selectedCard) {
      setSelectedDetails(null);
      setDetailReleases([]);
      return;
    }
    let active = true;
    const appId = selectedCard.steamAppId ?? null;

    setSelectedDetailsLoading(true);
    const metaPromise = appId
      ? ipc.fetchSteamGameDetails(appId, selectedCard.title)
      : ipc.resolveStoreGameArtwork(selectedCard.normalizedTitle, selectedCard.title, null);

    void metaPromise
      .then((det) => {
        if (active) setSelectedDetails(det);
      })
      .catch(() => {
        if (active) setSelectedDetails(null);
      })
      .finally(() => {
        if (active) setSelectedDetailsLoading(false);
      });

    setDetailLoading(true);
    void ipc
      .matchGameDownloadOptions(selectedCard.normalizedTitle || selectedCard.title, appId)
      .then((rows) => {
        if (active) setDetailReleases(rows);
      })
      .catch(() => {
        if (active) setDetailReleases([]);
      })
      .finally(() => {
        if (active) setDetailLoading(false);
      });

    return () => {
      active = false;
    };
  }, [selectedCard, sourcesRevision]);

  const handleAddCardToLibrary = async (card: StoreGameCard, meta?: ResolvedStoreArt | null) => {
    const title = meta?.canonicalTitle || card.title;
    const appId = meta?.steamAppId ?? card.steamAppId ?? null;
    try {
      const g = await ipc.addCatalogGameToLibrary({
        title,
        steamAppId: appId,
        summary: meta?.summary || card.summary || null,
        sizeLabel: card.sizeLabel ?? null,
        sizeBytes: card.sizeBytes ?? meta?.depotSizeBytes ?? null,
      });
      const updatedGames = await ipc.listGames();
      const merged = updatedGames.some((x) => x.id === g.id) ? updatedGames : [g, ...games];
      useLauncherStore.setState({ games: merged });
      openGame(g.id);
      showToast(`Added "${title}" to your Library`);
    } catch (err) {
      showToast(String(err));
    }
  };

  // Lookup helpers to show subtle source badges on matching Steam Store cards
  const sourceCountFor = (appId?: number | null, title?: string): number => {
    if (sourceMatches.length === 0) return 0;
    const norm = (title ?? "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
    const hit = sourceMatches.find(
      (s) =>
        (appId && s.steamAppId === appId) ||
        (norm.length >= 3 && (s.normalizedTitle === norm || s.normalizedTitle.startsWith(norm)))
    );
    return hit?.sourceCount ?? 0;
  };

  const enabledSources = sources.filter((s) => s.enabled);

  const allFeaturedItems = (() => {
    const seen = new Set<number>();
    const combined: SteamCatalogMatch[] = [];
    for (const sec of featuredSections) {
      for (const item of sec.items) {
        if (!seen.has(item.appId)) {
          seen.add(item.appId);
          combined.push(item);
        }
      }
    }
    return combined;
  })();

  const visibleCards: StoreGameCard[] = (() => {
    if (query.trim()) {
      return steamResults.map((h) => {
        const c = steamHitToCard(h);
        const sc = sourceCountFor(h.appId, h.title);
        return sc > 0 ? { ...c, sourceCount: sc } : c;
      });
    }
    if (activeTab === "in_sources") {
      return sourceMatches;
    }
    const items =
      activeTab === "all"
        ? allFeaturedItems
        : featuredSections.find((s) => s.key === activeTab)?.items ?? [];
    return items.map((h) => {
      const c = steamHitToCard(h);
      const sc = sourceCountFor(h.appId, h.title);
      return sc > 0 ? { ...c, sourceCount: sc } : c;
    });
  })();

  const heroCard = !query.trim() && !selectedCard ? visibleCards[0] ?? null : null;

  return (
    <div className="scroll-area">
      <div className="content-pad" style={{ display: "flex", flexDirection: "column", gap: 18 }}>
        {/* Single unified Store toolbar */}
        <div className="atlas-store-toolbar anim-in">
          <div style={{ display: "flex", alignItems: "center", gap: 12, flex: 1, minWidth: 240 }}>
            <div className="sb-search" style={{ flex: 1, maxWidth: 440 }}>
              <Search size={13} />
              <input
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (selectedCard) setSelectedCard(null);
                }}
                placeholder="Search Steam Store..."
              />
              {query && (
                <button className="win-btn" style={{ width: 20, height: 20 }} onClick={() => setQuery("")} title="Clear">
                  <X size={12} />
                </button>
              )}
            </div>
          </div>

          <button
            className="btn-subtle"
            style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12 }}
            onClick={() => openSettingsTab("sources")}
            title="Manage .json download sources in Settings"
          >
            <Settings size={13} />
            Sources{enabledSources.length > 0 ? ` (${enabledSources.length})` : ""}
          </button>
        </div>

        {/* UNIFIED STEAM STORE GAME DETAIL VIEW */}
        {selectedCard && (() => {
          const meta = selectedDetails;
          const displayTitle = meta?.canonicalTitle || selectedCard.title;
          const developer = meta?.developer || selectedCard.developer;
          const releaseYear = meta?.releaseYear ?? selectedCard.releaseYear;
          const summary = meta?.summary || selectedCard.summary;
          const genres = meta?.genres?.length ? meta.genres : selectedCard.genres ?? [];
          const protonTier = meta?.protonTier || selectedCard.protonTier;
          const hero = meta?.heroUrl ?? selectedCard.heroUrl ?? meta?.headerUrl ?? selectedCard.headerUrl;
          const logoUrl = meta?.logoUrl ?? selectedCard.logoUrl;
          const screenshots = meta?.screenshots?.length ? meta.screenshots : selectedCard.screenshots ?? [];
          const appId = meta?.steamAppId ?? selectedCard.steamAppId ?? null;

          return (
            <div className="atlas-store-detail anim-in">
              <div className="atlas-store-detail-hero">
                {hero ? (
                  <img src={hero} alt={displayTitle} />
                ) : (
                  <div className="atlas-store-detail-fallback">
                    <span>{displayTitle.slice(0, 2).toUpperCase()}</span>
                  </div>
                )}
                <div className="atlas-store-detail-scrim" />
                <div className="atlas-store-detail-head">
                  <button
                    className="btn-subtle"
                    style={{ display: "inline-flex", alignItems: "center", gap: 5, alignSelf: "flex-start" }}
                    onClick={() => setSelectedCard(null)}
                  >
                    <ArrowLeft size={13} /> Back to Store
                  </button>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-end", gap: 16, flexWrap: "wrap" }}>
                    <div>
                      {logoUrl ? (
                        <img
                          src={logoUrl}
                          alt={displayTitle}
                          style={{ maxHeight: 58, maxWidth: 300, objectFit: "contain", marginBottom: 6, display: "block" }}
                          onError={(e) => {
                            (e.currentTarget as HTMLImageElement).style.display = "none";
                          }}
                        />
                      ) : null}
                      <h1 style={{ margin: 0, fontSize: logoUrl ? 20 : 28, letterSpacing: "-0.02em" }}>{displayTitle}</h1>
                      <div style={{ fontSize: 12.5, color: "var(--fg-2)", marginTop: 4 }}>
                        {[
                          developer,
                          releaseYear ? String(releaseYear) : null,
                          genres.slice(0, 3).join(", "),
                          meta?.priceLabel ?? selectedCard.priceLabel,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </div>
                    </div>
                    <button className="btn-accent" onClick={() => void handleAddCardToLibrary(selectedCard, meta)}>
                      + Add to Library
                    </button>
                  </div>
                </div>
              </div>

              <div style={{ padding: 22, display: "flex", flexDirection: "column", gap: 20 }}>
                {selectedDetailsLoading && !summary && (
                  <div style={{ fontSize: 12.5, color: "var(--fg-3)", display: "flex", alignItems: "center", gap: 8 }}>
                    <RefreshCw size={13} className="spin" /> Fetching SteamCMD PICS &amp; Storepage details...
                  </div>
                )}

                {summary && (
                  <p style={{ margin: 0, fontSize: 13.5, color: "var(--fg-2)", lineHeight: 1.65, maxWidth: 860 }}>
                    {summary}
                  </p>
                )}

                <ScreenshotGallery screenshots={screenshots} title={displayTitle} />

                <SteamPicsStrip
                  steamAppId={appId}
                  reviewPercentage={meta?.reviewPercentage ?? selectedCard.reviewPercentage}
                  recommendations={meta?.recommendations ?? selectedCard.recommendations}
                  metascore={meta?.metascore ?? selectedCard.metascore}
                  steamDeckCategory={meta?.steamDeckCategory ?? selectedCard.steamDeckCategory}
                  protonTier={protonTier}
                  platforms={meta?.platforms?.length ? meta.platforms : selectedCard.platforms}
                  buildId={meta?.buildId ?? selectedCard.buildId}
                  installDir={meta?.installDir ?? selectedCard.installDir}
                  depotSizeBytes={meta?.depotSizeBytes ?? selectedCard.depotSizeBytes}
                  achievementsTotal={meta?.achievementsTotal ?? selectedCard.achievementsTotal}
                  publisher={meta?.publisher ?? selectedCard.publisher}
                  launchExecutables={meta?.launchExecutables?.length ? meta.launchExecutables : selectedCard.launchExecutables}
                />

                {/* Download Options provided transparently by all enabled .json sources */}
                <div style={{ display: "flex", flexDirection: "column", gap: 10, paddingTop: 12, borderTop: "1px solid var(--line-1)" }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
                    <strong style={{ fontSize: 14 }}>
                      Download Options ({detailLoading ? "..." : detailReleases.length})
                    </strong>
                    <button className="btn-subtle" style={{ fontSize: 12 }} onClick={() => openSettingsTab("sources")}>
                      {sources.length === 0 ? "Add .json Sources in Settings" : `Manage Sources (${enabledSources.length})`}
                    </button>
                  </div>

                  {!detailLoading && detailReleases.length === 0 && (
                    <div style={{ fontSize: 12.5, color: "var(--fg-3)", padding: "10px 12px", borderRadius: "var(--r-sm)", background: "var(--bg-elevated)", border: "1px solid var(--line-1)" }}>
                      {sources.length === 0
                        ? "No .json sources configured yet. Add your source links in Settings > Game Sources to see download options for Steam games here."
                        : `No matching release found for "${displayTitle}" across your ${enabledSources.length} enabled source(s).`}
                    </div>
                  )}

                  {detailReleases.map((item) => (
                    <div key={item.id} className="atlas-release-row">
                      <div style={{ minWidth: 0, flex: 1, display: "flex", flexDirection: "column", gap: 3 }}>
                        <strong style={{ fontSize: 13.5, color: "var(--fg-1)", wordBreak: "break-word" }}>{item.title}</strong>
                        <span style={{ fontSize: 12, color: "var(--fg-3)" }}>
                          {[item.sourceName, item.sizeLabel, item.uploadDate].filter(Boolean).join(" · ")}
                        </span>
                      </div>

                      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "flex-end", flexShrink: 0 }}>
                        {item.transfers.map((tr, idx) => {
                          const isTorrent = tr.protocol === "torrent" || tr.uri.startsWith("magnet:?");
                          return (
                            <button
                              key={`${item.id}-${idx}`}
                              className={isTorrent ? "btn-subtle" : "btn-accent"}
                              style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12, padding: "7px 13px" }}
                              onClick={() =>
                                void addCatalogGameAndDownload({
                                  title: displayTitle,
                                  steamAppId: appId ?? item.steamAppId,
                                  summary,
                                  sizeLabel: item.sizeLabel,
                                  sizeBytes: item.sizeBytes,
                                  protocol: isTorrent ? "torrent" : "https",
                                  uri: tr.uri,
                                  sha256: tr.sha256,
                                }).catch((err) => showToast(String(err)))
                              }
                            >
                              {isTorrent ? <Magnet size={13} /> : <Download size={13} />}
                              {isTorrent ? "Magnet" : "Download"}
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
        })()}

        {/* UNIFIED STEAM STORE GRID */}
        {!selectedCard && (
          <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
            {steamError && (
              <div style={{ fontSize: 12.5, color: "var(--danger)", padding: "10px 12px", borderRadius: "var(--r-sm)", background: "rgba(220,76,76,0.12)" }}>
                Steam Store lookup failed: {steamError}
              </div>
            )}

            {heroCard && (
              <div className="atlas-store-hero anim-in" onClick={() => setSelectedCard(heroCard)}>
                {heroCard.heroUrl || heroCard.headerUrl ? (
                  <img src={heroCard.heroUrl || heroCard.headerUrl || ""} alt={heroCard.title} />
                ) : (
                  <div className="atlas-store-detail-fallback">
                    <span>{heroCard.title.slice(0, 2).toUpperCase()}</span>
                  </div>
                )}
                <div className="atlas-store-hero-scrim" />
                <div className="atlas-store-hero-body">
                  <span className="gd-eyebrow">
                    {[
                      activeTab === "in_sources" ? "In Your Sources" : "Steam Store",
                      heroCard.priceLabel,
                      heroCard.sourceCount > 0 ? `${heroCard.sourceCount} source${heroCard.sourceCount === 1 ? "" : "s"}` : null,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                  <h2>{heroCard.title}</h2>
                  <p>
                    {heroCard.summary ||
                      "Live Steam Store catalog & SteamCMD.net PICS metadata — click for screenshots, build info, and download options."}
                  </p>
                  <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
                    <button
                      className="btn-accent"
                      style={{ padding: "8px 16px" }}
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedCard(heroCard);
                      }}
                    >
                      View Game &amp; Downloads
                    </button>
                    <button
                      className="btn-subtle"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleAddCardToLibrary(heroCard);
                      }}
                    >
                      + Add to Library
                    </button>
                  </div>
                </div>
              </div>
            )}

            {!query.trim() && (featuredSections.length > 0 || sourceMatches.length > 0) && (
              <div className="filter-strip">
                <button
                  className={`chip ${activeTab === "all" ? "active" : ""}`}
                  onClick={() => setActiveTab("all")}
                >
                  All Featured ({allFeaturedItems.length})
                </button>
                {sourceMatches.length > 0 && (
                  <button
                    className={`chip ${activeTab === "in_sources" ? "active" : ""}`}
                    onClick={() => setActiveTab("in_sources")}
                  >
                    In Your Sources ({sourceMatches.length})
                  </button>
                )}
                {featuredSections.map((sec) => (
                  <button
                    key={sec.key}
                    className={`chip ${activeTab === sec.key ? "active" : ""}`}
                    onClick={() => setActiveTab(sec.key)}
                  >
                    {sec.title} ({sec.items.length})
                  </button>
                ))}
              </div>
            )}

            {(featuredLoading || steamLoading) && visibleCards.length === 0 ? (
              <div className="atlas-empty-box" style={{ marginTop: 20 }}>
                <RefreshCw size={20} className="spin" style={{ color: "var(--accent)" }} />
                <strong style={{ fontSize: 15 }}>Loading Steam Store...</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  Pulling live catalog, SteamCMD PICS info, and storepage screenshots.
                </span>
              </div>
            ) : visibleCards.length === 0 ? (
              <div className="atlas-empty-box" style={{ marginTop: 20 }}>
                <Search size={20} style={{ color: "var(--fg-3)" }} />
                <strong style={{ fontSize: 15 }}>No games matched</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  {query.trim() ? `No Steam Store results for "${query}".` : "Type any game title above to search the Steam Store."}
                </span>
              </div>
            ) : (
              <div className="atlas-store-grid">
                {visibleCards.map((card) => (
                  <button
                    key={card.steamAppId ? `s-${card.steamAppId}` : card.dedupKey}
                    className="atlas-store-card"
                    onClick={() => setSelectedCard(card)}
                  >
                    <div className="atlas-steam-art">
                      {card.headerUrl ? (
                        <img src={card.headerUrl} alt={card.title} loading="lazy" />
                      ) : (
                        <div className="atlas-art-placeholder">
                          <span>{card.title.slice(0, 2).toUpperCase()}</span>
                          <small>Steam</small>
                        </div>
                      )}
                    </div>
                    <div className="atlas-store-card-body">
                      <strong>{card.title}</strong>
                      <span>
                        {[
                          card.sourceCount > 0 ? `${card.sourceCount} source${card.sourceCount === 1 ? "" : "s"}` : null,
                          card.priceLabel,
                          card.metascore ? `Metacritic ${card.metascore}` : null,
                          card.developer,
                        ]
                          .filter(Boolean)
                          .slice(0, 2)
                          .join(" · ") || (card.steamAppId ? `AppID ${card.steamAppId}` : "Game")}
                      </span>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      {downloadTarget && (
        <DownloadOptionsModal target={downloadTarget} onClose={() => setDownloadTarget(null)} />
      )}
    </div>
  );
};
