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

function matches(obj, id, cls) {
  return (
    obj?.id === id &&
    obj.classId === cls &&
    typeof obj.barcode?.value === "string" &&
    id.endsWith(".fila_" + serial(obj.barcode.value))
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
    !/^\d+\.fila_[\w-]{43}$/.test(objectId) ||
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
      !matches(obj, objectId, classId) ||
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
    return matches(resource, objectId, classId) && contains(resource)
      ? { ...ack, accepted: true }
      : problem("unknown");
  } catch {
    // A disconnected POST might already have published the message.
    return problem(submitted ? "unknown" : "network");
  }
}
