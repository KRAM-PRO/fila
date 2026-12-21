import { createECDH } from "node:crypto";
import {
  constants,
  openSync,
  closeSync,
  readFileSync,
  fstatSync,
} from "node:fs";
import { isAbsolute } from "node:path";
import webPush from "web-push";

// Keep in sync with api/src/auth/messages/push.rs. Reject credentials,
// nonstandard ports, redirects and arbitrary destinations supplied to the API.
export function allowedEndpoint(value) {
  if (
    typeof value !== "string" ||
    value.length < 32 ||
    value.length > 2048 ||
    /[^\x21-\x7e]|[@#\\]/.test(value)
  )
    return false;
  try {
    const url = new URL(value);
    if (
      url.href !== value ||
      url.protocol !== "https:" ||
      url.port ||
      url.username ||
      url.password
    )
      return false;
    const { hostname: host, pathname: path, search } = url;
    if (host.endsWith(".notify.windows.com"))
      return path === "/w/" && search.startsWith("?token=");
    if (search || value.includes("?")) return false;
    if (host === "fcm.googleapis.com")
      return path.startsWith("/fcm/send/") || path.startsWith("/wp/");
    if (host === "updates.push.services.mozilla.com")
      return path.startsWith("/wpush/");
    return (
      host === "web.push.apple.com" &&
      path.length > 10 &&
      !path.slice(1).includes("/")
    );
  } catch {
    return false;
  }
}

export function configure(env) {
  if (!env.FILA_PUSH_FILE && !env.FILA_PUSH_CONTACT) return null;
  let fd;
  try {
    if (
      !isAbsolute(env.FILA_PUSH_FILE) ||
      !/^mailto:[^@\s?]+@[^@\s?]+\.[^@\s?]+$/.test(env.FILA_PUSH_CONTACT)
    )
      throw Error();
    fd = openSync(
      env.FILA_PUSH_FILE,
      constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
    );
    const f = fstatSync(fd);
    if (!f.isFile() || f.size > 1024 || (f.mode & 0o077) !== 0) throw Error();
    const { publicKey, privateKey } = JSON.parse(readFileSync(fd, "utf8"));
    if (publicKey !== env.FILA_PUSH_PUBLIC || !/^[\w-]{43}$/.test(privateKey))
      throw Error();
    const pair = createECDH("prime256v1");
    pair.setPrivateKey(Buffer.from(privateKey, "base64url"));
    if (pair.getPublicKey("base64url") !== publicKey) throw Error();
    return { publicKey, privateKey, subject: env.FILA_PUSH_CONTACT };
  } catch {
    throw Error(
      "Revisa el archivo privado, la clave pública y el contacto de Web Push.",
    );
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

export async function exchange(message, keys, send = webPush.sendNotification) {
  const { id, attempt, driver, ttl, subscription, payload } = message;
  const ack = { driver, id, attempt };
  if (
    driver !== "web_push" ||
    !allowedEndpoint(subscription?.endpoint) ||
    !Number.isInteger(ttl) ||
    ttl <= 0 ||
    ttl > 86400 ||
    payload?.tag !== id ||
    typeof payload?.org !== "string"
  )
    return { ...ack, issue: "invalid" };
  // Stable topic coalesces retries waiting at the push service. The browser
  // also uses this message's tag to replace an already visible notification.
  try {
    await send(subscription, JSON.stringify(payload), {
      vapidDetails: keys,
      TTL: ttl,
      timeout: 15000,
      urgency: "normal",
      contentEncoding: "aes128gcm",
      topic: id.replaceAll("-", ""),
    });
    return { ...ack, accepted: true };
  } catch (error) {
    const status = error?.statusCode;
    if (status === 404 || status === 410) return { ...ack, issue: "gone" };
    if (status === 401 || status === 403)
      return { ...ack, issue: "configuration" };
    if (status === 429 || status === 408 || status >= 500) {
      const seconds = Number(error.headers?.["retry-after"]);
      return {
        ...ack,
        issue: status === 429 ? "limited" : "service",
        pause: Number.isFinite(seconds)
          ? Math.min(86400, Math.max(0, Math.ceil(seconds)))
          : 0,
      };
    }
    if (!status && (error?.code || error?.message === "Socket timeout"))
      return { ...ack, issue: "network" };
    return { ...ack, issue: "invalid" };
  }
}
