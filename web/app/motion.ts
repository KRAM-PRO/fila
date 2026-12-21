import { flushSync } from "react-dom";

const shared = {
  pass: "fila-holder",
  receipt: "fila-amount",
  backup: "fila-fingerprint",
  product: "fila-product",
  child: "fila-child",
  mandate: "fila-mandate",
  purchase: "fila-purchase",
  kitchen: "fila-kitchen",
  transfer: "fila-transfer",
};
let running: ViewTransition | undefined;
let sequence = 0;

// Snapshot only navigation triggered by the user. Payments, camera updates,
// sign-out and background refreshes never wait for an animation.
export function navigate(
  change: () => void,
  source?: HTMLElement | null,
  target: "section" | "billing" | keyof typeof shared = source
    ? "pass"
    : "section",
) {
  const root = document.documentElement;
  const id = ++sequence;
  running?.skipTransition();
  running = undefined;
  delete root.dataset.filaMotion;
  if (
    !document.startViewTransition ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches ||
    document.visibilityState !== "visible" ||
    document.querySelector("dialog[open], video")
  ) {
    change();
    return;
  }
  root.dataset.filaMotion = target;
  if (source && target !== "section" && target !== "billing") {
    source.dataset.filaSource = String(id);
    source.style.viewTransitionName = shared[target];
  }
  const release = () => {
    if (source?.dataset.filaSource === String(id)) {
      delete source.dataset.filaSource;
      source.style.removeProperty("view-transition-name");
    }
  };
  let applied = false;
  const update = () => {
    release();
    if (sequence !== id || applied) return;
    applied = true;
    flushSync(change);
  };
  const clean = () => {
    release();
    if (sequence === id) {
      delete root.dataset.filaMotion;
      running = undefined;
    }
  };
  try {
    running = document.startViewTransition(update);
    // A second click can supersede an in-flight transition before it is ready.
    running.ready.catch(() => {});
    running.finished.then(clean, clean);
  } catch {
    clean();
    update();
  }
}
