# Tambour — Launch Drafts (Ready for Adam to Post Once Domain & Live Stripe Are Active)

## 1. Show HN

**Title:** Show HN: Tambour – Cross-platform machine embroidery digitizing studio in Rust/WASM

**Body:**
I built Tambour, a cross-platform machine embroidery digitizing studio that runs in the browser (via Rust compiled to WebAssembly), natively as a CLI, and on macOS/Linux/Windows desktops.

Most commercial embroidery digitizing tools (Wilcom Hatch at ~$1,199, Brother PE-Design at $1,600+, Wilcom EmbroideryStudio at $3,500+) are Windows-only and carry steep prices, while free options require working through general-purpose vector editors with manual stitch tuning.

What Tambour includes today:
- Rust/WASM stitch compiler: 2-rail Bézier satin columns with directional rungs, short-stitch corner thinning, and staggered auto-split; 7 fill patterns (Tatami, Brick, Wave, Contour, Ripple, Cross-Stitch, Stipple) with exact hole clipping and interior travel routing; 6 underlay types; pull compensation; lock stitches; 1 mm² needle-break density heatmap; and automatic multi-hoop splitting with alignment crosses.
- Native read/write codecs for Tajima `.DST`, Brother `.PES`, Janome `.JEF`, Melco `.EXP`, and Husqvarna `.VP3`, plus `.SVG` import/export, pure-Rust 3D thread `.PNG` rendering, and printable PDF 1.4 operator run sheets.
- Perceptual CIELAB (CIEDE2000) raster and SVG auto-digitizer snapped to 288 swatches across Madeira, Brother, Sulky, Isacord, DMC, and Gütermann catalogs.
- 6 true digitized stitch-column fonts (including a 4–8 mm Micro Run font) with Straight, Arc, Circle, Wave, and Pennant envelopes, 38 parametric motifs, and 18 ready-to-edit showcase projects.

The browser studio is free to use with free machine export up to 5,000 stitches inside a 100×100 mm (4×4") hoop so you can test a real stitch-out on your machine. Unlimited stitches, large hoops, auto-digitizer export, multi-hoop splitting, PDF run sheets, and batch CLI unlock with a £149 perpetual offline Ed25519 licence key.

Web Studio & Gallery: https://tambourstitch.com
Source (BUSL-1.1): https://github.com/Huckcity/tambour

---

## 2. r/MachineEmbroidery & Mac Embroidery Communities

**Title:** Built a native Mac/Linux/Browser embroidery digitizing studio (PES/DST/JEF/EXP/VP3) with free 4×4" export

**Body:**
If you've been stuck running Windows VMs for Hatch or fighting Ink/Stitch on macOS/Linux, I built **Tambour** — a dedicated machine embroidery digitizing app written in Rust and WebAssembly that runs directly in your browser or desktop.

You can draw satin columns with stitch-direction rungs, fill shapes with tatami/wave/ripple/cross-stitch and automatic underlay + pull compensation, compose curved lettering with 6 digitized stitch fonts, auto-digitize PNG/SVG artwork into Madeira/Brother/Sulky/Isacord/DMC thread codes, check for needle-break density hotspots, watch the animated stitch-out simulator, and export `.PES`, `.DST`, `.JEF`, `.EXP`, or `.VP3` files.

The browser app is free to try right now (including 5 free 4×4" starter designs and free export up to 5,000 stitches in a 100×100 mm hoop so you can test a real sew-out). Full perpetual studio unlock is £149 one-time offline (works across Mac, Linux, Windows, and browser). Feedback from anyone running Brother, Janome, Tajima, or Babylock machines is very welcome.
