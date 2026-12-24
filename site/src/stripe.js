// Stripe Checkout Session verification, mode/live-key guard, and webhook HMAC verification.
// Supports STRIPE_API override (default https://api.stripe.com) and optional STRIPE_ACCOUNT context header
// so local stripe-sandbox proxy tests run cleanly without touching any live Stripe account.

export const SESSION_RE = /^cs_(test|live)_[A-Za-z0-9]{10,200}$/;

/** Detect every Stripe live key shape: secret, restricted, publishable, and organization keys. */
export const isLiveKey = (k) => /^(sk|rk|pk|sk_org)_live_/.test(String(k || ''));

/** Refuse any live Stripe key whenever LIVEMODE is not explicitly "true". */
export function assertStripeKeyMode(key, env) {
  const live = String(env?.LIVEMODE) === 'true';
  if (!live && isLiveKey(key)) {
    throw Object.assign(
      new Error('Refused live Stripe credential while LIVEMODE is not enabled.'),
      { status: 500 },
    );
  }
}

/** Read a secret from plain env vars (tests / local wrangler dev) or Cloudflare Secrets Store binding. */
export async function secret(env, name) {
  if (env?.[name]) return String(env[name]);
  const store = env?.[`${name}_STORE`];
  if (!store) return '';
  try {
    return (await store.get()) || '';
  } catch {
    return '';
  }
}

function stripeHeaders(key, env) {
  const headers = {
    Authorization: `Bearer ${key}`,
    'Stripe-Version': '2024-06-20',
  };
  const account = String(env?.STRIPE_ACCOUNT || '').trim();
  if (account) headers['Stripe-Context'] = account;
  return headers;
}

/** Resolve 'studio' or 'shop' for a Checkout Session, or null if it belongs to an unrelated payment link. */
export function resolveTierForSession(session, env) {
  const studioId = String(env?.PAYMENT_LINK_STUDIO_ID || '').trim();
  const shopId = String(env?.PAYMENT_LINK_SHOP_ID || '').trim();
  const link = String(session?.payment_link || '').trim();

  if (studioId || shopId) {
    if (shopId && link === shopId) return 'shop';
    if (studioId && link === studioId) return 'studio';
    return null;
  }

  const metaTier = String(session?.metadata?.tier || '').trim().toLowerCase();
  if (metaTier === 'shop') return 'shop';
  if (metaTier === 'studio') return 'studio';
  if (Number(session?.amount_total) >= 39900) return 'shop';
  return 'studio';
}

export async function getSession(sessionId, env, fetchFn = fetch) {
  const key = await secret(env, 'STRIPE_KEY');
  if (!key) {
    throw Object.assign(new Error('The licence service is not configured yet.'), { status: 500 });
  }
  assertStripeKeyMode(key, env);
  const api = String(env?.STRIPE_API || 'https://api.stripe.com').replace(/\/+$/, '');
  const res = await fetchFn(`${api}/v1/checkout/sessions/${encodeURIComponent(sessionId)}`, {
    headers: stripeHeaders(key, env),
  });
  if (res.status === 404) {
    throw Object.assign(new Error('We could not find that checkout session.'), { status: 404 });
  }
  if (!res.ok) {
    let detail = '';
    try {
      const body = await res.json();
      detail = body?.error?.message ? ` (${String(body.error.message).slice(0, 140)})` : '';
    } catch {
      // ignore non-JSON error body
    }
    throw Object.assign(
      new Error(`Stripe did not confirm that checkout session${detail}. Refresh in a minute.`),
      { status: 502 },
    );
  }
  return res.json();
}

/** Optional fallback lookup for lost-key resend when KV does not yet hold a past order. */
export async function findPaidSessionsByEmail(email, env, fetchFn = fetch) {
  const key = await secret(env, 'STRIPE_KEY');
  if (!key) return [];
  assertStripeKeyMode(key, env);
  const api = String(env?.STRIPE_API || 'https://api.stripe.com').replace(/\/+$/, '');
  const qs = new URLSearchParams({ 'customer_details[email]': email, limit: '10' });
  try {
    const res = await fetchFn(`${api}/v1/checkout/sessions?${qs.toString()}`, {
      headers: stripeHeaders(key, env),
    });
    if (!res.ok) return [];
    const data = await res.json();
    const list = Array.isArray(data?.data) ? data.data : [];
    return list.filter((s) => !unpaidReason(s, env));
  } catch {
    return [];
  }
}

/** Return an explanation when a session is not eligible for a Tambour key, or '' when valid. */
export function unpaidReason(session, env) {
  if (resolveTierForSession(session, env) === null) {
    return 'This checkout session is for a different product.';
  }
  if (
    session.mode !== 'payment' ||
    session.status !== 'complete' ||
    !['paid', 'no_payment_required'].includes(session.payment_status)
  ) {
    return 'This payment has not completed yet. If your card was charged, refresh in a minute.';
  }
  return '';
}

export const buyerEmail = (s) =>
  String((s?.customer_details && s.customer_details.email) || s?.customer_email || '').trim();

const hex = (buf) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');

/** Verify Stripe-Signature HMAC-SHA256 over the raw request body. Fails closed on any missing/stale input. */
export async function verifyStripeSignature(
  raw,
  header,
  whsec,
  nowSec = Math.floor(Date.now() / 1000),
  toleranceSec = 300,
) {
  if (!whsec || !header) return false;
  const parts = {};
  const v1 = [];
  for (const kv of String(header).split(',')) {
    const i = kv.indexOf('=');
    if (i < 0) continue;
    const k = kv.slice(0, i).trim();
    const v = kv.slice(i + 1).trim();
    if (k === 'v1') v1.push(v);
    else parts[k] = v;
  }
  const t = Number(parts.t);
  if (!t || !v1.length || Math.abs(nowSec - t) > toleranceSec) return false;
  const key = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(whsec),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  );
  const expected = hex(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(`${t}.${raw}`)));
  return v1.some((sig) => timingSafeEqual(sig, expected));
}

function timingSafeEqual(a, b) {
  if (a.length !== b.length) return false;
  let r = 0;
  for (let i = 0; i < a.length; i++) r |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return r === 0;
}

/** Generate a valid Stripe-Signature header for automated tests. */
export async function signForTest(raw, whsec, t = Math.floor(Date.now() / 1000)) {
  const key = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(whsec),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  );
  return `t=${t},v1=${hex(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(`${t}.${raw}`)))}`;
}
