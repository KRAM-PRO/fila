// Operator process only. Neither provider responses nor exception objects
// may reach the service logs: both can contain private contact information.
const accountId = /^AC[0-9a-f]{32}$/i;
const messageId = /^(SM|MM)[0-9a-f]{32}$/i;
const templateId = /^HX[0-9a-f]{32}$/i;
const keyId = /^SK[0-9a-f]{32}$/i;
const number = /^\+[1-9]\d{7,14}$/;
const statuses = new Set([
  "accepted",
  "queued",
  "scheduled",
  "sending",
  "sent",
  "delivered",
  "read",
  "failed",
  "undelivered",
  "canceled",
]);

export function credentials(raw) {
  if (!raw) return null;
  try {
    const keys = new Map(Object.entries(JSON.parse(raw)));
    if (
      keys.size &&
      [...keys].every(
        ([account, v]) =>
          accountId.test(account) &&
          keyId.test(v?.key) &&
          typeof v.secret === "string" &&
          /^[!-~]{16,256}$/.test(v.secret),
      )
    )
      return keys;
  } catch {}
  throw Error("Revisa las claves de Twilio en la configuración privada.");
}

function requestFields(value) {
  if (typeof value?.From !== "string" || typeof value.To !== "string") return;
  const { From, To, Body, ContentSid, ContentVariables } = value;
  if (
    number.test(From) &&
    number.test(To) &&
    typeof Body === "string" &&
    Body.length > 0 &&
    Body.length <= 1600
  )
    return new URLSearchParams({ From, To, Body });
  if (
    !From.startsWith("whatsapp:") ||
    !To.startsWith("whatsapp:") ||
    !number.test(From.slice(9)) ||
    !number.test(To.slice(9)) ||
    !templateId.test(ContentSid) ||
    typeof ContentVariables !== "string"
  )
    return;
  return new URLSearchParams({ From, To, ContentSid, ContentVariables });
}

export async function exchange(message, keys, transport = fetch) {
  const { driver, id, attempt, account, reference, payload } = message;
  const lookup = driver === "twilio_status";
  if (
    (!lookup && driver !== "twilio") ||
    !Number.isInteger(attempt) ||
    attempt < 1 ||
    !accountId.test(account) ||
    (lookup && !messageId.test(reference))
  )
    throw Error("Referencia de envío de Twilio incorrecta.");
  const ack = { driver, id, attempt, ...(lookup ? { reference } : {}) };
  const secret = keys.get(account);
  if (!secret) return { ...ack, issue: "configuration" };
  const body = lookup ? undefined : requestFields(payload);
  if (!lookup && !body) return { ...ack, issue: "invalid" };
  const url =
    "https://api.twilio.com/2010-04-01/Accounts/" +
    account +
    "/Messages" +
    (lookup ? "/" + reference : "") +
    ".json";
  const auth = Buffer.from(secret.key + ":" + secret.secret, "utf8").toString(
    "base64",
  );
  try {
    const response = await transport(url, {
      method: lookup ? "GET" : "POST",
      redirect: "error",
      signal: AbortSignal.timeout(20000),
      headers: {
        Authorization: "Basic " + auth,
        "User-Agent": "Fila-Canales/1.1",
        ...(!lookup
          ? { "Content-Type": "application/x-www-form-urlencoded" }
          : {}),
      },
      body,
    });
    if (!response.ok) {
      await response.body?.cancel();
      if ([401, 403].includes(response.status))
        return { ...ack, issue: "configuration" };
      if (response.status === 429) return { ...ack, issue: "limited" };
      if (response.status === 400) return { ...ack, issue: "invalid" };
      return { ...ack, issue: "unknown" };
    }
    const result = await response.json();
    if (
      result?.account_sid === account &&
      messageId.test(result.sid) &&
      (!lookup || result.sid === reference) &&
      statuses.has(result.status)
    )
      return { ...ack, reference: result.sid, receipt: result.status };
  } catch {
    // POST may already have succeeded. Never retry based on a network error.
  }
  return { ...ack, issue: "unknown" };
}
