import test from "node:test";
import assert from "node:assert/strict";
import { credentials, exchange } from "./twilio.mjs";

const account = "AC" + "1".repeat(32);
const reference = "SM" + "3".repeat(32);
const keys = credentials(
  JSON.stringify({
    [account]: { key: "SK" + "2".repeat(32), secret: "a".repeat(32) },
  }),
);
const queued = {
  driver: "twilio",
  id: "job",
  attempt: 1,
  account,
  payload: {
    From: "+15555550101",
    To: "+15555550102",
    Body: "Turno\nA las cinco",
  },
};
const reply = (status) =>
  Response.json({
    status,
    account_sid: account,
    sid: reference,
    body: "private",
  });

test("El SMS usa un formulario con un solo destino y el acuse omite datos privados", async () => {
  let wire;
  const result = await exchange(queued, keys, async (url, options) => {
    wire = { url, ...options };
    return reply("queued");
  });
  assert.equal(
    wire.url,
    "https://api.twilio.com/2010-04-01/Accounts/" + account + "/Messages.json",
  );
  assert.equal(wire.method, "POST");
  assert.equal(wire.redirect, "error");
  assert.deepEqual(Object.fromEntries(wire.body), queued.payload);
  assert.deepEqual(result, {
    driver: "twilio",
    id: "job",
    attempt: 1,
    reference,
    receipt: "queued",
  });
});
test("WhatsApp usa solo la plantilla y sus dos variables", async () => {
  const payload = {
    From: "whatsapp:+15555550101",
    To: "whatsapp:+15555550102",
    ContentSid: "HX" + "a".repeat(32),
    ContentVariables: JSON.stringify({ 1: "Turno", 2: "Mañana" }),
  };
  let fields;
  await exchange(
    { ...queued, payload: { ...payload, Body: "ignorar" } },
    keys,
    async (_, options) => {
      fields = Object.fromEntries(options.body);
      return reply("queued");
    },
  );
  assert.deepEqual(fields, payload);
});
test("El seguimiento consulta el SID y nunca vuelve a enviar el mensaje", async () => {
  let wire;
  const job = { ...queued, driver: "twilio_status", reference };
  const ack = await exchange(job, keys, async (url, options) => {
    wire = { url, ...options };
    return reply("delivered");
  });
  assert.equal(wire.method, "GET");
  assert.equal(wire.body, undefined);
  assert.ok(wire.url.endsWith("/Messages/" + reference + ".json"));
  assert.equal(ack.receipt, "delivered");
  const other = await exchange(job, keys, async () =>
    Response.json({
      status: "delivered",
      account_sid: account,
      sid: "SM" + "0".repeat(32),
    }),
  );
  assert.equal(other.issue, "unknown");
});
test("Un fallo ambiguo se notifica una vez y una cuenta sin clave no envía", async () => {
  let count = 0;
  const offline = async () => {
    count++;
    throw Error("Fallo");
  };
  assert.equal((await exchange(queued, keys, offline)).issue, "unknown");
  assert.equal(
    (await exchange(queued, new Map(), offline)).issue,
    "configuration",
  );
  assert.equal(count, 1);
});
