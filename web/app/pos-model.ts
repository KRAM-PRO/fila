export const statuses: Record<string, string> = {
  queued: "Recibida",
  working: "En preparación",
  ready: "Lista",
  served: "Entregada",
  cancelled: "Anulada",
};
export type Conversion = { mixed: string; rate: number; round: string };
export type Rule = Conversion & {
  points: boolean;
  cash: boolean;
  card: boolean;
  kitchen: boolean;
  mobile: boolean;
  limit: number;
  starts: string;
  ends: string;
  table: boolean;
  pickup: boolean;
};
export type Line = {
  sku: string;
  label: string;
  quantity: number;
  price: number;
  unit_points: number;
  cents: number;
  points: number;
  zone: string;
  allergens: string;
};
export type Ticket = {
  id: string;
  number: number;
  member: number;
  site: string;
  till: string;
  meeting: string;
  instant: number;
  channel: string;
  place: string;
  detail: string;
  note: string;
  points: number;
  cents: number;
  method: string;
  voided: number;
  reason: string;
};
export type Correction = {
  seq: number;
  sku: string;
  at: number;
  before: string;
  note: string;
};
export type Preparation = {
  version: number;
  confirmed: number;
  can_prepare: boolean;
  edited: number;
  items: Record<string, string>;
  pending: Correction[];
};
export type Job = {
  prep?: Preparation;
  ticket: string;
  zone: string;
  status: string;
  changed: number;
  note: string;
};
export type PaymentOrder = {
  order_code: string;
  channel: import("./billing-model").Channel;
  cents: number;
  points: number;
  status: string;
  issue: string;
  created: number;
  expires: number;
  mobile: number;
  ticket: number;
  site: string;
  own: number;
  reader?: string;
};
export type Till = {
  id: string;
  site: string;
  operator: string;
  opened: number;
  float_cents: number;
  closed: number;
  counted: number;
  expected: number;
  note: string;
  available: boolean;
  breakdown: Partial<
    Record<
      "bar" | "fee" | "member" | "guest" | "entry" | "refund" | "expense",
      number
    >
  >;
};
export type Pos = {
  gateway?: {
    adapter: "redsys-live" | "stripe-live";
    bizum: boolean;
    mobile: boolean;
    bar: boolean;
    physical?: boolean;
    readers?: Record<string, string>;
    version: string;
  };
  orders?: PaymentOrder[];
  linked?: Partial<Record<"fee" | "entry", string[]>> | null;
  config: {
    integrated: boolean;
    rules: Record<string, Rule>;
    overrides: Record<string, Conversion>;
    guest: Record<string, [number, number]>;
  };
  photos: Record<string, string>;
  tickets: Ticket[];
  jobs: Job[];
  open?: string[];
  tills: Till[];
};
export function activeRule(pos: Pos, site: string, event: string) {
  const rules = pos.config.rules;
  return (
    rules[site + "/" + event] ||
    rules["*/" + event] ||
    rules[site + "/"] ||
    rules["*/"]
  );
}
export function linePrice(
  q: number,
  pt: number,
  price: number,
  paid: number,
  rule: Conversion,
) {
  if (paid === q * pt) return 0;
  if (paid < 0 || paid > q * pt || !Number.isInteger(paid) || price === 0)
    return -1;
  const whole = Math.floor(paid / pt),
    frac = paid % pt;
  if (rule.mixed === "none" && frac !== 0) return -1;
  if (rule.mixed === "fixed")
    return rule.rate * frac >= price
      ? -1
      : (q - whole) * price - rule.rate * frac;
  const offset =
    rule.round === "up"
      ? pt - 1
      : rule.round === "down"
        ? 0
        : Math.floor(pt / 2);
  return (
    (q - whole - 1) * price + Math.floor(((pt - frac) * price + offset) / pt)
  );
}

// A customer's mobile status never grants access to the preparation screen.
export function stationRows(tickets: Ticket[], jobs: Job[]) {
  const index = new Map(tickets.map((t) => [t.id, t]));
  return jobs
    .flatMap((job) => {
      const ticket = index.get(job.ticket);
      if (!ticket || !job.prep) return [];
      const done = job.status === "served" || job.status === "cancelled";
      const pending = !done && job.prep.confirmed < job.prep.version;
      return [{ ticket, job, prep: job.prep, done, pending }];
    })
    .sort(
      (a, b) =>
        Number(a.done) - Number(b.done) ||
        Number(b.pending) - Number(a.pending) ||
        (a.done
          ? b.job.changed - a.job.changed
          : a.ticket.number - b.ticket.number) ||
        a.job.zone.localeCompare(b.job.zone),
    );
}
export type StationRow = ReturnType<typeof stationRows>[number];
