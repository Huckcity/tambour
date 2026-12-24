# Tambour — Parallel Workstreams & Directory Ownership

All Wave 1 and Wave 2 workstreams merged cleanly onto `main` with zero merge conflicts and clean worktree removal.

| Stream | Branch / Worktree | Owned Directories | Scope & Deliverable | Status |
|---|---|---|---|---|
| Orchestrator | `main` | `docs/`, `Cargo.toml`, `crates/tambour-model/`, `.github/`, `journeys/`, `scripts/` | Pick, Charter, Contracts, Spine, Integration, Visual Polish, Stripe Sandbox E2E, 550k Fuzzing, Cold-User Pass, Publishing | Complete |
| Stream A (`engine`) | `ws/engine` (merged) | `crates/tambour-engine/` | Satin, 7 Fill patterns + holes, 6 Run styles, 6 Underlays + locks, Optimizer, Density Analyzer, Multi-Hoop Splitter (29 tests) | Merged |
| Stream B (`formats`) | `ws/formats` (merged) | `crates/tambour-formats/` | DST/PES/JEF/EXP/VP3 binary R/W codecs, SVG R/W, Kajiya-Kay 3D PNG renderer, binary PDF 1.4 Run Sheet (14 + fuzz tests) | Merged |
| Stream C (`autodigitize`) | `ws/autodigitize` (merged) | `crates/tambour-autodigitize/` | CIELAB/CIEDE2000 k-means++, marching squares + holes, Schneider Bézier fitting, EDT+Zhang-Suen classifier, SVG auto-digitizer (14 tests) | Merged |
| Stream D (`lettering`) | `ws/lettering` (merged) | `crates/tambour-lettering/` | 6 digitized stitch fonts, 6 envelopes, 38 motifs, 6 thread brand catalogs (288 colors), 18 handcrafted `.tmb` showcases (8 tests) | Merged |
| Stream E (`platform`) | `ws/platform` (merged) | `crates/tambour-licence/`, `crates/tambour-cli/`, `site/` | Offline Ed25519 `TMB1.` licence crate (9 tests), full native CLI (4 tests), Cloudflare Worker storefront/gallery/Stripe/legal (8 tests) | Merged |
| Stream F (`studio-render`) | `ws/studio-render` (merged) | `crates/tambour-wasm/`, `apps/studio/src/engine/`, `apps/studio/src/renderer/` | 19-function WASM bridge (5 tests) + 60fps 3-ply twisted thread Canvas2D renderer (4 view modes, simulator, overlays) | Merged |
| Stream G (`studio-ui`) | `ws/studio-ui` (merged) | `apps/studio/` (UI/tools/state), `apps/desktop/` | Interactive Atelier Web Studio (8 tools, 4-tab inspector, 5 modals, undo/autosave/recovery) + Tauri v2 desktop wrapper | Merged |
