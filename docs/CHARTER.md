# Tambour — Product Charter

## 1. Product & Point of View

**Tambour** is a cross-platform machine embroidery digitizing and stitchcraft studio built in Rust, WebAssembly, and TypeScript, running natively in the browser, on macOS, Linux, and Windows desktops, and as a batch CLI.

**Point of view:** Embroidery software should show physical thread on real fabric as you draw and compile machine-safe stitches on every operating system, without a $1,199 Windows-only licence or a hardware USB dongle.

## 2. Buyer, Pricing & Positioning (Sourced in `docs/PICK.md`)

- **Buyers:** Home machine embroidery makers (Brother, Janome, Bernina, Babylock, Singer), Etsy patch/monogram/apparel sellers, small commercial embroidery shops, and macOS/Linux makers locked out of Windows-only suites.
- **Incumbents:** Wilcom Hatch Embroidery Digitizer (~$1,199, Windows-only), Brother PE-Design 11 ($1,600–$2,000, Windows + USB dongle), Wilcom EmbroideryStudio ($3,500–$4,000), Embrilliance Essentials + StitchArtist Level 3 (~$850+), and Ink/Stitch (free Inkscape plugin with steep manual workflow).
- **Pricing:**
  - **Free Browser Studio & Viewer (£0):** Full design canvas, all 18 showcase templates, live 3D physical thread rendering, stitch-out simulator, density heatmap, file viewer (`.DST`/`.PES`/`.JEF`/`.EXP`/`.VP3`/`.SVG`), and machine export up to **5,000 stitches** inside a **100×100 mm (4×4")** hoop.
  - **Tambour Studio Perpetual (£149 one-time):** Offline Ed25519 `TMB1.` licence key for Desktop (macOS/Linux/Windows), CLI, and Web Pro — unlimited stitches and hoop sizes, all 5 binary machine export formats, Raster & SVG Auto-Digitizer export, Multi-Hoop Splitting with registration crosses, Printable PDF Operator Run Sheets, and all 6 true stitch-path fonts.
  - **Tambour Shop 5-Seat (£399 one-time):** 5-seat offline commercial licence for studios, merch shops, and makerspaces, plus batch CLI order processing.

## 3. Subsystems (7 Subsystems on One Document Model)

| # | Subsystem | Owner Directory | User Capability | Milestone |
|---|---|---|---|---|
| 1 | Document Model & Contracts | `crates/tambour-model` | Shared `.tmb` project format, Bézier & satin-rail geometry, thread/fabric catalogs, compiled stitch plan IR, frozen cross-crate contracts | Spine (Frozen) |
| 2 | Computational Stitch Engine | `crates/tambour-engine` | Satin columns (rail/rung, mitered corners, auto-split, short-stitch thinning), Tatami/Wave/Contour/Ripple/Cross fills with holes, Running/Bean/Motif outlines, automatic Underlay, Pull Compensation, Lock Stitches, Jump/Trim optimizer, Density/Needle-Break analyzer, Multi-Hoop Splitter | M1 + M2 |
| 3 | Industrial Binary Formats & Production Output | `crates/tambour-formats` | Native read & write for Tajima `.DST`, Brother `.PES` (v1/v6), Janome `.JEF`, Melco `.EXP`, Husqvarna `.VP3`, plus `.SVG` import/export, photorealistic software `.PNG` thread preview, and printable `.PDF` Operator Run Sheets | M1 + M2 |
| 4 | Raster & Vector Auto-Digitizer | `crates/tambour-autodigitize` | Perceptual CIELAB thread-palette quantization, speck cleanup, marching-squares contour & hole extraction, Bézier fitting, skeleton-width Satin/Tatami/Run classification, back-to-front color sequencing | M1 + M2 |
| 5 | True Stitch-Path Typography, Motifs & Showcase Library | `crates/tambour-lettering` | 6 true digitized stitch-column fonts (Block, Serif, Script, Monogram Crest, Micro Run, Sashiko), Arc/Circle/Wave/Pennant envelopes, 35+ stitch motifs & frames, 6 real thread brand catalogs (Madeira, Brother, Sulky, Isacord, DMC, Gutermann), 18 handcrafted `.tmb` showcase projects | M1 + M2 |
| 6 | Interactive Atelier Studio, 3D Thread Renderer & Desktop Shell | `crates/tambour-wasm`, `apps/studio`, `apps/desktop` | 60fps physical 3-ply twisted thread renderer, procedural fabric textures & beechwood/machine hoops, animated needle stitch-out simulator, Bézier/Satin-Rail/Angle-Line editor, Inspector & Fabric Presets, Auto-Digitize modal, Multi-Hoop preview, Undo/Autosave/Recovery, Tauri v2 Desktop app | M1 + M2 |
| 7 | Licensing, CLI, Storefront & Showcase Gallery | `crates/tambour-licence`, `crates/tambour-cli`, `site` | Offline Ed25519 `TMB1.` key verification, full batch CLI, Cloudflare Worker landing page, interactive Showcase Gallery with rendered PNGs & `.tmb` downloads, Hatch/Ink-Stitch migration guides, Stripe sandbox checkout/webhook/claim/resend, ALGD LTD legal pages | M1 + M2 |

## 4. Feel & Performance Budgets (Checked in Journeys)

- **Studio cold load to interactive canvas:** < 1,500 ms (including WASM init)
- **Live stitch recompilation (up to 15,000 stitches):** < 80 ms native / < 150 ms WASM
- **Canvas pan/zoom frame budget:** ≥ 55 fps (60 fps target)
- **Binary format export (`.DST`/`.PES`/`.JEF`/`.EXP`/`.VP3`):** < 100 ms
- **Auto-digitize 512×512 raster artwork:** < 1,200 ms native / < 2,500 ms WASM
- **Crash safety:** Zero panics on fuzz-tested hostile inputs across all binary parsers and `.tmb` loader; automatic localStorage autosave with crash-recovery restore banner and full undo/redo stack.

## 5. Milestone Plan

- **M1 (Shipped this session):** Walking skeleton + all 7 subsystems operational, 12 core showcase pieces compiled, rendered, visually inspected, and published to the Showcase Gallery; Web Studio + CLI + Tauri Desktop scaffold; all 5 binary machine formats (read & write) + PDF operator sheet + Auto-Digitizer + 6 stitch fonts; Stripe sandbox purchase → `TMB1.` Ed25519 key verified end-to-end in CLI and Studio; cold-user pass completed and friction fixed; CI green; Worker live.
- **M2 (Shipped this session alongside M1 where achieved, remaining tracked on board):** All 18 showcase pieces including Multi-Hoop jacket-back split, photo-digitized patch, lace bookmark, and full Sashiko quilt block; fuzzing pass across every binary parser; leader comparison pages (`/hatch-alternative`, `/ink-stitch-alternative`, `/mac-embroidery-software`); signed cross-platform release workflow.
- **M3 (Follow-up on Estate Board after Adam approves domain & live Stripe):** Custom domain (`tambourstitch.com`) cutover, live Stripe payment links on ALGD shared account, notarized macOS & Authenticode-signed Windows desktop installers, community pattern pack releases.
