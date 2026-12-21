import { readFile } from "node:fs/promises";
import { apple, google } from "../../lib/passes.mjs";
export const runtime = "nodejs";
const base = "http://127.0.0.1:4275";
const failure = (error, status = 422) =>
  Response.json(
    { error },
    { status, headers: { "Cache-Control": "no-store" } },
  );
export async function POST(req) {
  const origin = req.headers.get("origin");
  const publicOrigin = process.env.FILA_PUBLIC_ORIGIN;
  const allowed = publicOrigin
    ? [publicOrigin]
    : ["http://127.0.0.1:3275", "http://localhost:3275"];
  if (!allowed.includes(origin) || req.headers.get("x-fila-client") !== "web")
    return failure("Origen no permitido.", 403);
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
      headers: {
        cookie: req.headers.get("cookie") || "",
        "x-fila-client": "web",
        origin,
      },
    });
    if (!r.ok) return failure("No se puede emitir este carnet.", r.status);
    const card = await r.json();
    const env = process.env;
    if (kind === "google") {
      if (
        !env.FILA_GOOGLE_KEY_FILE ||
        !env.FILA_GOOGLE_ISSUER ||
        !env.FILA_GOOGLE_CLASS
      )
        return failure(
          "Google Wallet necesita una cuenta de servicio, emisor y clase de pase.",
        );
      const credential = JSON.parse(
        await readFile(env.FILA_GOOGLE_KEY_FILE, "utf8"),
      );
      const url = google(
        card,
        credential,
        env.FILA_GOOGLE_ISSUER,
        env.FILA_GOOGLE_CLASS,
        new URL(origin).hostname,
      );
      return Response.json(
        { url },
        { headers: { "Cache-Control": "private, no-store" } },
      );
    }
    const settings = {
      cert: env.FILA_APPLE_CERT,
      key: env.FILA_APPLE_KEY,
      wwdr: env.FILA_APPLE_WWDR,
      team: env.FILA_APPLE_TEAM,
      type: env.FILA_APPLE_TYPE,
    };
    if (!Object.values(settings).every(Boolean))
      return failure(
        "Apple Wallet necesita certificados de emisor y un identificador de pase.",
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
    const body = await apple(card, icons, {
      ...settings,
      password: env.FILA_APPLE_PASSWORD,
    });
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
