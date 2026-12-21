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
export type State = {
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
};
export function checkSale(s: State, queue: Sale[], input: Sale) {
  const { device, site, meeting, fingerprint, points } = input;
  const rule = s.rules[meeting] || s.rules[""];
  if (!rule || rule.mode === "block")
    throw Error("El canje sin conexión está bloqueado.");
  if (!points || Object.keys(input.cart).some((k) => !s.allowed.includes(k)))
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
