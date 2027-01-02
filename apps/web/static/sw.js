const CACHE_NAME = 'vxp-static-v5';
const APP_SHELL = [
  '/index.html',
  '/spa.html',
  '/theme-init.js',
  '/manifest.webmanifest',
  '/favicon.svg',
  '/icon-192.png',
  '/icon-512.png',
  '/icon-maskable-192.png',
  '/icon-maskable-512.png',
  '/apple-touch-icon.png'
];

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE_NAME);
    await Promise.all(APP_SHELL.map(async (url) => {
      const response = await fetch(url, { cache: 'reload' });
      if (!response.ok) throw new Error(`No se pudo preparar ${url}`);
      await cache.put(url, response);
    }));
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    const names = await caches.keys();
    await Promise.all(names
      .filter((name) => name.startsWith('vxp-static-') && name !== CACHE_NAME)
      .map((name) => caches.delete(name)));
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET') return;

  const url = new URL(request.url);
  const isApi = url.pathname === '/api' || url.pathname.startsWith('/api/') || url.pathname === '/healthz' || url.pathname.startsWith('/healthz/');
  if (url.origin !== self.location.origin || isApi || url.pathname === '/sw.js') return;

  if (request.mode === 'navigate') {
    event.respondWith((async () => {
      let cache;
      try { cache = await caches.open(CACHE_NAME); } catch { /* la red sigue disponible */ }
      try {
        const response = await fetch(request);
        if (response.ok && cache) {
          try {
            await cache.put(request, response.clone());
            if (url.pathname === '/') await cache.put('/index.html', response.clone());
          } catch { /* no reemplazar una respuesta online válida por una caché llena */ }
        }
        return response;
      } catch {
        if (cache) {
          try {
            return (await cache.match(request)) || (await cache.match('/spa.html')) || (await cache.match('/index.html')) || Response.error();
          } catch { /* almacenamiento no disponible */ }
        }
        return Response.error();
      }
    })());
    return;
  }

  event.respondWith((async () => {
    let cache;
    try { cache = await caches.open(CACHE_NAME); } catch { /* continuar sin caché */ }
    if (cache) {
      try {
        const cached = await cache.match(request);
        if (cached) return cached;
      } catch { /* continuar con la lectura online */ }
    }

    const response = await fetch(request);
    if (response.ok && cache && (url.pathname.startsWith('/_app/') || /\.(?:css|js|png|svg|webmanifest)$/.test(url.pathname))) {
      try { await cache.put(request, response.clone()); } catch { /* la respuesta online no depende de la caché */ }
    }
    return response;
  })());
});
