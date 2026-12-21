// Opt-in local TLS front end. Rust and Next remain loopback-only.
import https from "node:https";
import http from "node:http";
import { readFileSync } from "node:fs";
import { isIP } from "node:net";
const {
  FILA_LAN_IP: host,
  FILA_LAN_ORIGIN: publicOrigin,
  FILA_LAN_KEY: key,
  FILA_LAN_CERT: cert,
} = process.env;
if (!host || !isIP(host) || !publicOrigin || !cert || !key)
  throw Error("Falta configuración de red.");
const info = new URL(publicOrigin);
if (
  info.protocol !== "https:" ||
  info.origin !== publicOrigin ||
  !/^127\.|^10\.|^192\.168\.|^172\.(1[6-9]|2[0-9]|3[01])\./.test(host)
)
  throw Error("Se requiere una dirección privada y un origen HTTPS exacto.");
const server = https.createServer(
  { key: readFileSync(key), cert: readFileSync(cert) },
  (req, res) => {
    const reject = () => {
      res.writeHead(403);
      res.end();
    };
    if (
      req.headers.host !== info.host ||
      !req.url.startsWith("/") ||
      req.url.startsWith("//") ||
      req.url.startsWith("/api/relay") ||
      req.headers["sec-fetch-site"] === "cross-site"
    )
      return reject();
    if (
      !["GET", "HEAD"].includes(req.method) &&
      req.headers.origin !== publicOrigin
    )
      return reject();
    const headers = { host: "127.0.0.1:3275" };
    for (const k of [
      "cookie",
      "accept",
      "content-type",
      "x-fila-client",
      "user-agent",
      "origin",
      "content-length",
      "if-none-match",
    ])
      if (req.headers[k]) headers[k] = req.headers[k];
    const upstream = http.request(
      {
        hostname: "127.0.0.1",
        port: 3275,
        path: req.url,
        headers,
        method: req.method,
      },
      (response) => {
        const cookies = response.headers["set-cookie"];
        if (cookies)
          response.headers["set-cookie"] = cookies.map((v) => v + "; Secure");
        res.writeHead(response.statusCode, response.headers);
        response.pipe(res);
      },
    );
    upstream.on("error", () => {
      if (!res.headersSent) res.writeHead(502);
      res.end();
    });
    req.pipe(upstream);
  },
);
server.listen(Number(info.port || 443), host, () =>
  console.log("Filà · Acceso local HTTPS", publicOrigin),
);
