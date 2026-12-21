import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { exchange } from "./google-wallet.mjs";
const card = "local-card";
const key = createHash("sha256").update(card).digest("base64url");
const object = {
  id: "123.fila_" + key,
  classId: "123.main",
  barcode: { value: card },
  state: "ACTIVE",
  hasUsers: true,
};
const config = () => ({
  issuer: "123",
  classId: object.classId,
  access: "fixture",
  expires: 4102444800,
});
const job = {
  driver: "google_wallet",
  id: "e112a087-674d-445e-901e-125f162cb636",
  object_id: object.id,
  class_id: object.classId,
  title: "Carnet",
  body: "Puertas abiertas",
  attempt: 1,
};
const response = (data) => ({ ok: true, json: async () => data });
test("Se comprueba el objeto y se solicita aviso sin enviar el QR", async () => {
  let post;
  const r = await exchange(job, config(), async (url, params) => {
    if (!params.method) return response(object);
    post = { url, ...params };
    return response({
      resource: { ...object, messages: [JSON.parse(params.body).message] },
    });
  });
  assert.equal(r.accepted, true);
  assert.equal(post.method, "POST");
  assert.equal(post.redirect, "error");
  assert.equal(
    post.url,
    "https://walletobjects.googleapis.com/walletobjects/v1/genericObject/" +
      object.id +
      "/addMessage",
  );
  assert.deepEqual(JSON.parse(post.body), {
    message: {
      id: "fila_" + job.id,
      header: job.title,
      body: job.body,
      messageType: "TEXT_AND_NOTIFY",
    },
  });
});
test("No se publica en carnets sin usuarios, ajenos o completos", async () => {
  let writes = 0;
  for (const partial of [
    { hasUsers: false },
    { classId: "123.other" },
    { state: "INACTIVE" },
    { barcode: { value: "another" } },
    { messages: Array(10).fill({}) },
  ]) {
    const r = await exchange(job, config(), async (_, req) => {
      if (req.method) writes++;
      return response({ ...object, ...partial });
    });
    assert.ok(["inactive", "full"].includes(r.issue));
  }
  assert.equal(writes, 0);
});
test("Una respuesta perdida después del POST se remite a revisión", async () => {
  let n = 0;
  const r = await exchange(job, config(), async (_, req) => {
    if (!req.method) return response(object);
    n++;
    throw Error("Fallo de red");
  });
  assert.equal(n, 1);
  assert.equal(r.issue, "unknown");
});
test("Un mensaje ya presente no se duplica", async () => {
  let count = 0;
  const r = await exchange(job, config(), async () => {
    count++;
    return response({
      ...object,
      messages: [{ id: "fila_" + job.id, header: job.title, body: job.body }],
    });
  });
  assert.equal(count, 1);
  assert.equal(r.accepted, true);
});

import { synchronize } from "./google-wallet.mjs";
const passId = "e112a087-674d-445e-901e-125f162cb636";
const current = { ...object, id: "123.fila_live_" + passId };
const sync = {
  driver: "google_sync",
  id: passId,
  reference: "lease",
  object_id: current.id,
  class_id: current.classId,
  qr_hash: key,
  retire: false,
  fields: {
    points: 20,
    club: "Cábila",
    name: "Socia",
    number: 3,
    year: 2027,
    accent: "#126653",
  },
  attempt: 1,
};
test("La actualización solo toca el contenido de Filà, sin sobrescribir mensajes ni QR", async () => {
  let received;
  const r = await synchronize(sync, config(), async (url, params) => {
    if (!params.method) return response(current);
    received = params;
    return response({ ...current, ...JSON.parse(params.body) });
  });
  assert.ok(r.accepted);
  assert.equal(received.method, "PATCH");
  const patch = JSON.parse(received.body);
  assert.equal(patch.header.defaultValue.value, "20 puntos");
  assert.equal(patch.barcode, undefined);
  assert.equal(patch.messages, undefined);
  assert.equal(patch.state, undefined);
  let writes = 0;
  const repeated = await synchronize(sync, config(), async (_, req) => {
    if (req.method) writes++;
    return response({ ...current, ...patch });
  });
  assert.ok(repeated.accepted);
  assert.equal(writes, 0);
});
test("Solo el firmante puede crear objetos y la clase y el QR deben coincidir", async () => {
  let writes = 0;
  for (const obj of [
    { ...current, classId: "123.different" },
    { ...current, barcode: { value: "another" } },
    { ...current, state: "INACTIVE" },
    null,
  ]) {
    const ack = await synchronize(sync, config(), async (_, req) => {
      if (req.method) writes++;
      return obj ? response(obj) : { ok: false, status: 404 };
    });
    assert.ok(["missing", "mismatch", "inactive"].includes(ack.issue));
  }
  assert.equal(writes, 0);
});
test("La baja sustituye el QR por texto y no usa datos del siguiente carnet", async () => {
  let patch;
  const ack = await synchronize(
    { ...sync, retire: true, fields: null },
    config(),
    async (_, req) => {
      if (!req.method) return response(current);
      patch = JSON.parse(req.body);
      return response({ ...current, ...patch });
    },
  );
  assert.equal(ack.accepted, true);
  assert.equal(patch.state, "INACTIVE");
  assert.equal(patch.barcode.type, "TEXT_ONLY");
  assert.doesNotMatch(JSON.stringify(patch), /local-card|Socia|20 puntos/);
});
