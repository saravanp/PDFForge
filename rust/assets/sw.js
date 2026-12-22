var cacheName = 'pdfforge-pwa-v4';
var filesToCache = [
  './',
  './index.html',
  './manifest.json',
];

function safeCachePut(request, response) {
  if (!response || !response.ok || response.type !== 'basic') return;
  try {
    var copy = response.clone();
    caches
      .open(cacheName)
      .then(function (cache) {
        return cache.put(request, copy);
      })
      .catch(function () {});
  } catch (_) {}
}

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

/* Network-first for navigation/JS/WASM/HTML/JSON, cache fallback for offline support. */
self.addEventListener('fetch', function (e) {
  if (e.request.method !== 'GET') return;
  const url = new URL(e.request.url);
  if (url.origin !== self.location.origin) return;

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
        safeCachePut(e.request, resp);
        return resp;
      } catch (err) {
        try {
          const cached = await caches.match(e.request);
          if (cached) return cached;
          if (e.request.mode === 'navigate') {
            const shell = await caches.match('./index.html');
            if (shell) return shell;
          }
        } catch (_) {}
        throw err;
      }
    })());
    return;
  }

  e.respondWith(
    caches
      .match(e.request)
      .catch(function () {
        return undefined;
      })
      .then(function (response) {
        return (
          response ||
          fetch(e.request).then(function (resp) {
            safeCachePut(e.request, resp);
            return resp;
          })
        );
      })
  );
});
