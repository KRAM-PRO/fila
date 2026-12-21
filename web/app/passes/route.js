import { appleIssuer, googleIssuer } from "../../lib/issuers.mjs";
import { base, failure, passHeaders } from "../../lib/pass-request.mjs";
import { signedAppleResponse } from "../../lib/apple-response.mjs";
import { google, googleReference } from "../../lib/passes.mjs";
import { provision } from "../../lib/google-wallet.mjs";
export const runtime = "nodejs";

export async function POST(req) {
  const headers = passHeaders(req);
  if (!headers) return failure("Origen no permitido.", 403);
  try {
    const { org, yr, member, kind } = await req.json();
    if (
      typeof org !== "string" ||
      !/^[a-zA-Z0-9_-]+$/.test(org) ||
      !Number.isSafeInteger(member) ||
      !Number.isSafeInteger(yr) ||
      !["apple", "google", "apple_live", "google_live"].includes(kind)
    )
      return failure("Datos de carnet incorrectos.");
    let googleSettings;
    if (kind === "google_live") {
      if (!process.env.FILA_GOOGLE_BRIDGE)
        return failure("Actualizaciones de Google Wallet desactivadas.", 503);
      googleSettings = (await googleIssuer()).settings;
      if (!googleSettings)
        return failure("Revisa las credenciales de Google Wallet.", 503);
      headers["x-fila-google-bridge"] = process.env.FILA_GOOGLE_BRIDGE;
    }
    if (kind === "apple_live") {
      if (!process.env.FILA_APPLE_BRIDGE)
        return failure("Actualizaciones de Apple Wallet desactivadas.", 503);
      headers["x-fila-apple-bridge"] = process.env.FILA_APPLE_BRIDGE;
    }
    const r = await fetch(base + "/api/pass/" + org + "/" + yr + "/" + member, {
      method: "POST",
      cache: "no-store",
      redirect: "error",
      headers,
    });
    if (!r.ok) {
      if (r.status === 429)
        return failure(
          "Espera cinco minutos antes de volver a guardar el pase.",
          429,
        );
      return failure(
        "No se puede emitir este carnet. Actualiza la pantalla o espera si ya se está preparando.",
        r.status,
      );
    }
    const card = await r.json();
    if (kind === "google_live") {
      const ack = await provision(card, googleSettings);
      const result = await fetch(base + "/api/pass/google/complete", {
        method: "POST",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(10000),
        headers: { ...headers, "content-type": "application/json" },
        body: JSON.stringify(ack),
      });
      if (!result.ok || !(await result.json()).accepted || !ack.accepted)
        return failure(
          ack.issue === "network" || ack.issue === "limited"
            ? "Google Wallet no está disponible. Inténtalo más tarde."
            : "No se pudo preparar el pase. Revisa el carnet y los permisos del emisor en Google Wallet.",
          503,
        );
      const url = googleReference(
        card.object_id,
        googleSettings,
        new URL(headers.origin).hostname,
      );
      return Response.json(
        { url },
        { headers: { "Cache-Control": "private, no-store" } },
      );
    }
    if (kind === "google") {
      const { settings } = await googleIssuer();
      if (!settings)
        return failure(
          "La administración debe revisar las credenciales de Google Wallet.",
          503,
        );
      const url = google(
        card,
        settings.credential,
        settings.issuer,
        settings.className,
        new URL(headers.origin).hostname,
      );
      return Response.json(
        { url },
        { headers: { "Cache-Control": "private, no-store" } },
      );
    }
    const { settings } = await appleIssuer();
    if (!settings)
      return failure(
        "La administración debe revisar las credenciales de Apple Wallet y las herramientas de firma.",
        503,
      );
    if (kind === "apple_live" && !card.authentication)
      return failure("Activa las actualizaciones en el servidor.", 503);
    return await signedAppleResponse(card, settings);
  } catch {
    return failure(
      "Comprueba las credenciales del emisor y las herramientas de firma.",
      503,
    );
  }
}
