const test = require("node:test");
const assert = require("node:assert/strict");
const { batchReview, bankName } = require("../.next/checks/billing-model.js");

test("Los códigos bancarios son orientativos, y las demás cuentas españolas siguen disponibles", () => {
  for (const [code, label] of [
    ["0049", "Santander"],
    ["0081", "Sabadell"],
    ["0128", "Bankinter"],
    ["0182", "BBVA"],
    ["2100", "CaixaBank"],
    ["2103", "Unicaja"],
    ["3058", "Cajamar"],
  ]) {
    assert.equal(bankName("es00 " + code + " 0000"), label);
  }
  assert.equal(bankName("ES00 9999"), "Entidad 9999");
  assert.equal(bankName("FR00 2100"), "");
  assert.equal(bankName("ES00 210"), "");
});
test("Revisión de la remesa solo con coincidencia inequívoca y completa", () => {
  const ref = "DEMO-123",
    day = "2026-03-16",
    line = ["L", "A", day, 10000, "ABONO " + ref, ""];
  const b = {
    lines: [line],
    batches: [[ref, "A", day, 10000, 2, 1]],
    receipts: [4000, 6000].map((cents, i) => ({
      batch: ref,
      reference: "F" + i,
      method: "Domiciliación",
      status: "sent",
      cents,
    })),
    allocations: [],
  };
  assert.equal(batchReview(b, line).items.length, 2);
  for (const [index, value] of [
    [1, "B"],
    [2, "2026-03-17"],
    [3, 9999],
    [4, "DEMO-123 DEMO-456"],
    [4, "DEMO-123 F123456789012345"],
  ]) {
    const wrong = [...line];
    wrong[index] = value;
    assert.equal(batchReview(b, wrong), null);
  }
  assert.equal(
    batchReview({ ...b, lines: [line, ["M", ...line.slice(1)]] }, line),
    null,
  );
  assert.equal(
    batchReview({ ...b, allocations: [["L0", "F1", 1]] }, line),
    null,
  );
  assert.equal(
    batchReview({ ...b, receipts: b.receipts.slice(0, 1) }, line),
    null,
  );
  assert.equal(
    batchReview(b, ["L", "A", day, 10000, "Abono individual", ""]),
    undefined,
  );
});

test("Los estados del TPV diferencian autorización y acreditación", () => {
  const {
    paymentStatus,
    sandbox,
  } = require("../.next/checks/billing-model.js");
  assert.equal(sandbox, "https://sis-t.redsys.es:25443/sis/realizarPago");
  const initial = { status: "open", receipt_status: "pending" };
  assert.equal(paymentStatus(initial), "Pendiente de respuesta");
  assert.match(
    paymentStatus({ ...initial, status: "authorized" }),
    /confirmación manual/,
  );
  assert.equal(
    paymentStatus({ status: "authorized", receipt_status: "confirmed" }),
    "Cobro confirmado",
  );
  assert.match(
    paymentStatus({ status: "authorized", receipt_status: "returned" }),
    /Devolución/,
  );
  assert.match(
    paymentStatus({ status: "review", receipt_status: "cancelled" }),
    /Revisar/,
  );
  assert.equal(
    paymentStatus({ status: "declined", receipt_status: "cancelled" }),
    "Denegado",
  );
});

test("Stripe solo abre enlaces de Checkout para una sesión de prueba", () => {
  const {
    stripeLink,
    paymentStatus,
  } = require("../.next/checks/billing-model.js");
  assert.ok(
    stripeLink("https://checkout.stripe.com/c/pay/cs_test_ejemplo#prueba"),
  );
  for (const bad of [
    null,
    {},
    "https://checkout.stripe.com/c/pay/cs_live_error",
    "https://checkout.stripe.com.ejemplo.es/c/pay/cs_test_123",
    "https://checkout.stripe.com@ejemplo.es/c/pay/cs_test_123",
    "http://checkout.stripe.com/c/pay/cs_test_123",
    "https://checkout.stripe.com/c/pay/cs_test_123/../cs_test_456",
  ])
    assert.equal(stripeLink(bad), false);
  assert.match(
    paymentStatus({ channel: "stripe_card", status: "declined" }),
    /caducado/,
  );
});

test("Las temporadas distinguen un diario sin asientos de un resultado cero", () => {
  const { seasonsCsv, yearBook } = require("../.next/checks/model.js");
  const t = {
    yr: 2027,
    members: 15,
    families: 8,
    paid: 90000,
    consumed: 42,
    posted: 3,
    income: 4500,
    expenses: 5021,
  };
  const empty = { ...t, yr: 2026, posted: 0, income: 0, expenses: 0 };
  assert.equal(yearBook(empty), null);
  assert.equal(yearBook({ ...empty, posted: 2 }).result, 0);
  assert.equal(yearBook(t).result, -521);
  const lines = seasonsCsv([t, empty]).split("\r\n");
  assert.equal(lines[1], "2026 / 2027;15;8;900,00;42;3;45,00;50,21;-5,21");
  assert.equal(lines[2], "2025 / 2026;15;8;900,00;42;0;;;");
});

test("Un adeudo SEPA puede estar pendiente del banco aunque haya puntos adelantados", () => {
  const { paymentStatus } = require("../.next/checks/billing-model.js");
  const order = {
    channel: "stripe_live_sepa",
    status: "open",
    debit_phase: "submitted",
    receipt_status: "sent",
  };
  assert.match(paymentStatus(order), /Pendiente del banco/);
  assert.match(
    paymentStatus({ ...order, receipt_status: "confirmed" }),
    /adelantado/,
  );
  assert.match(
    paymentStatus({
      ...order,
      debit_phase: "paid",
      status: "authorized",
      receipt_status: "waiting",
    }),
    /periodo de espera/,
  );
  assert.match(
    paymentStatus({
      ...order,
      debit_phase: "disputed",
      status: "declined",
      receipt_status: "returned",
    }),
    /Devolución bancaria SEPA/,
  );
  assert.match(paymentStatus({ ...order, status: "review" }), /Revisar/);
});
