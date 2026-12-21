import { credentials, exchange } from "./twilio.mjs";
// Operator-only worker. The queue keeps the original driver for each campaign.
import { setTimeout as delay } from "node:timers/promises";
const twilio = credentials(process.env.FILA_TWILIO_KEYS);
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
let pushModule, push;
let paused = false;
if (process.env.FILA_PUSH_FILE || process.env.FILA_PUSH_CONTACT) {
  try {
    pushModule = await import("./push/driver.mjs");
    push = pushModule.configure(process.env);
  } catch {
    paused = true;
    console.error(
      "Web Push en pausa. Revisa las claves y el contacto de la instalación.",
    );
  }
}
let appleModule, apple;
if (process.env.FILA_APPLE_APNS === "1") {
  try {
    appleModule = await import("./apple-wallet.mjs");
    apple = await appleModule.configure(process.env);
  } catch {
    paused = true;
    console.error(
      "Apple Wallet en pausa. Revisa el certificado Pass Type ID, su clave y el intermedio WWDR.",
    );
  }
}
let googleModule, google;
if (process.env.FILA_GOOGLE_NOTIFY_KEY_FILE) {
  try {
    googleModule = await import("./google-wallet.mjs");
    google = await googleModule.configure(process.env);
  } catch {
    paused = true;
    console.error(
      "Google Wallet en pausa. Revisa la clave de la cuenta de servicio y la clase.",
    );
  }
}
const relay = !!(token && endpoint && https(endpoint));
if (
  !key ||
  key.length < 32 ||
  (!relay && !resend && !twilio && !push && !google && !apple) ||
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

// Alternate channels so a large campaign cannot starve independent queues.
// An empty queue or a provider error removes that driver for this run.
const drivers = [
  ...(push ? ["web_push"] : []),
  ...(apple ? ["apple_wallet"] : []),
  ...(google
    ? [
        "google_wallet",
        ...(process.env.FILA_GOOGLE_UPDATE_ORGS ? ["google_sync"] : []),
      ]
    : []),
  ...(resend ? ["resend"] : []),
  ...(relay ? [""] : []),
  ...(twilio ? ["twilio", "twilio_status"] : []),
];
for (let n = 0; n < 100 && drivers.length; n++) {
  const driver = drivers.shift();
  let message;
  try {
    message = await job(
      driver === "apple_wallet"
        ? { driver, reference: apple.type }
        : driver === "google_wallet" || driver === "google_sync"
          ? { driver, reference: google.classId }
          : driver === "web_push"
            ? { driver, reference: push.publicKey }
            : driver
              ? { driver }
              : {},
    );
  } catch {
    paused = true;
    continue;
  }
  if (!message) continue;
  let proceed = true;
  if (!message.skipped) {
    if ((message.driver || "") !== driver || !uuid.test(message.id))
      throw Error("Ruta de comunicación no válida.");
    if (driver === "apple_wallet") {
      const ack = await appleModule.exchange(message, apple);
      await job(ack);
      proceed = !!ack.accepted || ack.issue === "gone";
    } else if (driver === "google_sync") {
      const ack = await googleModule.synchronize(message, google);
      await job(ack);
      proceed = !["network", "limited", "configuration"].includes(ack.issue);
      await delay(120);
    } else if (driver === "google_wallet") {
      const ack = await googleModule.exchange(message, google);
      await job(ack);
      proceed = !["network", "limited", "configuration", "unknown"].includes(
        ack.issue,
      );
      await delay(250);
    } else if (driver === "web_push") {
      const ack = await pushModule.exchange(message, push);
      await job(ack);
      proceed = !["limited", "configuration", "service", "network"].includes(
        ack.issue,
      );
    } else if (driver === "resend") {
      proceed = await mail(message);
      await delay(500);
    } else if (driver) {
      const ack = await exchange(message, twilio);
      await job(ack);
      proceed = !["limited", "configuration", "unknown"].includes(ack.issue);
      await delay(250);
    } else {
      const r = await submit(endpoint, token, message.id, message);
      await job({ id: message.id, accepted: !!r?.ok });
      proceed = !!r?.ok;
    }
  }
  if (proceed) drivers.push(driver);
  else paused = true;
}
if (apple) appleModule.close(apple);
if (paused) {
  console.error(
    "Hay un canal detenido. Revisa Comunicados y la configuración del proveedor.",
  );
  process.exitCode = 1;
}
