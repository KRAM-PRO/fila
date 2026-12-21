import { appleIssuer, googleIssuer } from "../../lib/issuers.mjs";
import { base, failure, passHeaders } from "../../lib/pass-request.mjs";
import { apple, google } from "../../lib/passes.mjs";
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
      !["apple", "google"].includes(kind)
    )
      return failure("Datos de carnet incorrectos.");
    const r = await fetch(base + "/api/pass/" + org + "/" + yr + "/" + member, {
      method: "POST",
      cache: "no-store",
      redirect: "error",
      headers,
    });
    if (!r.ok) return failure("No se puede emitir este carnet.", r.status);
    const card = await r.json();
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
    const icons = await Promise.all(
      card.icons.map(async (path) => {
        if (!path.startsWith("/api/demo/")) throw Error("icon");
        const result = await fetch(base + path, {
          cache: "no-store",
          redirect: "error",
        });
        if (!result.ok) throw Error("icon");
        return Buffer.from(await result.arrayBuffer());
      }),
    );
    const body = await apple(card, icons, settings);
    return new Response(body, {
      headers: {
        "content-type": "application/vnd.apple.pkpass",
        "content-disposition": "attachment; filename=Fila.pkpass",
        "cache-control": "private, no-store",
      },
    });
  } catch {
    return failure(
      "Comprueba las credenciales del emisor y las herramientas de firma.",
      503,
    );
  }
}
