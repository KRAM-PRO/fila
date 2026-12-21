import test from "node:test";
import assert from "node:assert/strict";
import { applePayload } from "../lib/passes.mjs";
import { outcome } from "../../scripts/apple-wallet.mjs";
const issuer = { type: "pass.es.example", team: "EXAMPLE" };
const card = {
  name: "Socia",
  club: "Fiesta",
  number: 3,
  serial: "opaque",
  pass: "fixed-qr",
  year: 2027,
  points: 21,
};
const enrolled = {
  ...card,
  service: "https://fila.example.org/apple-wallet",
  type: issuer.type,
  authentication: "a".repeat(43),
};
test("El pase estático y el actualizable usan permisos distintos", () => {
  const plain = applePayload(card, issuer);
  assert.equal(plain.webServiceURL, undefined);
  assert.equal(plain.authenticationToken, undefined);
  const pass = applePayload(
    {
      ...enrolled,
      notice: { title: "Cambio de horario", body: "Abrimos a las 19 h" },
    },
    issuer,
  );
  assert.equal(pass.authenticationToken, enrolled.authentication);
  assert.equal(
    pass.generic.secondaryFields.find((f) => f.key === "points").value,
    "21",
  );
  assert.equal(pass.generic.backFields[0].changeMessage, "%@");
  assert.throws(() =>
    applePayload(
      { ...enrolled, service: "http://example.org/apple-wallet" },
      issuer,
    ),
  );
  assert.throws(() =>
    applePayload(enrolled, { ...issuer, type: "pass.es.other" }),
  );
});
test("Un pase inactivo no muestra QR, saldo, nombre ni avisos", () => {
  const pass = applePayload(
    { ...enrolled, voided: true, notice: { title: "Privado", body: "Aviso" } },
    issuer,
  );
  assert.equal(pass.voided, true);
  assert.equal(pass.serialNumber, enrolled.serial);
  assert.equal(pass.barcodes, undefined);
  assert.equal(pass.generic.backFields, undefined);
  assert.equal(pass.generic.secondaryFields, undefined);
  assert.doesNotMatch(JSON.stringify(pass), /Socia|fixed-qr|Privado/);
});
test("APNs diferencia aceptación, baja, credenciales incorrectas y reintentos", () => {
  assert.ok(outcome(200, "", 1).accepted);
  assert.equal(outcome(410, "Unregistered", 1).issue, "gone");
  assert.equal(
    outcome(400, "DeviceTokenNotForTopic", 1).issue,
    "configuration",
  );
  assert.equal(outcome(503, "ServiceUnavailable", 1).issue, "service");
});
