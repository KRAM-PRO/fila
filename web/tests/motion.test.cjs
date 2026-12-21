const test = require("node:test");
const assert = require("node:assert/strict");
const { navigate } = require("../.next/checks/motion.js");

function browser(t) {
  const root = { dataset: {} };
  const doc = {
    documentElement: root,
    visibilityState: "visible",
    querySelector: () => null,
  };
  global.document = doc;
  global.window = { matchMedia: () => ({ matches: false }) };
  t.after(() => {
    delete global.document;
    delete global.window;
  });
  const image = {
    dataset: {},
    style: {
      removeProperty() {
        delete this.viewTransitionName;
      },
    },
  };
  return { doc, root, image };
}

test("La foto se abre sin animación si falta soporte, hay un diálogo o se reduce el movimiento", (t) => {
  const { doc, root, image } = browser(t);
  let updates = 0;
  const open = () => navigate(() => updates++, image, "product");
  open();
  let transitions = 0;
  doc.startViewTransition = () => {
    transitions++;
    throw Error("No disponible");
  };
  doc.querySelector = () => ({});
  open();
  doc.querySelector = () => null;
  window.matchMedia = () => ({ matches: true });
  open();
  assert.equal(updates, 3);
  assert.equal(transitions, 0);
  assert.deepEqual(root.dataset, {});
  assert.deepEqual(image.dataset, {});
});

test("Al cambiar de transición se ignora la apertura anterior y se libera la miniatura", async (t) => {
  const { doc, root, image } = browser(t);
  const changes = [],
    requests = [],
    sources = [];
  doc.startViewTransition = (update) => {
    sources.push(image.style.viewTransitionName);
    let resolve;
    const finished = new Promise((done) => {
      resolve = done;
    });
    requests.push(() => {
      update();
      resolve();
    });
    return { finished, ready: Promise.resolve(), skipTransition: resolve };
  };
  navigate(() => changes.push("foto"), image, "product");
  navigate(() => changes.push("huella"), image, "backup");
  assert.deepEqual(sources, ["fila-product", "fila-fingerprint"]);
  requests[0]();
  assert.equal(root.dataset.filaMotion, "backup");
  assert.equal(image.style.viewTransitionName, "fila-fingerprint");
  requests[1]();
  await Promise.resolve();
  assert.deepEqual(changes, ["huella"]);
  assert.deepEqual(root.dataset, {});
  assert.deepEqual(image.dataset, {});
  assert.equal(image.style.viewTransitionName, undefined);
});
