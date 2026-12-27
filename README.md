# Tambour

![Tambour — Machine Embroidery Digitizing Studio for Mac, Windows, Linux & Web](site/public/og.png)

**Machine embroidery software for home makers, Etsy sellers, and small shops, on Mac, Windows, and Linux.**

Turn a logo or drawing into stitches, add lettering, or paste a list of names and get a file for each one. Save for Brother and Baby Lock (`.PES`), Janome (`.JEF`), Bernina and Melco (`.EXP`), Husqvarna Viking and Pfaff (`.VP3`), or Tajima and most multi-needle machines (`.DST`). It opens in the browser and keeps working without internet after the first visit.

- **Web Studio & Showcase Gallery:** https://tambourstitch.com (Studio at https://tambourstitch.com/studio, 18-piece Showcase Gallery at https://tambourstitch.com/gallery, Commercial Shop guide at https://tambourstitch.com/embroidery-shop-software)
- **Free Tier:** Full interactive browser studio, all 18 built-in showcase templates, live 3D thread rendering, stitch simulator, density heatmap, 5-format binary viewer, and free machine export up to **5,000 stitches** inside a **100 × 100 mm (4×4")** hoop.
- **Tambour Studio Perpetual (£149 one-time):** Offline Ed25519 `TMB1.` licence key unlocking unlimited stitches and hoop sizes, all 5 binary machine export formats, PNG/SVG Auto-Digitizer export, Multi-Hoop Splitting with alignment crosses, names lists of up to 500, bulk file conversion, and printable PDF run sheets. A command-line tool is included for anyone who writes scripts.
- **Tambour Shop 5-Seat (£399 one-time):** Five-seat commercial licence for embroidery shops, merch studios, and classrooms.
- **Partner Programme (30% commission):** https://partners.algd.store/?p=tambour

---

## Architecture (7 Subsystems on One `.TMB` Document Model)

| Crate / App | Responsibility |
|---|---|
| `crates/tambour-model` | Frozen `.tmb` parametric document schema, millimeter Bézier & satin-rail geometry, thread/fabric catalogs, compiled stitch plan IR, diagnostics, and subsystem contracts |
| `crates/tambour-engine` | Computational stitch compiler: 2-rail Bézier satin with explicit rungs, short-stitch corner thinning & staggered auto-split; 7 fill patterns (`TatamiStandard`, `TatamiBrick`, `Wave`, `Contour`, `Ripple`, `CrossStitch`, `Stipple`) with exact hole clipping & Dijkstra interior travel routing; 6 run styles; 6 underlay passes + tie-in/tie-off lock stitches; z-order color-stop optimizer; 1 mm² needle-break density analyzer; multi-hoop splitter with `+` registration crosses |
| `crates/tambour-formats` | Native zero-panic binary read/write codecs for `.DST` (balanced-ternary), `.PES` (`#PES0001`–`#PES0060` + raw `.PEC` + 65-color Brother palette + monochrome thumbnails), `.JEF` (5 Janome hoops + 78-color palette), `.EXP`, and `.VP3` (24-bit RGB + catalog metadata); layered `.SVG` import/export; pure-Rust Kajiya-Kay 3D thread `.PNG` renderer; spec-compliant binary PDF 1.4 Operator Run Sheet |
| `crates/tambour-autodigitize` | Perceptual CIELAB (Sharma CIEDE2000) k-means++ thread quantization snapped to 6 real brand catalogs, background flood removal, speck cleanup, marching-squares outer+hole contour tracing, Taubin/Chaikin smoothing, Philip Schneider cubic Bézier fitting, exact Felzenszwalb-Huttenlocher Euclidean Distance Transform + Zhang-Suen skeleton Satin/Tatami/Run classifier, and full SVG auto-digitizer |
| `crates/tambour-lettering` | 6 true digitized stitch-column fonts (`Atelier Block`, `Belfast Serif`, `Tambour Script`, `Crest Monogram`, `Micro Run`, `Sashiko Geometric`), 6 path envelopes (`Straight`, `ArcUp`, `ArcDown`, `Circle`, `Wave`, `Pennant`), 38 parametric motifs + curve-bent motif runs, 288 curated swatches across 6 thread brands (Madeira Rayon 40, Brother, Sulky, Isacord, DMC Cotton, Gütermann), and 18 handcrafted `.tmb` showcase projects |
| `crates/tambour-wasm` & `apps/studio` & `apps/desktop` | 921 KiB gzipped WebAssembly engine + 60fps HTML5 Canvas2D physical 3-ply twisted thread renderer (4 view modes, animated needle/presser-foot simulator, 8 drawing tools, 4-tab inspector, undo/redo, localStorage crash recovery) + Tauri v2 desktop wrapper |
| `crates/tambour-licence`, `crates/tambour-cli`, `site/` | Offline Ed25519 `TMB1.` key verification & free-tier gates, native batch CLI (`compile`, `convert`, `inspect`, `render`, `sheet`, `autodigitize`, `split-hoop`, `showcase`, `batch`, `licence`), and Cloudflare Worker storefront, Showcase Gallery, migration guides, and Stripe checkout/webhook fulfilment |

---

## Verified Showcase Catalog (All 18 Pieces Compiled & Visually Inspected)

Measured from the release `tambour` binary (`tambour showcase --export-all`):

| # | Slug | Title | Milestone | Stitches | Size (mm) | Color Stops | Est. Time (800 SPM) | Export Tier |
|---:|---|---|---|---:|---:|---:|---:|---|
| 1 | `espresso-cup` | Espresso Cup Patch | M1 | 1,509 | 74.4 × 74.3 | 4 | 3m 42s | Free 4×4 |
| 2 | `varsity-monogram` | Varsity Monogram | M1 | 7,107 | 77.9 × 79.3 | 6 | 12m 28s | Studio |
| 3 | `lavender-sprig` | Provençal Lavender Sprig | M1 | 2,272 | 41.3 × 81.9 | 5 | 6m 42s | Free 4×4 |
| 4 | `atelier-crest` | Atelier Belfast Crest | M1 | 6,856 | 103.6 × 103.5 | 4 | 20m 11s | Studio |
| 5 | `mountain-badge` | Alpine Mountain Badge | M1 | 9,718 | 83.8 × 83.8 | 8 | 18m 26s | Studio |
| 6 | `honeybee-patch` | Honeybee & Honeycomb Patch | M1 | 4,564 | 67.6 × 69.9 | 9 | 10m 06s | Free 4×4 |
| 7 | `koi-medallion` | Koi Pond Medallion | M1 | 12,662 | 122.6 × 122.5 | 11 | 20m 12s | Studio |
| 8 | `art-deco-monogram` | Art Deco Heirloom Monogram | M1 | 5,587 | 116.5 × 150.0 | 10 | 13m 34s | Studio |
| 9 | `wildflower-wreath` | Meadow Wildflower Wreath | M1 | 7,464 | 112.3 × 112.3 | 11 | 21m 22s | Studio |
| 10 | `sashiko-asanoha` | Sashiko Asanoha Block | M1 | 5,260 | 108.0 × 149.0 | 3 | 20m 05s | Studio |
| 11 | `autumn-maple` | Autumn Maple Leaf | M1 | 3,855 | 72.9 × 78.9 | 4 | 7m 18s | Free 4×4 |
| 12 | `nautical-anchor` | North Sea Maritime Anchor | M1 | 1,887 | 66.0 × 76.7 | 6 | 5m 41s | Free 4×4 |
| 13 | `celtic-knot-border` | Emerald Celtic Braid Border | M2 | 7,706 | 71.4 × 211.4 | 7 | 16m 48s | Studio |
| 14 | `fox-woodcut` | Woodland Red Fox | M2 | 10,963 | 91.1 × 118.2 | 10 | 22m 41s | Studio |
| 15 | `vintage-bicycle` | French Town Bicycle | M2 | 5,282 | 104.6 × 90.1 | 10 | 15m 19s | Studio |
| 16 | `botanical-bookmark` | Heirloom Botanical Bookmark | M2 | 3,334 | 45.2 × 140.8 | 6 | 10m 09s | Studio |
| 17 | `sunset-autodigitize` | Coastal Sunset Badge | M2 | 7,637 | 82.2 × 82.2 | 8 | 14m 06s | Studio |
| 18 | `jacket-back-banner` | Atelier Jacket-Back Crest | M2 | 18,629 | 256.0 × 175.5 | 18 | 37m 08s | Studio |

---

## Verification & Quality Evidence

- **Rust workspace (`unsafe_code = "forbid"`, clippy `-D warnings`):** 87 tests passing across all 8 crates (0 warnings).
- **Hostile-input fuzzing:** 550,000 mutated/truncated/corrupted inputs across `.DST`, `.PES`, `.JEF`, `.EXP`, `.VP3`, `.SVG`, and `.TMB` JSON in 2.45 s — **0 panics**.
- **Cloudflare Worker suite:** 8/8 tests green (Ed25519 signing/verification, Stripe webhook + refund revocation, live-key guard across all 4 prefixes, XSS escaping, `copy-lint.sh` clean on every rendered page).
- **End-to-end Playwright Chromium journeys (`./journeys/run`):** 55/55 checks passing across desktop (1440×900) and mobile (380×844), WASM cold boot in **375 ms**, realistic 2x HiDPI canvas rendering in **5.4–12.5 ms/frame** (>80 FPS on 12,662 stitches).
- **Stripe Sandbox Checkout proof:** Full 4242 purchase in ALGD Tests sandbox → `/claim` deterministic `TMB1.` Ed25519 key → offline verification & 18,629-stitch `.PES`/`.PDF` export in Rust CLI → deep-link Pro unlock & `.PES` download in Web Studio → `[200]` webhook delivery.

---

## Quick Start (Development & CLI)

```bash
# Build & test all Rust crates
cargo test --workspace

# Compile a showcase pattern into Brother .PES and a 3D thread PNG
cargo run --release --bin tambour -- compile showcase:espresso-cup --out espresso-cup.pes
cargo run --release --bin tambour -- render showcase:espresso-cup --out espresso-cup.png

# Inspect any embroidery machine file
cargo run --release --bin tambour -- inspect espresso-cup.pes

# Build the full WASM Studio + Showcase Gallery Worker bundle
bash scripts/build-site.sh

# Run full CLI + Playwright Chromium browser journeys
./journeys/run
```

## Honest Limitations

- `.PES` writer emits `#PES0001` (v1, broadly accepted across Brother/Babylock machines and viewers) while the decoder reads `#PES0001`–`#PES0060` and raw `.PEC`; native `.PES` v6 object-block writing is planned for a future release.
- Interactive Bézier node handle dragging on the canvas edits parameters through the Inspector and drawing tools; direct on-canvas drag-to-resize of bounding-box corners and visual motif preview thumbnails inside the Motif dropdown are queued for M3.
- Desktop installers (`apps/desktop`) require macOS Developer ID notarization and Windows Azure Trusted Signing in CI before public distribution.

## Licence

Licensed under the **Business Source License 1.1** (`LICENSE`), converting to Apache-2.0 on 2030-12-24. Free tier export covers up to 5,000 stitches inside a 100 × 100 mm hoop; commercial and unrestricted studio use requires a paid ALGD LTD licence key.
