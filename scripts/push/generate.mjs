import webPush from "web-push";
import { writeFileSync } from "node:fs";
import { isAbsolute } from "node:path";
const file = process.argv[2];
if (!file || !isAbsolute(file) || process.argv.length !== 3)
  throw Error(
    "Indica la ruta absoluta de un archivo nuevo de claves Web Push.",
  );
const keys = webPush.generateVAPIDKeys();
try {
  writeFileSync(file, JSON.stringify(keys) + "\n", { flag: "wx", mode: 0o600 });
} catch {
  throw Error(
    "No se pudo crear el archivo privado. Usa una carpeta con permisos y un nombre que no exista.",
  );
}
// Only the public key belongs in the shared environment.
console.log("FILA_PUSH_PUBLIC=" + keys.publicKey);
