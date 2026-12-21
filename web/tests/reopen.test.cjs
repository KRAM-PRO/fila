const test = require("node:test");
const assert = require("node:assert/strict");
const {
  seal,
  unlock,
  storageKey,
  prefixFor,
  live,
  forgetStation,
} = require("../.next/checks/sin-red/storage.js");
const {
  saveDraft,
  queue,
  fingerprint,
  reconcile,
} = require("../.next/checks/offline-queue.js");
function fixture() {
  const profile = {};
  for (const [key, value] of Object.entries({
    getItem: (k) => profile[k] ?? null,
    setItem: (k, v) => {
      profile[k] = String(v);
    },
    removeItem: (k) => {
      delete profile[k];
    },
  }))
    Object.defineProperty(profile, key, { value });
  const now = Math.floor(Date.now() / 1000);
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: profile,
  });
  globalThis.location = { origin: "https://fila.example.invalid" };
  globalThis.window = new EventTarget();
  profile.setItem("fila-device", "board");
  return {
    version: 1,
    org: "lluna",
    yr: 2030,
    site: "main",
    meeting: "",
    device: "board",
    me: "bar",
    issued: now,
    expires: now + 60,
    rule: { mode: "reserve", cap: 5 },
    items: [{ id: "agua", cost: 1, label: "Agua", stock: 3 }],
  };
}
test("La copia caduca con el turno y solo vale en el navegador de origen", () => {
  const view = fixture();
  assert.equal(live(view, view.issued, "board"), true);
  assert.equal(live(view, view.issued, "other"), false);
  assert.equal(live(view, view.expires, "board"), false);
  assert.equal(
    live({ ...view, expires: view.issued + 14401 }, view.issued, "board"),
    false,
  );
  assert.equal(
    live({ ...view, rule: { mode: "block", cap: 1 } }, view.issued, "board"),
    false,
  );
});
test("La carta requiere clave local y retirarla conserva la cola", async () => {
  const view = fixture();
  const secret = "clave de ejemplo para el turno";
  const envelope = await seal(view, secret);
  const raw = JSON.stringify(envelope);
  assert.equal(raw.includes(secret), false);
  assert.equal(raw.includes("Agua"), false);
  localStorage.setItem(storageKey, raw);
  assert.deepEqual(await unlock(envelope, secret), view);
  await assert.rejects(unlock(envelope, "otra frase de ejemplo"));
  const k = prefixFor(view) + "abc";
  localStorage.setItem(k, "pending");
  forgetStation();
  assert.equal(localStorage.getItem(storageKey), null);
  assert.equal(localStorage.getItem(k), "pending");
});
test("Una reserva preparada usa la huella de admisión y entrega la prueba de canje solo a la cola", async () => {
  const v = fixture(),
    prefix = prefixFor(v);
  const pass = "codigo-de-ejemplo",
    nonce = "v1";
  const token = await fingerprint("fila-eligible:" + nonce + ":" + pass);
  const hold = {
    id: "r1",
    site: v.site,
    device: v.device,
    operator: v.me,
    meeting: "",
    points: 3,
    fingerprint: token,
  };
  const draft = {
    prefix,
    device: v.device,
    site: v.site,
    meeting: "",
    cart: { agua: 1 },
    pass,
    points: 1,
    prices: { agua: 1 },
    available: { agua: 3 },
    prepared: () => {},
    scope: {
      me: v.me,
      holds: [hold],
      eligibility: { nonce, valid: [token] },
      used: [],
      rules: { "": v.rule },
      allowed: ["agua"],
      sites: { "": ["main"] },
    },
  };
  await assert.rejects(saveDraft({ ...draft, pass: "otro-carnet" }));
  const saved = await saveDraft(draft);
  assert.equal(saved.hold, "r1");
  assert.equal(saved.fingerprint, await fingerprint(pass));
  assert.equal(JSON.stringify(saved).includes(pass), false);
  await assert.rejects(saveDraft(draft));
  assert.equal(queue(prefix).length, 1);
  localStorage.setItem(storageKey, "active");
  await reconcile(
    prefix,
    v.me,
    v.device,
    [saved],
    async () => ({
      results: [{ id: saved.id, status: "repeated", ticket: 123 }],
    }),
    () => {},
  );
  assert.equal(queue(prefix).length, 0);
  assert.equal(localStorage.getItem(storageKey), null);
});
