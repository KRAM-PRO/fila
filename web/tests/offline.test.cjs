const test = require("node:test");
const assert = require("node:assert/strict");
const { checkSale } = require("../.next/checks/offline-model.js");
test("El terminal suma las ventas pendientes al riesgo y respeta el bloqueo del evento", () => {
  const s = {
    rules: { "": { mode: "risk", cap: 6 }, fiesta: { mode: "block", cap: 10 } },
    allowed: ["agua"],
    used: [["", 3]],
  };
  const sale = { cart: { agua: 2 }, meeting: "", points: 2 };
  assert.equal(checkSale(s, [], sale), sale);
  assert.throws(() => checkSale(s, [sale], sale));
  assert.throws(() => checkSale(s, [], { ...sale, meeting: "fiesta" }));
  assert.throws(() => checkSale(s, [], { ...sale, cart: { vino: 1 } }));
});
test("Una reserva exige coincidir en código, equipo y ubicación y solo se usa una vez", () => {
  const m = {
    device: "terminal",
    site: "main",
    meeting: "",
    fingerprint: "credencial",
  };
  const s = {
    rules: { "": { mode: "reserve", cap: 5 } },
    allowed: ["agua"],
    me: "bar",
    holds: [{ id: "r", points: 5, operator: "bar", ...m }],
  };
  const sale = { cart: { agua: 1 }, points: 1, ...m };
  const first = checkSale(s, [], sale);
  assert.equal(first.hold, "r");
  assert.throws(() => checkSale(s, [first], sale));
  assert.throws(() => checkSale(s, [], { ...sale, device: "otro" }));
});

const {
  acknowledged,
  remaining,
  checkInventory,
} = require("../.next/checks/offline-model.js");
test("Solo retira confirmaciones, repeticiones con ticket y cierres explícitos", () => {
  const sales = ["a", "b", "c", "d", "e"].map((id) => ({ id }));
  const receipts = [
    { id: "c", status: "conflict" },
    { id: "a", status: "confirmed", ticket: 11 },
    { id: "b", status: "repeated", ticket: 12 },
    { id: "e", status: "invalid" },
    { id: "d", status: "dismissed" },
  ];
  assert.deepEqual(
    acknowledged(sales, receipts).map((v) => v.id),
    ["a", "b", "d"],
  );
  assert.throws(() => acknowledged(sales, receipts.slice(1)));
  assert.throws(() => acknowledged(sales, [receipts[1], ...receipts.slice(1)]));
  assert.throws(() =>
    acknowledged(sales, [
      { id: "c", status: "repeated" },
      ...receipts.slice(1),
    ]),
  );
  assert.throws(() =>
    acknowledged(sales, [
      { id: "c", status: "confirmed", ticket: 0 },
      ...receipts.slice(1),
    ]),
  );
  assert.throws(() =>
    acknowledged(sales, [
      { id: "z", status: "dismissed" },
      ...receipts.slice(1),
    ]),
  );
});
test("Solo resta las unidades pendientes de la barra seleccionada y exige el precio vigente", () => {
  const sale = { site: "main", cart: { agua: 2 }, points: 2 };
  const queued = [sale, { ...sale, site: "otra" }];
  assert.equal(remaining(queued, "main", "agua", 5), 3);
  checkInventory(queued, sale, { agua: 4 }, { agua: 1 });
  assert.throws(() => checkInventory(queued, sale, { agua: 3 }, { agua: 1 }));
  assert.throws(() => checkInventory(queued, sale, { agua: 4 }, { agua: 2 }));
  assert.throws(() => checkInventory(queued, sale, {}, { agua: 1 }));
  const state = {
    rules: { "": { mode: "risk", cap: 20 } },
    sites: { "": ["otra"] },
    used: [],
    allowed: ["agua"],
  };
  assert.throws(() => checkSale(state, [], { ...sale, meeting: "" }));
  assert.throws(() =>
    checkSale(state, [], {
      ...sale,
      site: "otra",
      meeting: "",
      cart: { agua: -1 },
    }),
  );
});
