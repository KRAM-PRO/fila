// Server only. Only report objects may be sent to a platform administrator.
// The issuer material stays in the process that signs the pass.
import { X509Certificate, createPrivateKey } from "node:crypto";
import { constants } from "node:fs";
import { access, open, stat } from "node:fs/promises";
import { delimiter, isAbsolute, join } from "node:path";

const report = (state, detail, dates = []) => ({ state, detail, dates });
const invalid = (detail, dates) => ({
  report: report("invalid", detail, dates),
});

async function readIssuerFile(path, secret = false) {
  if (!isAbsolute(path)) throw Error("path");
  const file = await open(path, constants.O_RDONLY | constants.O_NONBLOCK);
  try {
    const meta = await file.stat();
    if (!meta.isFile() || !meta.size || meta.size > 256 * 1024)
      throw Error("file");
    if (secret && process.platform !== "win32" && (meta.mode & 0o027) !== 0)
      throw Error("permissions");
    return await file.readFile("utf8");
  } finally {
    await file.close();
  }
}

async function executable(name) {
  for (const dir of (process.env.PATH || "").split(delimiter)) {
    if (!isAbsolute(dir)) continue;
    const path = join(dir, name);
    try {
      await access(path, constants.X_OK);
      if ((await stat(path)).isFile()) return true;
    } catch {
      /* Continue with the next directory. */
    }
  }
  return false;
}

async function certificate(path) {
  const pem = await readIssuerFile(path);
  if (pem.split("-----BEGIN CERTIFICATE-----").length !== 2) throw Error("pem");
  return new X509Certificate(pem);
}

export function certificateWindow(start, end, now) {
  if (!Number.isFinite(start) || !Number.isFinite(end) || start >= end)
    return "invalid";
  if (start > now) return "future";
  if (end <= now) return "expired";
  if (end - now <= 30 * 86400000) return "soon";
  return "valid";
}

function expiry(label, cert, now) {
  const start = Date.parse(cert.validFrom);
  const end = Date.parse(cert.validTo);
  return { label, start, end, state: certificateWindow(start, end, now) };
}

export async function appleIssuer(env = process.env) {
  const settings = {
    cert: env.FILA_APPLE_CERT,
    key: env.FILA_APPLE_KEY,
    wwdr: env.FILA_APPLE_WWDR,
    team: env.FILA_APPLE_TEAM,
    type: env.FILA_APPLE_TYPE,
  };
  if (!Object.values(settings).some(Boolean))
    return {
      report: report(
        "missing",
        "Configura el certificado Pass Type ID, su clave, el intermedio WWDR y los identificadores de Apple.",
      ),
    };
  if (!Object.values(settings).every(Boolean))
    return invalid(
      "Faltan datos de Apple. Revisa el certificado, la clave, el WWDR y los identificadores de equipo y de pase.",
    );
  const now = Date.now();
  const dates = [];
  let hint =
    "Usa un único certificado Pass Type ID de Apple en formato PEM. Revisa la ruta y los permisos. Reserva el archivo fullchain.pem de Let’s Encrypt para HTTPS.";
  try {
    const leaf = await certificate(settings.cert);
    const subject = leaf.toLegacyObject().subject;
    if (
      leaf.ca ||
      typeof subject?.UID !== "string" ||
      !subject.UID.startsWith("pass.") ||
      typeof subject.CN !== "string" ||
      !subject.CN.startsWith("Pass Type ID:")
    )
      return invalid(
        "Se necesita un certificado Pass Type ID de Apple. El de Let’s Encrypt sirve para el HTTPS de la web.",
      );
    dates.push(expiry("Pass Type ID", leaf, now));
    if (subject.UID !== settings.type || subject.OU !== settings.team)
      return invalid(
        "El tipo de pase o el equipo de Apple no coinciden con el certificado. Revisa FILA_APPLE_TYPE y FILA_APPLE_TEAM.",
        dates,
      );
    hint =
      "Revisa la ruta y los permisos del intermedio WWDR. Usa un único certificado en formato PEM.";
    const wwdr = await certificate(settings.wwdr);
    hint =
      "El certificado de pase no corresponde al intermedio indicado. Descarga el WWDR adecuado desde Apple.";
    const ca = wwdr.toLegacyObject().subject;
    if (
      !wwdr.ca ||
      ca?.CN !==
        "Apple Worldwide Developer Relations Certification Authority" ||
      ca.O !== "Apple Inc." ||
      !leaf.checkIssued(wwdr) ||
      !leaf.verify(wwdr.publicKey)
    )
      return invalid(hint, dates);
    dates.push(expiry("WWDR", wwdr, now));
    const problem = dates.find(
      (d) => d.state !== "valid" && d.state !== "soon",
    );
    if (problem)
      return invalid(
        problem.state === "future"
          ? "El certificado aún no es válido. Revisa la fecha de inicio y el reloj del servidor."
          : "Revisa la vigencia del certificado " +
              problem.label +
              " y sustituye los archivos caducados.",
        dates,
      );
    hint =
      "Revisa la ruta, los permisos y la contraseña de la clave privada de Apple.";
    const key = createPrivateKey({
      key: await readIssuerFile(settings.key, true),
      format: "pem",
      passphrase: env.FILA_APPLE_PASSWORD || "",
    });
    if (!leaf.checkPrivateKey(key))
      return invalid(
        "La clave privada no corresponde al certificado Pass Type ID.",
        dates,
      );
    if (!(await executable("openssl")) || !(await executable("zip")))
      return invalid(
        "Instala openssl y zip y habilita su uso para el servicio de Filà.",
        dates,
      );
    const soon = dates.some((d) => d.state === "soon");
    return {
      report: report(
        soon ? "soon" : "ready",
        soon
          ? "Quedan 30 días o menos. Renueva el certificado indicado antes de que caduque."
          : "El pase, el equipo y la clave coinciden. El WWDR indicado firma el certificado.",
        dates,
      ),
      settings: { ...settings, password: env.FILA_APPLE_PASSWORD },
    };
  } catch {
    return invalid(hint, dates);
  }
}

export async function googleIssuer(env = process.env) {
  const {
    FILA_GOOGLE_KEY_FILE: path,
    FILA_GOOGLE_ISSUER: issuer,
    FILA_GOOGLE_CLASS: className,
  } = env;
  if (!path && !issuer && !className)
    return {
      report: report(
        "missing",
        "Configura una cuenta de servicio autorizada, el número del emisor y la clase de pase.",
      ),
    };
  if (
    !path ||
    !/^\d+$/.test(issuer || "") ||
    !/^[a-zA-Z0-9._-]+$/.test(className || "") ||
    className.startsWith(issuer + ".")
  )
    return invalid(
      "Revisa el archivo JSON, el número de emisor y el sufijo de la clase. Omite el prefijo del emisor en FILA_GOOGLE_CLASS.",
    );
  try {
    const data = JSON.parse(await readIssuerFile(path, true));
    if (
      data.type !== "service_account" ||
      typeof data.client_email !== "string" ||
      !/^[^@\s]+@[^@\s]+$/.test(data.client_email) ||
      typeof data.private_key !== "string"
    )
      return invalid(
        "El JSON debe corresponder a una cuenta de servicio de Google con clave privada.",
      );
    const key = createPrivateKey(data.private_key);
    if (key.asymmetricKeyType !== "rsa")
      return invalid("La cuenta de servicio necesita una clave RSA.");
    return {
      report: report(
        "ready",
        "Se puede leer la clave de la cuenta de servicio. Confirma los permisos y la clase en Google Wallet.",
      ),
      settings: {
        issuer,
        className,
        credential: { client_email: data.client_email, private_key: key },
      },
    };
  } catch {
    return invalid(
      "Revisa la ruta, los permisos y el contenido del JSON de la cuenta de servicio de Google.",
    );
  }
}

export async function issuerStatus(env = process.env) {
  const [apple, google] = await Promise.all([
    appleIssuer(env),
    googleIssuer(env),
  ]);
  return { apple: apple.report, google: google.report };
}
