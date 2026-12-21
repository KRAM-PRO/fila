// Dedicated, narrow scope. The connected panel installs the generic HTML and
// its exact assets before departure. Never write network responses on access.
const shellCacheName = "fila-bar-shell-v1";
self.addEventListener("install", (e) => e.waitUntil(self.skipWaiting()));
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  const page =
    req.mode === "navigate" && url.pathname === "/sin-red/barra" && !url.search;
  const asset =
    url.pathname.startsWith("/_next/static/") &&
    /\.(?:js|css|woff2?)$/.test(url.pathname);
  if (!page && !asset) return;
  e.respondWith(
    (async () => {
      const cache = await caches.open(shellCacheName);
      const item = await cache.match(req, { ignoreVary: true });
      return item || fetch(req);
    })(),
  );
});
