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
