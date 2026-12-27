// HTML rendering for Tambour public pages, Showcase Gallery, switcher guides, docs,
// Stripe claim / lost-key resend pages, and canonical ALGD LTD legal pages.

import { formatIsoDate, TIERS } from './licence.js';
import {
  pngToPesPage as renderPngToPesPage,
  pesDstViewerPage as renderPesDstViewerPage,
  embrillianceAlternativePage as renderEmbrillianceAlternativePage,
  peDesignAlternativePage as renderPeDesignAlternativePage,
  shopSoftwarePage as renderShopSoftwarePage,
  namesPage as renderNamesPage,
} from './seo-pages.js';

const CF_BEACON_TOKEN = '06995c55049c44a690db2415803dc9a5';
const RELEASE_BASE = 'https://github.com/Huckcity/tambour/releases/download/v0.1.0';

const FABRIC_HEX = {
  raw_linen: '#EFE7D6',
  indigo_denim: '#29384D',
  cream_felt: '#F2ECE0',
  black_pique: '#1E2229',
  duck_canvas: '#DDD3BE',
  dark_velvet: '#1B1A24',
  cotton_twill: '#EAE5D8',
  terry_towel: '#F4F1EA',
};

export const esc = (s) =>
  String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');

const fmtNum = (n) => Number(n || 0).toLocaleString('en-GB');
const fmtMm = (w, h) => `${Number(w || 0).toFixed(0)} × ${Number(h || 0).toFixed(0)} mm`;
const fmtHoopBadge = (id) => {
  const s = String(id || '');
  if (s === '150_round') return '150 mm Round';
  if (/^\d+x\d+$/.test(s)) return `${s.replace('x', '×')} mm`;
  return s.replace(/_/g, ' ');
};

function pageHeaders({ noindex = false, cacheSeconds = 300 } = {}) {
  const csp = [
    "default-src 'self'",
    "img-src 'self' data:",
    "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
    "font-src 'self' https://fonts.gstatic.com",
    "script-src 'self' https://static.cloudflareinsights.com",
    "connect-src 'self' https://lookout.adam-p-gibbons.workers.dev https://cloudflareinsights.com",
    "form-action 'self'",
    "base-uri 'none'",
    "frame-ancestors 'none'",
  ].join('; ');

  const headers = {
    'content-type': 'text/html; charset=utf-8',
    'x-content-type-options': 'nosniff',
    'referrer-policy': noindex ? 'no-referrer' : 'strict-origin-when-cross-origin',
    'content-security-policy': csp,
    'cache-control': noindex ? 'no-store' : `public, max-age=${cacheSeconds}`,
  };
  if (noindex) headers['x-robots-tag'] = 'noindex';
  return headers;
}

function htmlResponse(markup, status = 200, opts = {}) {
  return new Response(markup, { status, headers: pageHeaders(opts) });
}

function originFrom(env) {
  return String(env?.SITE_ORIGIN || 'https://tambourstitch.com').replace(/\/+$/, '');
}

function renderArtworkPreview(item, size = 'card') {
  if (!item.placeholder && item.files && item.files.png) {
    const dim = size === 'hero' ? 420 : size === 'detail' ? 560 : 400;
    return `<img src="/gallery/${esc(item.files.png)}" alt="${esc(item.title)} embroidery preview in ${esc(item.hoop_name)}" loading="${size === 'hero' ? 'eager' : 'lazy'}" width="${dim}" height="${dim}">`;
  }

  const fabricBg = FABRIC_HEX[item.fabric] || '#EFE7D6';
  const stops = Array.isArray(item.color_stops) && item.color_stops.length
    ? item.color_stops
    : [{ hex: '#1B2A4A' }, { hex: '#D49B42' }, { hex: '#B03227' }];
  const c1 = stops[0]?.hex || '#1B2A4A';
  const c2 = stops[1]?.hex || '#D49B42';
  const c3 = stops[2]?.hex || c1;
  const isRound = String(item.hoop_id || '').includes('round');

  return `<svg viewBox="0 0 360 270" width="360" height="270" role="img" aria-label="${esc(item.title)} stitch preview on ${esc(item.fabric_name || 'linen')}">
    <rect width="360" height="270" fill="#1B1E23"/>
    ${isRound
      ? `<circle cx="180" cy="135" r="108" fill="${esc(fabricBg)}" stroke="#D49B42" stroke-width="6"/>
         <circle cx="180" cy="135" r="98" fill="none" stroke="#857B6C" stroke-width="1.2" stroke-dasharray="4 4"/>`
      : `<rect x="44" y="24" width="272" height="222" rx="22" fill="${esc(fabricBg)}" stroke="#D49B42" stroke-width="6"/>
         <rect x="54" y="34" width="252" height="202" rx="15" fill="none" stroke="#857B6C" stroke-width="1.2" stroke-dasharray="4 4"/>`}
    <g stroke-linecap="round" fill="none">
      <path d="M116 156 C140 94, 220 94, 244 156" stroke="${esc(c1)}" stroke-width="16" opacity="0.92"/>
      <path d="M126 156 C146 106, 214 106, 234 156" stroke="${esc(c2)}" stroke-width="7" stroke-dasharray="3 5"/>
      <ellipse cx="180" cy="162" rx="64" ry="18" stroke="${esc(c2)}" stroke-width="9"/>
      <path d="M148 92 Q156 76 148 64 M180 86 Q188 70 180 56 M212 92 Q220 76 212 64" stroke="${esc(c3)}" stroke-width="4.5" stroke-dasharray="6 4"/>
    </g>
    <text x="180" y="232" text-anchor="middle" font-family="ui-monospace, monospace" font-size="11" fill="#F5F0E6" opacity="0.88">${esc(fmtNum(item.stitches))} stitches · ${esc(fmtMm(item.width_mm, item.height_mm))}</text>
  </svg>`;
}

function renderSwatchStrip(stops, maxCount = 4) {
  const list = (stops || []).slice(0, maxCount);
  if (!list.length) return '';
  return `<div class="spool-strip">${list
    .map(
      (s) =>
        `<span class="spool"><span class="swatch" style="background:${esc(s.hex || '#1B2A4A')}"></span>${esc(s.code || s.name)}</span>`,
    )
    .join('')}</div>`;
}

function pageShell({
  title,
  description,
  canonicalPath = '/',
  activeNav = '',
  env = {},
  noindex = false,
  ogImage = '/og.png',
  jsonLd = null,
  body,
}) {
  const origin = originFrom(env);
  const canonicalUrl = `${origin}${canonicalPath}`;
  const ogImageUrl = ogImage.startsWith('http') ? ogImage : `${origin}${ogImage}`;
  const navItem = (href, label, key) =>
    `<a href="${href}"${activeNav === key ? ' aria-current="page"' : ''}>${label}</a>`;

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)}</title>
<meta name="description" content="${esc(description)}">
${noindex ? '<meta name="robots" content="noindex">' : `<link rel="canonical" href="${esc(canonicalUrl)}">`}
<meta name="theme-color" content="#F5F0E6">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Tambour">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(description)}">
<meta property="og:url" content="${esc(canonicalUrl)}">
<meta property="og:image" content="${esc(ogImageUrl)}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${esc(title)}">
<meta name="twitter:description" content="${esc(description)}">
<meta name="twitter:image" content="${esc(ogImageUrl)}">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Fraunces:opsz,wght@9..144,600;9..144,700&family=IBM+Plex+Mono:wght@400;600&family=Plus+Jakarta+Sans:wght@400;600;700&display=swap" rel="stylesheet">
<link rel="stylesheet" href="/styles.css">
${[jsonLd].flat().filter(Boolean).map((o) => `<script type="application/ld+json">${JSON.stringify(o)}</script>`).join('\n')}
</head>
<body>
<header class="site-header">
  <div class="wrap header-row">
    <a class="brand" href="/" aria-label="Tambour home"><span class="brand-hoop" aria-hidden="true"></span>Tambour</a>
    <nav class="top-nav" aria-label="Primary">
      ${navItem('/gallery', 'Gallery', 'gallery')}
      ${navItem('/png-to-pes', 'PNG to PES', 'png-to-pes')}
      ${navItem('/hatch-alternative', 'Compare', 'compare')}
      ${navItem('/docs', 'Docs', 'docs')}
      ${navItem('/#pricing', 'Pricing', 'pricing')}
    </nav>
    <a class="btn btn-primary btn-small" href="/studio">Open Studio</a>
    <details class="nav-menu">
      <summary>Menu</summary>
      <nav aria-label="Menu">
        ${navItem('/gallery', 'Gallery', 'gallery')}
        ${navItem('/png-to-pes', 'PNG to PES', 'png-to-pes')}
        ${navItem('/hatch-alternative', 'Compare', 'compare')}
        ${navItem('/docs', 'Docs', 'docs')}
        ${navItem('/#pricing', 'Pricing', 'pricing')}
      </nav>
    </details>
  </div>
</header>
<main>
${body}
</main>
<footer class="site-footer">
  <div class="wrap">
    <div class="footer-grid">
      <div class="footer-col">
        <a class="brand" href="/"><span class="brand-hoop" aria-hidden="true"></span>Tambour</a>
        <p style="margin-top:0.75rem">Machine embroidery software for makers and small shops, on Mac, Windows, and Linux.</p>
      </div>
      <div class="footer-col">
        <h3>Studio &amp; Tools</h3>
        <ul>
          <li><a href="/studio">Open the Studio</a></li>
          <li><a href="/png-to-pes">PNG &amp; SVG to PES Converter</a></li>
          <li><a href="/pes-dst-viewer">Free PES &amp; DST Viewer</a></li>
          <li><a href="/gallery">Showcase Gallery</a></li>
          <li><a href="/docs/getting-started">5-Minute Starter Patch</a></li>
          <li><a href="/personalized-name-embroidery">Names &amp; Personalized Orders</a></li>
          <li><a href="/docs">Digitizing Manual</a></li>
        </ul>
      </div>
      <div class="footer-col">
        <h3>Compare &amp; Shops</h3>
        <ul>
          <li><a href="/hatch-alternative">Wilcom Hatch Alternative</a></li>
          <li><a href="/embrilliance-alternative">Embrilliance Alternative</a></li>
          <li><a href="/pe-design-alternative">Brother PE-Design Alternative</a></li>
          <li><a href="/ink-stitch-alternative">Ink/Stitch Alternative</a></li>
          <li><a href="/mac-embroidery-software">Mac &amp; Linux Embroidery</a></li>
          <li><a href="/embroidery-shop-software">For Embroidery Shops</a></li>
        </ul>
      </div>
      <div class="footer-col">
        <h3>Company</h3>
        <ul>
          <li><a href="/resend">Lost Licence Key</a></li>
          <li><a href="https://partners.algd.store">Partners (30% Referral)</a></li>
          <li><a href="/terms">Terms of Service</a></li>
          <li><a href="/privacy">Privacy Policy</a></li>
          <li><a href="/refunds">Refund Policy</a></li>
          <li><a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a></li>
        </ul>
      </div>
    </div>
    <div class="footer-legal">
      <span>ALGD LTD (NI744090) · 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom</span>
      <span>Tajima .DST · Brother .PES · Janome .JEF · Melco .EXP · Husqvarna .VP3</span>
    </div>
  </div>
</footer>
<script src="/site.js" defer></script>
${noindex ? '' : `<script defer src="https://static.cloudflareinsights.com/beacon.min.js" data-cf-beacon='{"token":"${CF_BEACON_TOKEN}"}'></script>`}
</body>
</html>`;
}

function renderSeoPage(opts) {
  return htmlResponse(pageShell(opts));
}

export const pngToPesPage = (env = {}) => renderPngToPesPage(env, renderSeoPage);
export const pesDstViewerPage = (env = {}) => renderPesDstViewerPage(env, renderSeoPage);
export const embrillianceAlternativePage = (env = {}) => renderEmbrillianceAlternativePage(env, renderSeoPage);
export const peDesignAlternativePage = (env = {}) => renderPeDesignAlternativePage(env, renderSeoPage);
export const namesPage = (env = {}) => renderNamesPage(env, renderSeoPage);
export const shopSoftwarePage = (env = {}) => renderShopSoftwarePage(env, renderSeoPage);

export function landingPage(items, env = {}) {
  const origin = originFrom(env);
  const heroItem = items.find((i) => i.slug === 'espresso-cup') || items[0];
  const featuredSlugs = [
    'espresso-cup',
    'varsity-monogram',
    'lavender-sprig',
    'mountain-badge',
    'koi-medallion',
    'sashiko-asanoha',
  ];
  const featured = featuredSlugs
    .map((slug) => items.find((i) => i.slug === slug))
    .filter(Boolean);
  const previewList = featured.length >= 6 ? featured : items.slice(0, 6);

  const homeFaqs = [
    [
      'Can I sew a real test file on my embroidery machine before paying?',
      'Yes. Any design up to 5,000 stitches that fits a 4×4" (100×100 mm) hoop saves free, so you can sew it on your own fabric first. There is also a free Espresso Cup patch on this page if you want a file right away.',
    ],
    [
      'Does it work on a Mac?',
      'Yes. Tambour runs in Safari, Chrome, Firefox, or Edge, so a Mac, a Windows PC, and a Linux computer all get the same studio. You do not need Parallels or a USB dongle.',
    ],
    [
      'Which embroidery machines does it work with?',
      'Any machine that reads .PES (Brother, Baby Lock), .JEF (Janome, Elna), .EXP (Bernina, Melco), .VP3 (Husqvarna Viking, Pfaff), or .DST (Tajima, Ricoma, Barudan, and most multi-needle machines). Save the file to a USB stick and load it the way you load any other design.',
    ],
    [
      'I have never digitized anything. Can I use this?',
      'Yes. Start with a clear logo or simple drawing and Tambour turns it into stitches for you, or open one of the 18 ready-made designs and change the colors or lettering. Simple artwork with a few solid colors gives the best results. Photographs do not stitch well.',
    ],
    [
      'Do my designs get uploaded anywhere?',
      'No. Your artwork and stitch files stay on your computer. Nothing is sent to us when you import, digitize, or save.',
    ],
    [
      'Is £149 really a one-time payment?',
      'Yes. You pay £149 (about $190) once and keep it, with no subscription. You get a receipt from ALGD LTD by email, and a full refund if you ask within 14 days.',
    ],
    [
      'Can I sell what I make on Etsy or at markets?',
      'Yes. You can sell the patches, garments, gifts, and stitch files you make with your own artwork, on the free version or a paid one. Studio covers one person and Shop covers five.',
    ],
  ];

  const jsonLd = [
    {
      '@context': 'https://schema.org',
      '@type': 'SoftwareApplication',
      name: 'Tambour',
      url: `${origin}/`,
      image: `${origin}/og.png`,
      applicationCategory: 'DesignApplication',
      operatingSystem: 'macOS, Linux, Windows, Web Browser',
      description:
        'Machine embroidery software that turns artwork and names into PES, DST, JEF, EXP, and VP3 files on Mac, Windows, and Linux.',
      offers: [
        {
          '@type': 'Offer',
          name: 'Tambour Free Browser Studio',
          price: '0',
          priceCurrency: 'GBP',
          url: `${origin}/studio`,
        },
        {
          '@type': 'Offer',
          name: 'Tambour Studio Perpetual Licence',
          price: '149',
          priceCurrency: 'GBP',
          url: `${origin}/buy/studio`,
        },
        {
          '@type': 'Offer',
          name: 'Tambour Shop 5-Seat Licence',
          price: '399',
          priceCurrency: 'GBP',
          url: `${origin}/buy/shop`,
        },
      ],
      publisher: { '@type': 'Organization', name: 'ALGD LTD' },
    },
    {
      '@context': 'https://schema.org',
      '@type': 'FAQPage',
      mainEntity: homeFaqs.map(([q, a]) => ({
        '@type': 'Question',
        name: q,
        acceptedAnswer: { '@type': 'Answer', text: a },
      })),
    },
  ];

  const body = `
<section class="hero">
  <div class="wrap hero-grid">
    <div>
      <p class="kicker">Machine embroidery software for Mac, Windows, and Linux</p>
      <h1>Turn your own artwork into machine embroidery</h1>
      <p class="lede">Drop in a logo or drawing, add a name, and save a file your Brother, Baby Lock, Janome, Bernina, Pfaff, or Husqvarna Viking machine can stitch. See it in thread on your fabric before you sew. It opens in your browser, and designs that fit a 4×4" hoop are free.</p>
      <div class="cta-row">
        <a class="btn btn-primary" href="/studio">Start a Design Free</a>
        <a class="btn" href="/png-to-pes">Turn a Picture into Stitches</a>
      </div>
      <div class="spec-bar">
        <span><strong>Free:</strong> up to 5,000 stitches in a 4×4" hoop</span>
        <span><strong>Studio:</strong> £149 (~$190) once, every hoop size</span>
        <span><strong>Shop:</strong> £399 once for 5 people</span>
      </div>
    </div>
    <div class="atelier-frame">
      <a class="atelier-frame-link" href="/studio?showcase=${esc(heroItem.slug)}">
        <div class="atelier-bar">
          <span><strong>${esc(heroItem.title)}</strong> · ${esc(heroItem.hoop_name)}</span>
          <span>${esc(heroItem.fabric_name)} · Open in Studio →</span>
        </div>
        <div class="atelier-canvas">
          ${renderArtworkPreview(heroItem, 'hero')}
        </div>
      </a>
      <div class="atelier-foot">
        <span>${esc(fmtNum(heroItem.stitches))} stitches · ${esc(heroItem.estimated_time || '4m 10s')} at 800 SPM</span>
        <span>Test free: <a href="/gallery/espresso-cup.pes" download style="color:#E2AE55">.PES</a> · <a href="/gallery/espresso-cup.dst" download style="color:#E2AE55">.DST</a> · <a href="/gallery/espresso-cup.jef" download style="color:#E2AE55">.JEF</a></span>
      </div>
    </div>
  </div>
</section>

<section class="seam-section" id="showcase">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">01 · Ready to stitch</span>
        <h2>Start from one of 18 designs and make it yours</h2>
      </div>
      <a class="btn btn-small" href="/gallery">See all ${items.length} designs</a>
    </div>
    <p class="lede">Change the colors, the lettering, or the fabric, then save it for your machine. Five of them fit a 4×4" hoop and are free to stitch today.</p>
    <div class="grid-3" style="margin-top:1.4rem">
      ${previewList
        .map(
          (item) => `<article class="gallery-card">
        <a class="gallery-thumb" href="/gallery/${esc(item.slug)}">
          ${renderArtworkPreview(item, 'card')}
          <span class="hoop-badge">${esc(fmtHoopBadge(item.hoop_id))}</span>
          <span class="tier-badge">${item.free_tier ? 'Free 4×4' : 'Studio'}</span>
        </a>
        <div class="gallery-body">
          <h3><a href="/gallery/${esc(item.slug)}" style="text-decoration:none;color:var(--ink)">${esc(item.title)}</a></h3>
          <p class="muted" style="font-size:0.93rem;margin:0">${esc(item.summary)}</p>
          <div class="gallery-meta">
            <span>${esc(fmtNum(item.stitches))} stitches</span>
            <span>${esc(fmtMm(item.width_mm, item.height_mm))}</span>
            <span>${esc(item.estimated_time || '')}</span>
          </div>
          ${renderSwatchStrip(item.color_stops, 3)}
          <div class="gallery-actions">
            <a class="btn btn-primary btn-small" href="/studio?showcase=${esc(item.slug)}">Open Design</a>
            <a class="btn btn-small" href="/gallery/${esc(item.slug)}">Details</a>
          </div>
        </div>
      </article>`,
        )
        .join('')}
    </div>
  </div>
</section>

<section class="seam-section" id="capabilities">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">02 · What you can do</span>
        <h2>From a picture or a list of names to a file your machine reads</h2>
      </div>
      <div class="spool-strip" aria-label="Madeira thread palette">
        <span class="spool"><span class="swatch" style="background:#1B2A4A"></span>1043 Navy</span>
        <span class="spool"><span class="swatch" style="background:#D49B42"></span>1070 Brass</span>
        <span class="spool"><span class="swatch" style="background:#B03227"></span>1147 Crimson</span>
        <span class="spool"><span class="swatch" style="background:#2E6F4E"></span>1370 Pine</span>
      </div>
    </div>
    <div class="grid-3">
      <div class="card">
        <h3>Turn a logo or drawing into stitches</h3>
        <p class="muted">Drop in a PNG, JPEG, or SVG and Tambour chooses the stitches and matches the colors to Madeira, Brother, Sulky, Isacord, DMC, or Gutermann thread. You can change anything afterwards.</p>
      </div>
      <div class="card">
        <h3>Do a whole order of names at once</h3>
        <p class="muted">Paste the names from your orders and download a separate file for each one. Long names shrink to fit, and accents such as Siobhán and Zoë stitch properly.</p>
      </div>
      <div class="card">
        <h3>Add lettering and monograms</h3>
        <p class="muted">Six fonts made for stitching, from varsity block to script. Set them straight, curved over a badge, or around a circle.</p>
      </div>
      <div class="card">
        <h3>See it before you sew it</h3>
        <p class="muted">Watch the design stitch out on denim, linen, towel, or a polo shirt. Tambour marks spots where the thread is too thick, before they break a needle.</p>
      </div>
      <div class="card">
        <h3>Match your fabric</h3>
        <p class="muted">Choose the fabric and Tambour adjusts the stitches for it, and tells you which stabilizer and needle to reach for.</p>
      </div>
      <div class="card">
        <h3>Stitch designs bigger than your hoop</h3>
        <p class="muted">Split a jacket back into sections with alignment crosses to line them up, and print a sheet with the thread colors in order.</p>
      </div>
    </div>
    <figure class="names-figure">
      <img src="/names-list.png" width="1720" height="1540" loading="lazy" alt="The names list in Tambour Studio: three names pasted in, each with its size and stitch count, ready to download as Brother PES files">
      <figcaption>Making personalized gifts or team kits? <a href="/personalized-name-embroidery">See how the names list works</a>.</figcaption>
    </figure>
  </div>
</section>

<section class="seam-section" id="compare">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">03 · Compare</span>
        <h2>How Tambour compares with other embroidery software</h2>
      </div>
      <div class="cta-row" style="margin:0">
        <a class="btn btn-small" href="/hatch-alternative">vs Hatch</a>
        <a class="btn btn-small" href="/embrilliance-alternative">vs Embrilliance</a>
        <a class="btn btn-small" href="/pe-design-alternative">vs PE-Design</a>
        <a class="btn btn-small" href="/ink-stitch-alternative">vs Ink/Stitch</a>
        <a class="btn btn-small" href="/embroidery-shop-software">For Shops</a>
      </div>
    </div>
    <div class="table-scroll">
      <table>
        <thead>
          <tr>
            <th>Capability</th>
            <th class="col-highlight">Tambour Studio</th>
            <th>Wilcom Hatch 3 Digitizer</th>
            <th>Brother PE-Design 11</th>
            <th>Embrilliance Essentials + L3</th>
            <th>Ink/Stitch</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td><strong>Typical retail price</strong></td>
            <td class="col-highlight">£149 once (4×4 designs free)</td>
            <td>~$1,199 one-time</td>
            <td>$1,600–$2,000 retail</td>
            <td>~$850+ combined modules</td>
            <td>Free (open source)</td>
          </tr>
          <tr>
            <td><strong>Works on</strong></td>
            <td class="col-highlight">Mac, Windows, Linux, in your browser</td>
            <td>Windows only</td>
            <td>Windows only</td>
            <td>macOS &amp; Windows</td>
            <td>macOS, Linux, Windows (via Inkscape)</td>
          </tr>
          <tr>
            <td><strong>How it unlocks</strong></td>
            <td class="col-highlight">Licence key by email</td>
            <td>Online account check</td>
            <td>Requires physical USB dongle</td>
            <td>Per-module serial keys</td>
            <td>Software extension</td>
          </tr>
          <tr>
            <td><strong>Seeing it in thread</strong></td>
            <td class="col-highlight">Always on while you work</td>
            <td>TrueView toggle</td>
            <td>Realistic preview pane</td>
            <td>3D preview mode</td>
            <td>Separate simulator window</td>
          </tr>
          <tr>
            <td><strong>Machine files</strong></td>
            <td class="col-highlight">DST, PES, JEF, EXP, VP3, SVG, PDF</td>
            <td>EMB, DST, PES, JEF, EXP, VP3</td>
            <td>PES, DST, EXP, JEF, VP3</td>
            <td>BE, PES, DST, JEF, EXP, VP3</td>
            <td>DST, PES, JEF, EXP, VP3</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</section>

<section class="seam-section" id="pricing">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">04 · Pricing</span>
        <h2>Stitch a real patch free, then pay once</h2>
      </div>
      <span class="muted">No subscriptions · 14-day full refund on request</span>
    </div>
    <div class="grid-3">
      <div class="pricing-card">
        <span class="stop-num">To try it properly</span>
        <h3>Free</h3>
        <div class="price-figure">£0</div>

        <div class="price-term">No sign-up and no card</div>
        <ul class="check-list">
          <li>The full studio and all 18 designs</li>
          <li>Save files for your machine, up to 5,000 stitches in a 4×4" hoop</li>
          <li>Open and check any PES, DST, JEF, EXP, or VP3 file</li>
          <li>Try the names list with 3 names at a time</li>
        </ul>
        <div style="margin-top:auto;padding-top:0.75rem">
          <a class="btn" href="/studio" style="width:100%">Start a Design Free</a>
        </div>
      </div>
      <div class="pricing-card pricing-featured">
        <span class="stop-num">For makers and Etsy sellers</span>
        <h3>Tambour Studio</h3>
        <div class="price-figure">£149</div>
        <p class="price-anchor">About $190. Hatch 3 Digitizer is about $1,199.</p>
        <div class="price-term">Paid once, for one person</div>
        <ul class="check-list">
          <li>Every hoop size, up to 360×260 mm, with no stitch limit</li>
          <li>Logos and drawings turned into stitches at any size</li>
          <li>Names lists of up to 500, one file per name</li>
          <li>Convert a folder of bought designs to your machine's format</li>
          <li>Split big designs across hoops, and print thread color sheets</li>
        </ul>
        <div style="margin-top:auto;padding-top:0.75rem">
          <a class="btn btn-primary" href="/buy/studio" style="width:100%">Buy Tambour Studio — £149</a>
        </div>
      </div>
      <div class="pricing-card">
        <span class="stop-num">For embroidery shops</span>
        <h3>Tambour Shop</h3>
        <div class="price-figure">£399</div>
        <p class="price-anchor">About $500, or £80 a person</p>
        <div class="price-term">Paid once, for up to 5 people</div>
        <ul class="check-list">
          <li>Everything in Studio for five people</li>
          <li>Team names and staff uniforms from one pasted list</li>
          <li>A printed sheet for whoever runs the machine: thread colors in order, stitch count, sewing time</li>
          <li>Works on the Macs and PCs you already have</li>
        </ul>
        <div style="margin-top:auto;padding-top:0.75rem">
          <a class="btn btn-dark" href="/buy/shop" style="width:100%">Buy Tambour Shop — £399</a>
        </div>
      </div>
    </div>
    <div class="trust-strip">
      Sew a free 4×4" design on your own machine before you buy. You pay once in pounds and your bank converts it. If Tambour does not suit you, email <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a> within 14 days for a full refund. Sold by ALGD LTD (UK company NI744090).
    </div>
    <p class="muted" style="margin-top:0.9rem;font-size:0.92rem">Already bought a licence? <a href="/resend">Recover your key by email</a> or paste it into <a href="/studio">the studio</a>. Running a shop? Read <a href="/embroidery-shop-software">Tambour for embroidery shops</a>.</p>
  </div>
</section>

<section class="seam-section" id="install">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">05 · On your computer</span>
        <h2>Keep it on your desktop and use it without internet</h2>
      </div>
      <a class="btn btn-small" href="/studio">Open the Studio</a>
    </div>
    <p class="lede">There is nothing to download. Open the studio once while you are online, and after that it opens without internet too. To give it its own icon:</p>
    <div class="grid-2">
      <div class="card">
        <h3>Mac with Safari</h3>
        <p class="muted">Open the studio, then choose File and Add to Dock. If you have a licence key, paste it in once more in the new window.</p>
      </div>
      <div class="card">
        <h3>Chrome or Edge on any computer</h3>
        <p class="muted">Open the studio, then click the install icon at the right of the address bar.</p>
      </div>
    </div>
  </div>
</section>

<section class="seam-section" id="faq">
  <div class="wrap">
    <div class="seam-head">
      <div>
        <span class="stop-num">06 · Questions</span>
        <h2>Before you buy</h2>
      </div>
      <a class="btn btn-small" href="/docs/getting-started">5-Minute Starter Guide</a>
    </div>
    <div class="faq-list">
      ${homeFaqs
        .map(
          ([q, a]) => `<div class="faq-item">
        <h3>${esc(q)}</h3>
        <p>${esc(a)}</p>
      </div>`,
        )
        .join('')}
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Embroidery Digitizing Software for Mac, Win & Web | Tambour',
      description:
        'Turn logos, drawings, and names into PES, DST, JEF, EXP, or VP3 files for your embroidery machine. Works on Mac and Windows. 4x4 designs free, £149 once.',
      canonicalPath: '/',
      activeNav: 'home',
      env,
      jsonLd,
      body,
    }),
  );
}

export function galleryPage(items, env = {}) {
  const categories = [...new Set(items.map((i) => i.category).filter(Boolean))];
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Showcase Gallery · ${items.length} Compiled Embroidery Projects</p>
    <h1>Real stitch patterns ready to inspect, customize, and sew</h1>
    <p class="lede">Every piece in this gallery is a complete Tambour (.TMB) design compiled through our stitch engine with recorded stitch counts, hoop sizes, fabric presets, and Madeira Rayon 40 color stops. Open any pattern in Web Studio or download its project file.</p>

    <div class="filter-bar" role="group" aria-label="Filter gallery by category" style="margin-top:1.5rem">
      <button type="button" class="filter-btn" data-filter="all" aria-pressed="true">All (${items.length})</button>
      <button type="button" class="filter-btn" data-filter="free" aria-pressed="false">Free 4×4 Eligible (${items.filter((i) => i.free_tier).length})</button>
      ${categories
        .map(
          (cat) =>
            `<button type="button" class="filter-btn" data-filter="${esc(cat)}" aria-pressed="false">${esc(cat)}</button>`,
        )
        .join('')}
    </div>

    <div class="grid-3">
      ${items
        .map(
          (item) => `<article class="gallery-card" data-gallery-card data-category="${esc(item.category)}" data-free="${item.free_tier ? 'true' : 'false'}">
        <a class="gallery-thumb" href="/gallery/${esc(item.slug)}">
          ${renderArtworkPreview(item, 'card')}
          <span class="hoop-badge">${esc(fmtHoopBadge(item.hoop_id))}</span>
          <span class="tier-badge">${item.free_tier ? 'Free 4×4' : 'Studio'}</span>
        </a>
        <div class="gallery-body">
          <h3><a href="/gallery/${esc(item.slug)}" style="text-decoration:none;color:var(--ink)">${esc(item.title)}</a></h3>
          <p class="muted" style="font-size:0.92rem;margin:0">${esc(item.summary)}</p>
          <div class="gallery-meta">
            <span>${esc(fmtNum(item.stitches))} stitches</span>
            <span>${esc(fmtMm(item.width_mm, item.height_mm))}</span>
            <span>${esc(item.fabric_name || '')}</span>
          </div>
          ${renderSwatchStrip(item.color_stops, 4)}
          <div class="gallery-actions">
            <a class="btn btn-primary btn-small" href="/studio?showcase=${esc(item.slug)}">Open in Studio</a>
            <a class="btn btn-small" href="/gallery/${esc(item.slug)}">Details</a>
            ${item.files?.tmb ? `<a class="btn btn-small" href="/gallery/${esc(item.files.tmb)}" download>.TMB</a>` : ''}
          </div>
        </div>
      </article>`,
        )
        .join('')}
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Showcase Gallery · Tambour Machine Embroidery Studio',
      description:
        'Explore 18 complete machine embroidery designs with stitch counts, hoop sizes, Madeira thread palettes, live Web Studio editing, and .TMB downloads.',
      canonicalPath: '/gallery',
      activeNav: 'gallery',
      env,
      body,
    }),
  );
}

export function galleryDetailPage(item, allItems, env = {}) {
  const idx = allItems.findIndex((x) => x.slug === item.slug);
  const next = allItems[(idx + 1) % allItems.length];

  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker"><a href="/gallery" style="text-decoration:none">Gallery</a> / ${esc(item.category)} · ${item.free_tier ? 'Free 4×4 Tier' : 'Tambour Studio'}</p>
    <h1>${esc(item.title)}</h1>
    <p class="lede">${esc(item.summary)}</p>

    <div class="detail-grid" style="margin-top:1.75rem">
      <div class="atelier-frame">
        <div class="atelier-bar">
          <span><strong>${esc(item.hoop_name)}</strong></span>
          <span>${esc(item.fabric_name)}</span>
        </div>
        <div class="atelier-canvas">
          ${renderArtworkPreview(item, 'detail')}
        </div>
        <div class="atelier-foot">
          <span>${esc(fmtNum(item.stitches))} stitches</span>
          <span>${esc(Number(item.thread_m || 0).toFixed(1))} m thread · ${esc(item.estimated_time || '')} at 800 SPM</span>
        </div>
      </div>

      <div>
        <div class="cta-row" style="margin-top:0">
          <a class="btn btn-primary" href="/studio?showcase=${esc(item.slug)}">Open in Web Studio</a>
          ${item.files?.tmb ? `<a class="btn" href="/gallery/${esc(item.files.tmb)}" download>Download .TMB Project</a>` : ''}
          ${item.free_tier && item.files?.pes ? `<a class="btn" href="/gallery/${esc(item.files.pes)}" download>Free .PES</a>` : ''}
          ${item.free_tier && item.files?.dst ? `<a class="btn" href="/gallery/${esc(item.files.dst)}" download>Free .DST</a>` : ''}
        </div>

        <dl class="spec-dl">
          <div><dt>Total Stitches</dt><dd>${esc(fmtNum(item.stitches))}</dd></div>
          <div><dt>Finished Size</dt><dd>${esc(fmtMm(item.width_mm, item.height_mm))}</dd></div>
          <div><dt>Hoop Spec</dt><dd>${esc(item.hoop_name)}</dd></div>
          <div><dt>Fabric Preset</dt><dd>${esc(item.fabric_name)}</dd></div>
          <div><dt>Thread Estimate</dt><dd>${esc(Number(item.thread_m || 0).toFixed(1))} meters</dd></div>
          <div><dt>Sew Time (800 SPM)</dt><dd>${esc(item.estimated_time || '—')}</dd></div>
          <div><dt>Trims / Jumps</dt><dd>${esc(item.trim_count ?? 0)} trims · ${esc(item.jump_count ?? 0)} jumps</dd></div>
          <div><dt>Export Tier</dt><dd>${item.free_tier ? 'Free (<= 5k stitches)' : 'Studio / Shop Licence'}</dd></div>
        </dl>

        <h2 style="margin-top:1.5rem;font-size:1.3rem">Color Stop Sequence</h2>
        <div class="table-scroll">
          <table>
            <thead>
              <tr><th>Stop</th><th>Thread</th><th>Code</th><th>Stitches</th><th>Thread</th></tr>
            </thead>
            <tbody>
              ${(item.color_stops || [])
                .map(
                  (cs, i) => `<tr>
                <td class="mono">${String(i + 1).padStart(2, '0')}</td>
                <td><span style="display:inline-flex;align-items:center;gap:0.45rem"><span class="swatch" style="background:${esc(cs.hex)}"></span>${esc(cs.name)}</span></td>
                <td class="mono">${esc(cs.code)}</td>
                <td class="mono">${esc(fmtNum(cs.stitches))}</td>
                <td class="mono">${esc(Number(cs.thread_m || 0).toFixed(1))} m</td>
              </tr>`,
                )
                .join('')}
            </tbody>
          </table>
        </div>

        <div class="cta-row" style="margin-top:0.9rem">
          ${next ? `<a class="btn btn-small" href="/gallery/${esc(next.slug)}">Next: ${esc(next.title)}</a>` : ''}
        </div>
      </div>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: `${item.title} (${fmtNum(item.stitches)} stitches) · Tambour Showcase`,
      description: `${item.summary} ${fmtNum(item.stitches)} stitches, ${fmtMm(item.width_mm, item.height_mm)} in ${item.hoop_name}.`,
      canonicalPath: `/gallery/${item.slug}`,
      activeNav: 'gallery',
      ogImage: item.files?.png ? `/gallery/${item.files.png}` : '/og.png',
      env,
      body,
    }),
  );
}

export function hatchAlternativePage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Buyer Guide · Wilcom Hatch Embroidery 3 Alternative</p>
      <h1>Switching from Wilcom Hatch Embroidery 3 to Tambour</h1>
      <p class="lede">Wilcom Hatch Embroidery 3 Digitizer retails around $1,199 and runs exclusively on Windows. Tambour gives home embroiderers, monogram makers, and small shops their own studio for £149 once, on Mac, Windows, and Linux.</p>

      <h2 id="comparison" style="margin-top:2rem">Side-by-side feature and pricing comparison</h2>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Category</th><th class="col-highlight">Tambour Studio (£149)</th><th>Hatch 3 Digitizer (~$1,199)</th></tr>
          </thead>
          <tbody>
            <tr><td><strong>Platforms</strong></td><td class="col-highlight">macOS, Linux, Windows, Web Studio</td><td>Windows only (requires VM on Mac)</td></tr>
            <tr><td><strong>Licence model</strong></td><td class="col-highlight">Licence key, no account</td><td>Account login with seat tracking</td></tr>
            <tr><td><strong>Core digitizing</strong></td><td class="col-highlight">Satin rails, rungs, tatami with holes, wave, ripple, Sashiko</td><td>Full satin, tatami, motif, contour, and specialty fills</td></tr>
            <tr><td><strong>Lettering</strong></td><td class="col-highlight">6 true stitch-path fonts + arc, circle, wave, pennant envelopes</td><td>Large bundled ESA keyboard font catalog</td></tr>
            <tr><td><strong>Auto-digitizing</strong></td><td class="col-highlight">PNG, JPEG, and SVG artwork, matched to real thread colors</td><td>Click-to-Stitch and PhotoStitch wizards</td></tr>
            <tr><td><strong>Machine formats</strong></td><td class="col-highlight">DST, PES, JEF, EXP, VP3 read &amp; write</td><td>EMB native plus DST, PES, JEF, EXP, VP3</td></tr>
            <tr><td><strong>Multi-hooping &amp; sheets</strong></td><td class="col-highlight">Automatic hoop tiling with alignment crosses &amp; PDF run sheets</td><td>Multi-Hooping layout &amp; approval worksheet</td></tr>
          </tbody>
        </table>
      </div>

      <h2 id="migration" style="margin-top:2.2rem">Bringing existing Hatch files into Tambour</h2>
      <ol class="step-list">
        <li><strong>Export machine stitch files (.PES, .DST, .JEF, .EXP, .VP3)</strong><br>Tambour opens your existing machine stitch files directly to inspect needle counts, view color stops, preview 3-ply thread on different fabrics, re-export to another machine brand, or print operator run sheets.</li>
        <li><strong>Bring clean source artwork as .SVG or high-contrast .PNG</strong><br>For designs you plan to resize heavily or restyle with different underlay and stitch angles, export the vector outlines from your design package as SVG and open them in Tambour's Auto-Digitizer or vector tracer.</li>
        <li><strong>Match your existing thread wall</strong><br>Choose Madeira Rayon 40, Brother Embroidery, Sulky Rayon, Isacord Poly 40, DMC Cotton, or Gutermann catalogs inside Tambour so your printed stop sheets match the cones already on your rack.</li>
      </ol>

      <h2 id="honest-fit" style="margin-top:2rem">When Hatch still makes sense</h2>
      <p>If your shop depends on hundreds of proprietary Wilcom ESA alphabet files or exchanges editable .EMB working files with commercial Wilcom EmbroideryStudio contract digitizers every day, Hatch keeps direct .EMB compatibility. If you digitize original patches, crests, monograms, and apparel designs on macOS, Linux, or Windows and want predictable one-time pricing, Tambour covers the full daily production sequence.</p>

      <div class="cta-row">
        <a class="btn btn-primary" href="/studio/">Try Tambour Studio Free</a>
        <a class="btn" href="/buy/studio">Buy Studio Perpetual — £149</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Quick Facts</h3>
      <ul>
        <li><strong>Free 4×4 export:</strong> up to 5,000 stitches</li>
        <li><strong>Studio licence:</strong> £149 one-time</li>
        <li><strong>Shop 5-seat licence:</strong> £399 one-time</li>
        <li><strong>Formats:</strong> DST, PES, JEF, EXP, VP3</li>
        <li><a href="/gallery">Browse 18 showcase patterns</a></li>
        <li><a href="/docs/getting-started">5-minute starter guide</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Wilcom Hatch Alternative for Mac, Linux & Windows · Tambour',
      description:
        'Compare Tambour Studio (£149 one-time) with Wilcom Hatch Embroidery 3 (~$1,199, Windows only). Works on Mac, Windows, and Linux, with DST, PES, JEF, EXP, and VP3 export.',
      canonicalPath: '/hatch-alternative',
      activeNav: 'compare',
      env,
      body,
    }),
  );
}

export function inkStitchAlternativePage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Buyer Guide · Ink/Stitch Alternative</p>
      <h1>Moving from Ink/Stitch to a dedicated embroidery studio</h1>
      <p class="lede">Ink/Stitch is a capable open-source extension inside Inkscape, and many makers start there. Once you begin stitching patches and garments regularly, editing XML path parameters inside a general vector illustration app slows down every test sew-out.</p>

      <h2 style="margin-top:2rem">What changes when you digitize in Tambour</h2>
      <div class="grid-2" style="margin-top:1rem">
        <div class="card">
          <h3>Live 3-ply thread canvas while drawing</h3>
          <p class="muted">Adjust a satin rail node, shift a tatami fill angle, or add a cutout hole and watch physical twisted thread update directly over linen, denim, wool felt, or pique polo without opening a separate simulator dialog.</p>
        </div>
        <div class="card">
          <h3>Automatic fabric presets</h3>
          <p class="muted">Pick your substrate once to set sensible underlay passes, pull compensation in millimeters, row spacing density, and recommended stabilizer backing for your operator run sheet.</p>
        </div>
        <div class="card">
          <h3>Direct density diagnostics</h3>
          <p class="muted">Toggle the density heatmap to catch stacked needle penetrations above 7 per mm² on corners and overlaps before a thread snaps on your needle plate.</p>
        </div>
        <div class="card">
          <h3>Keep your existing SVG artwork</h3>
          <p class="muted">Import clean SVG paths drawn in Inkscape, Illustrator, or Affinity directly into Tambour, assign Madeira or Brother thread spools, and export DST, PES, JEF, EXP, or VP3 immediately.</p>
        </div>
      </div>

      <h2 style="margin-top:2.2rem">Feature comparison</h2>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Task</th><th class="col-highlight">Tambour</th><th>Ink/Stitch (Inkscape Extension)</th></tr>
          </thead>
          <tbody>
            <tr><td><strong>Installation</strong></td><td class="col-highlight">Opens in your browser, nothing to install</td><td>Requires Inkscape plus matching extension package</td></tr>
            <tr><td><strong>Satin columns &amp; rungs</strong></td><td class="col-highlight">Dedicated Satin Rail tool with visual angle rungs</td><td>Manual Combine path plus rung stroke ordering</td></tr>
            <tr><td><strong>Realistic preview</strong></td><td class="col-highlight">Live 60 fps physical thread on woven fabric</td><td>External simulator render window per change</td></tr>
            <tr><td><strong>Raster photo &amp; badge art</strong></td><td class="col-highlight">Built in, matched to real thread colors</td><td>Requires manual Trace Bitmap steps before digitizing</td></tr>
            <tr><td><strong>Multi-hoop splitting</strong></td><td class="col-highlight">Automatic tile splitting with registration crosses</td><td>Manual path slicing and alignment marks</td></tr>
            <tr><td><strong>Pricing</strong></td><td class="col-highlight">Free up to 5,000 stitches (4×4"); £149 Studio perpetual</td><td>Free (open source)</td></tr>
          </tbody>
        </table>
      </div>

      <div class="cta-row" style="margin-top:1.75rem">
        <a class="btn btn-primary" href="/studio/">Open Web Studio Free</a>
        <a class="btn" href="/docs/getting-started">Stitch Your First Patch</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Bring Your SVGs</h3>
      <ul>
        <li>Direct <code>.SVG</code> import</li>
        <li>Free machine export up to 5,000 stitches (100×100 mm)</li>
        <li>Works on Mac, Windows, and Linux</li>
        <li><a href="/gallery">Explore 18 example patterns</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Ink/Stitch Alternative with Live 3D Thread Preview · Tambour',
      description:
        'A dedicated machine embroidery studio for makers graduating from Ink/Stitch: live 3-ply thread preview, automatic fabric presets, density heatmap, and direct SVG import.',
      canonicalPath: '/ink-stitch-alternative',
      activeNav: 'compare',
      env,
      body,
    }),
  );
}

export function macEmbroideryPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Platform Guide · macOS &amp; Linux Machine Embroidery</p>
      <h1>Machine embroidery software that works on a Mac</h1>
      <p class="lede">Most commercial embroidery suites — including Wilcom Hatch, Wilcom EmbroideryStudio, Brother PE-Design 11, and Embird — require Windows, virtual machines, or physical USB security dongles. Tambour opens in Safari, Chrome, or Firefox, so it runs on any recent Mac, Linux computer, or Windows PC.</p>

      <h2 style="margin-top:2rem">Designed for real machines on your desk</h2>
      <div class="grid-2" style="margin-top:1rem">
        <div class="card">
          <h3>Brother &amp; Babylock (.PES)</h3>
          <p class="muted">Export clean Brother PES stitch files sized for standard 100×100 mm (4×4"), 130×180 mm (5×7"), and 160×260 mm (6×10") hoops ready to copy straight to a FAT32 USB flash drive.</p>
        </div>
        <div class="card">
          <h3>Janome &amp; Elna (.JEF)</h3>
          <p class="muted">Native Janome JEF encoding with matched Janome color indices, accurate hoop selection, and exact jump and trim commands.</p>
        </div>
        <div class="card">
          <h3>Tajima &amp; commercial multi-needle (.DST)</h3>
          <p class="muted">Standard Tajima DST 512-byte header and ternary stitch records with lock stitches, clean trims, and printable operator color-stop sheets.</p>
        </div>
        <div class="card">
          <h3>Melco (.EXP) &amp; Husqvarna Viking (.VP3)</h3>
          <p class="muted">Full read and write support for Bernina/Melco EXP and Husqvarna Viking/Pfaff VP3 formats from one project file.</p>
        </div>
      </div>

      <h2 style="margin-top:2.2rem">The same design on every computer you own</h2>
      <p>Start a patch on your MacBook, save the project file, and open it on another computer with every stitch in the same place. After the first visit the studio also opens without internet, and you can add it to your Dock from Safari's File menu.</p>

      <ol class="step-list">
        <li><strong>Start immediately in your browser</strong><br>Open <a href="/studio/">Tambour Web Studio</a> on macOS or Linux with zero installer or virtual machine setup.</li>
        <li><strong>Test a free 4×4" stitch-out on your machine</strong><br>Customize the Espresso Cup or Sashiko Asanoha starter pattern and export .PES, .JEF, .DST, .EXP, or .VP3 free up to 5,000 stitches.</li>
        <li><strong>Unlock every hoop size once</strong><br>One £149 licence key works on your Mac, Windows, and Linux computers.</li>
      </ol>

      <div class="cta-row">
        <a class="btn btn-primary" href="/studio/">Launch Web Studio</a>
        <a class="btn" href="/buy/studio">Buy Studio Perpetual — £149</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Supported Targets</h3>
      <ul>
        <li>Any recent Mac, Apple or Intel chip</li>
        <li>Linux</li>
        <li>Windows 10 and 11</li>
        <li>Safari, Chrome, Firefox, and Edge</li>
        <li><a href="/docs">Read the Studio Manual</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Machine Embroidery Software for Mac & Linux · Tambour',
      description:
        'Machine embroidery software for Mac and Linux without Windows virtual machines or USB dongles. Export Brother PES, Tajima DST, Janome JEF, Melco EXP, and VP3.',
      canonicalPath: '/mac-embroidery-software',
      activeNav: 'compare',
      env,
      body,
    }),
  );
}

export function docsPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">Digitizing manual</p>
      <h1>Tambour Digitizing Manual</h1>
      <p class="lede">Reference for Tambour's drawing tools, stitch parameters, fabric presets, machine formats, and licence keys. Looking for a guided first sew-out? Follow the <a href="/docs/getting-started">5-minute Espresso Cup walkthrough</a>.</p>

      <h2 id="tools" style="margin-top:2rem">1. Drawing tools and stitch types</h2>
      <div class="table-scroll">
        <table>
          <thead><tr><th>Tool</th><th>Best use</th><th>Key controls</th></tr></thead>
          <tbody>
            <tr><td><strong>Satin Rail (S)</strong></td><td>Borders, lettering strokes, stems, rope outlines</td><td>Left &amp; right Bézier rails, angle rungs, density (0.38–0.44 mm), auto-split threshold, corner thinning</td></tr>
            <tr><td><strong>Fill Shape (F)</strong></td><td>Solid patch bodies, leaves, sky &amp; terrain layers</td><td>Tatami Standard, Tatami Brick, Wave, Contour, Ripple, Cross-Stitch, Stipple, polygon cutout holes, stitch angle</td></tr>
            <tr><td><strong>Running Stitch (R)</strong></td><td>Fine sketches, Sashiko quilting, tie-in outlines</td><td>Single run, Triple Bean, Backstitch, Stem Stitch, Satin Border, Motif Run, stitch length (2.0–3.5 mm)</td></tr>
            <tr><td><strong>Lettering (T)</strong></td><td>Monograms, arched crests, micro captions</td><td>6 digitized stitch-path fonts + Straight, Arc Up/Down, Circle, Wave, and Pennant envelopes</td></tr>
            <tr><td><strong>Auto-Digitizer</strong></td><td>Converting raster PNG/JPEG logos or SVG art</td><td>Color matching to real thread catalogs, background removal, satin/tatami region classification</td></tr>
          </tbody>
        </table>
      </div>

      <h2 id="fabrics" style="margin-top:2.2rem">2. Underlay, pull compensation, and fabric presets</h2>
      <p>Embroidery thread pulls fabric inward along the direction of needle travel. Tambour applies fabric presets so columns stay crisp and outlines meet fills cleanly:</p>
      <div class="table-scroll">
        <table>
          <thead><tr><th>Fabric</th><th>Pull comp</th><th>Density</th><th>Underlay</th><th>Stabilizer note</th></tr></thead>
          <tbody>
            <tr><td><strong>Raw Linen</strong></td><td class="mono">0.20 mm</td><td class="mono">0.42 mm</td><td>Edge Run</td><td>Medium tear-away or fusible woven interfacing</td></tr>
            <tr><td><strong>Indigo Denim</strong></td><td class="mono">0.18 mm</td><td class="mono">0.40 mm</td><td>Edge Run</td><td>Medium tear-away; 75/11 sharp needle</td></tr>
            <tr><td><strong>Black Pique Polo</strong></td><td class="mono">0.35 mm</td><td class="mono">0.44 mm</td><td>Double ZigZag</td><td>No-show mesh cut-away plus water-soluble topping; 75/11 ballpoint</td></tr>
            <tr><td><strong>Patch Twill</strong></td><td class="mono">0.15 mm</td><td class="mono">0.38 mm</td><td>Edge Run</td><td>Heavy cut-away or badge film for crisp merrowed edges</td></tr>
            <tr><td><strong>Terry Towel</strong></td><td class="mono">0.35 mm</td><td class="mono">0.38 mm</td><td>Tatami</td><td>Tear-away backing plus heavy water-soluble topping to tame loops</td></tr>
          </tbody>
        </table>
      </div>

      <h2 id="formats" style="margin-top:2.2rem">3. Machine formats and hoop safety</h2>
      <p>Tambour reads and writes five industrial and home embroidery formats directly from the compiled needle plan: Tajima <code>.DST</code>, Brother/Babylock <code>.PES</code> (versions 1 and 6), Janome <code>.JEF</code>, Melco/Bernina <code>.EXP</code>, and Husqvarna Viking/Pfaff <code>.VP3</code>. Before writing to USB, check the inspector panel for two safeguards: hoop fit (confirming coordinates remain inside your physical frame) and density hotspots (flagging zones exceeding 7 needle penetrations per mm²).</p>

      <h2 id="licensing" style="margin-top:2.2rem">4. Your licence key</h2>
      <p>Your key starts with <code>TMB1.</code> and arrives by email. Click the key button in the studio and paste it in. It is checked on your own computer, so it keeps working without internet. Lost your email receipt? <a href="/resend">Request your key again</a>.</p>
      <h2 id="cli" style="margin-top:2.2rem">5. Command line, for scripts</h2>
      <p>Most people never need this: the studio does the same work. If you write scripts, both paid licences also cover a <code>tambour</code> command for <a href="${RELEASE_BASE}/tambour-macos-arm64.tar.gz">Mac (Apple chip)</a>, <a href="${RELEASE_BASE}/tambour-macos-x86_64.tar.gz">Mac (Intel)</a>, <a href="${RELEASE_BASE}/tambour-windows-x86_64.zip">Windows</a>, <a href="${RELEASE_BASE}/tambour-linux-x86_64.tar.gz">Linux x64</a>, and <a href="${RELEASE_BASE}/tambour-linux-aarch64.tar.gz">Linux arm64</a> (<a href="${RELEASE_BASE}/SHA256SUMS.txt">checksums</a>):</p>
      <pre id="docs-cli"><code># Compile a .tmb project or built-in showcase into a machine format
tambour compile patch.tmb --out patch.pes --hoop 100x100 --fabric indigo_denim --optimize

# Convert between DST, PES, JEF, EXP, VP3, SVG, PNG, PDF, and TMB
tambour convert logo.dst --out logo.pes

# Inspect stitch count, hoop bounds, color stops, thread meters, and density warnings
tambour inspect logo.pes
tambour inspect logo.pes --json

# Render a photorealistic 3D physical thread PNG preview
tambour render patch.tmb --out preview.png --width 1000 --height 1000

# Generate a printable PDF operator run sheet (Studio / Shop licence)
tambour sheet patch.tmb --out runsheet.pdf

# Auto-digitize a PNG, JPEG, or SVG into Madeira or Brother thread colors
tambour autodigitize crest.png --out crest.tmb --colors 6 --width-mm 85 --brand madeira

# Split an oversized jacket back across multiple 130x180 mm hoops
tambour split-hoop jacket-back.tmb --hoop 130x180 --overlap 15 --out-dir ./tiles --format pes

# Batch convert a folder of designs (Studio / Shop licence)
tambour batch ./incoming --out-dir ./machine-ready --format dst

# Install or verify a licence key
tambour licence install "TMB1...."
tambour licence status</code></pre>
      <div class="cta-row" style="margin-top:0.75rem">
        <button type="button" class="btn btn-small" data-copy="docs-cli">Copy commands</button>
      </div>
    </div>
    <aside class="side-box">
      <h3>Contents</h3>
      <ul>
        <li><a href="#tools">1. Drawing tools &amp; stitches</a></li>
        <li><a href="#fabrics">2. Underlay &amp; fabrics</a></li>
        <li><a href="#formats">3. Machine formats</a></li>
        <li><a href="#licensing">4. Your licence key</a></li>
        <li><a href="#cli">5. Command line, for scripts</a></li>
        <li><a href="/docs/getting-started">5-minute starter patch</a></li>
      </ul>
    </aside>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Digitizing Manual · Tambour',
      description:
        'Complete reference for Tambour stitch types, underlay, fabric presets, DST/PES/JEF/EXP/VP3 machine export, names lists, and licence keys.',
      canonicalPath: '/docs',
      activeNav: 'docs',
      env,
      body,
    }),
  );
}

export function gettingStartedPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap prose-grid">
    <div>
      <p class="kicker">5-Minute Walkthrough · Free 4×4" Starter Patch</p>
      <h1>Stitch your first Espresso Cup denim patch in five minutes</h1>
      <p class="lede">This walkthrough takes you from an empty browser tab to a stitched 4×4" (100×100 mm) espresso cup patch on your machine, completely inside Tambour's free tier.</p>

      <ol class="step-list">
        <li><strong>Open the starter pattern in Web Studio</strong><br>Launch <a href="/studio?showcase=espresso-cup">Espresso Cup Patch in Web Studio</a>. The project opens pre-hooped in a 100×100 mm frame over indigo denim with Raw Brass Gold, Warm Ivory, Dark Espresso, and Honey Ochre Madeira Rayon 40 threads.</li>
        <li><strong>Tune satin settings or add your initials</strong><br>Click the Brass Saucer or Merrowed Brass Badge Ring to adjust stitch density, pull compensation, and underlay in the right-hand Inspector, or pick the Lettering tool (T) to add small initials below the saucer. Watch the 3-ply twisted thread update live on screen.</li>
        <li><strong>Check the stitch-out simulator and density heatmap</strong><br>Press play on the animated needle simulator at the bottom of the hoop stage to watch each color stop stitch in order. Switch to the Density Heatmap view or Checks tab to verify zero needle-break warnings.</li>
        <li><strong>Export your machine stitch file free</strong><br>Open Export and choose your machine format: Brother <code>.PES</code>, Tajima <code>.DST</code>, Janome <code>.JEF</code>, Melco <code>.EXP</code>, or Husqvarna <code>.VP3</code>. Because the Espresso Cup stays under 5,000 stitches inside 100×100 mm, machine export downloads immediately free.</li>
        <li><strong>Hoop indigo denim with medium tear-away backing</strong><br>Copy the downloaded stitch file to your machine's USB drive, load a 75/11 sharp needle, thread Madeira 1070 Raw Brass Gold for Stop 1 (followed by 1002 Warm Ivory, 1129 Dark Espresso, and 1137 Honey Ochre), and stitch your patch in roughly four minutes at 800 SPM.</li>
      </ol>

      <div class="cta-row">
        <a class="btn btn-primary" href="/studio?showcase=espresso-cup">Open Espresso Cup in Studio</a>
        <a class="btn" href="/gallery/espresso-cup.pes" download>Download Free .PES</a>
        <a class="btn" href="/gallery/espresso-cup.dst" download>Download Free .DST</a>
      </div>
    </div>
    <aside class="side-box">
      <h3>Patch Spec</h3>
      <ul>
        <li><strong>Hoop:</strong> 100 × 100 mm (4×4")</li>
        <li><strong>Fabric:</strong> Indigo Denim</li>
        <li><strong>Backing:</strong> Medium tear-away</li>
        <li><strong>Needle:</strong> 75/11 sharp</li>
        <li><strong>Export cost:</strong> Free (£0)</li>
      </ul>
    </aside>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: '5-Minute Getting Started Guide · Tambour',
      description:
        'Create, simulate, inspect, and export your first 4×4" Espresso Cup machine embroidery patch in five minutes inside Tambour Web Studio.',
      canonicalPath: '/docs/getting-started',
      activeNav: 'docs',
      env,
      body,
    }),
  );
}

export function claimPage({ key, payload, tier }, env = {}) {
  const tierInfo = tier || TIERS[payload.k] || TIERS.studio;
  const issued = formatIsoDate(payload.iat);
  const studioDeepLink = `/studio?key=${encodeURIComponent(key)}`;
  const downloadText = [
    `Tambour Perpetual Licence Key (${tierInfo.label})`,
    '',
    key,
    '',
    `Licence ID: ${payload.id}`,
    `Seats: ${payload.seats}`,
    `Issued: ${issued}`,
    `Unlock the studio: ${originFrom(env)}${studioDeepLink}`,
    `Recover lost key: ${originFrom(env)}/resend`,
  ].join('\n');

  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Payment confirmed</p>
    <h1>Here is your ${esc(tierInfo.label)} licence key</h1>
    <p class="lede">Thank you for supporting Tambour. Click Unlock the Studio below and you are ready to stitch. You can come back to this page any time to see your key again.</p>

    <section class="ticket" aria-labelledby="key-label">
      <div class="ticket-head">
        <span class="ticket-badge">${esc(tierInfo.label)}</span>
        <span>${esc(payload.seats)} seat${payload.seats === 1 ? '' : 's'}</span>
        <span>Licence <strong>${esc(payload.id)}</strong></span>
        <span>Issued ${esc(issued)}</span>
        ${payload.e ? `<span>Licensed to <strong>${esc(payload.e)}</strong></span>` : ''}
      </div>
      <div class="ticket-body">
        <label id="key-label" for="licence-key">Your licence key</label>
        <textarea id="licence-key" class="key-box" readonly spellcheck="false">${esc(key)}</textarea>
        <div class="cta-row" style="margin-top:0.25rem">
          <button type="button" class="btn btn-primary" data-copy="licence-key">Copy key</button>
          <a class="btn btn-dark" href="${esc(studioDeepLink)}">Unlock the Studio</a>
          <a class="btn" download="tambour-licence.txt" href="data:text/plain;charset=utf-8,${encodeURIComponent(downloadText)}">Save as file</a>
        </div>
      </div>
    </section>

    <ol class="step-list">
      <li><strong>Unlock the studio</strong><br>Click <strong>Unlock the Studio</strong> above. Your key is saved in that browser, and every hoop size opens up.</li>
      <li><strong>Using another computer?</strong><br>Open the studio there, click the key button, and paste your key in.</li>
      <li><strong>Keep a backup</strong><br>Save <code>tambour-licence.txt</code> or recover the exact same key anytime from <a href="/resend">/resend</a> using your checkout email address.</li>
    </ol>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Your Tambour Licence Key · Tambour',
      description: 'Your Tambour licence key and how to unlock the studio.',
      canonicalPath: '/claim',
      env,
      noindex: true,
      body,
    }),
    200,
    { noindex: true },
  );
}

const FAIL_TITLES = {
  400: 'Checkout session link is incomplete',
  402: 'Payment is still clearing',
  403: 'Checkout session belongs to another product',
  404: 'We could not find that checkout session',
  500: 'Licence service is temporarily unavailable',
  502: 'Stripe did not confirm that session yet',
};

export function claimErrorPage(status, message, retryUrl = '', env = {}) {
  const retryable = [402, 500, 502].includes(status);
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Licence Claim</p>
    <h1>${esc(FAIL_TITLES[status] || 'Could not issue your licence key yet')}</h1>
    <p class="lede">${esc(message)}</p>
    <p class="muted">${retryable
      ? 'Card charges typically clear within a few seconds. Refresh this same link once Stripe confirms payment, or request your key by email.'
      : 'If you completed a Tambour purchase and still see this message, write to support@tambourstitch.com with your Stripe receipt number.'}</p>
    <div class="cta-row">
      ${retryable && retryUrl ? `<a class="btn btn-primary" href="${esc(retryUrl)}">Refresh claim link</a>` : ''}
      <a class="btn" href="/resend">Recover key by email</a>
      <a class="btn" href="mailto:support@tambourstitch.com">Email support@tambourstitch.com</a>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Licence Claim · Tambour',
      description: 'Claim your Tambour licence key.',
      canonicalPath: '/claim',
      env,
      noindex: true,
      body,
    }),
    status,
    { noindex: true },
  );
}

export function resendPage({ done = false, message = '', email = '' } = {}, env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Lost Licence Key Recovery</p>
    <h1>${done ? 'Check your email inbox' : 'Recover your Tambour licence key'}</h1>
    ${done
      ? `<p class="lede">If <strong>${esc(email)}</strong> was used to purchase a Tambour Studio or Shop licence, we have sent every matching key to that address from <code>licence@send.tambourstitch.com</code>.</p>
         <p class="muted">Check your spam folder if it takes a few minutes, or <a href="/resend">try another email address</a>. Need manual help? Write to <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a> with your Stripe receipt.</p>`
      : `<p class="lede">Enter the email address you used at Stripe checkout. Because Tambour keys are deterministically signed, we re-send your exact original TMB1 key.</p>
         <form method="post" action="/resend" class="form-stack" style="margin-top:1.25rem">
           <label for="resend-email">Checkout email address</label>
           <div class="form-row" style="margin-top:0.45rem">
             <input id="resend-email" name="email" type="email" required autocomplete="email" value="${esc(email)}" placeholder="maker@example.com">
             <button type="submit" class="btn btn-primary">Send my licence key</button>
           </div>
           ${message ? `<p class="alert alert-error" role="alert" style="margin-top:0.85rem">${esc(message)}</p>` : ''}
         </form>`}
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Recover Your Licence Key · Tambour',
      description: 'Request your Tambour Studio or Shop TMB1 licence key by email.',
      canonicalPath: '/resend',
      env,
      noindex: true,
      body,
    }),
    message ? 400 : 200,
    { noindex: true },
  );
}

function testModeBanner(env) {
  if (String(env?.LIVEMODE) === 'true') return '';
  return `<p class="alert alert-test" role="note" style="margin-bottom:1.5rem">This site currently runs checkout in Stripe test mode: no real card is charged and no live order starts.</p>`;
}

export function termsPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Legal · Terms of Service</p>
    <h1>Terms of Service</h1>
    ${testModeBanner(env)}
    <div class="card">
      <p>Tambour is provided by ALGD LTD, 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom (company number NI744090), contact <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a>.</p>
      <p>Tambour offers a free browser tier for machine exports up to 5,000 stitches inside a 100×100 mm hoop, alongside one-time perpetual licences: Tambour Studio (£149, 1 seat) and Tambour Shop (£399, 5 seats), billed once in advance through Stripe.</p>
      <p>You own the embroidery designs, artwork, and stitch files you create and may export them at any time. The software is provided on a best-efforts basis and is not a substitute for inspecting stitch density, hoop clearances, needle selection, and test sew-outs on your own embroidery machine before production runs.</p>
      <p>To the extent the law allows, our total liability is limited to the fees paid in the 12 months before the claim, and we exclude liability for consequential loss. Commercial use beyond the Free Tier limits requires a valid ALGD LTD Studio or Shop licence key.</p>
      <p>Governed by the laws of Northern Ireland. Last updated 2026-09-28.</p>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Terms of Service · Tambour',
      description: 'Terms of service for Tambour by ALGD LTD (NI744090).',
      canonicalPath: '/terms',
      env,
      body,
    }),
  );
}

export function privacyPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Legal · Privacy Policy</p>
    <h1>Privacy Policy</h1>
    ${testModeBanner(env)}
    <div class="card">
      <p>Controller: ALGD LTD, 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom (company number NI744090). Data-protection contact: <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a>.</p>
      <p>Tambour Web Studio compiles embroidery stitches in your browser, on your own computer; your artwork and stitch files remain on your device unless you choose to share them. When you buy a licence, payments are handled by Stripe, Inc. We never see or store card numbers.</p>
      <p>To issue and recover licence keys and honour refunds, we store only your licence identifier, masked email, cryptographic email hash, and Stripe payment reference on Cloudflare edge storage. Public marketing pages use privacy-preserving Cloudflare Web Analytics (no cookies, no advertising trackers, and no third-party ad embeds) and anonymous script error reporting.</p>
      <p>Purchase records are retained for licence recovery and statutory accounting; correction, export, and deletion requests go to <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a>. Governed by the laws of Northern Ireland. Last updated 2026-09-28.</p>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Privacy Policy · Tambour',
      description: 'Privacy policy for Tambour by ALGD LTD (NI744090).',
      canonicalPath: '/privacy',
      env,
      body,
    }),
  );
}

export function refundsPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Legal · Refund Policy</p>
    <h1>Refund Policy</h1>
    ${testModeBanner(env)}
    <div class="card">
      <p>Tambour is provided by ALGD LTD, 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom (company number NI744090). Contact <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a> with your order email or Stripe receipt.</p>
      <p>We offer a 14-day full refund on Tambour Studio (£149) and Tambour Shop (£399) perpetual licence purchases. Write to <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a> within 14 days of purchase and we will refund your charge in full through Stripe.</p>
      <p>Once a purchase is refunded, the associated TMB1 licence identifier is added to the revocation list and the licence key stops unlocking paid features. Governed by the laws of Northern Ireland. Last updated 2026-09-28.</p>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Refund Policy · Tambour',
      description: '14-day full refund policy for Tambour by ALGD LTD (NI744090).',
      canonicalPath: '/refunds',
      env,
      body,
    }),
  );
}

export function checkoutUnavailablePage(tierLabel, env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Checkout Setup</p>
    <h1>${esc(tierLabel)} checkout is opening shortly</h1>
    <p class="lede">The payment link for this tier is being finalized. You can use Tambour Web Studio immediately free for designs up to 5,000 stitches inside a 100×100 mm hoop, or write to <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a> to request an invoice link.</p>
    <div class="cta-row">
      <a class="btn btn-primary" href="/studio/">Open Web Studio Free</a>
      <a class="btn" href="/gallery">Explore Showcase Gallery</a>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: `${tierLabel} Checkout · Tambour`,
      description: 'Tambour Studio checkout status.',
      canonicalPath: '/buy',
      env,
      noindex: true,
      body,
    }),
    503,
    { noindex: true },
  );
}

export function studioFallbackPage(env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">Tambour Web Studio</p>
    <h1>Web Studio bundle is preparing for this host</h1>
    <p class="lede">Build and copy the studio bundle into the public studio folder to run the full interactive hoop canvas here. Meanwhile, explore the showcase specifications and the manual.</p>
    <div class="cta-row">
      <a class="btn btn-primary" href="/gallery">Browse Showcase Gallery</a>
      <a class="btn" href="/docs">Read the Manual</a>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Tambour Web Studio',
      description: 'Interactive browser embroidery digitizing studio.',
      canonicalPath: '/studio',
      env,
      noindex: true,
      body,
    }),
    200,
    { noindex: true },
  );
}

export function notFoundPage(path, env = {}) {
  const body = `
<section class="prose-page">
  <div class="wrap">
    <p class="kicker">404 · Page Missing</p>
    <h1>We could not find ${esc(path)}</h1>
    <p class="lede">Check the web address or jump back to the studio, showcase gallery, or digitizing manual.</p>
    <div class="cta-row">
      <a class="btn btn-primary" href="/">Return Home</a>
      <a class="btn" href="/gallery">Showcase Gallery</a>
      <a class="btn" href="/studio/">Open Web Studio</a>
    </div>
  </div>
</section>`;

  return htmlResponse(
    pageShell({
      title: 'Page Not Found · Tambour',
      description: 'Requested Tambour page could not be found.',
      canonicalPath: path,
      env,
      noindex: true,
      body,
    }),
    404,
    { noindex: true },
  );
}
