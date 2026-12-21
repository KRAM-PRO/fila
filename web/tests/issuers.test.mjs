import test from "node:test";
import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { rootCertificates } from "node:tls";
import { certificateWindow, issuerStatus } from "../lib/issuers.mjs";
import { passHeaders } from "../lib/pass-request.mjs";

test("Wallet · avisos a 30 días y bloqueo al caducar", () => {
  const day = 86400000;
  assert.equal(certificateWindow(1, 32 * day, day), "valid");
  assert.equal(certificateWindow(1, 31 * day, day), "soon");
  assert.equal(certificateWindow(1, day, day), "expired");
  assert.equal(certificateWindow(day + 1, 32 * day, day), "future");
  assert.equal(certificateWindow(1, NaN, day), "invalid");
});

test("Wallet · el informe exige el origen configurado y la cabecera de la aplicación", () => {
  const origin = "https://fila.example";
  const request = (o, client = "web", site = "same-origin") => ({
    headers: new Headers({
      origin: o,
      "x-fila-client": client,
      "sec-fetch-site": site,
      cookie: "fila_session=example",
    }),
  });
  assert.equal(passHeaders(request("http://localhost:3275"), origin), null);
  assert.equal(passHeaders(request(origin, "other"), origin), null);
  assert.equal(passHeaders(request(origin, "web", "cross-site"), origin), null);
  assert.equal(
    passHeaders(request(origin), origin).cookie,
    "fila_session=example",
  );
});

test("Wallet · distingue instalación sin emisores y configuración parcial", async () => {
  const empty = await issuerStatus({});
  assert.equal(empty.google.state, "missing");
  assert.equal(empty.apple.state, "missing");
  const partial = await issuerStatus({
    FILA_APPLE_CERT: "/secret/cert",
    FILA_GOOGLE_ISSUER: "123",
  });
  assert.equal(partial.google.state, "invalid");
  assert.equal(partial.apple.state, "invalid");
  assert.doesNotMatch(JSON.stringify(partial), /secret/);
});

test("Wallet · rechaza una CA web como pase y oculta los datos de la cuenta de servicio", async () => {
  const dir = await mkdtemp(join(tmpdir(), "fila-wallet-"));
  try {
    const cert = join(dir, "tls.pem");
    const file = join(dir, "cred.json");
    await writeFile(cert, rootCertificates[0], { mode: 0o600 });
    const { privateKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
    await writeFile(
      file,
      JSON.stringify({
        type: "service_account",
        client_email: "service@example.invalid",
        private_key: privateKey.export({ format: "pem", type: "pkcs8" }),
      }),
      { mode: 0o600 },
    );
    const env = {
      FILA_APPLE_CERT: cert,
      FILA_APPLE_WWDR: cert,
      FILA_APPLE_KEY: file,
      FILA_APPLE_PASSWORD: "hidden-password",
      FILA_APPLE_TYPE: "pass.example",
      FILA_APPLE_TEAM: "example",
      FILA_GOOGLE_KEY_FILE: file,
      FILA_GOOGLE_ISSUER: "123",
      FILA_GOOGLE_CLASS: "member",
    };
    const summary = await issuerStatus(env);
    assert.equal(summary.apple.state, "invalid");
    assert.match(summary.apple.detail, /Let’s Encrypt/);
    assert.equal(summary.google.state, "ready");
    assert.doesNotMatch(
      JSON.stringify(summary),
      /example|hidden-password|fila-wallet-|PRIVATE KEY|credential|settings/,
    );
    const wrong = await issuerStatus({
      ...env,
      FILA_GOOGLE_CLASS: "123.member",
    });
    assert.equal(wrong.google.state, "invalid");
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
