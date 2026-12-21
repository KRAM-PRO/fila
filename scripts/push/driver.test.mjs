import test from "node:test";
import assert from "node:assert/strict";
import { exchange, allowedEndpoint } from "./driver.mjs";
const id = "1473f224-32ef-4932-afa1-43708664b688";
const message = {
  id,
  driver: "web_push",
  attempt: 1,
  ttl: 3600,
  payload: { tag: id, org: "fiesta" },
  subscription: { endpoint: "https://fcm.googleapis.com/wp/browser-token" },
};
test("La ruta utiliza el tema estable y conserva el aviso privado", async () => {
  let request;
  const result = await exchange(message, {}, async (sub, body, options) => {
    request = { sub, body, options };
  });
  assert.equal(result.accepted, true);
  assert.deepEqual(JSON.parse(request.body), { tag: id, org: "fiesta" });
  assert.equal(request.options.topic, id.replaceAll("-", ""));
  assert.equal(request.options.TTL, 3600);
  assert.equal(request.options.contentEncoding, "aes128gcm");
});
test("Solo se admiten direcciones de servicios de notificación", async () => {
  let sent = false;
  for (const endpoint of [
    "https://example.invalid/wp/other",
    "https://web.push.apple.com.example.invalid/device",
    "https://fcm.googleapis.com/elsewhere/message",
  ]) {
    assert.equal(allowedEndpoint(endpoint), false);
    const result = await exchange(
      { ...message, subscription: { endpoint } },
      {},
      async () => {
        sent = true;
      },
    );
    assert.equal(result.issue, "invalid");
  }
  assert.equal(sent, false);
});
test("Las suscripciones retiradas son distintas de las respuestas temporales", async () => {
  for (const [statusCode, issue] of [
    [404, "gone"],
    [410, "gone"],
    [429, "limited"],
    [503, "service"],
    [403, "configuration"],
  ]) {
    const result = await exchange(message, {}, async () => {
      throw { statusCode, headers: { "retry-after": "80" } };
    });
    assert.equal(result.issue, issue);
    if (statusCode === 429) assert.equal(result.pause, 80);
  }
});
