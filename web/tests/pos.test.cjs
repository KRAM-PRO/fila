const test = require("node:test");
const assert = require("node:assert/strict");
const { linePrice } = require("../.next/checks/pos-model.js");
test("Precios mixtos, unidades completas y equivalencias", () => {
  const policy = { mixed: "proportional", round: "nearest", rate: 100 };
  assert.equal(linePrice(1, 5, 700, 3, policy), 280);
  assert.equal(linePrice(2, 5, 700, 8, policy), 280);
  assert.equal(linePrice(1, 5, 700, 3, { ...policy, mixed: "fixed" }), 400);
  assert.equal(linePrice(1, 5, 700, 3, { ...policy, mixed: "none" }), -1);
  assert.equal(linePrice(2, 5, 700, 5, { ...policy, mixed: "none" }), 700);
  assert.equal(linePrice(1, 3, 100, 1, { ...policy, round: "up" }), 67);
  assert.equal(linePrice(1, 3, 100, 1, { ...policy, round: "down" }), 66);
  assert.equal(linePrice(1, 5, 700, -1, policy), -1);
});

test("Las correcciones van primero y los pedidos personales no habilitan cocina", () => {
  const { stationRows } = require("../.next/checks/pos-model.js");
  const tickets = [1, 2, 3, 4, 5].map((number) => ({
    number,
    id: String(number),
  }));
  const job = (id, status, version = 0, confirmed = 0) => ({
    ticket: String(id),
    zone: "Horno",
    status,
    changed: id * 2,
    prep: { version, confirmed },
  });
  const rows = stationRows(tickets, [
    job(1, "working"),
    job(2, "served"),
    job(3, "cancelled", 1),
    job(4, "working", 2, 1),
    { ticket: "5", status: "queued", zone: "Horno" },
    job(6, "ready"),
  ]);
  assert.deepEqual(
    rows.map((r) => r.ticket.number),
    [4, 1, 3, 2],
  );
  assert.deepEqual(
    rows.map((r) => r.pending),
    [true, false, false, false],
  );
  assert.deepEqual(
    rows.map((r) => r.done),
    [false, false, true, true],
  );
});
