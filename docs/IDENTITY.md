# Tambour — Product Identity

```identity
product: Tambour
domain: tambourstitch.com
trade: Atelier machine embroidery & textile stitchcraft
surfaces:
  canvas_linen: "#F5F0E6"
  atelier_paper: "#FBF8F1"
  workshop_ink: "#1B1E23"
  hoop_panel: "#23272F"
  thread_surface: "#2C313B"
  hairline_seam: "#D8CFC0"
  dark_seam: "#3A404D"
text:
  on_light: "#1B1E23"
  muted_light: "#554F45"
  on_dark: "#F5F0E6"
  muted_dark: "#B4AEA2"
accent:
  primary_brass: "#A66E22"
  brass_bright: "#D49B42"
  marking_crimson: "#B03227"
  sage_pass: "#2E6F4E"
typography:
  display: "'Fraunces', Georgia, serif"
  ui: "'Plus Jakarta Sans', system-ui, sans-serif"
  mono: "'IBM Plex Mono', ui-monospace, monospace"
signature_detail: "Running-stitch dashed seam dividers (1px dashed brass/linen rules paired with needle-stop index numbers and real Madeira/Brother thread swatch spools)"
voice: "Calm master digitizer at the worktable: exact stitch counts, hoop sizes in millimeters, fabric realities, zero hype or SaaS filler."
```

## Who We Write For

Home machine embroiderers, Etsy and craft-fair sellers, then small embroidery shops. They own a Brother, Baby Lock, Janome, Bernina, Pfaff, Husqvarna Viking, or a multi-needle machine, and most are not technical.

- Say what they get: a picture turned into stitches, a file per name, any hoop size, works on a Mac.
- Leave out how it is built: Rust, WebAssembly, Ed25519, CIELAB, binaries, JSON.
- The command line belongs in `/docs#cli` only. Bulk work is sold through the names list and file conversion in the studio.

## Design Grounding

Machine embroidery lives at the intersection of tactile textile craft and industrial precision: unbleached linen stretched tight in a beechwood tambour hoop, glossy spools of 40-weight rayon thread, millimeter rulers, color-stop order sheets, and the steady rhythm of an 800 SPM needle bar.

- **Light marketing & gallery pages** sit on warm unbleached linen (`#F5F0E6`) and cotton paper (`#FBF8F1`) with deep charcoal ink (`#1B1E23`, contrast >14:1) and warm raw brass (`#A66E22`, contrast ≥4.6:1 on paper for interactive labels, with `#1B1E23` text on `#D49B42` buttons).
- **The interactive Studio** uses a grounded charcoal atelier frame (`#1B1E23` / `#23272F`) around the bright, realistic fabric hoop stage so every thread highlight, needle glint, and fabric weave stands out cleanly without visual glare.
- **No generic SaaS clichés:** Zero purple/indigo gradients, zero emoji feature grids, zero floating glow blobs, zero set-up-and-twist punchlines.
- **No measure caps:** Editorial paragraphs fill their grid column cleanly without artificial `ch` line-length clamps.

## Voice Do / Don't Pairs

| Context | Use | Avoid |
|---|---|---|
| Headline | "Machine embroidery digitizing with live physical thread preview" | "Embroidery software, not 1998 bloatware" |
| Free tier statement | "Export designs up to 5,000 stitches in a 100×100 mm hoop free in your browser." | "No subscriptions. Just pure stitching." |
| Density warning | "7 needle penetrations per mm² near top corner. Reduce density from 0.35 mm to 0.45 mm to prevent thread breaks." | "Oops! Something looks too dense!" |
| Missing licence | "This design has 8,420 stitches. Free export covers up to 5,000 stitches inside 100×100 mm. Enter a Tambour Studio key or buy a £149 perpetual licence to export." | "Upgrade to unlock pro superpowers!" |
| Empty canvas | "Choose a starter pattern, drop an SVG or PNG to auto-digitize, or select the Satin tool (S) to draw your first rail." | "Nothing here yet! Let's get started!" |
| Export success | "Saved koi-medallion.pes (9,412 stitches, 5 color stops, 11 min 45 sec at 800 SPM)." | "Woohoo! Exported successfully!" |
