# Atlas Launcher — AI Agent Entry Point

If you are an AI coding agent working on **Atlas Launcher**, read the handoff documentation in `agents/` before making changes:

1. `agents/README.md` — Project overview, current release state (`v0.1.0-alpha.2`), build/test commands, and repo map.
2. `agents/RULES_AND_ARCHITECTURE.md` — Locked stack decisions, security/licensing rules, theming contract, and ruled-out approaches.
3. `agents/KNOWN_GAPS_AND_ROADMAP.md` — Priority-ordered list of real bugs (starting with P0 Sources/Catalog persistence & UX) and remaining work to reach `v1.0`.
4. `agents/CRATE_AND_IPC_MAP.md` — Complete map of all 13 Rust crates, SQLite schema, Tauri IPC commands, events, and GitHub Actions release pipeline.
5. `agents/SKILLS_AND_ROLES.md` — Verified open-source Agent Skills (`npx skills add ...`) for every layer of this project + 4-agent specialist split.
6. `agents/UI_CRAFT_AGENT.md` — Dedicated UI/UX craft playbook, anti-AI-slop rules, Sources/Onboarding redesign spec, visual QA checklist, and copy-paste UI agent prompt.

## Quick Verification Commands
```bash
npm run build              # TypeScript typecheck + Vite frontend bundle
cargo test --workspace     # All 13 Rust crates (currently 31 passing tests)
npx tauri dev              # Live desktop dev window
npx tauri build --bundles deb   # Linux .deb release build
```

## Non-Negotiable Rules
- **Stack is locked:** Rust + Tauri 2 + React 19 + TypeScript + Vite + Tailwind CSS v4 + SQLite (`rusqlite`). Do not switch to Electron, GPUI, or egui.
- **Zero-JS theming & zero-RCE plugins:** Themes are declarative `theme.json` + Rust-sanitized CSS only. Plugins run in Wasmtime (fuel-metered) + sandboxed iframes with zero `window.__TAURI__` access.
- **Neutral source model:** Support user-supplied JSON manifests (both Atlas v1 and flat `{ name, downloads[] }` schemas). Never bundle or hardcode piracy URLs or piracy site scrapers.
- **Permissive licenses only:** Follow `deny.toml` (MIT / Apache-2.0 / BSD / ISC / MPL-2.0). Never copy GPL-3.0, Commons-Clause, or PolyForm Noncommercial code.
- **No em dashes** in user-facing UI copy or docs; keep UI clean and artwork-first (no generic purple AI gradients).
