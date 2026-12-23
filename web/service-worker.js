// Offline shell for the installable web client. Upstream ROM downloads remain
// network requests so their licenses and latest versions stay with their host.
// The origin's caches are shared with other sites on the same github.io domain.
const CACHE_PREFIX = 'arduboy-web-';
const CACHE_NAME = `${CACHE_PREFIX}v4`;
const APP_SHELL = [
  './',
  './index.html',
  './main.js',
  './emulator-worker.js',
  './skins.js',
  './audio-worklet.js',
  './manifest.webmanifest',
  './icon.png',
  './catalogs/arduboy-collection.json',
  './pkg/arduboy.js',
  './pkg/arduboy_bg.wasm',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME)
      .then((cache) => cache.addAll(APP_SHELL))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(
        keys.filter((key) => key.startsWith(CACHE_PREFIX) && key !== CACHE_NAME).map((key) => caches.delete(key)),
      ))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin || request.method !== 'GET') return;

  if (request.mode === 'navigate') {
    event.respondWith((async () => {
      try {
        const response = await fetch(request);
        if (response.ok) {
          const copy = response.clone();
          event.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.put('./index.html', copy)));
        }
        return response;
      } catch (error) {
        const cached = await caches.match('./index.html');
        if (cached) return cached;
        throw error;
      }
    })());
    return;
  }
  // Refresh fixed asset URLs on every online visit. A code/WASM release must
  // reach existing installations even when this worker's source is unchanged.
  // 'no-cache' revalidates past the host's max-age, so that files of different
  // releases are not mixed.
  event.respondWith((async () => {
    try {
      const response = await fetch(request, { cache: 'no-cache' });
      if (response.ok) {
        const copy = response.clone();
        event.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.put(request, copy)));
      }
      return response;
    } catch (error) {
      const cached = await caches.match(request);
      if (cached) return cached;
      throw error;
    }
  })());
});
