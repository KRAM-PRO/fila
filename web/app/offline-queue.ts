import type { Sale } from "./offline-model";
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
      const { results } = (await post({
        action: "reconcile",
        operator,
        device,
        sales,
      })) as { results: Outcome[] };
      for (const row of acknowledged(sales, results)) {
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
