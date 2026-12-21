// This worker only receives notifications. It neither intercepts fetches nor
// caches authenticated content, payment requests, passes or browser sessions.
self.addEventListener("push", (event) => {
  let payload = {};
  try {
    payload = event.data?.json() || {};
  } catch {}
  const title =
    typeof payload.title === "string" ? payload.title.slice(0, 180) : "Filà";
  const body =
    typeof payload.body === "string"
      ? payload.body.slice(0, 360)
      : "Tienes un nuevo comunicado. Abre Filà para consultarlo.";
  const org = typeof payload.org === "string" ? payload.org.slice(0, 100) : "";
  event.waitUntil(
    self.registration.showNotification(title, {
      body,
      icon: "/fila.svg",
      tag: typeof payload.tag === "string" ? "fila-" + payload.tag : undefined,
      data: { org },
    }),
  );
});
self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const url = new URL("/", self.location.origin);
  const org = event.notification.data?.org;
  if (typeof org === "string" && org.length)
    url.searchParams.set("cabila", org);
  url.searchParams.set("avisos", "1");
  // Never navigate an open cash register or interrupt an active checkout.
  event.waitUntil(self.clients.openWindow(url.href));
});
