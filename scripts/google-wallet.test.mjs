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
