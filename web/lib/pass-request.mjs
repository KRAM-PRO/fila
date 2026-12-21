export const base = "http://127.0.0.1:4275";
export const failure = (error, status = 422) =>
  Response.json(
    { error },
    { status, headers: { "Cache-Control": "no-store" } },
  );

export function passHeaders(
  req,
  publicOrigin = process.env.FILA_PUBLIC_ORIGIN,
) {
  const origin = req.headers.get("origin");
  const allowed = publicOrigin
    ? [publicOrigin]
    : ["http://127.0.0.1:3275", "http://localhost:3275"];
  if (
    !allowed.includes(origin) ||
    req.headers.get("x-fila-client") !== "web" ||
    req.headers.get("sec-fetch-site") === "cross-site"
  )
    return null;
  return {
    cookie: req.headers.get("cookie") || "",
    "x-fila-client": "web",
    origin,
  };
}
