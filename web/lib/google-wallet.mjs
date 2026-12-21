// This worker has no access to the application database. The private key
// never crosses the local queue boundary. OAuth and Wallet origins are fixed.
import { constants } from "node:fs";
import { open } from "node:fs/promises";
import { isAbsolute } from "node:path";
import { createPrivateKey, createHash, sign } from "node:crypto";

const tokenUrl = "https://oauth2.googleapis.com/token";
const scope = "https://www.googleapis.com/auth/wallet_object.issuer";
const api =
  "https://walletobjects.googleapis.com/walletobjects/v1/genericObject/";
const encode = (v) => Buffer.from(JSON.stringify(v)).toString("base64url");
const stamp = () => Math.floor(Date.now() / 1000);
const serial = (text) =>
  createHash("sha256").update(text, "utf8").digest("base64url");

export async function configure(env) {
  const path = env.FILA_GOOGLE_NOTIFY_KEY_FILE;
  const issuer = env.FILA_GOOGLE_ISSUER;
  const name = env.FILA_GOOGLE_CLASS;
  let file;
  try {
    if (
      !isAbsolute(path) ||
      !/^\d+$/.test(issuer || "") ||
      !/^[a-zA-Z0-9._-]+$/.test(name || "") ||
      name.startsWith(issuer + ".")
    )
      throw Error();
    file = await open(
      path,
      constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW,
    );
    const st = await file.stat();
    if (!st.isFile() || st.size > 262144 || (st.mode & 0o027) !== 0)
      throw Error();
    const json = JSON.parse(await file.readFile("utf8"));
    if (
      json.type !== "service_account" ||
      typeof json.client_email !== "string" ||
      !/^[^@\s]+@[^@\s]+$/.test(json.client_email) ||
      typeof json.private_key !== "string"
    )
      throw Error();
    const key = createPrivateKey(json.private_key);
    if (key.asymmetricKeyType !== "rsa") throw Error();
    return {
      issuer,
      classId: issuer + "." + name,
      email: json.client_email,
      key,
    };
  } catch {
    throw Error(
      "Revisa la cuenta de servicio autorizada para enviar mensajes de Google Wallet.",
    );
  } finally {
    await file?.close();
  }
}

async function token(config, request) {
  const now = stamp();
  if (config.expires > now + 90 && config.access) return config.access;
  const claims = {
    iss: config.email,
    scope,
    aud: tokenUrl,
    iat: now,
    exp: now + 1800,
  };
  const data = encode({ alg: "RS256", typ: "JWT" }) + "." + encode(claims);
  const assertion =
    data +
    "." +
    sign("RSA-SHA256", Buffer.from(data), config.key).toString("base64url");
  const response = await request(tokenUrl, {
    method: "POST",
    redirect: "error",
    signal: AbortSignal.timeout(12000),
    body: new URLSearchParams({
      grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
      assertion,
    }),
  });
  if (!response.ok) {
    if (response.status >= 500 || response.status === 429) throw Error();
    return null;
  }
  const value = await response.json();
  if (
    typeof value.access_token !== "string" ||
    !value.access_token ||
    value.token_type !== "Bearer" ||
    !(value.expires_in > 90)
  )
    return null;
  config.expires = now + Math.min(3600, value.expires_in);
  config.access = value.access_token;
  return config.access;
}

const live = /^\d+\.fila_live_[0-9a-f-]{36}$/;
function matches(obj, id, cls, expected) {
  return (
    obj?.id === id &&
    obj.classId === cls &&
    typeof obj.barcode?.value === "string" &&
    (live.test(id)
      ? serial(obj.barcode.value) === expected
      : id.endsWith(".fila_" + serial(obj.barcode.value)))
  );
}

export async function exchange(job, config, request = fetch) {
  const {
    id,
    driver,
    attempt,
    object_id: objectId,
    class_id: classId,
    title,
    body,
  } = job;
  const ack = { driver, id, attempt };
  const problem = (issue, pause = 0) => ({ ...ack, issue, pause });
  if (
    driver !== "google_wallet" ||
    classId !== config.classId ||
    (!/^\d+\.fila_[\w-]{43}$/.test(objectId) && !live.test(objectId)) ||
    !objectId.startsWith(config.issuer + ".") ||
    !Number.isInteger(attempt) ||
    !/^[0-9a-f-]{36}$/.test(id) ||
    typeof title !== "string" ||
    typeof body !== "string"
  )
    return problem("invalid");
  const endpoint = api + objectId;
  const message = {
    id: "fila_" + id,
    header: title,
    body,
    messageType: "TEXT_AND_NOTIFY",
  };
  const contains = (obj) =>
    Array.isArray(obj?.messages) &&
    obj.messages.some(
      (m) => m.id === message.id && m.header === title && m.body === body,
    );
  let submitted = false;
  try {
    const bearer = await token(config, request);
    if (!bearer) return problem("configuration");
    const headers = { Authorization: "Bearer " + bearer };
    const get = async () =>
      request(endpoint, {
        headers,
        redirect: "error",
        signal: AbortSignal.timeout(12000),
      });
    const failure = (r) => {
      if (r.status === 404) return problem("missing");
      if ([401, 403].includes(r.status)) {
        config.access = "";
        return problem("configuration");
      }
      if (r.status === 429) {
        const seconds = Number(r.headers?.get("retry-after"));
        return problem(
          "limited",
          Number.isFinite(seconds)
            ? Math.max(300, Math.min(86400, Math.floor(seconds)))
            : 300,
        );
      }
      if (r.status >= 500 || r.status === 408)
        return problem(submitted ? "unknown" : "network");
      return problem("invalid");
    };
    const prior = await get();
    if (!prior.ok) return failure(prior);
    const obj = await prior.json();
    if (
      !matches(obj, objectId, classId, job.qr_hash) ||
      obj.state !== "ACTIVE" ||
      obj.hasUsers !== true
    )
      return problem("inactive");
    if (contains(obj)) return { ...ack, accepted: true };
    if (obj.messages?.length >= 10) return problem("full");
    submitted = true;
    const result = await request(endpoint + "/addMessage", {
      method: "POST",
      headers: { ...headers, "Content-Type": "application/json" },
      body: JSON.stringify({ message }),
      redirect: "error",
      signal: AbortSignal.timeout(15000),
    });
    if (!result.ok) return failure(result);
    const { resource } = await result.json();
    return matches(resource, objectId, classId, job.qr_hash) &&
      contains(resource)
      ? { ...ack, accepted: true }
      : problem("unknown");
  } catch {
    // A disconnected POST might already have published the message.
    return problem(submitted ? "unknown" : "network");
  }
}

const localized = (value) => ({ defaultValue: { language: "es", value } });
const display = (card) => ({
  header: localized(card.points === 1 ? "1 punto" : card.points + " puntos"),
  subheader: localized(card.name + " · #" + card.number + " · " + card.year),
  cardTitle: localized(card.club),
  hexBackgroundColor: card.accent,
});
const retired = {
  state: "INACTIVE",
  barcode: { type: "TEXT_ONLY", value: "Carnet inactivo" },
  header: localized("Carnet inactivo"),
  subheader: localized("Solicita el nuevo carnet en Filà"),
  cardTitle: localized("Filà"),
  hexBackgroundColor: "#475569",
};
function updated(obj, patch) {
  return Object.entries(patch).every(([k, v]) => {
    if (k === "barcode")
      return obj.barcode?.type === v.type && obj.barcode?.value === v.value;
    if (k === "state") return obj.state === v;
    if (k === "hexBackgroundColor")
      return obj[k]?.toUpperCase() === v.toUpperCase();
    return obj[k]?.defaultValue?.value === v.defaultValue.value;
  });
}
// Only an explicit issuance can create a Google object or supply its QR.
// The worker never restores a retired pass or writes a replacement barcode.
async function update(job, config, issuing, request) {
  const {
    id,
    driver,
    reference,
    attempt,
    object_id: objectId,
    class_id: classId,
    fields,
    qr_hash: qr,
    create_qr: barcode,
    retire,
  } = job;
  const ack = { driver, id, reference, attempt };
  const problem = (issue, pause = 0) => ({ ...ack, issue, pause });
  if (
    driver !== "google_sync" ||
    !live.test(objectId) ||
    objectId !== config.issuer + ".fila_live_" + id ||
    classId !== config.classId ||
    !/^[\w-]{43}$/.test(qr) ||
    !Number.isSafeInteger(attempt) ||
    typeof retire !== "boolean" ||
    (issuing
      ? retire || typeof barcode !== "string" || serial(barcode) !== qr
      : barcode !== undefined) ||
    (!retire &&
      (!Number.isSafeInteger(fields?.points) ||
        fields.points < 0 ||
        typeof fields?.name !== "string" ||
        typeof fields?.club !== "string" ||
        !/^#[a-fA-F0-9]{6}$/.test(fields.accent)))
  )
    return problem("invalid");
  const endpoint = api + objectId;
  const patch = retire ? retired : display(fields);
  const own = (obj) => obj?.id === objectId && obj.classId === classId;
  const success = (obj) =>
    own(obj) &&
    updated(obj, patch) &&
    (retire || (obj.state === "ACTIVE" && matches(obj, objectId, classId, qr)));
  const ok = { ...ack, accepted: true };
  const failure = (r) => {
    if ([401, 403].includes(r.status)) {
      config.access = "";
      return problem("configuration");
    }
    if (r.status === 404) return problem("missing");
    if (r.status === 429)
      return problem(
        "limited",
        Math.min(
          86400,
          Math.max(
            300,
            Math.floor(Number(r.headers?.get("retry-after")) || 300),
          ),
        ),
      );
    if (r.status >= 500 || r.status === 408 || r.status === 409)
      return problem("network", 120);
    return problem("invalid");
  };
  try {
    const bearer = await token(config, request);
    if (!bearer) return problem("configuration");
    const headers = { Authorization: "Bearer " + bearer };
    const get = () =>
      request(endpoint, {
        headers,
        redirect: "error",
        signal: AbortSignal.timeout(10500),
      });
    const write = (method, url, body) =>
      request(url, {
        method,
        headers: { ...headers, "Content-Type": "application/json" },
        redirect: "error",
        signal: AbortSignal.timeout(12000),
        body: JSON.stringify(body),
      });
    let prior = await get();
    if (prior.status === 404 && issuing) {
      const insert = await write("POST", api.slice(0, -1), {
        id: objectId,
        classId,
        state: "ACTIVE",
        barcode: { type: "QR_CODE", value: barcode },
        ...patch,
      });
      if (insert.ok)
        return success(await insert.json()) ? ok : problem("mismatch");
      if (insert.status !== 409) return failure(insert);
      prior = await get();
    }
    if (!prior.ok) return failure(prior);
    const obj = await prior.json();
    if (!own(obj)) return problem("mismatch");
    if (success(obj)) return ok;
    if (!matches(obj, objectId, classId, qr)) return problem("mismatch");
    if (!retire && obj.state !== "ACTIVE") return problem("inactive");
    // Omit messages, modules and links. PATCH leaves those fields in place.
    const response = await write("PATCH", endpoint, patch);
    if (!response.ok) return failure(response);
    return success(await response.json()) ? ok : problem("mismatch");
  } catch {
    return problem("network", 120);
  }
}
export function synchronize(job, config, request = fetch) {
  return update(job, config, false, request);
}
export function provision(job, settings, request = fetch) {
  const config = {
    issuer: settings.issuer,
    classId: settings.issuer + "." + settings.className,
    email: settings.credential.client_email,
    key: settings.credential.private_key,
  };
  return update(job, config, true, request);
}
