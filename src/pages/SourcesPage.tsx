import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  Download,
  Globe,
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

const PAGE_SIZE = 48;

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
    sourceNames: ["Steam Store"],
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

  // Default to live Steam Store when no JSON feeds are configured yet; switch to My Sources when feeds exist
  const [mode, setMode] = useState<"steam" | "browse">(sources.length > 0 ? "browse" : "steam");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<"newest" | "sources" | "title" | "size">("newest");
  const [activeSourceId, setActiveSourceId] = useState<string | null>(null);

  // Deduplicated JSON Sources Store Grid state
  const [storeGames, setStoreGames] = useState<StoreGameCard[]>([]);
  const [storeTotal, setStoreTotal] = useState(0);
  const [storeLoading, setStoreLoading] = useState(false);
  const [artOverrides, setArtOverrides] = useState<Record<string, ResolvedStoreArt>>({});
  const artRequestedRef = useRef<Set<string>>(new Set());

  // Live Steam Store Featured + Search state
  const [featuredSections, setFeaturedSections] = useState<SteamFeaturedSection[]>([]);
  const [activeSectionKey, setActiveSectionKey] = useState<string>("all");
  const [featuredLoading, setFeaturedLoading] = useState(false);
  const [steamResults, setSteamResults] = useState<SteamCatalogMatch[]>([]);
  const [steamLoading, setSteamLoading] = useState(false);
  const [steamError, setSteamError] = useState<string | null>(null);

  // Unified in-page Store Game Detail view (works for both Steam Store & JSON Source games)
  const [selectedCard, setSelectedCard] = useState<StoreGameCard | null>(null);
  const [selectedDetails, setSelectedDetails] = useState<ResolvedStoreArt | null>(null);
  const [selectedDetailsLoading, setSelectedDetailsLoading] = useState(false);
  const [detailReleases, setDetailReleases] = useState<SourceCatalogItem[]>([]);
  const [detailLoading, setDetailLoading] = useState(false);
  const [downloadTarget, setDownloadTarget] = useState<DownloadTarget | null>(null);

  // Load real live Steam Featured Categories once on mount
  useEffect(() => {
    let active = true;
    setFeaturedLoading(true);
    void ipc
      .fetchSteamFeaturedCatalog()
      .then((sections) => {
        if (!active) return;
        setFeaturedSections(sections);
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

  const loadStoreGrid = useCallback(
    async (appendOffset = 0) => {
      setStoreLoading(true);
      try {
        const res = await ipc.browseStoreCatalog({
          query,
          sourceId: activeSourceId,
          sort,
          limit: PAGE_SIZE,
          offset: appendOffset,
        });
        setStoreTotal(res.total);
        setStoreGames((prev) => (appendOffset > 0 ? [...prev, ...res.games] : res.games));
      } catch (err) {
        showToast(String(err));
      } finally {
        setStoreLoading(false);
      }
    },
    [query, activeSourceId, sort, showToast]
  );

  useEffect(() => {
    if (mode === "browse") {
      const t = setTimeout(() => void loadStoreGrid(0), 90);
      return () => clearTimeout(t);
    }
  }, [mode, sourcesRevision, loadStoreGrid]);

  // Lazily resolve & SQLite-cache SteamCMD PICS + Steam Store metadata for visible JSON Source cards
  useEffect(() => {
    if (mode !== "browse" || storeGames.length === 0) return;
    let cancelled = false;
    const missing = storeGames
      .filter(
        (g) =>
          (!g.headerUrl || !g.summary) &&
          !artOverrides[g.normalizedTitle] &&
          !artRequestedRef.current.has(g.normalizedTitle)
      )
      .slice(0, 12);
    if (missing.length === 0) return;

    missing.forEach((g) => artRequestedRef.current.add(g.normalizedTitle));

    void (async () => {
      for (const card of missing) {
        if (cancelled) break;
        try {
          const meta = await ipc.resolveStoreGameArtwork(
            card.normalizedTitle,
            card.title,
            card.steamAppId ?? null
          );
          if (!cancelled) {
            setArtOverrides((prev) => ({ ...prev, [card.normalizedTitle]: meta }));
          }
        } catch {
          // Non-fatal
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [mode, storeGames, artOverrides]);

  // Load full SteamCMD.net PICS + Steam Store screenshots + JSON Source download options when opening a game detail
  useEffect(() => {
    if (!selectedCard) {
      setSelectedDetails(null);
      setDetailReleases([]);
      return;
    }
    let active = true;
    const existing = artOverrides[selectedCard.normalizedTitle];
    const appId = selectedCard.steamAppId ?? existing?.steamAppId ?? null;

    setSelectedDetailsLoading(true);
    const metaPromise = appId
      ? ipc.fetchSteamGameDetails(appId, selectedCard.title)
      : ipc.resolveStoreGameArtwork(selectedCard.normalizedTitle, selectedCard.title, null);

    void metaPromise
      .then((det) => {
        if (!active) return;
        setSelectedDetails(det);
        setArtOverrides((prev) => ({ ...prev, [selectedCard.normalizedTitle]: det }));
      })
      .catch(() => {
        if (active) setSelectedDetails(existing ?? null);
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

  // Live Steam Store search
  useEffect(() => {
    if (mode !== "steam") return;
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
    }, 280);
    return () => clearTimeout(t);
  }, [mode, query]);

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
  const currentSteamSection =
    activeSectionKey === "all"
      ? null
      : featuredSections.find((s) => s.key === activeSectionKey) ?? null;
  const visibleSteamItems = query.trim()
    ? steamResults
    : activeSectionKey === "all"
      ? allFeaturedItems
      : currentSteamSection?.items ?? [];
  const featuredSteamHero =
    !query.trim() && mode === "steam" && !selectedCard ? visibleSteamItems[0] ?? null : null;
  const featuredSourceHero =
    !query.trim() && !activeSourceId && mode === "browse" && !selectedCard
      ? storeGames.find((g) => Boolean(g.heroUrl || g.headerUrl || artOverrides[g.normalizedTitle]?.headerUrl)) ??
        storeGames[0]
      : null;

  return (
    <div className="scroll-area">
      <div className="content-pad" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
        {/* Calm Store Toolbar */}
        <div className="atlas-store-toolbar anim-in">
          <div style={{ display: "flex", alignItems: "center", gap: 12, flex: 1, minWidth: 240 }}>
            <div data-slot="view-switcher">
              <button
                className={`vs-btn ${mode === "steam" ? "active" : ""}`}
                onClick={() => {
                  setMode("steam");
                  setSelectedCard(null);
                }}
              >
                Steam Store
              </button>
              <button
                className={`vs-btn ${mode === "browse" ? "active" : ""}`}
                onClick={() => {
                  setMode("browse");
                  setSelectedCard(null);
                }}
              >
                My Sources{sources.length > 0 ? ` (${sources.length})` : ""}
              </button>
            </div>

            <div className="sb-search" style={{ flex: 1, maxWidth: 380 }}>
              <Search size={13} />
              <input
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (selectedCard) setSelectedCard(null);
                }}
                placeholder={mode === "steam" ? "Search live Steam Store..." : "Search indexed JSON sources..."}
              />
              {query && (
                <button className="win-btn" style={{ width: 20, height: 20 }} onClick={() => setQuery("")} title="Clear">
                  <X size={12} />
                </button>
              )}
            </div>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            {mode === "browse" && !selectedCard && storeGames.length > 1 && (
              <select
                value={sort}
                onChange={(e) => setSort(e.target.value as "newest" | "sources" | "title" | "size")}
                style={{
                  background: "var(--bg-surface)",
                  border: "1px solid var(--line-1)",
                  borderRadius: "var(--r-sm)",
                  padding: "5px 9px",
                  fontSize: 12,
                  color: "var(--fg-2)",
                }}
                title="Sort games"
              >
                <option value="newest">Newest</option>
                <option value="sources">Most Sources</option>
                <option value="title">A to Z</option>
                <option value="size">Largest</option>
              </select>
            )}
            <button
              className="btn-subtle"
              style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12 }}
              onClick={() => openSettingsTab("sources")}
              title="Configure .json game sources in Settings"
            >
              <Settings size={13} />
              Sources{sources.length > 0 ? ` (${sources.length})` : ""}
            </button>
          </div>
        </div>

        {/* UNIFIED IN-PAGE STORE GAME DETAIL VIEW (SteamCMD PICS + Storepage Screenshots + Download Options) */}
        {selectedCard && (() => {
          const meta = selectedDetails ?? artOverrides[selectedCard.normalizedTitle] ?? null;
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

                {/* Official Storepage Pictures / Screenshots Gallery with Lightbox */}
                <ScreenshotGallery screenshots={screenshots} title={displayTitle} />

                {/* Live SteamCMD.net PICS & Steam Store Metadata Strip */}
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

                {/* Matched JSON Source Download Options */}
                <div style={{ display: "flex", flexDirection: "column", gap: 10, paddingTop: 12, borderTop: "1px solid var(--line-1)" }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
                    <strong style={{ fontSize: 14 }}>
                      Download Options ({detailLoading ? "..." : detailReleases.length})
                    </strong>
                    {sources.length === 0 ? (
                      <button className="btn-subtle" style={{ fontSize: 12 }} onClick={() => openSettingsTab("sources")}>
                        Add .json Sources in Settings
                      </button>
                    ) : (
                      <span style={{ fontSize: 12, color: "var(--fg-3)" }}>
                        Matched across {enabledSources.length} enabled JSON source{enabledSources.length === 1 ? "" : "s"}
                      </span>
                    )}
                  </div>

                  {!detailLoading && detailReleases.length === 0 && (
                    <div style={{ fontSize: 12.5, color: "var(--fg-3)", padding: "10px 12px", borderRadius: "var(--r-sm)", background: "var(--bg-elevated)", border: "1px solid var(--line-1)" }}>
                      {sources.length === 0
                        ? "No user JSON sources configured yet. Add your own .json source links or files in Settings > Game Sources to see download options here."
                        : `No matching release found for "${displayTitle}" in your enabled JSON sources.`}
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

        {/* MODE 1: LIVE STEAM STORE (Featured Categories + Live Search + Click -> SteamCMD PICS + Screenshots) */}
        {mode === "steam" && !selectedCard && (
          <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
            {steamError && (
              <div style={{ fontSize: 12.5, color: "var(--danger)", padding: "10px 12px", borderRadius: "var(--r-sm)", background: "rgba(220,76,76,0.12)" }}>
                Steam Store lookup failed: {steamError}
              </div>
            )}

            {/* Featured Steam Hero */}
            {featuredSteamHero && (
              <div
                className="atlas-store-hero anim-in"
                onClick={() => setSelectedCard(steamHitToCard(featuredSteamHero))}
              >
                <img src={featuredSteamHero.heroUrl || featuredSteamHero.headerUrl} alt={featuredSteamHero.title} />
                <div className="atlas-store-hero-scrim" />
                <div className="atlas-store-hero-body">
                  <span className="gd-eyebrow">
                    {[currentSteamSection?.title ?? "Steam Store", featuredSteamHero.priceLabel].filter(Boolean).join(" · ")}
                  </span>
                  <h2>{featuredSteamHero.title}</h2>
                  <p>Live from Steam Store &amp; SteamCMD.net PICS — click for full screenshots, build info, and source matches.</p>
                  <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
                    <button
                      className="btn-accent"
                      style={{ padding: "8px 16px" }}
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedCard(steamHitToCard(featuredSteamHero));
                      }}
                    >
                      Inspect Game &amp; Screenshots
                    </button>
                    <button
                      className="btn-subtle"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleAddCardToLibrary(steamHitToCard(featuredSteamHero));
                      }}
                    >
                      + Add to Library
                    </button>
                  </div>
                </div>
              </div>
            )}

            {/* Category filter chips when not searching */}
            {!query.trim() && featuredSections.length > 0 && (
              <div className="filter-strip">
                <button
                  className={`chip ${activeSectionKey === "all" ? "active" : ""}`}
                  onClick={() => setActiveSectionKey("all")}
                >
                  All Featured ({allFeaturedItems.length})
                </button>
                {featuredSections.map((sec) => (
                  <button
                    key={sec.key}
                    className={`chip ${activeSectionKey === sec.key ? "active" : ""}`}
                    onClick={() => setActiveSectionKey(sec.key)}
                  >
                    {sec.title} ({sec.items.length})
                  </button>
                ))}
              </div>
            )}

            {(featuredLoading || steamLoading) && visibleSteamItems.length === 0 ? (
              <div className="atlas-empty-box" style={{ marginTop: 20 }}>
                <RefreshCw size={20} className="spin" style={{ color: "var(--accent)" }} />
                <strong style={{ fontSize: 15 }}>Loading live Steam Store...</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  Pulling live catalog, PICS info, and storepage screenshots directly from Steam.
                </span>
              </div>
            ) : visibleSteamItems.length === 0 ? (
              <div className="atlas-empty-box" style={{ marginTop: 20 }}>
                <Search size={20} style={{ color: "var(--fg-3)" }} />
                <strong style={{ fontSize: 15 }}>No Steam games matched</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  {query.trim() ? `No Steam Store results for "${query}".` : "Type any game title above to search the live Steam Store."}
                </span>
              </div>
            ) : (
              <div className="atlas-store-grid">
                {visibleSteamItems.map((hit) => (
                  <button
                    key={hit.appId}
                    className="atlas-store-card"
                    onClick={() => setSelectedCard(steamHitToCard(hit))}
                  >
                    <div className="atlas-steam-art">
                      <img src={hit.headerUrl} alt={hit.title} loading="lazy" />
                    </div>
                    <div className="atlas-store-card-body">
                      <strong>{hit.title}</strong>
                      <span>
                        {[hit.priceLabel, hit.metascore ? `Metacritic ${hit.metascore}` : null, `AppID ${hit.appId}`]
                          .filter(Boolean)
                          .slice(0, 2)
                          .join(" · ")}
                      </span>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {/* MODE 2: USER'S IMPORTED JSON SOURCES STORE VIEW */}
        {mode === "browse" && !selectedCard && (
          <>
            {sources.length === 0 ? (
              <div className="atlas-empty-box anim-in" style={{ marginTop: 32 }}>
                <Globe size={28} style={{ color: "var(--accent)", opacity: 0.9 }} />
                <strong style={{ fontSize: 17 }}>No JSON game sources configured yet</strong>
                <span style={{ fontSize: 13, color: "var(--fg-2)", maxWidth: 460, lineHeight: 1.5 }}>
                  Add your own <code>.json</code> game source links or files in Settings. Every game is automatically enriched with real SteamCMD.net PICS metadata and Storepage screenshots.
                </span>
                <div style={{ display: "flex", gap: 10, marginTop: 8 }}>
                  <button className="btn-accent" onClick={() => openSettingsTab("sources")}>
                    Add Sources in Settings
                  </button>
                  <button className="btn-subtle" onClick={() => setMode("steam")}>
                    Browse Live Steam Store
                  </button>
                </div>
              </div>
            ) : storeGames.length === 0 && !storeLoading ? (
              <div className="atlas-empty-box anim-in" style={{ marginTop: 24 }}>
                <Search size={20} style={{ color: "var(--fg-3)" }} />
                <strong style={{ fontSize: 15 }}>No games found</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  {query
                    ? `No games in your sources matched "${query}".`
                    : "Enable a source or refresh feeds in Settings to populate your sources."}
                </span>
              </div>
            ) : (
              <>
                {featuredSourceHero && (() => {
                  const meta = artOverrides[featuredSourceHero.normalizedTitle];
                  const displayTitle = meta?.canonicalTitle || featuredSourceHero.title;
                  const developer = meta?.developer || featuredSourceHero.developer;
                  const releaseYear = meta?.releaseYear ?? featuredSourceHero.releaseYear;
                  const genres = meta?.genres?.length ? meta.genres : featuredSourceHero.genres ?? [];
                  const summary = meta?.summary || featuredSourceHero.summary;
                  const hero =
                    meta?.heroUrl ?? featuredSourceHero.heroUrl ?? meta?.headerUrl ?? featuredSourceHero.headerUrl;
                  return (
                    <div className="atlas-store-hero anim-in" onClick={() => setSelectedCard(featuredSourceHero)}>
                      {hero ? (
                        <img src={hero} alt={displayTitle} />
                      ) : (
                        <div className="atlas-store-detail-fallback">
                          <span>{displayTitle.slice(0, 2).toUpperCase()}</span>
                        </div>
                      )}
                      <div className="atlas-store-hero-scrim" />
                      <div className="atlas-store-hero-body">
                        <span className="gd-eyebrow">
                          {[developer, releaseYear ? String(releaseYear) : null, genres[0]].filter(Boolean).join(" · ") || "Featured in Sources"}
                        </span>
                        <h2>{displayTitle}</h2>
                        <p style={{ display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>
                          {summary || [featuredSourceHero.sizeLabel, featuredSourceHero.sourceNames[0]].filter(Boolean).join(" · ")}
                        </p>
                        <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
                          <button
                            className="btn-accent"
                            style={{ padding: "8px 16px" }}
                            onClick={(e) => {
                              e.stopPropagation();
                              setSelectedCard(featuredSourceHero);
                            }}
                          >
                            View Downloads &amp; Info
                          </button>
                          <button
                            className="btn-subtle"
                            onClick={(e) => {
                              e.stopPropagation();
                              void handleAddCardToLibrary(featuredSourceHero, meta);
                            }}
                          >
                            + Add to Library
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })()}

                {enabledSources.length > 1 && (
                  <div className="filter-strip">
                    <button
                      className={`chip ${activeSourceId === null ? "active" : ""}`}
                      onClick={() => setActiveSourceId(null)}
                    >
                      All ({storeTotal})
                    </button>
                    {enabledSources.map((src) => (
                      <button
                        key={src.id}
                        className={`chip ${activeSourceId === src.id ? "active" : ""}`}
                        onClick={() => setActiveSourceId(src.id)}
                      >
                        {src.name}
                      </button>
                    ))}
                  </div>
                )}

                <div className="atlas-store-grid">
                  {storeGames.map((card) => {
                    const meta = artOverrides[card.normalizedTitle];
                    const displayTitle = meta?.canonicalTitle || card.title;
                    const developer = meta?.developer || card.developer;
                    const releaseYear = meta?.releaseYear ?? card.releaseYear;
                    const genres = meta?.genres?.length ? meta.genres : card.genres ?? [];
                    const headerUrl = meta?.headerUrl ?? card.headerUrl ?? null;
                    const subtitle =
                      [developer, releaseYear ? String(releaseYear) : null, genres[0]]
                        .filter(Boolean)
                        .slice(0, 2)
                        .join(" · ") ||
                      [card.sizeLabel, card.sourceCount > 1 ? `${card.sourceCount} sources` : card.sourceNames[0]]
                        .filter(Boolean)
                        .join(" · ");

                    return (
                      <button
                        key={card.normalizedTitle || card.dedupKey}
                        className="atlas-store-card"
                        onClick={() => setSelectedCard(card)}
                      >
                        <div className="atlas-steam-art">
                          {headerUrl ? (
                            <img src={headerUrl} alt={displayTitle} loading="lazy" />
                          ) : (
                            <div className="atlas-art-placeholder">
                              <span>{displayTitle.slice(0, 2).toUpperCase()}</span>
                              <small>{card.sourceNames[0] ?? "Source"}</small>
                            </div>
                          )}
                        </div>
                        <div className="atlas-store-card-body">
                          <strong>{displayTitle}</strong>
                          <span>{subtitle}</span>
                        </div>
                      </button>
                    );
                  })}
                </div>

                {storeGames.length < storeTotal && (
                  <div style={{ display: "flex", justifyContent: "center", paddingTop: 4 }}>
                    <button
                      className="btn-subtle"
                      disabled={storeLoading}
                      onClick={() => void loadStoreGrid(storeGames.length)}
                    >
                      {storeLoading ? "Loading..." : `Show More (${storeTotal - storeGames.length} remaining)`}
                    </button>
                  </div>
                )}
              </>
            )}
          </>
        )}
      </div>

      {downloadTarget && (
        <DownloadOptionsModal target={downloadTarget} onClose={() => setDownloadTarget(null)} />
      )}
    </div>
  );
};
