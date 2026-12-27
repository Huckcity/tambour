import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  PREFIX,
  BUILTIN_PUBLIC_KEY,
  signLicence,
  verifyLicence,
  importPrivateKey,
  importPublicKey,
  payloadFor,
  bytesFromB64,
  b64urlFromBytes,
} from '../src/licence.js';
import {
  isLiveKey,
  assertStripeKeyMode,
  verifyStripeSignature,
  signForTest,
} from '../src/stripe.js';
import { claim, webhook, resend, createMemoryKv, resetFallbackStore } from '../src/sales.js';
import { handleRequest } from '../src/index.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const SITE_ROOT = dirname(__dirname);
const COPY_LINT = '/home/adam/.agents/skills/tools/copy-lint.sh';

async function generateEd25519Keypair() {
  const kp = await crypto.subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify']);
  return {
    pub: Buffer.from(await crypto.subtle.exportKey('raw', kp.publicKey)).toString('base64url'),
    priv: Buffer.from(await crypto.subtle.exportKey('pkcs8', kp.privateKey)).toString('base64'),
  };
}

const KEY_A = await generateEd25519Keypair();
const KEY_B = await generateEd25519Keypair();

const STUDIO_SESSION = {
  id: 'cs_test_tambourStudio123456',
  object: 'checkout.session',
  mode: 'payment',
  status: 'complete',
  payment_status: 'paid',
  payment_link: 'plink_test_studio',
  payment_intent: 'pi_test_studio_1',
  amount_total: 14900,
  created: 1798070400,
  customer_details: { email: 'maker@example.com' },
};

const SHOP_SESSION = {
  id: 'cs_test_tambourShop98765432',
  object: 'checkout.session',
  mode: 'payment',
  status: 'complete',
  payment_status: 'paid',
  payment_link: 'plink_test_shop',
  payment_intent: 'pi_test_shop_1',
  amount_total: 39900,
  created: 1798070400,
  customer_details: { email: 'studio@workshop.co.uk' },
};

function makeFakeFetch(sessionsById, recordedHeaders = []) {
  return async (url, init = {}) => {
    recordedHeaders.push({ url: String(url), headers: init.headers || {} });
    for (const [id, session] of Object.entries(sessionsById)) {
      if (String(url).endsWith(`/v1/checkout/sessions/${encodeURIComponent(id)}`)) {
        return new Response(JSON.stringify(session), {
          status: 200,
          headers: { 'content-type': 'application/json' },
        });
      }
    }
    return new Response(JSON.stringify({ error: { message: 'No such checkout.session' } }), {
      status: 404,
      headers: { 'content-type': 'application/json' },
    });
  };
}

function makeEnv(overrides = {}) {
  const backing = new Map();
  const sent = [];
  return {
    backing,
    sent,
    LIVEMODE: 'false',
    SITE_ORIGIN: 'https://tambourstitch.com',
    STRIPE_API: 'http://127.0.0.1:12111',
    STRIPE_ACCOUNT: '',
    STRIPE_KEY: 'sk_test_mock_key',
    STRIPE_WEBHOOK_SECRET: 'whsec_test_tambour',
    LICENCE_SIGNING_KEY: KEY_A.priv,
    LICENCE_PUBLIC_KEY: KEY_A.pub,
    PAYMENT_LINK_STUDIO_ID: 'plink_test_studio',
    PAYMENT_LINK_STUDIO_URL: 'https://buy.stripe.com/test_studio_link',
    PAYMENT_LINK_SHOP_ID: 'plink_test_shop',
    PAYMENT_LINK_SHOP_URL: 'https://buy.stripe.com/test_shop_link',
    LICENCES: createMemoryKv(backing),
    EMAIL: {
      async send(msg) {
        sent.push(msg);
        return { messageId: `msg_${sent.length}` };
      },
    },
    ...overrides,
  };
}

test('Ed25519 licence sign & verify round-trip for Studio and Shop tiers', async () => {
  // Built-in public key imports cleanly as a raw 32-byte Ed25519 verifying key
  await importPublicKey(BUILTIN_PUBLIC_KEY);

  const studioPayload = await payloadFor({
    source: STUDIO_SESSION.id,
    email: 'Ada@Example.com',
    iat: 1798070400,
    kind: 'studio',
  });
  const studioKey = await signLicence(studioPayload, await importPrivateKey(KEY_A.priv));
  assert.ok(studioKey.startsWith(`${PREFIX}.`));
  const sRes = await verifyLicence(studioKey, KEY_A.pub);
  assert.equal(sRes.valid, true);
  assert.equal(sRes.tier, 'studio');
  assert.equal(sRes.seats, 1);
  assert.equal(sRes.payload.p, 'tambour');
  assert.equal(sRes.payload.e, 'A***@E***.com');
  assert.equal(sRes.issued, '2026-12-24');
  // Deterministic Ed25519 signature
  assert.equal(studioKey, await signLicence(studioPayload, await importPrivateKey(KEY_A.priv)));

  const shopPayload = await payloadFor({
    source: SHOP_SESSION.id,
    email: 'shop@atelier.org',
    iat: 1798070400,
    kind: 'shop',
  });
  const shopKey = await signLicence(shopPayload, await importPrivateKey(KEY_A.priv));
  const shopRes = await verifyLicence(shopKey, KEY_A.pub);
  assert.equal(shopRes.valid, true);
  assert.equal(shopRes.tier, 'shop');
  assert.equal(shopRes.seats, 5);

  // Whitespace and quote wrappers are cleaned
  const messy = `  "<${studioKey.slice(0, 28)}\n  ${studioKey.slice(28)}>"  `;
  assert.equal((await verifyLicence(messy, KEY_A.pub)).valid, true);

  // Tampered payload rejected
  const [p, body, sig] = studioKey.split('.');
  const forgedPayload = JSON.parse(new TextDecoder().decode(bytesFromB64(body)));
  forgedPayload.seats = 99;
  const forged = `${p}.${b64urlFromBytes(new TextEncoder().encode(JSON.stringify(forgedPayload)))}.${sig}`;
  assert.equal((await verifyLicence(forged, KEY_A.pub)).valid, false);

  // Wrong signing key rejected
  const wrongKey = await signLicence(studioPayload, await importPrivateKey(KEY_B.priv));
  assert.equal((await verifyLicence(wrongKey, KEY_A.pub)).valid, false);

  // Revoked id rejected
  const rev = await verifyLicence(studioKey, KEY_A.pub, [studioPayload.id]);
  assert.equal(rev.valid, false);
  assert.match(rev.reason, /refunded/);
});

test('Live-key guard rejects all four live Stripe prefixes unless LIVEMODE is true', () => {
  const liveSamples = [
    'sk_live_51ABC1234567890',
    'rk_live_51ABC1234567890',
    'pk_live_51ABC1234567890',
    'sk_org_live_51ABC1234567890',
  ];
  for (const k of liveSamples) {
    assert.equal(isLiveKey(k), true, `expected live key detected: ${k}`);
    assert.throws(() => assertStripeKeyMode(k, { LIVEMODE: 'false' }), /Refused live Stripe/);
    assert.throws(() => assertStripeKeyMode(k, {}), /Refused live Stripe/);
    assert.doesNotThrow(() => assertStripeKeyMode(k, { LIVEMODE: 'true' }));
  }

  const safeSamples = ['sk_test_51ABC', 'rk_test_51ABC', 'pk_test_51ABC', 'via-proxy'];
  for (const k of safeSamples) {
    assert.equal(isLiveKey(k), false);
    assert.doesNotThrow(() => assertStripeKeyMode(k, { LIVEMODE: 'false' }));
  }
});

test('Stripe webhook signature verification, issuance idempotency, and refund revocation', async () => {
  const raw = '{"id":"evt_sig"}';
  const hdr = await signForTest(raw, 'whsec_a');
  assert.equal(await verifyStripeSignature(raw, hdr, 'whsec_a'), true);
  assert.equal(await verifyStripeSignature(raw, hdr, 'whsec_b'), false);
  assert.equal(await verifyStripeSignature(`${raw} `, hdr, 'whsec_a'), false);
  assert.equal(
    await verifyStripeSignature(raw, await signForTest(raw, 'whsec_a', Math.floor(Date.now() / 1000) - 900), 'whsec_a'),
    false,
  );
  assert.equal(await verifyStripeSignature(raw, '', 'whsec_a'), false);
  assert.equal(await verifyStripeSignature(raw, hdr, ''), false);

  const env = makeEnv();
  const fakeFetch = makeFakeFetch({
    [STUDIO_SESSION.id]: STUDIO_SESSION,
    [SHOP_SESSION.id]: SHOP_SESSION,
  });

  const postEvent = async (event) => {
    const body = JSON.stringify(event);
    const req = new Request('https://tambourstitch.com/api/stripe', {
      method: 'POST',
      body,
      headers: { 'stripe-signature': await signForTest(body, env.STRIPE_WEBHOOK_SECRET) },
    });
    return handleRequest(req, env, fakeFetch);
  };

  // Bad signature returns 400
  const badRes = await handleRequest(
    new Request('https://tambourstitch.com/api/stripe', {
      method: 'POST',
      body: '{}',
      headers: { 'stripe-signature': 't=1,v1=00' },
    }),
    env,
    fakeFetch,
  );
  assert.equal(badRes.status, 400);

  // Studio checkout completed -> issues key and emails once
  const evtStudio = {
    id: 'evt_studio_1',
    livemode: false,
    type: 'checkout.session.completed',
    data: { object: STUDIO_SESSION },
  };
  const r1 = await postEvent(evtStudio);
  assert.equal(r1.status, 200);
  const issuedBody = await r1.text();
  assert.match(issuedBody, /^issued /);
  assert.equal(env.sent.length, 1);
  assert.equal(env.sent[0].to, 'maker@example.com');

  // Redelivery does not send duplicate email
  await postEvent(evtStudio);
  assert.equal(env.sent.length, 1);

  // Live event ignored in test mode
  const liveIgnored = await postEvent({ ...evtStudio, livemode: true });
  assert.match(await liveIgnored.text(), /other mode/);

  // Claim returns the exact same key that was emailed
  const claimed = await claim(STUDIO_SESSION.id, env, fakeFetch);
  assert.ok(env.sent[0].text.includes(claimed.key));

  // Verify endpoint confirms active key before refund
  const vBefore = await handleRequest(
    new Request('https://tambourstitch.com/api/licence/verify', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ key: claimed.key }),
    }),
    env,
    fakeFetch,
  );
  const vBeforeJson = await vBefore.json();
  assert.equal(vBeforeJson.valid, true);
  assert.equal(vBeforeJson.tier, 'studio');
  assert.equal(vBeforeJson.seats, 1);

  // Refund revokes licence id
  const rRef = await postEvent({
    id: 'evt_ref_1',
    livemode: false,
    type: 'charge.refunded',
    data: { object: { refunded: true, payment_intent: STUDIO_SESSION.payment_intent } },
  });
  assert.equal(await rRef.text(), `revoked ${claimed.payload.id}`);

  // /api/licence/revoked publishes revoked id with CORS
  const revRes = await handleRequest(new Request('https://tambourstitch.com/api/licence/revoked'), env, fakeFetch);
  assert.equal(revRes.headers.get('access-control-allow-origin'), '*');
  const revJson = await revRes.json();
  assert.deepEqual(revJson.revoked, [claimed.payload.id]);

  // Verify endpoint now rejects refunded key
  const vAfter = await handleRequest(
    new Request('https://tambourstitch.com/api/licence/verify', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ key: claimed.key }),
    }),
    env,
    fakeFetch,
  );
  const vAfterJson = await vAfter.json();
  assert.equal(vAfterJson.valid, false);
  assert.match(vAfterJson.reason, /refunded/);
});

test('/claim renders Studio and Shop keys, respects STRIPE_API override, and handles errors', async () => {
  const recorded = [];
  const fakeFetch = makeFakeFetch(
    {
      [STUDIO_SESSION.id]: STUDIO_SESSION,
      [SHOP_SESSION.id]: SHOP_SESSION,
      cs_test_unpaid12345678: { ...STUDIO_SESSION, id: 'cs_test_unpaid12345678', payment_status: 'unpaid', status: 'open' },
      cs_test_otherprod12345: { ...STUDIO_SESSION, id: 'cs_test_otherprod12345', payment_link: 'plink_other' },
    },
    recorded,
  );
  const env = makeEnv({ STRIPE_API: 'http://127.0.0.1:12111', STRIPE_ACCOUNT: '' });

  // Studio claim
  const resStudio = await handleRequest(
    new Request(`https://tambourstitch.com/claim?session_id=${STUDIO_SESSION.id}`),
    env,
    fakeFetch,
  );
  assert.equal(resStudio.status, 200);
  const htmlStudio = await resStudio.text();
  assert.match(htmlStudio, /TMB1\./);
  assert.match(htmlStudio, /Tambour Studio/);
  assert.match(htmlStudio, /\/studio\?key=TMB1/);
  assert.match(htmlStudio, /Unlock the Studio/);
  assert.doesNotMatch(htmlStudio, /tambour licence install/);
  assert.ok(recorded[0].url.startsWith('http://127.0.0.1:12111/v1/checkout/sessions/'));
  assert.equal(recorded[0].headers['Stripe-Context'], undefined);

  // Shop 5-seat claim with explicit STRIPE_ACCOUNT header
  const envWithAcct = makeEnv({ STRIPE_ACCOUNT: 'acct_1UKO7rISCz7PyaP9' });
  const resShop = await handleRequest(
    new Request(`https://tambourstitch.com/claim?session_id=${SHOP_SESSION.id}`),
    envWithAcct,
    fakeFetch,
  );
  assert.equal(resShop.status, 200);
  const htmlShop = await resShop.text();
  assert.match(htmlShop, /Tambour Shop \(5 seats\)/);
  assert.match(htmlShop, /5 seats/);
  assert.equal(recorded.at(-1).headers['Stripe-Context'], 'acct_1UKO7rISCz7PyaP9');

  // Error statuses
  assert.equal((await handleRequest(new Request('https://tambourstitch.com/claim'), env, fakeFetch)).status, 400);
  assert.equal(
    (await handleRequest(new Request('https://tambourstitch.com/claim?session_id=cs_test_unpaid12345678'), env, fakeFetch)).status,
    402,
  );
  assert.equal(
    (await handleRequest(new Request('https://tambourstitch.com/claim?session_id=cs_test_otherprod12345'), env, fakeFetch)).status,
    403,
  );
});

test('/resend recovers keys by email, hides strangers, rate-limits, and works with memory fallback', async () => {
  resetFallbackStore();
  const env = makeEnv({ LICENCES: undefined }); // exercises in-memory fallback!
  const fakeFetch = makeFakeFetch({ [STUDIO_SESSION.id]: STUDIO_SESSION });
  const issued = await claim(STUDIO_SESSION.id, env, fakeFetch);

  const formOk = new FormData();
  formOk.set('email', 'MAKER@example.com ');
  const r1 = await handleRequest(
    new Request('https://tambourstitch.com/resend', { method: 'POST', body: formOk }),
    env,
    fakeFetch,
  );
  assert.equal(r1.status, 200);
  assert.equal(env.sent.length, 1);
  assert.ok(env.sent[0].text.includes(issued.key));

  // Stranger gets same UI response, zero email sent
  const stranger = await resend('nobody@example.com', '10.0.0.2', env, fakeFetch);
  assert.equal(stranger.ok, true);
  assert.equal(env.sent.length, 1);

  // Invalid email rejected
  assert.equal((await resend('not-an-email', '10.0.0.3', env, fakeFetch)).ok, false);

  // Rate limit triggers on 4th attempt for same email
  await resend('maker@example.com', '10.0.0.4', env, fakeFetch);
  await resend('maker@example.com', '10.0.0.5', env, fakeFetch);
  const limited = await resend('maker@example.com', '10.0.0.6', env, fakeFetch);
  assert.equal(limited.ok, false);
  assert.match(limited.message, /Too many requests/);
});

test('All public routes, buy links, health, sitemap, robots, legal pages, and XSS escaping', async () => {
  const envTest = makeEnv({ LIVEMODE: 'false' });
  const envLive = makeEnv({ LIVEMODE: 'true' });

  const publicRoutes = [
    '/',
    '/gallery',
    '/gallery/espresso-cup',
    '/gallery/jacket-back-banner',
    '/hatch-alternative',
    '/ink-stitch-alternative',
    '/mac-embroidery-software',
    '/docs',
    '/docs/getting-started',
    '/resend',
    '/terms',
    '/privacy',
    '/refunds',
  ];

  for (const route of publicRoutes) {
    const res = await handleRequest(new Request(`https://tambourstitch.com${route}`), envTest);
    assert.equal(res.status, 200, `expected 200 for ${route}`);
    const body = await res.text();
    assert.match(body, /<!doctype html>/i);
    assert.match(body, /\/styles\.css/);
    assert.match(body, /\/site\.js/);
    if (!['/resend'].includes(route)) {
      assert.match(body, /06995c55049c44a690db2415803dc9a5/, `missing CF analytics beacon on ${route}`);
    }
  }

  // Buy redirects
  const buyStudio = await handleRequest(new Request('https://tambourstitch.com/buy/studio?ref=gallery-1'), envTest);
  assert.equal(buyStudio.status, 302);
  assert.equal(
    buyStudio.headers.get('location'),
    'https://buy.stripe.com/test_studio_link?client_reference_id=gallery-1',
  );
  const buyShop = await handleRequest(new Request('https://tambourstitch.com/buy/shop'), envTest);
  assert.equal(buyShop.status, 302);
  assert.equal(buyShop.headers.get('location'), 'https://buy.stripe.com/test_shop_link');

  // Health, robots, sitemap, 404
  const health = await handleRequest(new Request('https://tambourstitch.com/health'), envTest);
  assert.equal(health.status, 200);
  const hJson = await health.json();
  assert.equal(hJson.ok, true);
  assert.equal(hJson.service, 'tambour-site');

  const robots = await handleRequest(new Request('https://tambourstitch.com/robots.txt'), envTest);
  assert.equal(robots.status, 200);
  assert.match(await robots.text(), /Sitemap:/);

  const sitemap = await handleRequest(new Request('https://tambourstitch.com/sitemap.xml'), envTest);
  assert.equal(sitemap.status, 200);
  assert.match(await sitemap.text(), /\/gallery\/espresso-cup/);

  const missing = await handleRequest(new Request('https://tambourstitch.com/gallery/does-not-exist'), envTest);
  assert.equal(missing.status, 404);

  // Legal pages: ALGD LTD posture + test-mode notice gating + NO VAT line
  for (const path of ['/terms', '/privacy', '/refunds']) {
    const testHtml = await (await handleRequest(new Request(`https://tambourstitch.com${path}`), envTest)).text();
    const liveHtml = await (await handleRequest(new Request(`https://tambourstitch.com${path}`), envLive)).text();
    for (const html of [testHtml, liveHtml]) {
      assert.match(html, /ALGD LTD/);
      assert.match(html, /NI744090/);
      assert.match(html, /121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom/);
      assert.match(html, /support@tambourstitch\.com/);
      assert.match(html, /Northern Ireland/);
      assert.match(html, /2026-09-28/);
      assert.doesNotMatch(html, /\bVAT\b/);
    }
    assert.match(testHtml, /Stripe test mode/, `test mode notice missing on ${path} when LIVEMODE=false`);
    assert.doesNotMatch(liveHtml, /Stripe test mode/, `test mode notice leaked on ${path} when LIVEMODE=true`);
  }
  const termsHtml = await (await handleRequest(new Request('https://tambourstitch.com/terms'), envLive)).text();
  assert.match(termsHtml, /12 months/);
  const refundsHtml = await (await handleRequest(new Request('https://tambourstitch.com/refunds'), envLive)).text();
  assert.match(refundsHtml, /14-day full refund/);

  // XSS escaping on hostile paths and resend input
  const xss404 = await (
    await handleRequest(new Request('https://tambourstitch.com/%3Cscript%3Ealert(1)%3C/script%3E'), envTest)
  ).text();
  assert.doesNotMatch(xss404, /<script>alert\(1\)<\/script>/i);

  const hostileForm = new FormData();
  hostileForm.set('email', '"><img src=x onerror=alert(1)>');
  const xssResend = await (
    await handleRequest(new Request('https://tambourstitch.com/resend', { method: 'POST', body: hostileForm }), envTest)
  ).text();
  assert.doesNotMatch(xssResend, /<img src=x/i);
  assert.match(xssResend, /&quot;&gt;&lt;img/);
});

test('Stylesheet, wrangler.jsonc, site.js beacon, and copy-lint.sh checks pass cleanly', async () => {
  const css = readFileSync(join(SITE_ROOT, 'public/styles.css'), 'utf8');
  assert.ok(css.startsWith('[hidden]{display:none!important}'), 'CSS must start with [hidden]{display:none!important}');
  assert.doesNotMatch(css, /max-width\s*:\s*[0-9.]+ch/i, 'CSS must not set max-width in ch units');

  const wrangler = readFileSync(join(SITE_ROOT, 'wrangler.jsonc'), 'utf8');
  assert.match(wrangler, /"observability"\s*:\s*\{\s*"enabled"\s*:\s*true\s*\}/);
  assert.match(wrangler, /"tail_consumers"\s*:\s*\[\s*\{\s*"service"\s*:\s*"lookout-tail"\s*\}\s*\]/);
  assert.match(wrangler, /PHfWP4jj7Uee0Uz5v5kb2uYT7FXhp3wmBbTFUFQ8xL0/);

  const siteJs = readFileSync(join(SITE_ROOT, 'public/site.js'), 'utf8');
  assert.match(siteJs, /https:\/\/lookout\.adam-p-gibbons\.workers\.dev\/err/);

  // Run copy-lint.sh --file against every public HTML page AND site.js
  const env = makeEnv({ LIVEMODE: 'true' });
  const pagesToLint = [
    ['landing.html', '/'],
    ['gallery.html', '/gallery'],
    ['gallery-detail.html', '/gallery/espresso-cup'],
    ['hatch.html', '/hatch-alternative'],
    ['embrilliance.html', '/embrilliance-alternative'],
    ['pe-design.html', '/pe-design-alternative'],
    ['ink-stitch.html', '/ink-stitch-alternative'],
    ['mac.html', '/mac-embroidery-software'],
    ['png-to-pes.html', '/png-to-pes'],
    ['pes-dst-viewer.html', '/pes-dst-viewer'],
    ['shop-software.html', '/embroidery-shop-software'],
    ['docs.html', '/docs'],
    ['getting-started.html', '/docs/getting-started'],
    ['resend.html', '/resend'],
  ];

  const hasCopyLint = existsSync(COPY_LINT);
  const inlineBanned =
    /, not (a |an |the |just |only |your )?[a-z'’-]+( [a-z'’-]+){0,4}[.!]|[—–] not\b|\brather than\b|\brepository\b|\bendpoint\b|\bbackend\b|\bpipeline\b|\bworkflow\b|\bMVP\b/i;
  const checkCopy = (route, html, file) => {
    const visible = html
      .replace(/<(script|style|noscript|head)\b[\s\S]*?<\/\1>/gi, ' ')
      .replace(/<[^>]+>/g, ' ')
      .replace(/\s+/g, ' ');
    assert.ok(!inlineBanned.test(visible), `inline copy-lint failed on ${route}`);
    if (hasCopyLint) {
      writeFileSync(file, html, 'utf8');
      const out = execFileSync('bash', [COPY_LINT, '--file', file], { encoding: 'utf8' });
      assert.match(out, /copy-lint: clean/, `copy-lint failed on ${route}:\n${out}`);
    }
  };

  const dir = mkdtempSync(join(tmpdir(), 'tambour-copy-lint-'));
  try {
    for (const [filename, route] of pagesToLint) {
      const res = await handleRequest(new Request(`https://tambourstitch.com${route}`), env);
      const html = await res.text();
      checkCopy(route, html, join(dir, filename));
    }
    if (hasCopyLint) {
      const jsOut = execFileSync('bash', [COPY_LINT, '--file', join(SITE_ROOT, 'public/site.js')], {
        encoding: 'utf8',
      });
      assert.match(jsOut, /copy-lint: clean/);
    }

    // Also copy-lint rendered /claim page
    const claimFetch = makeFakeFetch({ [STUDIO_SESSION.id]: STUDIO_SESSION });
    const claimRes = await handleRequest(
      new Request(`https://tambourstitch.com/claim?session_id=${STUDIO_SESSION.id}`),
      makeEnv(),
      claimFetch,
    );
    checkCopy('/claim', await claimRes.text(), join(dir, 'claim.html'));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('/studio SPA fallback and ASSETS-backed gallery manifest loading work cleanly', async () => {
  const manifestRaw = readFileSync(join(SITE_ROOT, 'public/gallery/manifest.json'), 'utf8');
  const fakeAssets = {
    async fetch(req) {
      const p = new URL(req.url).pathname;
      if (p === '/gallery/manifest.json') {
        return new Response(manifestRaw, { status: 200, headers: { 'content-type': 'application/json' } });
      }
      if (p === '/studio/index.html') {
        return new Response('<!doctype html><div id="studio-root">Studio</div>', {
          status: 200,
          headers: { 'content-type': 'text/html; charset=utf-8' },
        });
      }
      return new Response('not found', { status: 404 });
    },
  };
  const env = makeEnv({ ASSETS: fakeAssets });

  // /studio and nested /studio/foo both fall back to /studio/index.html
  const s1 = await handleRequest(new Request('https://tambourstitch.com/studio'), env);
  assert.equal(s1.status, 200);
  assert.match(await s1.text(), /studio-root/);

  const s2 = await handleRequest(new Request('https://tambourstitch.com/studio/project/123'), env);
  assert.equal(s2.status, 200);
  assert.match(await s2.text(), /studio-root/);

  // /gallery reads from ASSETS /gallery/manifest.json and shows all 18 entries
  const gal = await handleRequest(new Request('https://tambourstitch.com/gallery'), env);
  assert.equal(gal.status, 200);
  const galHtml = await gal.text();
  assert.match(galHtml, /18 Compiled Embroidery Projects/);
  assert.match(galHtml, /jacket-back-banner/);
});

test('www.tambourstitch.com redirects GET and HEAD to apex with 301, never redirects POST', async () => {
  const env = makeEnv();
  const getRes = await handleRequest(new Request('https://www.tambourstitch.com/gallery?q=1', { method: 'GET' }), env);
  assert.equal(getRes.status, 301);
  assert.equal(getRes.headers.get('location'), 'https://tambourstitch.com/gallery?q=1');

  const headRes = await handleRequest(new Request('https://www.tambourstitch.com/gallery', { method: 'HEAD' }), env);
  assert.equal(headRes.status, 301);
  assert.equal(headRes.headers.get('location'), 'https://tambourstitch.com/gallery');

  const postRes = await handleRequest(new Request('https://www.tambourstitch.com/api/stripe', { method: 'POST', body: '{}' }), env);
  assert.notEqual(postRes.status, 301);
});

test('/pricing redirects to the landing page pricing section', async () => {
  for (const path of ['/pricing', '/pricing/']) {
    const res = await handleRequest(new Request(`https://tambourstitch.com${path}`), {});
    assert.equal(res.status, 301);
    assert.equal(res.headers.get('location'), '/#pricing');
  }
});
