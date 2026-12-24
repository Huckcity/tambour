// Fulfilment, KV persistence (with local in-memory fallback), email delivery, refunds, and lost-key recovery.
// KV layout (binding LICENCES):
//   p:<licence id>       { id, session, e, h, iat, k, seats, pi }
//   b:<email hash>       [licence id, ...]
//   pi:<payment_intent>  licence id
//   revoked              [licence id, ...]
//   sent:<session>       "1"
//   rl:<bucket>          count

import {
  importPrivateKey,
  payloadFor,
  signLicence,
  emailHash,
  formatIsoDate,
  TIERS,
} from './licence.js';
import {
  secret,
  getSession,
  unpaidReason,
  buyerEmail,
  resolveTierForSession,
  verifyStripeSignature,
  findPaidSessionsByEmail,
} from './stripe.js';

const FROM = { email: 'licence@send.tambourstitch.com', name: 'Tambour' };
const REPLY_TO = 'support@tambourstitch.com';

const fallbackStore = new Map();

export function createMemoryKv(backing = new Map()) {
  return {
    async get(key) {
      return backing.has(key) ? backing.get(key) : null;
    },
    async put(key, value) {
      backing.set(key, String(value));
    },
  };
}

function kvOf(env) {
  return env?.LICENCES || createMemoryKv(fallbackStore);
}

export function resetFallbackStore() {
  fallbackStore.clear();
}

export async function keyFor(payload, env) {
  const pk = await secret(env, 'LICENCE_SIGNING_KEY');
  if (!pk) {
    throw Object.assign(new Error('The licence signing service is not configured yet.'), { status: 500 });
  }
  return signLicence(payload, await importPrivateKey(pk));
}

async function remember(env, session, payload) {
  const kv = kvOf(env);
  const rec = {
    id: payload.id,
    session: session.id,
    e: payload.e,
    h: payload.h,
    iat: payload.iat,
    k: payload.k,
    seats: payload.seats,
    pi: session.payment_intent || '',
  };
  await kv.put(`p:${payload.id}`, JSON.stringify(rec));
  const ids = JSON.parse((await kv.get(`b:${payload.h}`)) || '[]');
  if (!ids.includes(payload.id)) ids.push(payload.id);
  await kv.put(`b:${payload.h}`, JSON.stringify(ids));
  if (session.payment_intent) {
    await kv.put(`pi:${session.payment_intent}`, payload.id);
  }
}

/** Claim a paid Checkout Session: verify with Stripe, sign deterministic TMB1 key, and remember in KV. */
export async function claim(sessionId, env, fetchFn = fetch) {
  const s = await getSession(sessionId, env, fetchFn);
  const tier = resolveTierForSession(s, env);
  const why = unpaidReason(s, env);
  if (why) {
    throw Object.assign(new Error(why), { status: tier === null ? 403 : 402 });
  }
  const email = buyerEmail(s);
  const kind = tier || 'studio';
  const seats = kind === 'shop' ? 5 : 1;
  const payload = await payloadFor({ source: s.id, email, iat: s.created, kind, seats });
  const key = await keyFor(payload, env);
  await remember(env, s, payload);
  return { key, payload, email, tier: TIERS[kind] || TIERS.studio };
}

const esc = (s) =>
  String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');

export function keyEmail(keys, origin = 'https://tambourstitch.com') {
  const many = keys.length > 1;
  const base = String(origin || 'https://tambourstitch.com').replace(/\/+$/, '');
  const text = [
    many
      ? 'Here are your Tambour licence keys.'
      : 'Thank you for buying Tambour. Here is your perpetual licence key.',
    '',
    ...keys.flatMap((item) => {
      const tierInfo = TIERS[item.payload.k] || TIERS.studio;
      return [
        `${tierInfo.label} (${item.payload.seats} seat${item.payload.seats === 1 ? '' : 's'})`,
        item.key,
        `Licence ${item.payload.id}, issued ${formatIsoDate(item.payload.iat)}`,
        `Activate in Web Studio: ${base}/studio?key=${encodeURIComponent(item.key)}`,
        `CLI install: tambour licence install "${item.key}"`,
        '',
      ];
    }),
    'The key is checked offline on your machine. It covers macOS, Linux, Windows, the native CLI, and the Web Studio.',
    `Lost this email? Request your key again at ${base}/resend`,
    'Support: support@tambourstitch.com',
    '',
    'Tambour is provided by ALGD LTD (NI744090), 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom.',
  ].join('\n');

  const html = `<div style="font-family:'Plus Jakarta Sans',system-ui,sans-serif;font-size:16px;line-height:1.6;color:#1B1E23;max-width:640px">
<p>${many ? 'Here are your Tambour licence keys.' : 'Thank you for buying Tambour. Here is your perpetual licence key.'}</p>
${keys
  .map((item) => {
    const tierInfo = TIERS[item.payload.k] || TIERS.studio;
    return `<p style="margin-bottom:6px"><strong>${esc(tierInfo.label)}</strong> &middot; ${item.payload.seats} seat${item.payload.seats === 1 ? '' : 's'}</p>
<pre style="white-space:pre-wrap;word-break:break-all;background:#1B1E23;color:#F5F0E6;padding:14px 16px;border-radius:6px;font-size:13px;border-left:4px solid #D49B42">${esc(item.key)}</pre>
<p style="color:#554F45;font-size:13px;margin-top:4px">Licence ${esc(item.payload.id)}, issued ${esc(formatIsoDate(item.payload.iat))} &middot; <a href="${esc(base)}/studio?key=${encodeURIComponent(item.key)}">Activate in Web Studio</a></p>`;
  })
  .join('')}
<p>The key is verified offline on your own machine and works across macOS, Linux, Windows, the CLI, and Web Studio.</p>
<p>Lost this email? <a href="${esc(base)}/resend">Request your key again</a>. Questions: <a href="mailto:support@tambourstitch.com">support@tambourstitch.com</a>.</p>
<p style="color:#554F45;font-size:13px">ALGD LTD (NI744090), 121 Glencam Road, Omagh, Tyrone, BT79 7HB, United Kingdom.</p>
</div>`;

  return {
    subject: many ? 'Your Tambour licence keys' : 'Your Tambour licence key',
    text,
    html,
  };
}

export async function sendKeys(env, to, keys) {
  if (!env?.EMAIL) return null;
  const m = keyEmail(keys, env?.SITE_ORIGIN);
  return env.EMAIL.send({ to, from: FROM, replyTo: REPLY_TO, subject: m.subject, text: m.text, html: m.html });
}

/** POST /api/stripe webhook handler. Verifies HMAC signature over raw body before parsing JSON. */
export async function webhook(request, env, fetchFn = fetch) {
  const raw = await request.text();
  const whsec = await secret(env, 'STRIPE_WEBHOOK_SECRET');
  if (!(await verifyStripeSignature(raw, request.headers.get('stripe-signature'), whsec))) {
    return { status: 400, body: 'bad signature' };
  }
  let event;
  try {
    event = JSON.parse(raw);
  } catch {
    return { status: 400, body: 'invalid json' };
  }
  const live = String(env?.LIVEMODE) === 'true';
  if (Boolean(event.livemode) !== live) {
    return { status: 200, body: 'ignored: other mode' };
  }
  const o = event.data?.object || {};
  const kv = kvOf(env);

  if (
    event.type === 'checkout.session.completed' ||
    event.type === 'checkout.session.async_payment_succeeded'
  ) {
    if (resolveTierForSession(o, env) === null) {
      return { status: 200, body: 'ignored: other product' };
    }
    if (!['paid', 'no_payment_required'].includes(o.payment_status)) {
      return { status: 200, body: 'ignored: not paid yet' };
    }
    const s = await getSession(o.id, env, fetchFn);
    if (unpaidReason(s, env)) {
      return { status: 200, body: 'ignored: not paid' };
    }
    const tier = resolveTierForSession(s, env) || 'studio';
    const email = buyerEmail(s);
    const payload = await payloadFor({
      source: s.id,
      email,
      iat: s.created,
      kind: tier,
      seats: tier === 'shop' ? 5 : 1,
    });
    const key = await keyFor(payload, env);
    await remember(env, s, payload);
    if (email && !(await kv.get(`sent:${s.id}`))) {
      if (env?.EMAIL) {
        await sendKeys(env, email, [{ key, payload }]);
      }
      await kv.put(`sent:${s.id}`, '1');
    }
    return { status: 200, body: `issued ${payload.id}` };
  }

  if (event.type === 'charge.refunded' && o.refunded && o.payment_intent) {
    const id = await kv.get(`pi:${o.payment_intent}`);
    if (!id) return { status: 200, body: 'ignored: no licence for that payment' };
    const revoked = JSON.parse((await kv.get('revoked')) || '[]');
    if (!revoked.includes(id)) revoked.push(id);
    await kv.put('revoked', JSON.stringify(revoked));
    return { status: 200, body: `revoked ${id}` };
  }

  return { status: 200, body: 'ignored' };
}

/** Lost-key recovery: look up by hashed email in KV (or Stripe fallback) and resend deterministic keys. */
export async function resend(email, ip, env, fetchFn = fetch) {
  const addr = String(email || '').trim();
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(addr) || addr.length > 254) {
    return { ok: false, message: 'Enter a valid email address.' };
  }
  const kv = kvOf(env);
  const hour = Math.floor(Date.now() / 3600000);
  const h = await emailHash(addr);
  for (const bucket of [`rl:ip:${ip}:${hour}`, `rl:em:${h}:${hour}`]) {
    const n = Number((await kv.get(bucket)) || 0);
    if (n >= (bucket.startsWith('rl:ip') ? 10 : 3)) {
      return { ok: false, message: 'Too many requests this hour. Wait an hour or write to support@tambourstitch.com.' };
    }
    await kv.put(bucket, String(n + 1), { expirationTtl: 3700 });
  }

  const ids = JSON.parse((await kv.get(`b:${h}`)) || '[]');
  const keys = [];
  for (const id of ids) {
    const rec = JSON.parse((await kv.get(`p:${id}`)) || 'null');
    if (!rec) continue;
    const kind = rec.k === 'shop' ? 'shop' : 'studio';
    const payload = {
      v: 1,
      p: 'tambour',
      k: kind,
      seats: Number(rec.seats) || (kind === 'shop' ? 5 : 1),
      id: rec.id,
      e: rec.e,
      h: rec.h,
      iat: rec.iat,
    };
    keys.push({ key: await keyFor(payload, env), payload });
  }

  if (!keys.length) {
    const sessions = await findPaidSessionsByEmail(addr, env, fetchFn);
    for (const s of sessions) {
      const kind = resolveTierForSession(s, env) || 'studio';
      const payload = await payloadFor({
        source: s.id,
        email: addr,
        iat: s.created,
        kind,
        seats: kind === 'shop' ? 5 : 1,
      });
      const key = await keyFor(payload, env);
      await remember(env, s, payload);
      keys.push({ key, payload });
    }
  }

  if (!env?.EMAIL) {
    return {
      ok: false,
      message:
        'Automatic key email is not active on this server yet. Write to support@tambourstitch.com with your Stripe receipt email and we will send your key straight back.',
    };
  }
  if (keys.length) {
    await sendKeys(env, addr, keys);
  }
  return { ok: true, count: keys.length };
}

export async function revokedList(env) {
  const kv = kvOf(env);
  return JSON.parse((await kv.get('revoked')) || '[]');
}
