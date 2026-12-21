import test from "node:test";
import assert from "node:assert/strict";
import { generateKeyPairSync, verify, createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { apple, google } from "../lib/passes.mjs";

const card = {
  name: "Socia de prueba",
  number: 3,
  club: "Cábila de prueba",
  accent: "#136356",
  serial: "abc123",
  pass: "demo-fila",
};
test("Google Wallet · verifica localmente firma, clase y QR con una cuenta ficticia", () => {
  const { privateKey, publicKey } = generateKeyPairSync("rsa", {
    modulusLength: 2048,
  });
  const url = google(
    card,
    { client_email: "prueba@example.invalid", private_key: privateKey },
    "123",
    "test",
    "localhost",
  );
  const [header, data, sig] = url.split("/").at(-1).split(".");
  assert.ok(
    verify(
      "RSA-SHA256",
      Buffer.from(header + "." + data),
      publicKey,
      Buffer.from(sig, "base64url"),
    ),
  );
  const [obj] = JSON.parse(Buffer.from(data, "base64url").toString()).payload
    .genericObjects;
  assert.equal(obj.classId, "123.test");
  assert.equal(obj.barcode.value, card.pass);
});
test("Apple Wallet · verifica archivo, manifiesto, firma separada y QR con certificados de prueba", async () => {
  const dir = mkdtempSync(join(tmpdir(), "fila-test-"));
  const file = (s) => join(dir, s);
  const run = (cmd, args) =>
    execFileSync(cmd, args, { cwd: dir, stdio: "pipe" });
  try {
    for (const name of ["intermediate", "signer"])
      run("openssl", [
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-x509",
        "-days",
        "1",
        "-subj",
        "/CN=" + name,
        "-keyout",
        name + ".key",
        "-out",
        name + ".pem",
      ]);
    const icon = Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Wl2eCcAAAAASUVORK5CYII=",
      "base64",
    );
    const bytes = await apple(card, [icon, icon, icon], {
      type: "pass.test.fila",
      team: "DEMO",
      cert: file("signer.pem"),
      key: file("signer.key"),
      wwdr: file("intermediate.pem"),
    });
    writeFileSync(file("test.pkpass"), bytes);
    run("unzip", ["-q", "test.pkpass"]);
    const verified = run("openssl", [
      "smime",
      "-verify",
      "-binary",
      "-inform",
      "DER",
      "-in",
      "signature",
      "-content",
      "manifest.json",
      "-CAfile",
      "signer.pem",
    ]);
    const manifest = JSON.parse(verified.toString());
    assert.equal(Object.keys(manifest).length, 4);
    for (const [name, value] of Object.entries(manifest))
      assert.equal(
        value,
        createHash("sha1")
          .update(readFileSync(file(name)))
          .digest("hex"),
      );
    assert.equal(
      JSON.parse(readFileSync(file("pass.json"))).barcodes[0].message,
      card.pass,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

import { googleReference } from "../lib/passes.mjs";
test("El enlace de un pase precreado solo incluye el identificador de Google", () => {
  const { privateKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
  const settings = {
    issuer: "123",
    credential: {
      client_email: "issuer@example.invalid",
      private_key: privateKey,
    },
  };
  const id = "123.fila_live_e112a087-674d-445e-901e-125f162cb636";
  const url = googleReference(id, settings, "example.invalid");
  const payload = JSON.parse(
    Buffer.from(url.split("/").at(-1).split(".")[1], "base64url"),
  ).payload;
  assert.deepEqual(payload, { genericObjects: [{ id }] });
  assert.throws(() =>
    googleReference(id.replace("123.", "456."), settings, "example.invalid"),
  );
});
