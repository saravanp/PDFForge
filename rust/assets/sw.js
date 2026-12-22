var cacheName = 'pdfforge-pwa-v3';
var filesToCache = [
  './',
  './index.html',
  './manifest.json',
];

/* Install: cache minimal shell. (Hashed JS/WASM are cached at runtime.) */
self.addEventListener('install', function (e) {
  self.skipWaiting();
  e.waitUntil(
    caches.open(cacheName).then(function (cache) {
      return cache.addAll(filesToCache);
    })
  );
});

self.addEventListener('activate', function (e) {
  e.waitUntil((async function () {
    const keys = await caches.keys();
    await Promise.all(keys.filter((k) => k !== cacheName).map((k) => caches.delete(k)));
    await self.clients.claim();
  })());
});

/* Network-first for navigation/JS/WASM, cache fallback for offline support. */
self.addEventListener('fetch', function (e) {
  if (e.request.method !== 'GET') return;
  const url = new URL(e.request.url);
  const isAppAsset =
    e.request.mode === 'navigate' ||
    url.pathname.endsWith('.js') ||
    url.pathname.endsWith('.wasm') ||
    url.pathname.endsWith('.html') ||
    url.pathname.endsWith('.json');

  if (isAppAsset) {
    e.respondWith((async function () {
      try {
        const resp = await fetch(e.request);
        const copy = resp.clone();
        const cache = await caches.open(cacheName);
        cache.put(e.request, copy);
        return resp;
      } catch (err) {
        const cached = await caches.match(e.request);
        if (cached) return cached;
        throw err;
      }
    })());
    return;
  }

  e.respondWith(
    caches.match(e.request).then(function (response) {
      return response || fetch(e.request).then(function (resp) {
        const copy = resp.clone();
        caches.open(cacheName).then((cache) => cache.put(e.request, copy));
        return resp;
      });
    })
  );
});
