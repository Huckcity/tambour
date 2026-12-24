# Tambour — Growth Roundtable & Conversion Audit (24 Dec 2026)

Five-seat specialist audit (Acquisition & SEO, Positioning & Copy, Visual & Interaction Design, Pricing & Funnel, and Skeptical Cold Buyer) executed against live `https://tambourstitch.com` and fixed in the same session.

## Scorecard (Before → After)

| Axis | Before | After | Key Shipped Fixes |
| --- | --- | --- | --- |
| **Search & Click Magnet** | 6/10 | 9/10 | Custom 1200×630 `og.png` + `twitter:card="summary_large_image"` everywhere; 59-char head-query `<title>` + 149-char meta description; 5 new commercial/format SEO pages (`/png-to-pes`, `/pes-dst-viewer`, `/embrilliance-alternative`, `/pe-design-alternative`, `/embroidery-shop-software`) with `FAQPage` JSON-LD; `/studio` added to `sitemap.xml` (legal pages removed); IndexNow submitted (31 URLs, HTTP 202); Page-1 sibling cross-link live on `hoopbench.com`; 14 GitHub discovery topics. |
| **First-5s Hook & Positioning** | 5/10 | 8.5/10 | Outcome- and price-anchored H1 (`Digitize machine-ready embroidery on Mac, Linux, or Windows for £149 once`); cut 3rd orphan CTA; replaced dev jargon (`compiled`, `quantize`, `Raster`, `Ed25519`, `TMB1 key`) with buyer language; fixed `/docs/getting-started` Steps 2–5 to match real UI & Stop 1 Brass; truthful `"simulated in real hoop sizes"` phrasing; 14/14 pages pass `copy-lint.sh`. |
| **Visual Trust & Craft** | 6.5/10 | 9/10 | `[id] { scroll-margin-top: 5.5rem; }` fixes clipped `#pricing` heading; `.gallery-thumb` switched from `4/3` `cover` to `1/1` `contain` so brass hoop screws are never amputated; unstick mobile header (`<=680px`); removed yellow hero image border; widened Studio tool rail (`64px`) with readable tool labels; auto-selected flagship satin border so Inspector opens populated. |
| **Product-Led Proof** | 4/10 | 8.5/10 | Retuned flagship `espresso-cup` so Web Studio opens with green **`Checks 0`** (max density 5.0/mm², 0 warnings); direct free `.PES` / `.DST` / `.JEF` test-file download links right inside the hero card; direct links to all 5 real GitHub Release CLI binaries (`macOS ARM64/Intel`, `Windows`, `Linux x64/ARM64`) on `/#desktop-cli`, `/embroidery-shop-software`, and `/claim` (zero phantom desktop links). |
| **Path-to-Buy Friction** | 5/10 | 9/10 | Anchored `£149 (~$190) · 85% less than Hatch 3 ($1,199) · 6 outsourced logos` and `£399 (~$500) · £80/seat for 5 workstations`; added GBP/FX/invoice/14-day refund reassurance strip under Buy buttons; fixed blocked Studio Export modal so `Unlock Studio — £149 · 14-day refund` is the primary brass button opening in a new tab; preserved user autosave + auto-opened Export on `?key=` return; enabled Cloudflare Email Sending (`licence@send.tambourstitch.com`) so buyers receive emailed keys and `/resend` delivers; wired Tambour into `https://partners.algd.store` (30% referral commission: £44.70 Studio / £119.70 Shop). |

## Remaining Operator Opportunities (Optional, High-Leverage)

1. **Real sewn patch photo:** Stitch `espresso-cup.pes` or `espresso-cup.dst` on a real Brother/Tajima machine and place an unretouched front/back macro photo beside the 3D render on `/`.
2. **Stripe Checkout branding:** Add the Tambour logo and product title on the ALGD Signals Stripe checkout branding screen so buyers see `Tambour (ALGD LTD)` rather than generic `Pay ALGD`.
3. **Signed GUI desktop installers:** Run the signed macOS `.dmg` / Windows `.msi` desktop release workflow once ready (all 8 signing secrets + 4 Azure Trusted Signing variables are already wired on `Huckcity/tambour`).
4. **Optional lower hobbyist tier:** Consider testing a £59 Hobbyist 5×7" tier if analytics show high blocked-export traffic from home Brother PE800/SE1900 users who hesitate at £149.
