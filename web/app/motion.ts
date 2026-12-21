import { flushSync } from "react-dom";

let running: ViewTransition | undefined;
let sequence = 0;

// Snapshot only navigation triggered by the user. Payments, camera updates,
// sign-out and background refreshes never wait for an animation.
export function navigate(change: () => void, source?: HTMLElement | null) {
  const root = document.documentElement;
  const id = ++sequence;
  running?.skipTransition();
  running = undefined;
  delete root.dataset.filaMotion;
  if (
    !document.startViewTransition ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches ||
    document.visibilityState !== "visible" ||
    document.querySelector("dialog[open]")
  ) {
    change();
    return;
  }
  root.dataset.filaMotion = source ? "pass" : "section";
  if (source) source.style.viewTransitionName = "fila-holder";
  let applied = false;
  const update = () => {
    source?.style.removeProperty("view-transition-name");
    if (sequence !== id || applied) return;
    applied = true;
    flushSync(change);
  };
  const clean = () => {
    source?.style.removeProperty("view-transition-name");
    if (sequence === id) {
      delete root.dataset.filaMotion;
      running = undefined;
    }
  };
  try {
    running = document.startViewTransition(update);
    running.finished.then(clean, clean);
  } catch {
    clean();
    update();
  }
}
