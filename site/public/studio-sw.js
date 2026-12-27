// Lets Tambour Studio open without internet. Pages come from the network first so updates arrive;
// the saved copy is the fallback. Hashed assets never change, so those come from the saved copy first.
const CACHE = 'tambour-studio-v1';

self.addEventListener('install', (e) => {
  e.waitUntil(
    caches
      .open(CACHE)
      .then((c) => c.add('/studio'))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('message', (e) => {
  if (e.data?.type !== 'keep' || !Array.isArray(e.data.urls)) return;
  e.waitUntil(
    (async () => {
      const cache = await caches.open(CACHE);
      const wanted = new Set(e.data.urls);
      await Promise.all(
        [...wanted].map(async (url) => {
          if (await cache.match(url)) return;
          await cache.add(new Request(url, { mode: 'cors' })).catch(() => {});
        }),
      );
      // Drop files from earlier versions of the studio.
      for (const req of await cache.keys()) {
        if (req.url.includes('/assets/') && !wanted.has(req.url)) await cache.delete(req);
      }
      e.source?.postMessage({ type: 'kept' });
    })(),
  );
});

self.addEventListener('fetch', (e) => {
  const { request } = e;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (request.mode === 'navigate') {
    // A licence link carries the key in its address, so only the plain page is ever stored.
    e.respondWith(
      fetch(request)
        .then((res) => {
          if (res.ok && !url.search) {
            const copy = res.clone();
            e.waitUntil(caches.open(CACHE).then((c) => c.put('/studio', copy)));
          }
          return res;
        })
        .catch(async () => (await caches.match('/studio')) || Response.error()),
    );
    return;
  }
  const keep =
    (url.origin === self.location.origin && url.pathname.includes('/assets/')) ||
    /^fonts\.(googleapis|gstatic)\.com$/.test(url.hostname);
  if (keep) e.respondWith(caches.match(request.url).then((hit) => hit || fetch(request)));
});
