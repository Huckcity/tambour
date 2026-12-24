// High-intent commercial SEO landing pages for Tambour:
// /png-to-pes, /pes-dst-viewer, /embrilliance-alternative, /pe-design-alternative, /embroidery-shop-software

const RELEASE_BASE = 'https://github.com/Huckcity/tambour/releases/download/v0.1.0';

function faqJsonLd(items) {
  return {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: items.map(([q, a]) => ({
      '@type': 'Question',
      name: q,
      acceptedAnswer: { '@type': 'Answer', text: a },
    })),
  };
}

function renderFaqBlock(items) {
  return `<section style="margin-top:2.25rem">
    <h2>Frequently asked questions</h2>
    <div class="faq-list">
      ${items
        .map(
          ([q, a]) => `<div class="faq-item">
        <h3>${q}</h3>
        <p>${a}</p>
      </div>`,
        )
        .join('')}
    </div>
  </section>`;
}

export function pngToPesPage(env, renderPage) {
  const faqs = [
    [
      'Can I convert a PNG or SVG logo to PES or DST without uploading it to a server?',
      'Yes. Tambour runs its stitch compiler and perceptual thread color matcher locally in your browser via WebAssembly, so your client logos stay on your computer.',
    ],
    [
      'Which embroidery formats can I export after auto-digitizing?',
      'Tambour writes native Brother and Babylock .PES, Tajima .DST, Janome .JEF, Melco and Bernina .EXP, and Husqvarna Viking .VP3 stitch files, plus editable .TMB projects and printable PDF run sheets.',
    ],
    [
      'Can I test a converted logo on my embroidery machine before paying?',
      'Yes. Any design up to 5,000 stitches inside a 100×100 mm (4×4") hoop exports free right from the browser so you can stitch a sample on real fabric before buying a £149 perpetual licence.',
    ],
    [
      'Why does Tambour adjust underlay and pull compensation during conversion?',
      'Flat pixel converters dump raw zigzags that pucker fabric or snap needles. Tambour lets you pick your fabric (denim, linen, pique polo, twill, towel) so underlay, stitch density, and pull compensation adjust automatically.',
    ],
  ];

  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Auto-Digitizer · PNG &amp; SVG to Embroidery Stitch Files</p>
      <h1>Convert PNG and SVG logos into Brother .PES, Tajima .DST, and Janome .JEF</h1>
      <p class="lede">Drop a flat logo, badge, or SVG illustration into Tambour Web Studio to match colors directly to Madeira, Brother, Sulky, Isacord, DMC, or Gutermann thread cones, classify narrow strokes as satin columns and wide areas as tatami fills, and export machine-ready stitch files right in your browser.</p>

      <div class="cta-row">
        <a class="btn btn-primary" href="/studio?tool=autodigitize">Open Auto-Digitizer in Studio</a>
        <a class="btn" href="/gallery/espresso-cup.pes" download>Download Free Test .PES File</a>
      </div>

      <h2 style="margin-top:2.2rem">How browser auto-digitizing works in Tambour</h2>
      <ol class="step-list">
        <li><strong>Drop your PNG, JPEG, or SVG locally</strong><br>Your artwork never leaves your browser. Pick your target logo width in millimeters, set the maximum number of thread colors (2 to 12), and optionally remove the outer background color.</li>
        <li><strong>Snap colors to real thread catalogs</strong><br>Tambour maps artwork regions using perceptual CIELAB color matching into 288 real thread swatches across Madeira Rayon 40, Brother Embroidery, Sulky Rayon, Isacord Poly 40, DMC Cotton, and Gutermann.</li>
        <li><strong>Inspect stitches, density, and fabric tuning before hooping</strong><br>Switch between raw linen, indigo denim, black pique polo, patch twill, or terry towel to tune pull compensation and underlay. Open the density heatmap to catch heavy needle buildup before stitching.</li>
        <li><strong>Export .PES, .DST, .JEF, .EXP, or .VP3</strong><br>Designs up to 5,000 stitches inside 100×100 mm (4×4") export free. Larger left-chest logos, 5×7" crests, jacket backs, and PDF run sheets unlock permanently with a £149 one-time Studio key.</li>
      </ol>

      <h2 style="margin-top:2rem">What makes clean source artwork stitch best</h2>
      <div class="grid-2" style="margin-top:1rem">
        <div class="card">
          <h3>Flat vector SVGs and crisp PNG logos</h3>
          <p class="muted">Clean shapes with solid colors and high contrast convert cleanly into crisp satin borders and directional tatami fills with minimal trim jumps.</p>
        </div>
        <div class="card">
          <h3>Edit every satin rail and fill afterwards</h3>
          <p class="muted">Unlike black-box online converters, Tambour creates editable satin and tatami objects inside your project so you can tweak stitch angles, remove tiny clutter, or replace text with true digitized stitch fonts.</p>
        </div>
      </div>

      ${renderFaqBlock(faqs)}

      <div class="cta-row" style="margin-top:1.75rem">
        <a class="btn btn-primary" href="/studio?tool=autodigitize">Try Auto-Digitizer Free</a>
        <a class="btn" href="/#pricing">View Studio (£149) &amp; Shop (£399)</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Supported Formats</h3>
      <ul>
        <li><strong>Inputs:</strong> PNG, JPEG, SVG, TMB</li>
        <li><strong>Outputs:</strong> PES, DST, JEF, EXP, VP3</li>
        <li><strong>Thread brands:</strong> Madeira, Brother, Sulky, Isacord, DMC, Gutermann</li>
        <li><strong>Free limit:</strong> 5,000 stitches in 100×100 mm</li>
        <li><strong>Full unlock:</strong> £149 (~$190) one-time</li>
        <li><a href="/pes-dst-viewer">Free PES &amp; DST Viewer</a></li>
        <li><a href="/embroidery-shop-software">Commercial Shop 5-Seat</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return renderPage({
    title: 'Convert PNG & SVG to PES, DST & JEF Online | Tambour',
    description:
      'Auto-digitize PNG, JPEG, and SVG logos into Brother PES, Tajima DST, and Janome JEF stitch files right in your browser with real thread palettes. Free 4x4 export.',
    canonicalPath: '/png-to-pes',
    activeNav: 'compare',
    env,
    jsonLd: faqJsonLd(faqs),
    body,
  });
}

export function pesDstViewerPage(env, renderPage) {
  const faqs = [
    [
      'How do I open a .PES, .DST, or .JEF embroidery file on a Mac?',
      'Open Tambour Web Studio in Safari, Chrome, or Firefox and click Import to open .PES, .DST, .JEF, .EXP, or .VP3 files locally on macOS without installing Windows software.',
    ],
    [
      'Can I inspect stitch count, thread colors, and sew time for free?',
      'Yes. Viewing stitch files, watching the animated 800 SPM needle simulator, checking the density heatmap, and reading color stops and thread meters are free in the browser.',
    ],
    [
      'Can I convert between .DST, .PES, .JEF, .EXP, and .VP3?',
      'Yes. Import any supported machine stitch file and export it to another machine format right in Web Studio (free up to 5,000 stitches in 100×100 mm, or unlimited with Studio) or batch-convert folders using the native CLI.',
    ],
  ];

  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Embroidery File Viewer &amp; Converter · Mac · Windows · Linux · Browser</p>
      <h1>Free online .PES, .DST, .JEF, .EXP, and .VP3 viewer and stitch editor</h1>
      <p class="lede">Open machine embroidery files directly in your browser on Mac, Linux, or Windows without uploading designs to a remote server. Inspect 3-ply physical thread on woven fabric, scrub the animated needle player, check needle-break density hotspots, and convert or edit stitches in one place.</p>

      <div class="cta-row">
        <a class="btn btn-primary" href="/studio">Open Viewer &amp; Studio Free</a>
        <a class="btn" href="/png-to-pes">Convert PNG / SVG to PES</a>
      </div>

      <h2 style="margin-top:2.2rem">Machine formats supported natively</h2>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Extension</th><th>Machines &amp; Brands</th><th>Read &amp; Preview</th><th>Export &amp; Convert</th></tr>
          </thead>
          <tbody>
            <tr><td class="mono"><strong>.PES</strong></td><td>Brother, Baby Lock, Bernette</td><td>Full version 1 and 6 stitch &amp; color decoding</td><td>Native Brother PES with color table</td></tr>
            <tr><td class="mono"><strong>.DST</strong></td><td>Tajima, Barudan, Ricoma, Happy, SWF</td><td>512-byte header + ternary stitches</td><td>Clean trims, jumps, and lock stitches</td></tr>
            <tr><td class="mono"><strong>.JEF</strong></td><td>Janome, Elna, Kenmore</td><td>Native hoop + Janome palette index</td><td>Exact hoop sizing and thread codes</td></tr>
            <tr><td class="mono"><strong>.EXP</strong></td><td>Melco, Bernina, Bravo</td><td>Binary command &amp; stitch decoding</td><td>Commercial Melco/Bernina output</td></tr>
            <tr><td class="mono"><strong>.VP3</strong></td><td>Husqvarna Viking, Pfaff</td><td>Multi-block color &amp; coordinate read</td><td>Native VP3 machine export</td></tr>
          </tbody>
        </table>
      </div>

      <h2 style="margin-top:2.2rem">Go further than a read-only viewer</h2>
      <div class="grid-2" style="margin-top:1rem">
        <div class="card">
          <h3>Animated stitch-out player &amp; density check</h3>
          <p class="muted">Play back any imported file needle by needle at 800 SPM to verify stop order and trim placements, then flip on the density heatmap to catch heavy spots above 7 penetrations per mm².</p>
        </div>
        <div class="card">
          <h3>Add lettering, change hoops, or print run sheets</h3>
          <p class="muted">Drop digitized monogram lettering onto an imported badge, test how it sits in a 100×100 mm or 130×180 mm hoop, or generate a printable PDF operator run sheet with thread lengths and stop order.</p>
        </div>
      </div>

      ${renderFaqBlock(faqs)}

      <div class="cta-row" style="margin-top:1.75rem">
        <a class="btn btn-primary" href="/studio">Open a Stitch File Now</a>
        <a class="btn" href="/#desktop-cli">Download Native CLI</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Viewer Highlights</h3>
      <ul>
        <li>Zero upload — runs locally via WebAssembly</li>
        <li>Native macOS, Linux, Windows &amp; Safari/Chrome</li>
        <li>3-ply twisted thread on 8 fabric presets</li>
        <li>Instant stitch count, size &amp; sew-time readout</li>
        <li><a href="/gallery">Test with 18 built-in patterns</a></li>
        <li><a href="/mac-embroidery-software">Mac &amp; Linux guide</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return renderPage({
    title: 'Free Online PES, DST, JEF, EXP & VP3 File Viewer | Tambour',
    description:
      'Open and inspect Brother PES, Tajima DST, Janome JEF, Melco EXP, and VP3 embroidery files on Mac, Linux, Windows, or browser with live 3D thread playback and conversion.',
    canonicalPath: '/pes-dst-viewer',
    activeNav: 'compare',
    env,
    jsonLd: faqJsonLd(faqs),
    body,
  });
}

export function embrillianceAlternativePage(env, renderPage) {
  const faqs = [
    [
      'How does Tambour pricing compare to buying Embrilliance modules?',
      'Embrilliance splits capabilities across separate paid modules: Essentials (~$159) plus StitchArtist Level 1 (~$169), Level 2 (~$369), or Level 3 (~$699), totalling $530 to $850+ for full digitizing and management. Tambour Studio includes all digitizing, lettering, auto-digitizing, density analysis, multi-hoop splitting, PDF run sheets, and CLI for £149 (~$190) one-time.',
    ],
    [
      'Does Tambour run natively on Apple Silicon Macs like Embrilliance?',
      'Yes. Tambour runs directly in Safari, Chrome, and Firefox on Apple Silicon and Intel Macs, and includes a native macOS ARM64/x86_64 CLI binary with zero Windows virtual machine required.',
    ],
    [
      'Can I test Tambour on my machine before buying?',
      'Yes. Export any design up to 5,000 stitches inside a 100×100 mm hoop free directly from the browser, and every paid licence carries a 14-day full refund.',
    ],
  ];

  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Buyer Guide · Embrilliance StitchArtist &amp; Essentials Alternative</p>
      <h1>One £149 Mac and Windows embroidery studio instead of stacking paid modules</h1>
      <p class="lede">Embrilliance is popular on macOS because it runs natively without Parallels, yet unlocking full Bézier digitizing, vector import, and design management means buying Essentials (~$159) plus StitchArtist Level 2 (~$369) or Level 3 (~$699). Tambour puts manual satin/tatami digitizing, SVG/PNG auto-digitizing, lettering, density checks, multi-hoop splitting, and batch CLI into one £149 (~$190) perpetual licence.</p>

      <h2 style="margin-top:2rem">Tambour Studio vs Embrilliance modules</h2>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Capability</th><th class="col-highlight">Tambour Studio (£149 once)</th><th>Embrilliance Essentials + StitchArtist L2/L3</th></tr>
          </thead>
          <tbody>
            <tr><td><strong>Total cost for full digitizing</strong></td><td class="col-highlight">£149 (~$190) all-in-one</td><td>~$530 (L2+Ess) to ~$858 (L3+Ess)</td></tr>
            <tr><td><strong>Operating systems</strong></td><td class="col-highlight">macOS, Linux, Windows, Web Browser</td><td>macOS &amp; Windows desktop</td></tr>
            <tr><td><strong>Satin rails, rungs &amp; tatami fills</strong></td><td class="col-highlight">Included at £149</td><td>Requires StitchArtist Level 2+</td></tr>
            <tr><td><strong>SVG &amp; PNG auto-digitizing</strong></td><td class="col-highlight">Included (CIELAB thread catalog match)</td><td>Vector import requires Level 3 ($699)</td></tr>
            <tr><td><strong>Density heatmap &amp; stitch checks</strong></td><td class="col-highlight">Included (1 mm² needle-break overlay)</td><td>Basic stitch simulator</td></tr>
            <tr><td><strong>Multi-hoop splitting &amp; PDF sheets</strong></td><td class="col-highlight">Included with alignment crosses</td><td>Split/hoop tools spread across modules</td></tr>
            <tr><td><strong>Commercial 5-seat &amp; CLI</strong></td><td class="col-highlight">£399 one-time for 5 seats + batch CLI</td><td>Per-user desktop modules, no CLI</td></tr>
          </tbody>
        </table>
      </div>

      <h2 style="margin-top:2rem">When Embrilliance still fits better</h2>
      <p>If your entire library consists of third-party <code>.BX</code> keyboard fonts bought from Etsy font sellers and you mainly merge pre-digitized designs, Embrilliance's native <code>.BX</code> ecosystem is hard to beat. If you want to digitize original logos, badges, and patches on Mac, Linux, or Windows from scratch or SVG/PNG without paying $500–$850 across modules, Tambour gives you the complete engine in one purchase.</p>

      ${renderFaqBlock(faqs)}

      <div class="cta-row" style="margin-top:1.75rem">
        <a class="btn btn-primary" href="/studio">Try Tambour Free in Browser</a>
        <a class="btn" href="/buy/studio">Buy Tambour Studio — £149</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Quick Comparison</h3>
      <ul>
        <li><strong>Tambour Studio:</strong> £149 (~$190) once</li>
        <li><strong>Tambour Shop (5 seats):</strong> £399 (~$500) once</li>
        <li><strong>Free test export:</strong> 4×4" up to 5,000 stitches</li>
        <li><strong>Refunds:</strong> 14-day full refund</li>
        <li><a href="/hatch-alternative">Compare with Wilcom Hatch 3</a></li>
        <li><a href="/pe-design-alternative">Compare with Brother PE-Design 11</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return renderPage({
    title: 'Embrilliance Alternative for Mac & Windows (£149) | Tambour',
    description:
      'Compare Tambour Studio (£149 one-time, all features included) with Embrilliance Essentials and StitchArtist L2/L3 ($530–$850+). Native Mac, Windows, Linux & web.',
    canonicalPath: '/embrilliance-alternative',
    activeNav: 'compare',
    env,
    jsonLd: faqJsonLd(faqs),
    body,
  });
}

export function peDesignAlternativePage(env, renderPage) {
  const faqs = [
    [
      'Does Tambour export Brother .PES files that work on Brother PE800, SE1900, PR680W, and Luminaire machines?',
      'Yes. Tambour writes standard Brother .PES stitch files with Brother color tables and standard 100×100 mm (4×4"), 130×180 mm (5×7"), 160×260 mm (6×10"), and multi-needle hoop clearances ready to copy to USB.',
    ],
    [
      'Do I need a physical USB security dongle to run Tambour?',
      'No. Unlike Brother PE-Design 11, Tambour activates with an offline software licence key that works on macOS, Linux, Windows, and your browser with no hardware dongle to lose or break.',
    ],
    [
      'Can I test a Brother .PES file from Tambour on my machine before paying?',
      'Yes. Download our free Espresso Cup .PES test file or design your own 4×4" patch under 5,000 stitches in Web Studio and stitch it on your Brother machine before spending a penny.',
    ],
  ];

  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Buyer Guide · Brother PE-Design 11 Alternative</p>
      <h1>Brother .PES digitizing on Mac, Linux, and Windows without a $1,600 USB dongle</h1>
      <p class="lede">Brother PE-Design 11 retails between $1,600 and $2,000, runs only on Windows, and requires a physical USB security dongle plugged in every time you work. Tambour exports native Brother and Baby Lock .PES files directly from macOS, Linux, Windows, or your browser for £149 (~$190) one-time.</p>

      <h2 style="margin-top:2rem">Tambour Studio vs Brother PE-Design 11</h2>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Category</th><th class="col-highlight">Tambour Studio (£149 once)</th><th>Brother PE-Design 11 (~$1,600–$2,000)</th></tr>
          </thead>
          <tbody>
            <tr><td><strong>Operating systems</strong></td><td class="col-highlight">macOS, Linux, Windows, Browser</td><td>Windows only</td></tr>
            <tr><td><strong>Licence protection</strong></td><td class="col-highlight">Offline software key (never breaks or gets lost)</td><td>Physical USB security dongle required</td></tr>
            <tr><td><strong>Brother .PES output</strong></td><td class="col-highlight">Native .PES + Brother Embroidery thread palette</td><td>Native .PES + wireless LAN transfer to Brother</td></tr>
            <tr><td><strong>Other machine brands</strong></td><td class="col-highlight">DST, JEF, EXP, VP3 included</td><td>PES, DST, EXP, JEF, VP3</td></tr>
            <tr><td><strong>Try before buying</strong></td><td class="col-highlight">Free 4×4" browser export up to 5,000 stitches</td><td>Trial blocks saving and machine export</td></tr>
            <tr><td><strong>Multi-seat workshop</strong></td><td class="col-highlight">£399 one-time for 5 seats</td><td>One USB dongle per workstation</td></tr>
          </tbody>
        </table>
      </div>

      <h2 style="margin-top:2rem">Test a real .PES file on your Brother machine in two minutes</h2>
      <p>Download the compiled Espresso Cup sample patch or customize it inside Web Studio, copy the <code>.PES</code> file onto your Brother USB flash drive, hoop indigo denim with medium tear-away backing, and check stitch quality directly on your own machine before paying for a full licence.</p>

      ${renderFaqBlock(faqs)}

      <div class="cta-row" style="margin-top:1.75rem">
        <a class="btn btn-primary" href="/studio?showcase=espresso-cup">Open Free 4×4" PES Patch</a>
        <a class="btn" href="/gallery/espresso-cup.pes" download>Download espresso-cup.pes</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Brother Hoops Built In</h3>
      <ul>
        <li>100 × 100 mm (4×4" — Free export)</li>
        <li>130 × 180 mm (5×7")</li>
        <li>160 × 260 mm (6×10")</li>
        <li>200 × 300 mm &amp; 360 × 260 mm</li>
        <li>Multi-hoop splitting with alignment crosses</li>
        <li><a href="/png-to-pes">PNG/SVG to PES Auto-Digitizer</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return renderPage({
    title: 'Brother PE-Design 11 Alternative for Mac & Win (£149) | Tambour',
    description:
      'Native Brother .PES embroidery digitizing for Mac, Linux, Windows, and browser at £149 one-time without a $1,600 Windows USB dongle. Free 4x4 PES test export.',
    canonicalPath: '/pe-design-alternative',
    activeNav: 'compare',
    env,
    jsonLd: faqJsonLd(faqs),
    body,
  });
}

export function shopSoftwarePage(env, renderPage) {
  const faqs = [
    [
      'How many shop computers can run a Tambour Shop (£399) licence?',
      'Up to 5 seats across your art desk, digitizing workstations, and air-gapped shop-floor PCs or Macs. The offline key verifies locally without internet checks or USB dongles.',
    ],
    [
      'Does Tambour work with Tajima, Barudan, Ricoma, Happy, SWF, and Brother PR multi-needle machines?',
      'Yes. Tambour outputs clean Tajima .DST (with trims, jumps, and lock stitches), Brother .PES, Melco .EXP, Janome .JEF, and Husqvarna .VP3 files alongside printable PDF operator run sheets showing stop order, Madeira/Isacord/Brother thread codes, stitch counts, and estimated sew time.',
    ],
    [
      'Can we automate format conversions and operator run sheets from our order scripts?',
      'Yes. Both Tambour Studio (£149) and Tambour Shop (£399) include native macOS, Linux, and Windows CLI binaries to inspect stitch counts as JSON, batch-convert folders to .DST/.PES, render 3D client approval PNGs, and generate PDF run sheets.',
    ],
    [
      'Do we get a VAT/company invoice and a refund guarantee?',
      'Yes. Stripe sends an automatic invoice/receipt from ALGD LTD (UK Company #NI744090) at checkout, and every purchase carries a 14-day full refund on request.',
    ],
  ];

  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Commercial Embroidery · Workwear · Schoolwear · Merch &amp; Patches</p>
      <h1>Commercial embroidery digitizing for 5 shop seats at £399 one-time</h1>
      <p class="lede">Outfitting art desks and production computers with commercial Windows-only embroidery software or hardware dongles costs £1,000 to £3,500 per seat. Tambour Shop equips up to 5 Mac, Linux, or Windows workstations with interactive digitizing, PNG/SVG logo conversion, density checks, printable operator PDF run sheets, and a batch command-line tool for £399 (~$500) once.</p>

      <div class="cta-row">
        <a class="btn btn-primary" href="/buy/shop">Buy Tambour Shop (5 Seats) — £399</a>
        <a class="btn" href="/studio">Test Free in Browser First</a>
        <a class="btn" href="/gallery/espresso-cup.dst" download>Download Sample .DST</a>
      </div>

      <h2 style="margin-top:2.2rem">Built for daily workwear, teamwear, and contract production</h2>
      <div class="grid-2" style="margin-top:1rem">
        <div class="card">
          <h3>Runs on the Macs your art team already uses</h3>
          <p class="muted">Stop bouncing artwork back and forth to a single Windows PC with a dongle. Graphic designers can inspect stitch counts, generate 3D client proofs, adjust logos, and export .DST straight from macOS, Linux, Windows, or Chrome.</p>
        </div>
        <div class="card">
          <h3>Operator PDF run sheets in one click</h3>
          <p class="muted">Print clear floor worksheets with stop-by-stop color order, Madeira/Isacord/Brother/Sulky thread cone numbers, stitch count, hoop dimensions, estimated sew time at 800 SPM, and fabric stabilizer notes.</p>
        </div>
        <div class="card">
          <h3>Batch CLI for quoting and folder conversion</h3>
          <p class="muted">Run <code>tambour inspect --json</code> to feed stitch counts into your job quoting script, render client proof PNGs with <code>tambour render</code>, or batch-convert order folders into .DST or .PES.</p>
        </div>
        <div class="card">
          <h3>Offline verification on air-gapped floor PCs</h3>
          <p class="muted">No account logins, no annual maintenance renewals, and no cloud outages stopping production. One signed offline key unlocks all 5 shop seats permanently.</p>
        </div>
      </div>

      <h2 style="margin-top:2.2rem">Download native CLI binaries</h2>
      <ul class="download-list">
        <li><span><strong>macOS Apple Silicon</strong> (M1–M4)</span><a href="${RELEASE_BASE}/tambour-macos-arm64.tar.gz">tambour-macos-arm64.tar.gz</a></li>
        <li><span><strong>macOS Intel</strong> (x86_64)</span><a href="${RELEASE_BASE}/tambour-macos-x86_64.tar.gz">tambour-macos-x86_64.tar.gz</a></li>
        <li><span><strong>Windows 10 / 11</strong> (x86_64)</span><a href="${RELEASE_BASE}/tambour-windows-x86_64.zip">tambour-windows-x86_64.zip</a></li>
        <li><span><strong>Linux</strong> (x86_64 / ARM64)</span><span><a href="${RELEASE_BASE}/tambour-linux-x86_64.tar.gz">x86_64</a> · <a href="${RELEASE_BASE}/tambour-linux-aarch64.tar.gz">arm64</a></span></li>
      </ul>

      ${renderFaqBlock(faqs)}

      <div class="trust-strip">
        <strong>Try on your own machine before paying:</strong> export any 4×4" design up to 5,000 stitches free in the browser and stitch it on your Tajima, Barudan, or Brother head. Charged in GBP (£149 Studio / £399 Shop 5-Seat) via Stripe with instant company invoice and a 14-day full refund from ALGD LTD (NI744090).
      </div>
    </div>
    <aside class="side-box">
      <h3>Shop Economics</h3>
      <ul>
        <li><strong>Tambour Shop (5 seats):</strong> £399 (~$500) once</li>
        <li><strong>Per seat:</strong> £79.80 once, zero renewals</li>
        <li><strong>Solo Studio (1 seat):</strong> £149 (~$190) once</li>
        <li><strong>Formats:</strong> DST, PES, JEF, EXP, VP3, PDF</li>
        <li><strong>Support:</strong> <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return renderPage({
    title: 'Commercial Embroidery Shop Software (5 Seats £399) | Tambour',
    description:
      'Equip up to 5 Mac, Windows, or Linux embroidery shop workstations with digitizing, DST/PES export, PDF operator run sheets, and batch CLI for £399 one-time.',
    canonicalPath: '/embroidery-shop-software',
    activeNav: 'pricing',
    env,
    jsonLd: faqJsonLd(faqs),
    body,
  });
}
