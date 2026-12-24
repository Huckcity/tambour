# Tambour — Build Status & Resume Point

- **Current Milestone:** M1 + M2 Complete (`v0.1.0` shipped 2026-12-24)
- **Codebase Size:** 57,801 lines across 8 Rust crates, WASM Studio (TypeScript/Canvas2D), Tauri v2 Desktop shell, and Cloudflare Worker storefront/gallery
- **Showcase State:** **18 / 18 good** (all compiled, exported in 8 formats, rendered to 3D thread PNG, and visually inspected)
- **Verification State:**
  - Rust workspace: 87 tests passing, 0 clippy warnings (`-D warnings`), `unsafe_code = "forbid"`
  - Hostile fuzzing: 550,000 executions across DST/PES/JEF/EXP/VP3/SVG/TMB in 2.45 s — 0 panics
  - Cloudflare Worker: 8/8 unit tests green, `copy-lint.sh` 0 hits across all pages
  - Playwright Chromium journeys (`./journeys/run`): 55/55 checks green (Desktop 1440×900 & Mobile 380×844, cold WASM boot 375 ms, zero JS errors, XSS inert)
  - Stripe ALGD Tests sandbox E2E: 4242 checkout → `/claim` deterministic `TMB1.` Ed25519 key → verified offline in Rust CLI & Web Studio Pro export → `[200]` webhook delivery
  - Cold-user blind test pass: completed end-to-end; all top layout/z-order/monogram/honesty findings fixed and re-verified
- **Approvals Owed by Adam (filed as `needs-adam` GitHub issue on Estate board):**
  1. Domain purchase (`tambourstitch.com`, checked available via WHOIS) + DNS cutover.
  2. Live Stripe products & payment links on ALGD shared account (`acct_1UKO7rISCz7PyaP9`) for Studio (£149) and Shop 5-Seat (£399) + Cloudflare Secrets Store upload of `TAMBOUR_LICENCE_SIGNING_KEY` and `TAMBOUR_STRIPE_WEBHOOK_SECRET`.
  3. Optional signed Tauri v2 desktop build release (`MAC_CSC_*` + Azure Trusted Signing secrets copied to `Huckcity/tambour`).
- **Next Milestone (M3 — tracked via GitHub issues on Estate board):**
  - Cutover live domain & live Stripe payment links once approved.
  - Direct on-canvas drag-to-resize handles, visual SVG thumbnails inside the Motif picker, and native `#PES0060` v6 object-block writer.
  - Community launch posts (Show HN, r/MachineEmbroidery, r/Embroidery, Indie Hackers — drafts included in `docs/LAUNCH.md`).
