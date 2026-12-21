// Operator-only worker. The queue keeps the original driver for each campaign.
import { setTimeout as delay } from "node:timers/promises";
const {
  FILA_RELAY_KEY: key,
  FILA_RELAY_URL: endpoint,
  FILA_RELAY_TOKEN: token,
  FILA_RESEND_KEY: resend,
} = process.env;
function https(value) {
  try {
    const url = new URL(value);
    return (
      url.protocol === "https:" && !url.username && !url.password && !url.hash
    );
  } catch {
    return false;
  }
}
const relay = !!(token && endpoint && https(endpoint));
if (
  !key ||
  key.length < 32 ||
  (!relay && !resend) ||
  (!!(token || endpoint) && !relay) ||
  (resend && !/^re_[a-zA-Z0-9_-]+$/.test(resend))
)
  throw Error("Revisa la configuración privada de los canales de envío.");

async function job(body) {
  const r = await fetch("http://127.0.0.1:4275/api/relay", {
    method: "POST",
    headers: {
      "X-Fila-Client": "web",
      Authorization: "Bearer " + key,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(8000),
  });
  if (!r.ok) throw Error("No se pudo consultar la cola.");
  return r.json();
}

async function submit(url, secret, id, body) {
  return fetch(url, {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(20000),
    headers: {
      Authorization: "Bearer " + secret,
      "Content-Type": "application/json",
      "Idempotency-Key": id,
      "User-Agent": "Fila-Canales/1.0",
    },
    body: JSON.stringify(body),
  }).catch(() => null);
}

const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i;
async function mail(message) {
  const { driver, id, attempt, payload } = message;
  if (
    driver !== "resend" ||
    !uuid.test(id) ||
    !Number.isInteger(attempt) ||
    !Array.isArray(payload?.to) ||
    payload.to.length !== 1
  )
    throw Error("La versión del servidor no admite este envío directo.");
  const r = await submit(
    "https://api.resend.com/emails",
    resend,
    "fila/" + id,
    payload,
  );
  const info = await r?.json().catch(() => null);
  const ack = { driver, id, attempt };
  if (r?.ok && uuid.test(info?.id)) {
    await job({ ...ack, accepted: true, reference: info.id });
    return true;
  }
  let issue = "invalid";
  if (!r) issue = "network";
  else if (r.ok) issue = "response";
  else if (r.status === 429) issue = "limited";
  else if (r.status === 401 || r.status === 403) issue = "configuration";
  else if (r.status === 409)
    issue =
      info?.name === "concurrent_idempotent_requests" ? "busy" : "conflict";
  else if (r.status >= 500 || r.status === 408) issue = "service";
  const seconds = Number(r?.headers.get("retry-after"));
  const pause = Number.isFinite(seconds)
    ? Math.max(0, Math.min(86400, Math.ceil(seconds)))
    : 0;
  await job({ ...ack, issue, pause });
  return ![
    "network",
    "limited",
    "service",
    "configuration",
    "response",
  ].includes(issue);
}

// One failure must not block an independent channel. Messages and credentials
// must never be copied into service logs.
let directOpen = !!resend,
  relayOpen = relay,
  paused = false;
for (let n = 0; n < 100 && (directOpen || relayOpen); n++) {
  if (directOpen && (!relayOpen || n % 2 === 0)) {
    const message = await job({ driver: "resend" });
    if (!message) {
      directOpen = false;
      continue;
    }
    if (message.skipped) continue;
    if (!(await mail(message))) {
      directOpen = false;
      paused = true;
    }
    await delay(500);
  } else {
    const message = await job({});
    if (!message) {
      relayOpen = false;
      continue;
    }
    if (message.driver) throw Error("Ruta de comunicación no válida.");
    const r = await submit(endpoint, token, message.id, message);
    await job({ id: message.id, accepted: !!r?.ok });
    if (!r?.ok) {
      relayOpen = false;
      paused = true;
    }
  }
}
if (paused) {
  console.error(
    "Hay un canal detenido. Revisa Comunicados y la configuración del proveedor.",
  );
  process.exitCode = 1;
}
