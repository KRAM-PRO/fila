export type Rule = { mode: "block" | "reserve" | "risk"; cap: number };
export type Hold = {
  id: string;
  device: string;
  operator: string;
  site: string;
  meeting: string;
  fingerprint: string;
  points: number;
  created: number;
};
export type Review = {
  id: string;
  operator: string;
  device: string;
  site: string;
  meeting: string;
  hold_id: string;
  basket: Record<string, number>;
  points: number;
  submitted: number;
  updated: number;
  attempts: number;
  issue: string;
  state: "pending" | "posted" | "dismissed";
  reason: string;
  number: number;
};
export type Outcome = {
  id: string;
  status: "confirmed" | "repeated" | "dismissed" | "conflict" | "invalid";
  ticket?: number;
  message?: string;
};
export type State = {
  direct?: boolean;
  reviews: Review[];
  sites: Record<string, string[]>;
  eligibility: { nonce: string; valid: string[] };
  me: string;
  rules: Record<string, Rule>;
  holds: Hold[];
  used: [string, number][];
  events: [string, string][];
  allowed: string[];
};
export type Sale = {
  id: string;
  site: string;
  meeting: string;
  device: string;
  hold: string;
  points: number;
  fingerprint: string;
  cart: Record<string, number>;
  recorded?: number;
  prices?: Record<string, number>;
};
export type Limits = Pick<
  State,
  "rules" | "sites" | "allowed" | "used" | "holds" | "me"
>;
export function checkSale(s: Limits, queue: Sale[], input: Sale) {
  const { device, site, meeting, fingerprint, points } = input;
  const rule = s.rules[meeting] || s.rules[""];
  if (!rule || rule.mode === "block")
    throw Error("El canje sin conexión está bloqueado.");
  if (s.sites && !s.sites[meeting]?.includes(site))
    throw Error("No tienes permiso para esta barra y evento.");
  if (
    !Number.isSafeInteger(points) ||
    points < 1 ||
    !Object.keys(input.cart).length ||
    Object.keys(input.cart).length > 80 ||
    Object.entries(input.cart).some(
      ([k, q]) =>
        !s.allowed.includes(k) || !Number.isInteger(q) || q < 1 || q > 999,
    )
  )
    throw Error("Selecciona productos sin alcohol.");
  if (rule.mode === "risk") {
    const used =
      queue
        .filter((v) => !v.hold && v.meeting === meeting)
        .reduce((a, v) => a + v.points, 0) +
      (s.used.find((v) => v[0] === meeting)?.[1] || 0);
    if (used + points > rule.cap) throw Error("Se supera el límite de riesgo.");
    return input;
  }
  if (points > rule.cap)
    throw Error("El canje supera el máximo de la reserva.");
  const hold = s.holds.find(
    (h) =>
      h.site === site &&
      h.device === device &&
      h.meeting === meeting &&
      h.operator === s.me &&
      h.fingerprint === fingerprint &&
      h.points >= points &&
      !queue.some((v) => v.hold === h.id),
  );
  if (!hold)
    throw Error(
      "No hay una reserva suficiente de este carnet en este terminal.",
    );
  return { ...input, hold: hold.id };
}

// Negative, missing or ambiguous receipts must leave the local basket intact.
export function acknowledged(sales: Sale[], results: Outcome[]) {
  const ids = new Set(sales.map((s) => s.id));
  if (
    !Array.isArray(results) ||
    results.length !== sales.length ||
    !results.every(
      (row) =>
        row &&
        ids.delete(row.id) &&
        ["confirmed", "repeated", "dismissed", "invalid", "conflict"].includes(
          row.status,
        ) &&
        (!(row.status === "confirmed" || row.status === "repeated") ||
          (Number.isSafeInteger(row.ticket) && (row.ticket ?? 0) > 0)),
    )
  ) {
    throw Error("Falta la confirmación de una venta. Vuelve a sincronizar.");
  }
  return results.filter(
    (r) =>
      r.status === "dismissed" ||
      r.status === "confirmed" ||
      r.status === "repeated",
  );
}

export function remaining(
  sales: Sale[],
  site: string,
  sku: string,
  stock: number,
) {
  return Math.max(
    0,
    stock -
      sales.reduce((n, s) => n + (s.site === site ? s.cart[sku] || 0 : 0), 0),
  );
}

export function checkInventory(
  sales: Sale[],
  input: Sale,
  available: Record<string, number>,
  prices: Record<string, number>,
) {
  let total = 0;
  for (const [key, q] of Object.entries(input.cart)) {
    if (
      !Object.hasOwn(prices, key) ||
      !Object.hasOwn(available, key) ||
      remaining(sales, input.site, key, available[key]) < q
    )
      throw Error("No quedan existencias suficientes en esta barra.");
    total += q * prices[key];
  }
  if (total !== input.points)
    throw Error("El precio ha cambiado. Revisa la cesta.");
}
