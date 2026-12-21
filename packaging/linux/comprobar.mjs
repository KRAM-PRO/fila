import { access, open, readFile } from "node:fs/promises";
import { constants } from "node:fs";
import { join } from "node:path";
const base = import.meta.dirname;
if (process.platform !== "linux" || process.arch !== "x64")
  throw Error("Se requiere Linux x86-64.");
for (const file of ["fila-api", "fila-device"]) {
  const path = join(base, "bin", file);
  await access(path, constants.X_OK);
  const handle = await open(path, "r");
  const head = Buffer.alloc(20);
  await handle.read(head, 0, 20, 0);
  await handle.close();
  if (
    head.readUInt32BE(0) !== 0x7f454c46 ||
    head[4] !== 2 ||
    head.readUInt16LE(18) !== 62
  )
    throw Error("El archivo " + file + " no corresponde a Linux x86-64.");
}
for (const file of [
  "web/server.js",
  "web/.next/BUILD_ID",
  "web/public/fila.svg",
  "LICENSE",
  "linux.md",
  "produccion.md",
  "bancos.md",
  "desplegar.py",
  "fila.service",
  "nginx.conf",
  "canales.mjs",
  "twilio.mjs",
  "google-wallet.mjs",
  "apple-wallet.mjs",
  "push/driver.mjs",
  "push/generate.mjs",
  "fila-canales.service",
  "fila-canales.timer",
  "fila-equipo@.service",
  "Dependencias.txt",
])
  await access(join(base, file));
const version = await readFile(join(base, "VERSION"), "utf8");
console.log(
  "Filà " +
    version.trim() +
    " · Linux x86-64 · Node " +
    process.version +
    " · Servidor, web y terminal disponibles.",
);
