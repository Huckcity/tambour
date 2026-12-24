# Tambour — Parallel Workstreams & Directory Ownership

Each workstream owns strictly its listed paths. Only the orchestrator modifies `crates/tambour-model` (frozen contracts) and merges worktrees onto `main`.

| Stream | Branch / Worktree | Owned Directories | Scope & Deliverable | Unblocks Showcase | Status |
|---|---|---|---|---|---|
| Orchestrator | `main` | `docs/`, `Cargo.toml`, `crates/tambour-model/`, `.github/`, `journeys/` | Pick, Charter, Contracts, Spine, Integration, Visual Inspection, Stripe Sandbox E2E, Cold-User Pass, Publishing | All | Active |
| Stream A (`engine`) | `ws/engine` | `crates/tambour-engine/` | Satin, Tatami, Wave/Contour/Ripple/Cross, Run/Bean/Motif, Underlay, Pull Comp, Lock Stitches, Optimizer, Density Analyzer, Multi-Hoop Splitter + tests | #1–#18 | Queued (Wave 1) |
| Stream B (`formats`) | `ws/formats` | `crates/tambour-formats/` | Binary R/W codecs (`.DST`, `.PES`, `.JEF`, `.EXP`, `.VP3`), `.SVG` R/W, photorealistic software `.PNG` renderer, `.PDF` Operator Run Sheet + round-trip & fuzz tests | #1–#18 | Queued (Wave 1) |
| Stream C (`autodigitize`) | `ws/autodigitize` | `crates/tambour-autodigitize/` | CIELAB thread quantization, noise cleanup, marching-squares contours + holes, Bézier fitting, Satin/Tatami/Run classification, SVG auto-digitizer + tests | #17 | Queued (Wave 1) |
| Stream D (`lettering`) | `ws/lettering` | `crates/tambour-lettering/` | 6 true digitized stitch fonts, envelopes, 35+ motifs/frames, 6 thread brand catalogs, 18 handcrafted `.tmb` showcase projects + tests | #1–#18 | Queued (Wave 1) |
| Stream E (`platform`) | `ws/platform` | `crates/tambour-licence/`, `crates/tambour-cli/`, `site/` | Offline Ed25519 `TMB1.` licence crate, full CLI, Cloudflare Worker storefront + Showcase Gallery + Stripe checkout/webhook + comparison & legal pages | All + Revenue | Queued (Wave 1) |
| Stream F (`studio-render`) | `ws/studio-render` | `crates/tambour-wasm/`, `apps/studio/src/engine/`, `apps/studio/src/renderer/` | WASM bindings + 60fps 3-ply twisted thread Canvas2D renderer, fabric textures, hoops, needle simulator, wireframe/density/jump overlays | All Web/Desktop | Queued (Wave 2) |
| Stream G (`studio-ui`) | `ws/studio-ui` | `apps/studio/` (except `engine/` & `renderer/`), `apps/desktop/` | Atelier creative studio UI, Bézier/Satin/Angle/Lettering/Motif tools, Auto-Digitize modal, Sequence & Color-Stop panel, Inspector & Fabric presets, Export/Licence UI, Undo/Autosave, Tauri v2 Desktop | All Web/Desktop | Queued (Wave 2) |
