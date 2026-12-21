import { createHash, sign } from "node:crypto";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
const exec = promisify(execFile);
const serialize = (value) =>
  Buffer.from(JSON.stringify(value)).toString("base64url");
const localized = (value) => ({ defaultValue: { language: "es", value } });
export function google(card, credentials, issuer, className, origin) {
  if (!/^\d+$/.test(issuer) || !/^[a-zA-Z0-9._-]+$/.test(className))
    throw Error("issuer");
  const object = {
    id: issuer + ".fila_" + card.serial,
    classId: issuer + "." + className,
    state: "ACTIVE",
    hexBackgroundColor: card.accent,
    cardTitle: localized(card.club),
    header: localized(card.name),
    subheader: localized(
      (card.title ? card.title + " · " : "") + "Socio #" + card.number,
    ),
    barcode: { type: "QR_CODE", value: card.pass },
  };
  return saveLink(object, credentials, origin);
}
export function googleReference(id, settings, origin) {
  if (
    !/^\d+\.fila_live_[0-9a-f-]{36}$/.test(id) ||
    !id.startsWith(settings.issuer + ".")
  )
    throw Error("issuer");
  return saveLink({ id }, settings.credential, origin);
}
function saveLink(object, credentials, origin) {
  const claims = {
    iss: credentials.client_email,
    aud: "google",
    typ: "savetowallet",
    iat: Math.floor(Date.now() / 1000),
    origins: [origin],
    payload: { genericObjects: [object] },
  };
  const data =
    serialize({ alg: "RS256", typ: "JWT" }) + "." + serialize(claims);
  return (
    "https://pay.google.com/gp/v/save/" +
    data +
    "." +
    sign("RSA-SHA256", Buffer.from(data), credentials.private_key).toString(
      "base64url",
    )
  );
}
// Both Wallet issuers receive the same background. Apple also needs explicit ink.
function appleColours(hex) {
  const bg = /^#[0-9a-f]{6}$/i.test(hex) ? hex : "#0c483c";
  const rgb = [1, 3, 5].map((i) => parseInt(bg.slice(i, i + 2), 16));
  const [r, g, b] = rgb
    .map((n) => n / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  const ink =
    0.2126 * r + 0.7152 * g + 0.0722 * b > 0.179
      ? "rgb(0, 0, 0)"
      : "rgb(255, 255, 255)";
  return {
    backgroundColor: "rgb(" + rgb.join(", ") + ")",
    foregroundColor: ink,
    labelColor: ink,
  };
}
export function applePayload(card, settings) {
  const pass = {
    formatVersion: 1,
    passTypeIdentifier: settings.type,
    teamIdentifier: settings.team,
    serialNumber: card.serial,
    organizationName: card.club,
    description: card.title
      ? card.title + " · " + card.club
      : "Carnet de " + card.club,
    logoText: card.club,
    ...appleColours(card.accent),
    generic: {
      primaryFields: [
        { key: "name", label: card.title || "SOCIO", value: card.name },
      ],
      secondaryFields: [
        { key: "number", label: "NÚMERO", value: String(card.number) },
      ],
    },
    barcodes: [
      {
        format: "PKBarcodeFormatQR",
        message: card.pass,
        messageEncoding: "iso-8859-1",
      },
    ],
  };
  if (card.authentication) {
    if (
      card.type !== settings.type ||
      !/^https:\/\/[^/]+\/apple-wallet$/.test(card.service) ||
      !/^[a-zA-Z0-9_-]{43}$/.test(card.authentication)
    )
      throw Error("issuer");
    pass.webServiceURL = card.service;
    pass.authenticationToken = card.authentication;
    pass.sharingProhibited = true;
    if (card.voided) {
      pass.voided = true;
      delete pass.barcodes;
      pass.generic = {
        primaryFields: [
          { key: "name", label: "ESTADO", value: "Carnet inactivo" },
        ],
      };
    } else {
      pass.generic.secondaryFields.push({
        key: "points",
        label: "PUNTOS",
        value: String(card.points),
      });
      pass.generic.backFields = [
        {
          key: "notice",
          label: "Último aviso de la cábila",
          value: card.notice
            ? card.notice.title + "\n" + card.notice.body
            : "Sin avisos",
          ...(card.notice ? { changeMessage: "%@" } : {}),
        },
        { key: "season", label: "Temporada", value: String(card.year) },
        {
          key: "info",
          label: "Saldo",
          value:
            "Puede tardar en actualizarse. Consulta el saldo actual y las condiciones de uso en Filà.",
        },
      ];
    }
  }
  return pass;
}
export async function apple(card, icons, settings) {
  const dir = await mkdtemp(join(tmpdir(), "fila-pass-"));
  try {
    const pass = applePayload(card, settings);
    const files = {
      "pass.json": Buffer.from(JSON.stringify(pass)),
      "icon.png": icons[0],
      "icon@2x.png": icons[1],
      "icon@3x.png": icons[2],
    };
    const manifest = {};
    for (const [name, bytes] of Object.entries(files)) {
      await writeFile(join(dir, name), bytes, { mode: 0o600 });
      manifest[name] = createHash("sha1").update(bytes).digest("hex");
    }
    await writeFile(join(dir, "manifest.json"), JSON.stringify(manifest), {
      mode: 0o600,
    });
    const opts = {
      cwd: dir,
      timeout: 10000,
      env: { PATH: process.env.PATH, FILA_PASSWORD: settings.password || "" },
    };
    await exec(
      "openssl",
      [
        "smime",
        "-binary",
        "-sign",
        "-in",
        "manifest.json",
        "-out",
        "signature",
        "-outform",
        "DER",
        "-signer",
        settings.cert,
        "-inkey",
        settings.key,
        "-passin",
        "env:FILA_PASSWORD",
        "-certfile",
        settings.wwdr,
        "-md",
        "sha256",
      ],
      opts,
    );
    await exec(
      "zip",
      [
        "-q",
        "-X",
        "pass.pkpass",
        ...Object.keys(files),
        "manifest.json",
        "signature",
      ],
      { cwd: dir, timeout: 10000, env: { PATH: process.env.PATH } },
    );
    return await readFile(join(dir, "pass.pkpass"));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}
