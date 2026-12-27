// Tambour Cloudflare Worker router:
// Serves editorial landing page, Web Studio SPA from ASSETS, Showcase Gallery,
// Hatch/Ink-Stitch/Mac switcher guides, Docs, Stripe Checkout/Webhook/Claim/Resend,
// offline Ed25519 revocation & verify APIs, ALGD LTD legal pages, and health/SEO endpoints.

import { BUILTIN_PUBLIC_KEY, verifyLicence } from './licence.js';
import { SESSION_RE } from './stripe.js';
import { claim, webhook, resend, revokedList } from './sales.js';
import { loadGalleryItems } from './gallery.js';
import {
  landingPage,
  galleryPage,
  galleryDetailPage,
  hatchAlternativePage,
  inkStitchAlternativePage,
  macEmbroideryPage,
  pngToPesPage,
  pesDstViewerPage,
  embrillianceAlternativePage,
  peDesignAlternativePage,
  shopSoftwarePage,
  namesPage,
  docsPage,
  gettingStartedPage,
  claimPage,
  claimErrorPage,
  resendPage,
  termsPage,
  privacyPage,
  refundsPage,
  checkoutUnavailablePage,
  studioFallbackPage,
  notFoundPage,
} from './pages.js';

const plain = (text, status = 200, extra = {}) =>
  new Response(text, {
    status,
    headers: {
      'content-type': 'text/plain; charset=utf-8',
      'cache-control': 'no-store',
      ...extra,
    },
  });

const jsonCors = (obj, status = 200, cache = 'no-store') =>
  new Response(JSON.stringify(obj), {
    status,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'cache-control': cache,
      'access-control-allow-origin': '*',
      'access-control-allow-methods': 'GET, POST, OPTIONS',
      'access-control-allow-headers': 'content-type',
    },
  });

function checkoutRedirect(paymentLinkUrl, reqUrl, tierLabel, env) {
  const raw = String(paymentLinkUrl || '').trim();
  if (!raw) return checkoutUnavailablePage(tierLabel, env);
  try {
    const dest = new URL(raw);
    const ref = reqUrl.searchParams.get('ref') || '';
    if (/^[a-z0-9_-]{1,48}$/i.test(ref)) {
      dest.searchParams.set('client_reference_id', ref);
    }
    return new Response(null, {
      status: 302,
      headers: { location: dest.toString(), 'cache-control': 'no-store' },
    });
  } catch {
    return checkoutUnavailablePage(tierLabel, env);
  }
}

async function serveStudio(request, url, env) {
  if (env?.ASSETS && typeof env.ASSETS.fetch === 'function') {
    const direct = await env.ASSETS.fetch(request);
    if (direct.status !== 404) return direct;
    // SPA history fallback for /studio and /studio/*
    const spaUrl = new URL('/studio/index.html', url);
    const spa = await env.ASSETS.fetch(new Request(spaUrl, { method: 'GET' }));
    if (spa.status !== 404) return spa;
  }
  return studioFallbackPage(env);
}

export async function handleRequest(request, env = {}, fetchFn = fetch) {
  const url = new URL(request.url);
  if (url.hostname === 'www.tambourstitch.com' && (request.method === 'GET' || request.method === 'HEAD')) {
    const apex = new URL(url.toString());
    apex.hostname = 'tambourstitch.com';
    return new Response(null, { status: 301, headers: { location: apex.toString(), 'cache-control': 'public, max-age=3600' } });
  }
  const path = url.pathname.replace(/\/+$/, '') || '/';
  const origin = String(env?.SITE_ORIGIN || url.origin).replace(/\/+$/, '');

  if (path === '/health') {
    return Response.json(
      {
        ok: true,
        service: 'tambour-site',
        livemode: String(env?.LIVEMODE) === 'true',
      },
      { headers: { 'cache-control': 'no-store' } },
    );
  }

  if (path === '/robots.txt') {
    const body = [
      'User-agent: *',
      'Allow: /',
      'Disallow: /claim',
      'Disallow: /api/',
      `Sitemap: ${origin}/sitemap.xml`,
      '',
    ].join('\n');
    return new Response(body, {
      status: 200,
      headers: { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'public, max-age=3600' },
    });
  }

  if (path === '/sitemap.xml') {
    const items = await loadGalleryItems(env, url.origin);
    const paths = [
      '/',
      '/studio',
      '/gallery',
      ...items.map((i) => `/gallery/${i.slug}`),
      '/png-to-pes',
      '/pes-dst-viewer',
      '/hatch-alternative',
      '/embrilliance-alternative',
      '/pe-design-alternative',
      '/ink-stitch-alternative',
      '/mac-embroidery-software',
      '/embroidery-shop-software',
      '/personalized-name-embroidery',
      '/docs',
      '/docs/getting-started',
    ];
    const xml = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${paths
      .map((p) => `  <url><loc>${origin}${p}</loc></url>`)
      .join('\n')}\n</urlset>\n`;
    return new Response(xml, {
      status: 200,
      headers: { 'content-type': 'application/xml; charset=utf-8', 'cache-control': 'public, max-age=3600' },
    });
  }

  // Web Studio SPA
  if (path === '/studio' || path.startsWith('/studio/')) {
    return serveStudio(request, url, env);
  }
  if (path.startsWith('/assets/') && env?.ASSETS && typeof env.ASSETS.fetch === 'function') {
    const studioAssetUrl = new URL(`/studio${url.pathname}`, url);
    const res = await env.ASSETS.fetch(new Request(studioAssetUrl, { method: request.method }));
    if (res.status !== 404) return res;
  }

  // Landing & Showcase Gallery
  if (path === '/') {
    const items = await loadGalleryItems(env, url.origin);
    return landingPage(items, env);
  }

  if (path === '/gallery') {
    const items = await loadGalleryItems(env, url.origin);
    return galleryPage(items, env);
  }

  if (path.startsWith('/gallery/')) {
    const rest = path.slice('/gallery/'.length);
    // Static gallery assets (.png, .tmb, .dst, .pes, .jef, .exp, .vp3, .pdf, .json) come from ASSETS
    if (rest.includes('.')) {
      if (env?.ASSETS && typeof env.ASSETS.fetch === 'function') {
        const assetRes = await env.ASSETS.fetch(request);
        if (assetRes.status !== 404) return assetRes;
      }
      return notFoundPage(path, env);
    }
    const items = await loadGalleryItems(env, url.origin);
    const item = items.find((i) => i.slug === rest);
    if (!item) return notFoundPage(path, env);
    return galleryDetailPage(item, items, env);
  }

  // Switcher, converter & buyer guides
  if (path === '/hatch-alternative') return hatchAlternativePage(env);
  if (path === '/embrilliance-alternative') return embrillianceAlternativePage(env);
  if (path === '/pe-design-alternative') return peDesignAlternativePage(env);
  if (path === '/ink-stitch-alternative') return inkStitchAlternativePage(env);
  if (path === '/mac-embroidery-software') return macEmbroideryPage(env);
  if (path === '/png-to-pes') return pngToPesPage(env);
  if (path === '/pes-dst-viewer') return pesDstViewerPage(env);
  if (path === '/embroidery-shop-software') return shopSoftwarePage(env);
  if (path === '/personalized-name-embroidery') return namesPage(env);

  // Pricing lives on the landing page; people and crawlers still try /pricing.
  if (path === '/pricing') {
    return new Response(null, { status: 301, headers: { location: '/#pricing', 'cache-control': 'public, max-age=3600' } });
  }

  // Documentation
  if (path === '/docs') return docsPage(env);
  if (path === '/docs/getting-started') return gettingStartedPage(env);

  // Checkout redirects (Studio £149 & Shop £399)
  if (path === '/buy' || path === '/buy/studio') {
    return checkoutRedirect(env?.PAYMENT_LINK_STUDIO_URL, url, 'Tambour Studio (£149)', env);
  }
  if (path === '/buy/shop') {
    return checkoutRedirect(env?.PAYMENT_LINK_SHOP_URL, url, 'Tambour Shop 5-Seat (£399)', env);
  }

  // Stripe Checkout return -> deterministic TMB1 key issuance
  if (path === '/claim') {
    const sid = url.searchParams.get('session_id') || '';
    if (!SESSION_RE.test(sid)) {
      return claimErrorPage(
        400,
        'The link is missing a valid checkout session identifier. Use the link from your payment confirmation or request your key by email.',
        '',
        env,
      );
    }
    try {
      const issued = await claim(sid, env, fetchFn);
      return claimPage(issued, env);
    } catch (e) {
      const status = Number(e?.status) || 500;
      const msg = e?.status
        ? e.message
        : 'Could not issue your licence key right now. Refresh in a moment or request your key by email.';
      return claimErrorPage(status, msg, url.pathname + url.search, env);
    }
  }

  // Lost-key recovery
  if (path === '/lost') {
    return new Response(null, { status: 301, headers: { location: '/resend' } });
  }
  if (path === '/resend') {
    if (request.method === 'POST') {
      const form = await request.formData().catch(() => null);
      const email = String(form?.get('email') || '');
      const ip = request.headers.get('cf-connecting-ip') || 'local';
      try {
        const res = await resend(email, ip, env, fetchFn);
        return res.ok
          ? resendPage({ done: true, email }, env)
          : resendPage({ message: res.message, email }, env);
      } catch {
        return resendPage(
          {
            message: 'We could not process that request right now. Try again shortly or email support@tambourstitch.com.',
            email,
          },
          env,
        );
      }
    }
    return resendPage({}, env);
  }

  // Stripe Webhook
  if (path === '/api/stripe' && request.method === 'POST') {
    try {
      const r = await webhook(request, env, fetchFn);
      return plain(r.body, r.status);
    } catch (e) {
      return plain(`error: ${e.message}`, 500);
    }
  }

  // Revocation list for Studio / CLI offline sync
  if (path === '/api/licence/revoked') {
    if (request.method === 'OPTIONS') return jsonCors({}, 204);
    const revoked = await revokedList(env);
    return jsonCors({ revoked }, 200, 'public, max-age=300');
  }

  // Helper key verification route
  if (path === '/api/licence/verify') {
    if (request.method === 'OPTIONS') return jsonCors({}, 204);
    let key = url.searchParams.get('key') || '';
    if (!key && request.method === 'POST') {
      const body = await request.json().catch(() => null);
      key = String(body?.key || '');
    }
    if (!key) {
      return jsonCors({ valid: false, reason: 'Provide a TMB1 licence key to verify.' }, 400);
    }
    const pub = String(env?.LICENCE_PUBLIC_KEY || BUILTIN_PUBLIC_KEY);
    const revoked = await revokedList(env);
    const result = await verifyLicence(key, pub, revoked);
    if (!result.valid) {
      return jsonCors({ valid: false, reason: result.reason }, 200);
    }
    return jsonCors({
      valid: true,
      tier: result.tier,
      seats: result.seats,
      id: result.payload.id,
      licensed_to: result.payload.e,
      issued: result.issued,
      reason: '',
    });
  }

  // Canonical ALGD LTD legal pages
  if (path === '/terms') return termsPage(env);
  if (path === '/privacy') return privacyPage(env);
  if (path === '/refunds') return refundsPage(env);

  // Static assets passthrough (/styles.css, /site.js, /favicon.svg, etc.)
  if (env?.ASSETS && typeof env.ASSETS.fetch === 'function') {
    const assetRes = await env.ASSETS.fetch(request);
    if (assetRes.status !== 404) return assetRes;
  }

  return notFoundPage(path, env);
}

export default {
  async fetch(request, env) {
    return handleRequest(request, env);
  },
};
