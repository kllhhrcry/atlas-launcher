import React, { useState } from "react";
import { ChevronLeft, ChevronRight, Search } from "lucide-react";
import { useLauncherStore } from "../stores/useLauncherStore";

const HERO_IDS = ["hollow-knight", "cyberpunk", "elden-ring", "hades", "rdr2"];

export const SourcesPage: React.FC = () => {
  const games = useLauncherStore((s) => s.games);
  const sources = useLauncherStore((s) => s.sources);
  const theme = useLauncherStore((s) => s.settings.activeTheme);
  const selectedId = useLauncherStore((s) => s.selectedStoreGameId);
  const setSelectedId = useLauncherStore((s) => s.setSelectedStoreGameId);
  const queueDownload = useLauncherStore((s) => s.queueDownload);
  const importSourceManifest = useLauncherStore((s) => s.importSourceManifest);
  const openGame = useLauncherStore((s) => s.openGame);
  const showToast = useLauncherStore((s) => s.showToast);

  const [filter, setFilter] = useState("all");
  const [query, setQuery] = useState("");
  const [slideIdx, setSlideIdx] = useState(0);
  const [tab, setTab] = useState<"new" | "playtime" | "linux" | "all">("new");
  const [hoverId, setHoverId] = useState("cyberpunk");
  const [featThumbSrc, setFeatThumbSrc] = useState<string | null>(null);
  const [stageIdx, setStageIdx] = useState(0);
  const [showFeedPanel, setShowFeedPanel] = useState(false);
  const [feedUrl, setFeedUrl] = useState("");
  const [feedJson, setFeedJson] = useState(
    `{\n  "name": "My Community JSON Feed",\n  "downloads": [\n    {\n      "title": "Hollow Knight",\n      "uris": ["https://nas.local/hollow-knight.zip"],\n      "uploadDate": "2026-03-01",\n      "fileSize": "9.1 GB"\n    }\n  ]\n}`
  );
  const [feedErr, setFeedErr] = useState<string | null>(null);

  const byId = (id: string) => games.find((g) => g.id === id) ?? games[0];
  const filtered = games.filter((g) => {
    if (query && !g.title.toLowerCase().includes(query.toLowerCase())) return false;
    if (filter !== "all" && !g.genres.some((x) => x.toLowerCase().includes(filter))) return false;
    return true;
  });

  const sel = selectedId ? byId(selectedId) : null;

  if (theme === "hearth-dark") {
    return (
      <div className="scroll-area">
        <div className="content-pad">
          <div className="sec-head" style={{ marginBottom: 0 }}>
            <div className="filter-strip">
              {["all", "rpg", "roguelike", "open world", "indie"].map((k) => (
                <button key={k} className={`chip ${filter === k ? "active" : ""}`} onClick={() => setFilter(k)}>
                  {k === "all" ? "All" : k.toUpperCase()}
                </button>
              ))}
            </div>
            <div className="sb-search" style={{ width: 230 }}>
              <Search size={13} />
              <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Filter catalog..." />
            </div>
          </div>

          {sel ? (
            <div className="surface-block anim-in" style={{ gap: 16 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
                  <img src={sel.headerUrl} style={{ width: 146, height: 68, objectFit: "cover", borderRadius: "var(--r-sm)" }} alt="" />
                  <div>
                    <strong style={{ fontSize: 18 }}>{sel.title}</strong>
                    <div style={{ fontSize: 12, color: "var(--fg-2)" }}>{sel.developer} · {sel.releaseYear} · {sel.genres.join(", ")}</div>
                  </div>
                </div>
                <button className="btn-subtle" onClick={() => setSelectedId(null)}>Back</button>
              </div>
              <p style={{ margin: 0, color: "var(--fg-2)" }}>{sel.summary}</p>
              <div className="dl-card" style={{ padding: "11px 14px" }}>
                <div className="dl-info"><strong>Direct HTTPS Archive ({sel.sizeLabel})</strong><span style={{ fontSize: 11.5, color: "var(--fg-3)" }}>Personal NAS Feed · SHA-256 verified</span></div>
                <button className="btn-accent" onClick={() => void queueDownload(sel.id, "HTTPS")}>Download</button>
              </div>
              <div className="dl-card" style={{ padding: "11px 14px" }}>
                <div className="dl-info"><strong>BitTorrent Mirror ({sel.sizeLabel})</strong><span style={{ fontSize: 11.5, color: "var(--fg-3)" }}>Verified Archive Mirror · Piece-checked</span></div>
                <button className="btn-subtle" onClick={() => void queueDownload(sel.id, "Torrent")}>Download</button>
              </div>
            </div>
          ) : (
            <div className="wide-row">
              {filtered.map((g, i) => (
                <button key={g.id} className="wide-card tilt-card anim-in" style={{ ["--stagger" as string]: Math.min(i, 8) }} onClick={() => setSelectedId(g.id)}>
                  <div className="tilt-glare" />
                  <img src={g.headerUrl} alt={g.title} loading="lazy" />
                  <div className="wide-overlay">
                    <span className="wide-name">{g.title}</span>
                    <span className="wide-sub">{g.genres[0]} · {g.sizeLabel}</span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  // Steam Classic & Glass Dusk Store App Detail Page
  if (sel) {
    const shots = [
      { src: sel.heroUrl, pos: "center 20%" },
      { src: sel.headerUrl, pos: "center center" },
      { src: sel.heroUrl, pos: "left center" },
      { src: sel.heroUrl, pos: "right center" },
    ];
    const activeShot = shots[stageIdx] ?? shots[0];
    return (
      <div className="st-store-bg">
        <div className="st-store-shell app-detail">
          <div className="st-col anim-in">
            <div className="st-subnav">
              <button className="st-subnav-btn" onClick={() => setSelectedId(null)}>Your Store</button>
              <button className="st-subnav-btn" onClick={() => { setSelectedId(null); setTab("new"); }}>New &amp; Noteworthy</button>
              <button className="st-subnav-btn" onClick={() => { setSelectedId(null); setTab("linux"); }}>Linux Native</button>
              <div className="st-search-box">
                <input value={query} onChange={(e) => { setQuery(e.target.value); setSelectedId(null); }} placeholder="search" />
                <button className="st-search-go"><Search size={13} /></button>
              </div>
            </div>

            <div className="st-app-crumb">
              <div>All Sources &gt; <span>{sel.genres[0]}</span> &gt; {sel.title}</div>
              <button className="btn-subtle" style={{ padding: "4px 10px" }} onClick={() => setSelectedId(null)}>Back to Store</button>
            </div>

            <div className="st-app-header">
              <h1>{sel.title}</h1>
              <button className="btn-subtle" onClick={() => openGame(sel.id)}>
                {sel.installed ? "Open in Library" : "View Library Page"}
              </button>
            </div>

            <div className="st-app-hero">
              <div className="st-app-media">
                <img className="st-app-stage" src={activeShot.src} style={{ objectPosition: activeShot.pos }} alt={sel.title} />
                <div className="st-app-strip">
                  {shots.map((s, idx) => (
                    <img
                      key={idx}
                      src={s.src}
                      style={{ objectPosition: s.pos }}
                      className={idx === stageIdx ? "active" : ""}
                      onClick={() => setStageIdx(idx)}
                      alt=""
                    />
                  ))}
                </div>
              </div>
              <div className="st-app-side">
                <img className="cap" src={sel.headerUrl} alt={sel.title} />
                <p className="st-app-desc">{sel.summary}</p>
                <div className="st-app-meta">
                  <div><span>Compatibility:</span><span>{sel.protonTier}</span></div>
                  <div><span>Release Date:</span><span>{sel.releaseYear ?? "-"}</span></div>
                  <div><span>Developer:</span><span>{sel.developer}</span></div>
                  <div><span>Install Size:</span><span>{sel.sizeLabel}</span></div>
                </div>
                <div className="st-tag-row" style={{ marginTop: 4 }}>
                  {sel.genres.map((x) => <span key={x} className="st-tag">{x}</span>)}
                  <span className="st-tag">SHA-256 Verified</span>
                </div>
              </div>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 26, marginTop: 4 }}>
              <div className="st-acquire-box">
                <h3>Download {sel.title} — Direct HTTPS Archive</h3>
                <div className="st-acquire-sub">Source: Personal NAS Feed · Resumable segmented HTTPS · SHA-256 verified</div>
                <div className="st-acquire-dock">
                  <span className="st-acquire-size">{sel.sizeLabel}</span>
                  <button className="st-green-cta" onClick={() => void queueDownload(sel.id, "HTTPS")}>Download via HTTPS</button>
                </div>
              </div>
              <div className="st-acquire-box">
                <h3>Download {sel.title} — BitTorrent Mirror</h3>
                <div className="st-acquire-sub">Source: Verified Archive Mirror · Piece-verified transfer</div>
                <div className="st-acquire-dock">
                  <span className="st-acquire-size">{sel.sizeLabel}</span>
                  <button className="st-green-cta" onClick={() => void queueDownload(sel.id, "Torrent")}>Download via Torrent</button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  // Steam Classic & Glass Dusk Store Main View
  const featSlides = HERO_IDS.map(byId);
  const feat = featSlides[slideIdx % featSlides.length];
  let tabList = [...filtered];
  if (tab === "playtime") tabList.sort((a, b) => b.playtimeSeconds - a.playtimeSeconds);
  else if (tab === "linux") tabList = tabList.filter((g) => g.protonTier.includes("Linux") || g.protonTier.includes("Platinum"));
  else if (tab === "new") tabList.sort((a, b) => (b.releaseYear ?? 0) - (a.releaseYear ?? 0));
  if (!tabList.length) tabList = filtered;
  const hovered = tabList.find((g) => g.id === hoverId) ?? tabList[0] ?? games[0];
  const spots = ["elden-ring", "hades", "balatro"].map(byId);

  return (
    <div className="st-store-bg">
      <div className="st-store-shell">
        <aside className="st-gutter">
          <div className="st-gutter-group">
            <div className="st-gutter-title">Configured Sources</div>
            {sources.map((s) => (
              <button key={s.id} className="st-gutter-link" onClick={() => showToast(`Source feed: ${s.name} (${s.itemCount} items)`)}>
                {s.name}
              </button>
            ))}
          </div>
          <div className="st-gutter-group">
            <div className="st-gutter-title">Browse by Genre</div>
            {["all", "rpg", "roguelike", "open world", "indie", "action", "platformer"].map((k) => (
              <button key={k} className={`st-gutter-link ${filter === k ? "active" : ""}`} onClick={() => setFilter(k)}>
                {k === "all" ? "All Releases" : k[0].toUpperCase() + k.slice(1)}
              </button>
            ))}
          </div>
        </aside>

        <div className="st-col">
          <div className="st-subnav">
            <button className="st-subnav-btn active" onClick={() => setFilter("all")}>Your Store</button>
            <button className="st-subnav-btn" onClick={() => setTab("new")}>New &amp; Noteworthy</button>
            <button className="st-subnav-btn" onClick={() => setTab("linux")}>Linux Native</button>
            <button className="st-subnav-btn" onClick={() => setShowFeedPanel((v) => !v)}>Manage Feeds ({sources.length})</button>
            <div className="st-search-box">
              <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="search" />
              <button className="st-search-go"><Search size={13} /></button>
            </div>
          </div>

          {showFeedPanel && (
            <div className="surface-block anim-in" style={{ gap: 10 }}>
              <div className="block-title">
                <strong style={{ color: "var(--fg-1)" }}>Add JSON Source Feed (Atlas v1 or Flat &#123; name, downloads[] &#125;)</strong>
                <button className="btn-subtle" onClick={() => setShowFeedPanel(false)}>Close</button>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  value={feedUrl}
                  onChange={(e) => setFeedUrl(e.target.value)}
                  placeholder="https://example.org/feed.json"
                  style={{ flex: 1, background: "var(--bg-elevated)", border: "1px solid var(--line-2)", borderRadius: "var(--r-sm)", padding: "6px 10px", fontSize: 12 }}
                />
                <button
                  className="btn-subtle"
                  onClick={async () => {
                    try {
                      setFeedErr(null);
                      const { ipc } = await import("../lib/ipc");
                      const report = await ipc.fetchSourceManifestUrl(feedUrl.trim());
                      showToast(`Fetched "${report.source.name}" (${report.unifiedCount} unified game(s))`);
                      setShowFeedPanel(false);
                    } catch (e) {
                      setFeedErr(String(e));
                    }
                  }}
                >
                  Fetch URL
                </button>
              </div>
              <textarea
                className="css-box"
                style={{ minHeight: 120 }}
                spellCheck={false}
                value={feedJson}
                onChange={(e) => setFeedJson(e.target.value)}
              />
              {feedErr && <div className="san-msg warn">{feedErr}</div>}
              <div style={{ display: "flex", gap: 8 }}>
                <button
                  className="btn-accent"
                  onClick={async () => {
                    try {
                      setFeedErr(null);
                      await importSourceManifest(feedJson, "local://custom-feed.json");
                      setShowFeedPanel(false);
                    } catch (e) {
                      setFeedErr(String(e));
                    }
                  }}
                >
                  Validate &amp; Add Feed
                </button>
              </div>
            </div>
          )}

          <section className="anim-in">
            <h2 className="st-sec-hdr">Featured &amp; Recommended</h2>
            <div className="st-feat-outer">
              <button className="st-arrow prev" onClick={() => { setFeatThumbSrc(null); setSlideIdx((i) => (i - 1 + featSlides.length) % featSlides.length); }}>
                <ChevronLeft size={22} />
              </button>
              <button className="st-arrow next" onClick={() => { setFeatThumbSrc(null); setSlideIdx((i) => (i + 1) % featSlides.length); }}>
                <ChevronRight size={22} />
              </button>
              <div className="st-feat-box" onClick={() => { setStageIdx(0); setSelectedId(feat.id); }}>
                <div className="st-feat-main">
                  <img src={featThumbSrc ?? feat.heroUrl} alt={feat.title} />
                </div>
                <div className="st-feat-info">
                  <div className="st-feat-title">{feat.title}</div>
                  <div className="st-thumb-2x2">
                    {[feat.headerUrl, feat.heroUrl, feat.heroUrl, feat.coverUrl].map((src, i) => (
                      <img
                        key={i}
                        src={src}
                        style={{ objectPosition: i === 1 ? "left center" : i === 2 ? "right center" : "center" }}
                        onMouseEnter={() => setFeatThumbSrc(src)}
                        onMouseLeave={() => setFeatThumbSrc(null)}
                        alt=""
                      />
                    ))}
                  </div>
                  <div className="st-feat-status">Now Available in Your Sources</div>
                  <div className="st-tag-row">
                    {feat.genres.map((x) => <span key={x} className="st-tag">{x}</span>)}
                    <span className="st-tag">{feat.protonTier}</span>
                  </div>
                  <div className="st-feat-foot">
                    <span>{feat.sizeLabel} · SHA-256 Verified</span>
                    <span className="st-green-badge">{feat.installed ? "In Library" : "Ready"}</span>
                  </div>
                </div>
              </div>
              <div className="st-pagers">
                {featSlides.map((g, i) => (
                  <button key={g.id} className={`st-pager ${i === slideIdx ? "active" : ""}`} onClick={() => { setFeatThumbSrc(null); setSlideIdx(i); }} />
                ))}
              </div>
            </div>
          </section>

          <section className="anim-in" style={{ ["--stagger" as string]: 1 }}>
            <h2 className="st-sec-hdr">Featured Feeds &amp; Releases</h2>
            <div className="st-spot-row">
              {spots.map((g) => (
                <button key={g.id} className="st-spot-card" onClick={() => { setStageIdx(0); setSelectedId(g.id); }}>
                  <img src={g.headerUrl} alt={g.title} loading="lazy" />
                  <div className="st-spot-body">
                    <span className="st-spot-title">{g.title}</span>
                    <div className="st-spot-foot">
                      <span>{g.sizeLabel}</span>
                      <span className="st-green-badge">{g.installed ? "Installed" : "Verified"}</span>
                    </div>
                  </div>
                </button>
              ))}
            </div>
          </section>

          <section className="anim-in" style={{ ["--stagger" as string]: 2 }}>
            <div className="st-tab-bar">
              {(["new", "playtime", "linux", "all"] as const).map((k) => (
                <button key={k} className={`st-tab-btn ${tab === k ? "active" : ""}`} onClick={() => setTab(k)}>
                  {k === "new" ? "New & Updated" : k === "playtime" ? "Most Played" : k === "linux" ? "Linux Native" : "All Releases"}
                </button>
              ))}
            </div>
            <div className="st-tabs-split">
              <div className="st-row-list">
                {tabList.slice(0, 7).map((g) => (
                  <button
                    key={g.id}
                    className={`st-item-row ${g.id === hovered.id ? "active" : ""}`}
                    onMouseEnter={() => setHoverId(g.id)}
                    onClick={() => { setStageIdx(0); setSelectedId(g.id); }}
                  >
                    <img src={g.headerUrl} alt={g.title} loading="lazy" />
                    <div className="st-item-mid">
                      <span className="st-item-name">{g.title}</span>
                      <span className="st-item-tags">{g.genres.join(", ")}</span>
                    </div>
                    <div className="st-item-right">
                      <span className="st-green-badge">{g.installed ? "In Library" : "Ready"}</span>
                      <span className="st-item-size">{g.sizeLabel}</span>
                    </div>
                  </button>
                ))}
              </div>
              <div className="st-preview-card">
                <div className="st-preview-title">{hovered.title}</div>
                <div className="st-preview-rev">
                  Overall compatibility:
                  <strong>{hovered.protonTier} · SHA-256 Verified</strong>
                  Configured JSON feed release
                </div>
                <div className="st-preview-pills">{hovered.genres.map((x) => <span key={x}>{x}</span>)}</div>
                <img className="st-preview-shot" src={hovered.heroUrl} alt={hovered.title} />
                <img className="st-preview-shot" src={hovered.headerUrl} alt={hovered.title} />
                <button className="st-green-cta" style={{ marginTop: "auto" }} onClick={() => { setStageIdx(0); setSelectedId(hovered.id); }}>
                  View Release Page
                </button>
              </div>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};
