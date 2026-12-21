import { issuerStatus } from "../../../lib/issuers.mjs";
import { base, failure, passHeaders } from "../../../lib/pass-request.mjs";
export const runtime = "nodejs";

export async function POST(req) {
  const headers = passHeaders(req);
  if (!headers) return failure("Origen no permitido.", 403);
  try {
    const response = await fetch(base + "/api/platform/wallet", {
      method: "POST",
      cache: "no-store",
      redirect: "error",
      headers,
    });
    if (!response.ok || (await response.json()).allowed !== true)
      return failure(
        "Se necesita una sesión de administración de plataforma.",
        response.status === 401 ? 401 : 403,
      );
    return Response.json(await issuerStatus(), {
      headers: { "Cache-Control": "private, no-store" },
    });
  } catch {
    return failure("No se pudo consultar la configuración de Wallet.", 503);
  }
}
