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
    subheader: localized("Socio #" + card.number),
    barcode: { type: "QR_CODE", value: card.pass },
  };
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
export async function apple(card, icons, settings) {
  const dir = await mkdtemp(join(tmpdir(), "fila-pass-"));
  try {
    const pass = {
      formatVersion: 1,
      passTypeIdentifier: settings.type,
      teamIdentifier: settings.team,
      serialNumber: card.serial,
      organizationName: card.club,
      description: "Carnet de " + card.club,
      logoText: card.club,
      backgroundColor: "rgb(12, 72, 60)",
      foregroundColor: "rgb(255, 255, 255)",
      labelColor: "rgb(211, 240, 233)",
      generic: {
        primaryFields: [{ key: "name", label: "SOCIO", value: card.name }],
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
