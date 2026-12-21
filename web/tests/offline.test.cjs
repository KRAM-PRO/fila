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
