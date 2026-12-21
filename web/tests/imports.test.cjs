const test = require("node:test");
const assert = require("node:assert/strict");
const {
  groupRows,
  readFamilies,
  template,
} = require("../.next/checks/import.js");
const file = (text) => ({
  size: text.length,
  name: "socios.csv",
  text: async () => text,
});
const head = ["Familia", "Nombre", "Menor", "Cuota", "Puntos", "Correo"];

test("La plantilla agrupa al responsable y al menor y conserva los céntimos", async () => {
  const groups = await readFamilies(
    file("\uFEFF" + template.replace("300;", "300,25;")),
  );
  assert.equal(groups.length, 2);
  assert.equal(groups[0].due, 30025);
  assert.equal(groups[0].people[1][1], true);
  assert.equal(groups[1].contact, "");
});
test("CSV admite nombres entrecomillados y una coma como separador", async () => {
  const groups = await readFamilies(
    file(head.join(",") + '\nA,"Soler, Joan",No,120.50,60,'),
  );
  assert.equal(groups[0].people[0][0], "Soler, Joan");
  assert.equal(groups[0].due, 12050);
});
test("Las celdas numéricas, booleanas y vacías de una hoja se agrupan por referencia", () => {
  const groups = groupRows([
    head,
    [2, "Leo", false, 90, 33, null],
    [3, "Luz", false, 100, 0, null],
    [2, "Iris", true, null, null, null],
  ]);
  assert.equal(groups[0].people.length, 2);
  assert.equal(groups[1].award, 0);
});
test("Una cabecera incorrecta, un menor a cargo o dos importes en la misma cuota se rechazan", () => {
  const parent = ["A", "Leo", false, 100, 20, ""];
  assert.throws(() => groupRows([head.slice(1), parent]), /columnas/);
  assert.throws(() => groupRows([head, ["A", "Leo", true, 100, 20]]), /adulto/);
  assert.throws(() => groupRows([head, parent, parent]), /primera fila/);
  assert.throws(() => groupRows([head, ...Array(501).fill(parent)]), /500/);
});
