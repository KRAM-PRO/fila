// The Wallet notification is deliberately empty. Only the device, after
// authenticating with ApplePass, can download the revised pass from Filà.
import { connect } from "node:http2";
import { constants } from "node:fs";
import { open } from "node:fs/promises";
import { isAbsolute } from "node:path";
import { createPrivateKey, X509Certificate } from "node:crypto";

async function file(path, privateKey = false) {
  if (!isAbsolute(path)) throw Error("path");
  const handle = await open(
    path,
    constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW,
  );
  try {
    const st = await handle.stat();
    if (
      !st.isFile() ||
      st.size > 262144 ||
      !st.size ||
      (privateKey && (st.mode & 0o027) !== 0)
    )
      throw Error("file");
    return await handle.readFile("utf8");
  } finally {
    await handle.close();
  }
}
export async function configure(env) {
  const type = env.FILA_APPLE_TYPE;
  const leaf = new X509Certificate(await file(env.FILA_APPLE_CERT));
  const ca = new X509Certificate(await file(env.FILA_APPLE_WWDR));
  const key = createPrivateKey({
    key: await file(env.FILA_APPLE_KEY, true),
    format: "pem",
    passphrase: env.FILA_APPLE_PASSWORD || "",
  });
  const subject = leaf.toLegacyObject().subject;
  const time = Date.now();
  if (
    !/^pass\.[a-zA-Z0-9.-]+$/.test(type) ||
    type !== subject.UID ||
    subject.OU !== env.FILA_APPLE_TEAM ||
    !subject.CN?.startsWith("Pass Type ID:") ||
    leaf.ca ||
    !ca.ca ||
    ca.toLegacyObject().subject.O !== "Apple Inc." ||
    !leaf.checkIssued(ca) ||
    !leaf.verify(ca.publicKey) ||
    !leaf.checkPrivateKey(key) ||
    [leaf, ca].some(
      (c) => !(Date.parse(c.validFrom) <= time && time < Date.parse(c.validTo)),
    )
  )
    throw Error("issuer");
  return {
    type,
    tls: {
      cert: leaf.toString() + "\n" + ca.toString(),
      key: key.export({ format: "pem", type: "pkcs8" }),
      minVersion: "TLSv1.2",
      rejectUnauthorized: true,
    },
  };
}
const origin = "https://api.push.apple.com";
function send(config, push) {
  return new Promise((resolve) => {
    let client = config.client;
    if (!client || client.destroyed || client.closed) {
      client = config.client = connect(origin, config.tls);
      client.on("error", () => client.destroy());
      client.setTimeout(30000, () => client.close());
    }
    let status = 0,
      body = "",
      done = false;
    const finish = (reason) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve({ status, reason });
    };
    const timer = setTimeout(() => {
      finish("timeout");
      client.destroy();
    }, 12000);
    try {
      const req = client.request({
        ":method": "POST",
        ":path": "/3/device/" + push,
        "apns-topic": config.type,
        "apns-priority": "5",
        "apns-expiration": String(Math.floor(Date.now() / 1000) + 86400),
        "content-type": "application/json",
      });
      req.setEncoding("utf8");
      req.on("response", (headers) => {
        status = headers[":status"];
      });
      req.on("data", (data) => {
        if (body.length < 4096) body += data;
      });
      req.on("error", () => finish("error"));
      req.on("end", () => {
        let reason = "";
        try {
          reason = JSON.parse(body).reason;
        } catch {}
        finish(reason);
      });
      req.on("close", () => finish("closed"));
      req.end("{}");
    } catch {
      finish("error");
      client.destroy();
    }
  });
}
export function outcome(status, reason, attempt) {
  if (status === 200) return { accepted: true };
  if (
    (status === 410 &&
      (reason === "Unregistered" || reason === "ExpiredToken")) ||
    (status === 400 && reason === "BadDeviceToken")
  )
    return { issue: "gone" };
  if (status === 429) return { issue: "limited", pause: 900 };
  if (status >= 500) return { issue: "service", pause: 900 };
  if (!status)
    return { issue: "network", pause: Math.min(3600, 120 * 2 ** attempt) };
  return { issue: "configuration" };
}
export async function exchange(message, config) {
  const { driver, id, attempt, reference, push, type } = message;
  const ack = { driver, id, attempt, reference };
  if (
    type !== config.type ||
    driver !== "apple_wallet" ||
    !Number.isSafeInteger(attempt) ||
    !/^(?:[a-fA-F0-9]{2}){16,256}$/.test(push)
  )
    return { ...ack, issue: "configuration" };
  try {
    const { status, reason } = await send(config, push);
    return { ...ack, ...outcome(status, reason, attempt) };
  } catch {
    return { ...ack, issue: "network", pause: 300 };
  }
}
export function close(config) {
  config.client?.close();
}
