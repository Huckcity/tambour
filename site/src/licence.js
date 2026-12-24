// Tambour offline Ed25519 licence keys (`TMB1.<base64url(payload)>.<base64url(sig)>`).
// Payload fields match `crates/tambour-model/src/contracts.rs::LicencePayload`:
//   { v: 1, p: 'tambour', k: 'studio' | 'shop', seats: 1 | 5, id, e, h, iat }
// Ed25519 signatures are deterministic, so /claim, email receipts, and /resend always produce the same key.

export const PREFIX = 'TMB1';
export const PRODUCT = 'tambour';
export const BUILTIN_PUBLIC_KEY = 'PHfWP4jj7Uee0Uz5v5kb2uYT7FXhp3wmBbTFUFQ8xL0';

export const TIERS = {
  studio: { kind: 'studio', seats: 1, label: 'Tambour Studio', priceGbp: 149 },
  shop: { kind: 'shop', seats: 5, label: 'Tambour Shop (5 seats)', priceGbp: 399 },
};

const enc = new TextEncoder();
const dec = new TextDecoder();

export const b64urlFromBytes = (bytes) => {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
};

export const bytesFromB64 = (s) => {
  try {
    const b = String(s).replace(/-/g, '+').replace(/_/g, '/');
    const bin = atob(b + '='.repeat((4 - (b.length % 4)) % 4));
    return Uint8Array.from(bin, (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
};

const sha256 = async (text) => new Uint8Array(await crypto.subtle.digest('SHA-256', enc.encode(text)));

export async function importPrivateKey(pkcs8B64) {
  const raw = bytesFromB64(pkcs8B64);
  if (!raw) throw new Error('Invalid signing key encoding.');
  return crypto.subtle.importKey('pkcs8', raw, { name: 'Ed25519' }, false, ['sign']);
}

export async function importPublicKey(rawB64url) {
  const raw = bytesFromB64(rawB64url);
  if (!raw || raw.length !== 32) throw new Error('Invalid verifying key encoding.');
  return crypto.subtle.importKey('raw', raw, { name: 'Ed25519' }, false, ['verify']);
}

export async function signLicence(payload, privateKey) {
  const body = `${PREFIX}.${b64urlFromBytes(enc.encode(JSON.stringify(payload)))}`;
  const sig = new Uint8Array(await crypto.subtle.sign({ name: 'Ed25519' }, privateKey, enc.encode(body)));
  return `${body}.${b64urlFromBytes(sig)}`;
}

/** Strip whitespace and quoting wrappers added by email clients or terminals. */
export const cleanKey = (s) => String(s || '').replace(/[\s"'<>]/g, '');

export function formatIsoDate(unixSecs) {
  const n = Number(unixSecs);
  if (!Number.isFinite(n) || n < 0) return '1970-01-01';
  return new Date(n * 1000).toISOString().slice(0, 10);
}

/** Verify a `TMB1.` key against a base64url Ed25519 public key and optional revoked list. */
export async function verifyLicence(key, publicKey = BUILTIN_PUBLIC_KEY, revoked = []) {
  const parts = cleanKey(key).split('.');
  if (parts.length !== 3 || parts[0] !== PREFIX) {
    return { valid: false, reason: 'That is not a Tambour licence key. It starts with TMB1.' };
  }
  const payloadBytes = bytesFromB64(parts[1]);
  if (!payloadBytes) return { valid: false, reason: 'The key is damaged. Copy it again in full.' };
  let payload;
  try {
    payload = JSON.parse(dec.decode(payloadBytes));
  } catch {
    return { valid: false, reason: 'The key is damaged. Copy it again in full.' };
  }
  const sig = bytesFromB64(parts[2]);
  if (!sig || sig.length !== 64) {
    return { valid: false, reason: 'The key is damaged. Copy it again in full.' };
  }
  let pub;
  try {
    pub = await importPublicKey(publicKey);
  } catch {
    return { valid: false, reason: 'Licence verification key is misconfigured.' };
  }
  const ok = await crypto.subtle.verify({ name: 'Ed25519' }, pub, sig, enc.encode(`${parts[0]}.${parts[1]}`));
  if (!ok) {
    return { valid: false, reason: 'That key does not check out. Copy it again in full.' };
  }
  if (payload.v !== 1 || payload.p !== PRODUCT) {
    return { valid: false, reason: 'That key is for a different product.' };
  }
  if (payload.k !== 'studio' && payload.k !== 'shop') {
    return { valid: false, reason: 'That key has an unrecognized licence tier.' };
  }
  if (revoked.includes(payload.id)) {
    return { valid: false, reason: 'That key was refunded and no longer works.' };
  }
  const defaultSeats = payload.k === 'shop' ? 5 : 1;
  return {
    valid: true,
    payload,
    tier: payload.k,
    seats: Number(payload.seats) > 0 ? Number(payload.seats) : defaultSeats,
    issued: formatIsoDate(payload.iat),
    reason: '',
  };
}

/** Deterministic non-reversible licence id derived from the Stripe Checkout Session id. */
export async function licenceIdFor(source) {
  return b64urlFromBytes(await sha256(`tambour:${source}`)).slice(0, 16);
}

/** Hashed buyer email so key lookup works without storing plain addresses in KV. */
export async function emailHash(email) {
  return b64urlFromBytes(await sha256(`tambour-email:${String(email || '').trim().toLowerCase()}`)).slice(0, 22);
}

export function maskEmail(email) {
  if (!email || !email.includes('@')) return '';
  const [local, domain] = email.trim().split('@');
  const dot = domain.lastIndexOf('.');
  const tld = dot > 0 ? domain.slice(dot) : '';
  return `${local[0]}***@${domain[0]}***${tld}`;
}

/** Build the canonical Tambour licence payload matching Rust `LicencePayload`. */
export async function payloadFor({ source, email, iat, kind = 'studio', seats }) {
  const k = kind === 'shop' ? 'shop' : 'studio';
  const resolvedSeats = Number(seats) > 0 ? Number(seats) : (k === 'shop' ? 5 : 1);
  return {
    v: 1,
    p: PRODUCT,
    k,
    seats: resolvedSeats,
    id: await licenceIdFor(source),
    e: maskEmail(email),
    h: await emailHash(email),
    iat: Math.floor(Number(iat) || 0),
  };
}
