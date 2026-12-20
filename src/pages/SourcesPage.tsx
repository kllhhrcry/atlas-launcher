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
import { ipc } from "../lib/ipc";
import { useLauncherStore } from "../stores/useLauncherStore";
import type { ResolvedStoreArt, SourceCatalogItem, SteamCatalogMatch, StoreGameCard } from "../types";

const PAGE_SIZE = 48;

export const SourcesPage: React.FC = () => {
  const sources = useLauncherStore((s) => s.sources);
  const sourcesRevision = useLauncherStore((s) => s.sourcesRevision);
  const games = useLauncherStore((s) => s.games);
  const openSettingsTab = useLauncherStore((s) => s.openSettingsTab);
  const addCatalogGameAndDownload = useLauncherStore((s) => s.addCatalogGameAndDownload);
  const openGame = useLauncherStore((s) => s.openGame);
  const showToast = useLauncherStore((s) => s.showToast);

  const [mode, setMode] = useState<"browse" | "steam">("browse");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<"newest" | "sources" | "title" | "size">("newest");
  const [activeSourceId, setActiveSourceId] = useState<string | null>(null);

  // Deduplicated Store Grid state
  const [storeGames, setStoreGames] = useState<StoreGameCard[]>([]);
  const [storeTotal, setStoreTotal] = useState(0);
  const [storeLoading, setStoreLoading] = useState(false);
  const [artOverrides, setArtOverrides] = useState<Record<string, ResolvedStoreArt>>({});
  const artRequestedRef = useRef<Set<string>>(new Set());

  // Selected Store Game Detail view
  const [selectedCard, setSelectedCard] = useState<StoreGameCard | null>(null);
  const [detailReleases, setDetailReleases] = useState<SourceCatalogItem[]>([]);
  const [detailLoading, setDetailLoading] = useState(false);

  // Steam Store search state
  const [steamResults, setSteamResults] = useState<SteamCatalogMatch[]>([]);
  const [steamLoading, setSteamLoading] = useState(false);
  const [steamError, setSteamError] = useState<string | null>(null);
  const [downloadTarget, setDownloadTarget] = useState<DownloadTarget | null>(null);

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

  // Lazily resolve & SQLite-cache full canonical Steam Store metadata + art for visible Store cards.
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
          // Non-fatal fallback
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [mode, storeGames, artOverrides]);

  // Load all matching releases when opening an in-page Store Game Detail view
  useEffect(() => {
    if (!selectedCard) return;
    let active = true;
    setDetailLoading(true);
    const resolvedArt = artOverrides[selectedCard.normalizedTitle];
    const appId = selectedCard.steamAppId ?? resolvedArt?.steamAppId ?? null;
    void ipc
      .matchGameDownloadOptions(selectedCard.normalizedTitle || selectedCard.title, appId)
      .then((rows) => {
        if (active) setDetailReleases(rows);
      })
      .catch((err) => {
        if (active) showToast(String(err));
      })
      .finally(() => {
        if (active) setDetailLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedCard, artOverrides, sourcesRevision, showToast]);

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

  const handleAddCardToLibrary = async (card: StoreGameCard) => {
    const art = artOverrides[card.normalizedTitle];
    try {
      const g = await ipc.addCatalogGameToLibrary({
        title: card.title,
        steamAppId: card.steamAppId ?? art?.steamAppId ?? null,
        summary: `Available from ${card.sourceNames.join(", ")}`,
        sizeLabel: card.sizeLabel,
        sizeBytes: card.sizeBytes,
      });
      const updatedGames = await ipc.listGames();
      useLauncherStore.setState({ games: updatedGames.length ? updatedGames : [g, ...games] });
      openGame(g.id);
      showToast(`Added "${card.title}" to your Library`);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleAddSteamGameToLibrary = async (hit: SteamCatalogMatch) => {
    try {
      const g = await ipc.addCatalogGameToLibrary({
        title: hit.title,
        steamAppId: hit.appId,
        summary: hit.priceLabel ? `Steam Store (${hit.priceLabel})` : "Added from Steam Store catalog",
      });
      const updatedGames = await ipc.listGames();
      useLauncherStore.setState({ games: updatedGames.length ? updatedGames : [g, ...games] });
      openGame(g.id);
      showToast(`Added "${hit.title}" to your Library`);
    } catch (err) {
      showToast(String(err));
    }
  };

  const enabledSources = sources.filter((s) => s.enabled);
  const featured =
    !query.trim() && !activeSourceId && mode === "browse" && !selectedCard
      ? storeGames.find((g) => Boolean(g.heroUrl || g.headerUrl || artOverrides[g.normalizedTitle]?.headerUrl)) ?? storeGames[0]
      : null;

  return (
    <div className="scroll-area">
      <div className="content-pad" style={{ display: "flex", flexDirection: "column", gap: 20 }}>
        {/* Single calm, minimal Store toolbar */}
        <div className="atlas-store-toolbar anim-in">
          <div style={{ display: "flex", alignItems: "center", gap: 12, flex: 1, minWidth: 240 }}>
            <div data-slot="view-switcher">
              <button
                className={`vs-btn ${mode === "browse" ? "active" : ""}`}
                onClick={() => {
                  setMode("browse");
                  setSelectedCard(null);
                }}
              >
                Store
              </button>
              <button
                className={`vs-btn ${mode === "steam" ? "active" : ""}`}
                onClick={() => {
                  setMode("steam");
                  setSelectedCard(null);
                }}
              >
                Steam Catalog
              </button>
            </div>

            <div className="sb-search" style={{ flex: 1, maxWidth: 360 }}>
              <Search size={13} />
              <input
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (selectedCard) setSelectedCard(null);
                }}
                placeholder={mode === "steam" ? "Search Steam catalog..." : "Search store..."}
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
                style={{ background: "var(--bg-surface)", border: "1px solid var(--line-1)", borderRadius: "var(--r-sm)", padding: "5px 9px", fontSize: 12, color: "var(--fg-2)" }}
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

        {/* IN-PAGE STORE GAME DETAIL VIEW */}
        {selectedCard && (() => {
          const meta = artOverrides[selectedCard.normalizedTitle];
          const displayTitle = meta?.canonicalTitle || selectedCard.title;
          const developer = meta?.developer || selectedCard.developer;
          const releaseYear = meta?.releaseYear ?? selectedCard.releaseYear;
          const summary = meta?.summary || selectedCard.summary;
          const genres = meta?.genres?.length ? meta.genres : selectedCard.genres ?? [];
          const protonTier = meta?.protonTier || selectedCard.protonTier;
          const hero = selectedCard.heroUrl ?? meta?.heroUrl ?? selectedCard.headerUrl ?? meta?.headerUrl;
          const logoUrl = selectedCard.logoUrl ?? meta?.logoUrl;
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
                        <img src={logoUrl} alt={displayTitle} style={{ maxHeight: 54, maxWidth: 280, objectFit: "contain", marginBottom: 6, display: "block" }} />
                      ) : (
                        <h1 style={{ margin: 0, fontSize: 28, letterSpacing: "-0.02em" }}>{displayTitle}</h1>
                      )}
                      <div style={{ fontSize: 12.5, color: "var(--fg-2)", marginTop: 4 }}>
                        {[
                          developer,
                          releaseYear ? String(releaseYear) : null,
                          genres.slice(0, 3).join(", "),
                          protonTier,
                        ]
                          .filter(Boolean)
                          .join(" · ") || selectedCard.sourceNames.join(" · ")}
                      </div>
                    </div>
                    <button className="btn-subtle" onClick={() => void handleAddCardToLibrary({ ...selectedCard, title: displayTitle })}>
                      + Add to Library
                    </button>
                  </div>
                </div>
              </div>

              <div style={{ padding: 20, display: "flex", flexDirection: "column", gap: 14 }}>
                {summary && (
                  <p style={{ margin: 0, fontSize: 13.5, color: "var(--fg-2)", lineHeight: 1.6, maxWidth: 780 }}>
                    {summary}
                  </p>
                )}

                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", paddingTop: summary ? 6 : 0, borderTop: summary ? "1px solid var(--line-1)" : "none" }}>
                  <strong style={{ fontSize: 14 }}>
                    Download Options ({detailLoading ? "..." : detailReleases.length})
                  </strong>
                  <span style={{ fontSize: 12, color: "var(--fg-3)" }}>
                    Release filenames shown below to pick your preferred version
                  </span>
                </div>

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
                                steamAppId: selectedCard.steamAppId ?? meta?.steamAppId ?? item.steamAppId,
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
          );
        })()}

        {/* MODE 1: CALM, ARTWORK-FIRST STORE VIEW */}
        {mode === "browse" && !selectedCard && (
          <>
            {sources.length === 0 ? (
              <div className="atlas-empty-box anim-in" style={{ marginTop: 32 }}>
                <Globe size={28} style={{ color: "var(--accent)", opacity: 0.9 }} />
                <strong style={{ fontSize: 17 }}>No game sources configured yet</strong>
                <span style={{ fontSize: 13, color: "var(--fg-2)", maxWidth: 440, lineHeight: 1.5 }}>
                  Add your <code>.json</code> game source links or files in Settings. Once added, your games appear right here automatically.
                </span>
                <div style={{ display: "flex", gap: 10, marginTop: 8 }}>
                  <button className="btn-accent" onClick={() => openSettingsTab("sources")}>
                    Add Sources in Settings
                  </button>
                  <button className="btn-subtle" onClick={() => setMode("steam")}>
                    Browse Steam Catalog
                  </button>
                </div>
              </div>
            ) : storeGames.length === 0 && !storeLoading ? (
              <div className="atlas-empty-box anim-in" style={{ marginTop: 24 }}>
                <Search size={20} style={{ color: "var(--fg-3)" }} />
                <strong style={{ fontSize: 15 }}>No games found</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>
                  {query
                    ? `No games in your Store matched "${query}".`
                    : "Enable a source or refresh feeds in Settings to populate the Store."}
                </span>
              </div>
            ) : (
              <>
                {/* Featured Store Hero Banner */}
                {featured && (() => {
                  const meta = artOverrides[featured.normalizedTitle];
                  const displayTitle = meta?.canonicalTitle || featured.title;
                  const developer = meta?.developer || featured.developer;
                  const releaseYear = meta?.releaseYear ?? featured.releaseYear;
                  const genres = meta?.genres?.length ? meta.genres : featured.genres ?? [];
                  const summary = meta?.summary || featured.summary;
                  const hero = featured.heroUrl ?? meta?.heroUrl ?? featured.headerUrl ?? meta?.headerUrl;
                  return (
                    <div
                      className="atlas-store-hero anim-in"
                      onClick={() => setSelectedCard(featured)}
                    >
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
                          {[developer, releaseYear ? String(releaseYear) : null, genres[0]].filter(Boolean).join(" · ") || "Featured in Store"}
                        </span>
                        <h2>{displayTitle}</h2>
                        <p style={{ display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>
                          {summary ||
                            [
                              featured.sizeLabel,
                              featured.sourceCount > 1 ? `${featured.sourceCount} sources` : featured.sourceNames[0],
                            ]
                              .filter(Boolean)
                              .join(" · ")}
                        </p>
                        <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
                          <button
                            className="btn-accent"
                            style={{ padding: "8px 16px" }}
                            onClick={(e) => {
                              e.stopPropagation();
                              setSelectedCard(featured);
                            }}
                          >
                            View Downloads
                          </button>
                          <button
                            className="btn-subtle"
                            onClick={(e) => {
                              e.stopPropagation();
                              void handleAddCardToLibrary({ ...featured, title: displayTitle });
                            }}
                          >
                            + Add to Library
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })()}

                {/* Subtle source filter chips ONLY when 2+ feeds are active */}
                {enabledSources.length > 1 && (
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10, flexWrap: "wrap" }}>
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
                  </div>
                )}

                {/* Spacious, uncluttered Store card grid */}
                <div className="atlas-store-grid">
                  {storeGames.map((card) => {
                    const meta = artOverrides[card.normalizedTitle];
                    const displayTitle = meta?.canonicalTitle || card.title;
                    const developer = meta?.developer || card.developer;
                    const releaseYear = meta?.releaseYear ?? card.releaseYear;
                    const genres = meta?.genres?.length ? meta.genres : card.genres ?? [];
                    const headerUrl = card.headerUrl ?? meta?.headerUrl ?? null;
                    const subtitle =
                      [
                        developer,
                        releaseYear ? String(releaseYear) : null,
                        genres[0],
                      ]
                        .filter(Boolean)
                        .slice(0, 2)
                        .join(" · ") ||
                      [
                        card.sizeLabel,
                        card.sourceCount > 1 ? `${card.sourceCount} sources` : card.sourceNames[0],
                      ]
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
                      {storeLoading ? "Loading..." : `Load More (${storeTotal - storeGames.length} remaining)`}
                    </button>
                  </div>
                )}
              </>
            )}
          </>
        )}

        {/* MODE 2: STEAM CATALOG SEARCH */}
        {mode === "steam" && !selectedCard && (
          <>
            {steamError && <div className="san-msg warn">{steamError}</div>}

            {!query.trim() ? (
              <div className="atlas-empty-box anim-in" style={{ marginTop: 24 }}>
                <Search size={22} style={{ color: "var(--accent)" }} />
                <strong style={{ fontSize: 15 }}>Search the Steam Catalog</strong>
                <span style={{ fontSize: 12.5, color: "var(--fg-2)", maxWidth: 440 }}>
                  Look up any game for official artwork and match downloads across your configured sources.
                </span>
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "center", marginTop: 4 }}>
                  {["Hollow Knight", "Hades", "Celeste", "Balatro", "Elden Ring"].map((sample) => (
                    <button key={sample} className="chip" onClick={() => setQuery(sample)}>
                      {sample}
                    </button>
                  ))}
                </div>
              </div>
            ) : steamLoading ? (
              <div className="atlas-empty-box">
                <RefreshCw size={18} style={{ color: "var(--accent)" }} />
                <span style={{ fontSize: 12.5, color: "var(--fg-2)" }}>Searching for "{query}"...</span>
              </div>
            ) : steamResults.length === 0 ? (
              <div className="atlas-empty-box">
                <strong style={{ fontSize: 14 }}>No matches for "{query}"</strong>
              </div>
            ) : (
              <div className="atlas-store-grid">
                {steamResults.map((hit) => (
                  <div key={hit.appId} className="atlas-steam-card">
                    <div className="atlas-steam-art">
                      <img src={hit.headerUrl} alt={hit.title} loading="lazy" />
                      {hit.metascore && <span className="atlas-meta-badge">{hit.metascore}</span>}
                    </div>
                    <div style={{ padding: "12px 14px", display: "flex", flexDirection: "column", gap: 10, flex: 1 }}>
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline", gap: 8 }}>
                        <strong style={{ fontSize: 13.5, color: "var(--fg-1)" }}>{hit.title}</strong>
                        {hit.priceLabel && <span className="mono" style={{ fontSize: 11.5, color: "var(--fg-3)" }}>{hit.priceLabel}</span>}
                      </div>
                      <div style={{ display: "flex", gap: 8, marginTop: "auto" }}>
                        <button
                          className="btn-accent"
                          style={{ flex: 1, fontSize: 12, padding: "6px 10px" }}
                          onClick={() =>
                            setDownloadTarget({
                              title: hit.title,
                              steamAppId: hit.appId,
                              coverUrl: hit.coverUrl,
                              summary: hit.priceLabel ? `Steam Store (${hit.priceLabel})` : undefined,
                            })
                          }
                        >
                          Downloads
                        </button>
                        <button
                          className="btn-subtle"
                          style={{ fontSize: 12, padding: "6px 10px" }}
                          onClick={() => void handleAddSteamGameToLibrary(hit)}
                        >
                          + Library
                        </button>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </div>

      <DownloadOptionsModal
        target={downloadTarget}
        onClose={() => setDownloadTarget(null)}
        onOpenAddFeed={() => openSettingsTab("sources")}
      />
    </div>
  );
};
