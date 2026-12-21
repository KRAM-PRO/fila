import { appleIssuer } from "../../../../lib/issuers.mjs";
import { signedAppleResponse } from "../../../../lib/apple-response.mjs";
import { base } from "../../../../lib/pass-request.mjs";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";
const headers = { "cache-control": "private, no-store" };
const empty = (status) => new Response(null, { status, headers });
async function readPush(req) {
  const reader = req.body?.getReader();
  if (!reader) return null;
  const chunks = [];
  let n = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.length;
    if (n > 4096) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  try {
    const token = JSON.parse(Buffer.concat(chunks).toString("utf8")).pushToken;
    return typeof token === "string" &&
      /^(?:[a-fA-F0-9]{2}){16,256}$/.test(token)
      ? token
      : null;
  } catch {
    return null;
  }
}
async function handle(req, context) {
  const key = process.env.FILA_APPLE_BRIDGE,
    kind = process.env.FILA_APPLE_TYPE;
  if (!key || !kind || !process.env.FILA_PUBLIC_ORIGIN?.startsWith("https://"))
    return empty(404);
  const { parts } = await context.params;
  const method = req.method;
  const body = { kind };
  if (parts.length === 1 && parts[0] === "log" && method === "POST") {
    // Device logs can contain tokens or personal data. Discard them.
    return empty(200);
  }
  if (
    parts.length === 3 &&
    parts[0] === "passes" &&
    parts[1] === kind &&
    method === "GET"
  ) {
    body.action = "fetch";
    body.serial = parts[2];
  } else if (
    parts[0] === "devices" &&
    parts[2] === "registrations" &&
    parts[3] === kind &&
    /^[a-zA-Z0-9._~-]{8,512}$/.test(parts[1])
  ) {
    body.device = parts[1];
    if (parts.length === 4 && method === "GET") {
      const since =
        new URL(req.url).searchParams.get("passesUpdatedSince") || "0";
      if (!/^\d+$/.test(since) || !Number.isSafeInteger(Number(since)))
        return empty(400);
      body.action = "list";
      body.since = Number(since);
    } else if (
      parts.length === 5 &&
      (method === "POST" || method === "DELETE")
    ) {
      body.action = method === "POST" ? "register" : "unregister";
      body.serial = parts[4];
    } else return empty(404);
  } else return empty(404);
  if (body.action !== "list") {
    const match = /^ApplePass ([a-zA-Z0-9_-]{43})$/i.exec(
      req.headers.get("authorization") || "",
    );
    if (!match || !/^[a-zA-Z0-9_-]{43}$/.test(body.serial)) return empty(401);
    body.auth = match[1];
  }
  try {
    if (body.action === "register") {
      body.push = await readPush(req);
      if (!body.push) return empty(400);
    }
    const r = await fetch(base + "/api/apple-wallet", {
      method: "POST",
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(10000),
      headers: {
        "content-type": "application/json",
        "x-fila-apple-bridge": key,
      },
      body: JSON.stringify(body),
    });
    if (!r.ok)
      return empty(
        r.status === 401 || r.status === 403
          ? 401
          : r.status === 422
            ? 400
            : 503,
      );
    const { status, card, list } = await r.json();
    if (list) return Response.json(list, { headers });
    if (!card) return empty(status);
    if (
      card.type !== kind ||
      card.serial !== body.serial ||
      card.authentication !== body.auth
    )
      return empty(503);
    const modified = new Date(card.modified * 1000).toUTCString();
    if (!card.collision && req.headers.get("if-modified-since") === modified)
      return new Response(null, {
        status: 304,
        headers: { ...headers, "last-modified": modified },
      });
    const { settings } = await appleIssuer();
    if (!settings) return empty(503);
    return await signedAppleResponse(card, settings);
  } catch {
    return empty(503);
  }
}
export const GET = handle;
export const POST = handle;
export const DELETE = handle;
