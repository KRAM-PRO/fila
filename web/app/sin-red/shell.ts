export const route = "/sin-red/barra";
const cacheName = "fila-bar-shell-v1";

async function load(url: string, type: RegExp) {
  const res = await fetch(url, {
    credentials: "omit",
    cache: "no-store",
    redirect: "error",
  });
  if (!res.ok || !type.test(res.headers.get("content-type") || ""))
    throw Error("No se pudo guardar la pantalla de barra.");
  return res;
}
async function activate() {
  const reg = await navigator.serviceWorker.register("/sin-red/sw.js", {
    scope: "/sin-red/",
    updateViaCache: "none",
  });
  // The root page can already have a different worker for push. Wait for
  // this registration specifically, without relying on serviceWorker.ready.
  const worker = reg.installing || reg.waiting || reg.active;
  if (!worker) throw Error("No se pudo guardar la pantalla de barra.");
  if (worker.state === "activated") return;
  await new Promise<void>((ok, reject) => {
    function cleanup() {
      clearTimeout(timer);
      worker!.removeEventListener("statechange", observe);
    }
    function fail() {
      cleanup();
      reject(Error("No se pudo guardar la pantalla de barra."));
    }
    function observe() {
      if (worker!.state === "activated") {
        cleanup();
        ok();
      } else if (worker!.state === "redundant") fail();
    }
    const timer = setTimeout(fail, 15000);
    worker.addEventListener("statechange", observe);
    observe();
  });
}
export async function installShell() {
  if (
    !window.isSecureContext ||
    !navigator.locks ||
    !("serviceWorker" in navigator) ||
    !window.caches ||
    !crypto.subtle
  )
    throw Error("Usa HTTPS y un navegador compatible con reapertura sin red.");
  await activate();
  const page = await load(route, /^text\/html/i);
  const dom = new DOMParser().parseFromString(
    await page.clone().text(),
    "text/html",
  );
  if (!dom.querySelector("[data-fila-reopen]"))
    throw Error("No se pudo guardar la pantalla de barra.");
  const resources = new Map<string, RegExp>();
  function include(raw: string | null) {
    if (!raw) return;
    const url = new URL(raw, location.origin);
    if (
      url.origin !== location.origin ||
      !url.pathname.startsWith("/_next/static/")
    )
      return;
    if (url.pathname.endsWith(".js")) resources.set(url.href, /javascript/i);
    if (url.pathname.endsWith(".css")) resources.set(url.href, /^text\/css/i);
    if (/\.woff2?$/.test(url.pathname))
      resources.set(url.href, /font|woff|octet-stream/i);
  }
  dom
    .querySelectorAll(
      "script[src],link[rel=stylesheet],link[rel=preload],link[rel=modulepreload]",
    )
    .forEach((node) =>
      include(node.getAttribute("src") || node.getAttribute("href")),
    );
  if (
    !Array.from(resources.keys()).some((k) =>
      new URL(k).pathname.endsWith(".js"),
    )
  )
    throw Error("No se pudo guardar la pantalla de barra.");
  const cache = await caches.open(cacheName);
  // Commit the HTML last so an interrupted download cannot strand the last
  // prepared version with a partial set of chunks.
  await Promise.all(
    [...resources].map(async ([url, type]) => {
      const asset = await load(url, type);
      if (new URL(url).pathname.endsWith(".css")) {
        const css = await asset.clone().text();
        const fonts = new Set<string>();
        for (const ref of css.matchAll(
          /url\(\s*["']?([^)"'\s]+\.woff2?)["']?\s*\)/gi,
        )) {
          const font = new URL(ref[1], url);
          if (
            font.origin === location.origin &&
            font.pathname.startsWith("/_next/static/")
          )
            fonts.add(font.href);
        }
        for (const src of fonts) {
          if (resources.has(src)) continue;
          include(src);
          const kind = resources.get(src);
          if (kind) await cache.put(src, await load(src, kind));
        }
      }
      await cache.put(url, asset);
    }),
  );
  await cache.put(route, page);
  for (const old of await cache.keys())
    if (new URL(old.url).pathname !== route && !resources.has(old.url))
      await cache.delete(old);
}
