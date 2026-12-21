const test = require("node:test");
const assert = require("node:assert/strict");
const { documentFields } = require("../.next/checks/document-fields.js");

test("Spanish and Valencian document labels map to reviewable fields only", () => {
  assert.deepEqual(
    documentFields(
      "Factura Nº: A-123/27\nAlbarà: B-2027\nLot: Z-99\nData de caducitat: 29/02/2028\nVencimiento: 1.3.2028\nPagado: 25,00 €\nEnvases: 321\nTOTAL 55,00",
    ),
    {
      invoice: "A-123/27",
      note: "B-2027",
      code: "Z-99",
      until: "2028-02-29",
      due_date: "2028-03-01",
    },
  );
});

test("English references preserve prefixes and ISO dates", () => {
  assert.deepEqual(
    documentFields(
      "Invoice Number: NO-234\nDelivery note: NO2204\nBatch 988\nDue date: 2028-08-03",
    ),
    { invoice: "NO-234", note: "NO2204", code: "988", due_date: "2028-08-03" },
  );
});

test("ambiguous references, bad dates, control text and amounts are not applied", () => {
  assert.deepEqual(
    documentFields(
      "Factura 2026-03-01\nFecha de caducidad: 31/02/2027\nFactura nº 042\nVencimiento 1/2/27\nAlbarán AB\t09\nPedido: 45\nPago EUR 7",
    ),
    {},
  );
  assert.deepEqual(
    documentFields(
      "Factura 001\nFactura 002\nVencimiento 02/04/2027\nLote L-01\nLote L-02\nCaducidad 03/04/2027",
    ),
    {},
  );
  assert.deepEqual(
    documentFields("Lote A-77\nLote A-77\nImporte total 77,00"),
    { code: "A-77" },
  );
});
