# Atlas Launcher

Cross-platform (Windows & Linux first-class) desktop game launcher built with **Rust**, **Tauri 2**, **React 19**, **TypeScript**, **Tailwind CSS v4**, and **SQLite**, featuring zero-JavaScript pure-CSS theming and a WebAssembly Component Model (WIT) plugin contract.

## Built-in Zero-JS Themes (Single Semantic DOM)

1. **Glass Dusk** *(Default)* — Smoky translucent dark glass over blurred live game artwork, film grain, right-side floating glass sidebar, adaptive per-game two-tone accents computed in Rust, tabular-num Library Home stats, and smoky-glass Store.
2. **Steam Classic** — Original pure-CSS recreation of Steam's 2-row top header, dense sidebar, hero Play bar, Store + hover preview split, and bottom downloads strip (zero Valve assets).
3. **Hearth Dark** — Warm near-black surfaces, collapsible left rail with quick-launch game list and disk meter, and selectable warm accent presets.

## Quick Start

```bash
# 1. Install frontend dependencies
npm install

# 2. Run all Rust + Tauri 2 workspace unit tests
cargo test --workspace

# 3. Build TypeScript + Vite production bundle
npm run build

# 4. Run full desktop launcher in dev mode (Tauri 2 + Vite)
npm run tauri dev
```

## Architecture & Preserved References

- [`DESIGN.md`](DESIGN.md) — Visual design system, `:root` tokens, performance tiers, and semantic `data-slot` contract.
- [`launcher-architecture-plan.md`](launcher-architecture-plan.md) — Complete buildable architecture and 6-milestone roadmap.
- [`docs/references/README.md`](docs/references/README.md) — Preserved research index covering all reference repositories, URLs, licenses, and adopted/rejected patterns.
- [`launcher-ui-preview.html`](launcher-ui-preview.html) — Standalone interactive UI preview defaulting to Glass Dusk.
