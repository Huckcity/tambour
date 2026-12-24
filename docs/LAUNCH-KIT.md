# Tambour — Customer Acquisition & Launch Distribution Kit

## 1. Already Live & Running Autonomously (24 Dec 2026)

- **Direct B2B Outreach (Fastmail `outreach.mjs`, 24 verified commercial embroidery shops queued):**
  - **Wave 1A (12 US commercial embroidery shops):** queued for **Tue 29 Dec 2026 15:00–15:11 UTC** (10:00 AM EST / 7:00 AM PST).
  - **Wave 1B (12 UK Companies-House & Ireland CRO-verified incorporated embroidery companies):** queued for **Mon 4 Jan 2027 09:00–09:11 UTC** (9:00 AM GMT, first working Monday of January).
  - Follow-up replies tracked on `adam@algd.store` via dated Estate board ticket (`Owner: tamsin`).
- **Page-1 Sibling Traffic Funnel:** Live cross-link deployed on **https://hoopbench.com** (converter box + footer) routing existing Page-1 embroidery format viewers straight to `https://tambourstitch.com/studio`.
- **High-Intent Organic SEO Engine + IndexNow:** 5 new commercial/converter landing pages live (`/png-to-pes`, `/pes-dst-viewer`, `/embrilliance-alternative`, `/pe-design-alternative`, `/embroidery-shop-software`) with `FAQPage` JSON-LD, custom `og.png`, and 31 URLs submitted to IndexNow (HTTP 202).
- **30% Self-Serve Partner Programme:** Tambour is live on **https://partners.algd.store** (£44.70 per Studio referral, £119.70 per Shop 5-seat referral) and linked from Tambour's footer.

---

## 2. Ready-to-Post Community Launches (Hold for Adam's Click)

### A. Show HN (Best posted Tue–Thu 13:30–15:30 UTC)
- **URL:** `https://tambourstitch.com/studio?showcase=koi-medallion` (or `https://tambourstitch.com`)
- **Title:** `Show HN: Tambour – Machine embroidery digitizing studio in Rust and WebAssembly`
- **First comment:**
  > I built Tambour, a cross-platform machine embroidery digitizing studio that runs locally in the browser (Rust compiled to WebAssembly) and as a native macOS/Linux/Windows CLI.
  >
  > Commercial embroidery digitizers like Wilcom Hatch ($1,199) and Brother PE-Design ($1,600+) are Windows-only (or dongle-locked), while Ink/Stitch lives inside a general vector editor. I wanted a dedicated stitch compiler you can open on a MacBook or Linux desktop with live 3-ply physical thread rendering while drawing.
  >
  > Technical bits under the hood:
  > - 2-rail Bézier satin column compiler with directional angle rungs, short-stitch inner-corner thinning, and staggered auto-split past 7.5 mm.
  > - 7 fill patterns (Tatami, Brick, Wave, Contour, Ripple, Cross-Stitch, Stipple) with exact polygon hole clipping and interior travel routing.
  > - Pure-Rust read/write binary codecs for Tajima `.DST`, Brother `.PES`, Janome `.JEF`, Melco `.EXP`, and Husqvarna `.VP3` (fuzz-tested across 550k hostile inputs with zero panics).
  > - Perceptual CIELAB (CIEDE2000) PNG/SVG auto-digitizer snapped to 288 thread codes across Madeira, Brother, Sulky, Isacord, DMC, and Gütermann.
  > - 1 mm² needle-break density heatmap, 800 SPM stitch simulator, automatic multi-hoop splitting with registration crosses, and PDF 1.4 operator run sheets.
  >
  > Web Studio is free to use with free machine export up to 5,000 stitches inside a 4×4" hoop so anyone with a Brother, Janome, or Tajima machine can test a real stitch-out before paying £149 once for unlimited hoops/CLI.
  >
  > Site & Gallery: https://tambourstitch.com · Source (BUSL-1.1): https://github.com/Huckcity/tambour

### B. `r/MachineEmbroidery` & Mac Embroidery Facebook Groups
- **Title:** `Made a Mac/Linux/Browser embroidery digitizing app (PES/DST/JEF/EXP/VP3) — 5 free 4×4" test designs included`
- **Body:**
  > If you run a Mac (or Linux) and got tired of booting Parallels for Hatch or fighting Ink/Stitch menus, I built **Tambour** — a dedicated machine embroidery digitizer that runs straight in Safari/Chrome/Firefox with zero install.
  >
  > You can draw satin columns with angle rungs, tatami/wave/ripple/Sashiko fills with automatic fabric underlay + pull compensation, compose curved lettering with 6 digitized stitch fonts, auto-digitize flat PNG/SVG logos into Madeira/Brother/Isacord/DMC thread codes, check for needle-break density hotspots, and export `.PES`, `.DST`, `.JEF`, `.EXP`, or `.VP3`.
  >
  > It's free to use in the browser and includes free export up to 5,000 stitches in a 4×4" (100×100 mm) hoop — plus 5 free 4×4" starter patterns (including an Espresso Cup patch with direct `.PES`/`.DST`/`.JEF` downloads) so you can run a real test sew-out on your own machine before considering the £149 one-time full unlock.
  >
  > Link: https://tambourstitch.com (would genuinely love sew-out feedback from Brother, Janome, Babylock, Tajima, or Barudan owners).

### C. Embroidery YouTube / Creator Partner Pitch (30% Commission = £44.70 / £119.70)
- Target channels: Mac embroidery tutorials, Brother PE800/SE1900 beginners, small embroidery business channels, Hatch/Embrilliance reviewers.
- Direct sign-up link: `https://partners.algd.store/?p=tambour`
- Pitch angle: 30% commission on first payment (£44.70 per £149 Studio licence, £119.70 per £399 5-seat Shop licence), free 4×4" browser demo viewers can try immediately with no card, zero Windows VM required on Mac.

### D. Directory & Registry Listings (5 Minutes Each)
1. **AlternativeTo.net:** Submit Tambour as an alternative to *Wilcom Hatch Embroidery*, *Embrilliance*, *Brother PE-Design*, *Embird*, and *Ink/Stitch* (drives steady high-intent comparison clicks forever).
2. **Product Hunt:** Schedule a Tuesday/Wednesday launch using `https://tambourstitch.com/og.png` and a 30-second GIF of live 3-ply satin rail dragging + 800 SPM stitch playback.
3. **Awesome lists:** Submit clean PRs to `awesome-rust` (Graphics/CAD) and `awesome-wasm` (Applications).
