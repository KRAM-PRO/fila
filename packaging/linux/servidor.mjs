import { randomBytes } from "node:crypto";
import { spawn } from "node:child_process";
import { mkdir } from "node:fs/promises";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { homedir } from "node:os";

const root = import.meta.dirname;
const mode = "local";
const base =
  process.env.FILA_HOME ||
  join(process.env.XDG_DATA_HOME || join(homedir(), ".local/share"), "fila");
const data = resolve(base, mode);
const host = "127.0.0.1";
const children = new Set();
let stopping = false;
process.umask(0o077);

function stop(code) {
  if (stopping) return;
  stopping = true;
  process.exitCode = code;
  for (const p of children) p.kill("SIGTERM");
  setTimeout(() => {
    for (const p of children) p.kill("SIGKILL");
  }, 8000).unref();
}
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"])
  process.on(signal, () => stop(0));
function service(name, cmd, args, env) {
  const p = spawn(join(root, "bin", cmd), args, {
    env,
    stdio: ["ignore", "inherit", "inherit"],
    cwd: root,
  });
  children.add(p);
  p.on("error", () => {
    children.delete(p);
    console.error("No se pudo iniciar " + name + ".");
    stop(1);
  });
  p.on("exit", () => {
    children.delete(p);
    if (!stopping) {
      console.error("Se ha detenido " + name + ".");
      stop(1);
    }
  });
}
function available(port) {
  return new Promise((ok, fail) => {
    const test = createServer();
    test.on("error", () =>
      fail(
        Error(
          "El puerto " +
            port +
            " no está disponible. Cierra la otra instancia antes de continuar.",
        ),
      ),
    );
    test.listen(port, host, () => test.close(ok));
  });
}
async function ready(port) {
  for (let i = 0; i < 240 && !stopping; i++) {
    try {
      const r = await fetch("http://" + host + ":" + port + "/api/health", {
        signal: AbortSignal.timeout(1500),
        redirect: "error",
      });
      if (r.ok && (await r.json()).mode === mode) return;
    } catch {}
    await delay(250);
  }
  throw Error("El servidor no ha respondido a tiempo.");
}
try {
  await available(4275);
  await available(3275);
  await mkdir(data, { recursive: true, mode: 0o700 });
  const api = {
    ...process.env,
    FILA_DATA_DIR: data,
    FILA_LOCAL: "1",
  };
  // Only the web signer needs issuer secrets. Only the API needs the database.
  for (const key of Object.keys(api)) {
    if (
      key.startsWith("FILA_") &&
      ![
        "FILA_DATA_DIR",
        "FILA_LOCAL",
        "FILA_DATABASE_URL",
        "FILA_PUBLIC_ORIGIN",
        "FILA_TPV_CUOTAS_DIR",
        "FILA_N43_DIR",
        "FILA_EQUIPOS",
        "FILA_OCR",
        "FILA_OCR_LANG",
        "FILA_OCR_PAGES",
        "FILA_RELAY_KEY",
        "FILA_APPLE_UPDATE_ORGS",
        "FILA_APPLE_TYPE",
        "FILA_PUSH_ORGS",
        "FILA_GOOGLE_CLASS",
        "FILA_GOOGLE_ISSUER",
        "FILA_GOOGLE_NOTIFY_ORGS",
        "FILA_GOOGLE_UPDATE_ORGS",
        "FILA_PUSH_PUBLIC",
        "FILA_RESEND_SENDERS",
        "FILA_TWILIO_ROUTES",
        "FILA_ACCESS_RESEND_KEY",
        "FILA_ACCESS_FROM",
        "FILA_SIGNIN_GOOGLE_CLIENT",
        "FILA_SIGNIN_GOOGLE_SECRET",
        "FILA_SIGNIN_APPLE_CLIENT",
        "FILA_SIGNIN_APPLE_TEAM",
        "FILA_SIGNIN_APPLE_KEY_ID",
        "FILA_SIGNIN_APPLE_KEY_FILE",
        "FILA_INVITATION_SENDERS",
      ].includes(key)
    )
      delete api[key];
  }
  api.FILA_MAINTENANCE_FILE = "/etc/fila-mantenimiento";
  if (api.FILA_GOOGLE_UPDATE_ORGS)
    api.FILA_GOOGLE_BRIDGE = randomBytes(32).toString("base64url");
  if (api.FILA_APPLE_UPDATE_ORGS)
    api.FILA_APPLE_BRIDGE = randomBytes(32).toString("base64url");
  if (!stopping) service("la API", "fila-api", [], api);
  await ready(4275);
  const env = {
    ...process.env,
    FILA_APPLE_BRIDGE: api.FILA_APPLE_BRIDGE,
    FILA_GOOGLE_BRIDGE: api.FILA_GOOGLE_BRIDGE,
    PORT: "3275",
    HOSTNAME: host,
    NODE_ENV: "production",
    NEXT_TELEMETRY_DISABLED: "1",
  };
  for (const key of Object.keys(env)) {
    if (
      key.startsWith("FILA_") &&
      key !== "FILA_PUBLIC_ORIGIN" &&
      !key.startsWith("FILA_APPLE_") &&
      !key.startsWith("FILA_GOOGLE_")
    )
      delete env[key];
  }
  if (!stopping)
    service("la web", "node", [join(root, "web", "server.js")], env);
  await ready(3275);
  if (!stopping)
    console.log(
      "\nFilà · Producción · " +
        (process.env.FILA_PUBLIC_ORIGIN ||
          "Primer acceso privado en http://localhost:3275") +
        "\nDatos en " +
        data +
        "\nPulsa Ctrl+C para salir.\n",
    );
} catch (e) {
  if (!stopping) {
    console.error(e.message);
    stop(1);
  }
}
