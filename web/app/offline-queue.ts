import { forgetStation } from "./sin-red/storage";
import {
  checkSale,
  checkInventory,
  type Limits,
  type Sale,
  type State,
} from "./offline-model";
import { acknowledged, type Outcome } from "./offline-model";

export function queue(prefix: string): Sale[] {
  return Object.keys(localStorage)
    .filter((k) => k.startsWith(prefix))
    .map((key) => {
      let sale: Sale;
      try {
        sale = JSON.parse(localStorage.getItem(key)!);
      } catch {
        throw Error("Hay un canje ilegible en este dispositivo.");
      }
      if (
        !sale ||
        typeof sale.id !== "string" ||
        key !== prefix + sale.id ||
        !sale.cart ||
        typeof sale.cart !== "object" ||
        typeof sale.device !== "string" ||
        !Number.isSafeInteger(sale.points) ||
        (sale.recorded !== undefined &&
          (!Number.isSafeInteger(sale.recorded) ||
            sale.recorded < 1 ||
            sale.recorded > 253402300799))
      )
        throw Error("Hay un canje ilegible en este dispositivo.");
      return sale;
    })
    .sort(
      (a, b) =>
        (a.recorded || 0) - (b.recorded || 0) || a.id.localeCompare(b.id),
    );
}
export async function exclusive<T>(
  prefix: string,
  fn: () => Promise<T> | T,
): Promise<T> {
  if (navigator.locks) return await navigator.locks.request(prefix, fn);
  return await fn();
}
export async function fingerprint(pass: string) {
  const bytes = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(pass),
  );
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}

export async function reconcile(
  prefix: string,
  operator: string,
  device: string,
  selected: Sale[],
  post: (change: object) => Promise<unknown>,
  progress: (results: Outcome[]) => void,
) {
  return exclusive(prefix, async () => {
    const seen = new Map(selected.map((v) => [v.id, JSON.stringify(v)]));
    const remaining = queue(prefix).filter(
      (s) => s.device === device && seen.get(s.id) === JSON.stringify(s),
    );
    const replies: Outcome[] = [];
    for (let i = 0; i < remaining.length; i += 25) {
      const sales = remaining.slice(i, i + 25);
      // After reconciliation, holds, available units and risk counters can
      // change. The old offline view must not become usable a second time.
      const { results } = (await post({
        action: "reconcile",
        operator,
        device,
        sales,
      })) as { results: Outcome[] };
      const ok = acknowledged(sales, results);
      if (ok.length) forgetStation();
      for (const row of ok) {
        const key = prefix + row.id;
        const local = localStorage.getItem(key);
        if (
          local &&
          JSON.stringify(JSON.parse(local)) ===
            JSON.stringify(sales.find((s) => s.id === row.id))
        )
          localStorage.removeItem(key);
      }
      replies.push(...results);
      progress([...replies]);
    }
    return replies;
  });
}

type Draft = {
  scope: Limits & Pick<State, "eligibility">;
  prefix: string;
  device: string;
  site: string;
  meeting: string;
  pass: string;
  cart: Record<string, number>;
  points: number;
  available: Record<string, number>;
  prices: Record<string, number>;
  // Prepared stations use per-view salted admission hashes for their holds.
  prepared?: () => void;
};
export async function saveDraft({
  scope,
  prefix,
  device,
  site,
  meeting,
  pass,
  cart,
  points,
  available,
  prices,
  prepared,
}: Draft) {
  const token = await fingerprint(
    "fila-eligible:" + scope.eligibility.nonce + ":" + pass,
  );
  if (!scope.eligibility.valid.includes(token))
    throw Error("El carnet no figura entre los autorizados sin conexión.");
  const fp = await fingerprint(pass);
  return exclusive(prefix, () => {
    prepared?.();
    if (!device || device !== localStorage.getItem("fila-device"))
      throw Error("La carta no coincide con este terminal.");
    const waiting = queue(prefix);
    const sale = checkSale(scope, waiting, {
      id: crypto.randomUUID(),
      site,
      device,
      meeting,
      recorded: Math.floor(Date.now() / 1000),
      points,
      cart,
      prices,
      hold: "",
      fingerprint: prepared ? token : fp,
    });
    checkInventory(waiting, sale, available, prices);
    const stored = { ...sale, fingerprint: fp };
    localStorage.setItem(prefix + stored.id, JSON.stringify(stored));
    return stored;
  });
}
