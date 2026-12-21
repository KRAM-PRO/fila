export type Quote = {
  household: number;
  pending: number;
  left: number;
  next: number;
  late: number;
  blocked: boolean;
  due_date: string;
  schedule: [string, number][];
  title: string;
  recovery: string;
  spent: number;
};
export type Receipt = {
  reference: string;
  household: number;
  member: number;
  method: string;
  cents: number;
  status: string;
  created: number;
  rule: string;
  delay_days: number;
  release_at: number;
  batch: string;
  reason: string;
  provider: string;
};
export type Rules = {
  cash: string;
  tpv: string;
  debit: string;
  delay: number;
  returns: string;
  costs: number;
  mixed: boolean;
  gateway: string;
};
export type Line = [string, string, string, number, string, string];
export type Rate = {
  title: string;
  base: number;
  adult: number;
  minor: number;
  discount: number;
  min: number;
  max: number;
  plan: number;
  award: number;
  opens: string;
  closes: string;
};
export type Channel = "redsys_card" | "redsys_bizum" | "stripe_card";
export type Checkout = {
  order: string;
  channel: Channel;
  cents: number;
  action?: string;
  fields?: {
    Ds_SignatureVersion: string;
    Ds_MerchantParameters: string;
    Ds_Signature: string;
  };
};
export type Order = {
  reference: string;
  code: string;
  channel: Channel;
  status: "open" | "authorized" | "declined" | "cancelled" | "review";
  created: number;
  member: number;
  cents: number;
  receipt_status: string;
  resume: string;
};
export function paymentStatus(o: Order) {
  if (o.status === "review") return "Revisar con el proveedor";
  if (o.receipt_status === "returned") return "Devolución registrada en Filà";
  if (o.status === "declined")
    return o.channel === "stripe_card" ? "Fallido o caducado" : "Denegado";
  if (o.receipt_status === "cancelled" || o.status === "cancelled")
    return "Anulado";
  if (o.status === "authorized")
    return o.receipt_status === "confirmed"
      ? "Cobro confirmado"
      : "Autorizado · falta confirmación manual";
  return "Pendiente de respuesta";
}
export function stripeLink(link: unknown): link is string {
  if (
    typeof link !== "string" ||
    link.length > 8192 ||
    !link.startsWith("https://checkout.stripe.com/c/pay/")
  )
    return false;
  try {
    const u = new URL(link);
    return (
      u.href === link && /^\/c\/pay\/cs_test_[a-zA-Z0-9_]+$/.test(u.pathname)
    );
  } catch {
    return false;
  }
}
export const sandbox = "https://sis-t.redsys.es:25443/sis/realizarPago";
export const channelName: Record<Channel, string> = {
  stripe_card: "Tarjeta · Stripe",
  redsys_card: "Tarjeta",
  redsys_bizum: "Bizum",
};
export type BillingData = {
  terminal?: {
    adapter: "redsys-test" | "stripe-test";
    webhookUrl?: string;
    bizum: boolean;
    terminal?: string;
    fuc?: string;
    origin?: string;
  };
  orders?: Order[];
  rules: Rules;
  quotes: Quote[];
  receipts: Receipt[];
  accounts: [string, string, string, Booking][];
  allocations: [string, string, number][];
  incidents: [string, string, string, number][];
  mandates: [number, string, string, string, number][];
  batches: [string, string, string, number, number, number][];
  lines: Line[];
  rates: { code: string; rate: Rate }[];
};
export type BillResult = {
  id?: string;
  xml?: string;
  added?: number;
  matched?: number;
  duplicates?: number;
  format?: string;
  rows?: BankRow[];
  skipped?: number;
  approval?: string;
};
export type Booking = "single" | "group" | "contract";
export type BankRow = {
  reference: string;
  household: number;
  amount: number;
  code: string;
  date: string;
  effect: "confirm" | "return" | "cancel" | "link" | "noted" | "wait";
};
export const bookings: Record<Booking, string> = {
  single: "Un apunte por recibo",
  group: "Un apunte por remesa",
  contract: "Según el convenio con el banco",
};
function bankIds(note: string) {
  return note
    .split(/[^A-Za-z0-9-]+/)
    .filter(
      (id) =>
        id.startsWith("DEMO-") || (id.length === 16 && id.startsWith("F")),
    );
}
export function batchReview(b: BillingData, line: Line) {
  const [id, account, day, cents, note, linked] = line;
  const refs = bankIds(note);
  if (linked || !refs.some((r) => r.startsWith("DEMO-"))) return;
  const batch = b.batches.find(
    ([ref, acc, date, total, , sent]) =>
      ref === refs[0] &&
      acc === account &&
      date === day &&
      cents > 0 &&
      total === cents &&
      sent > 0,
  );
  if (!batch || refs.length !== 1) return null;
  if (
    b.lines.some(
      ([other, acc, date, total, concept]) =>
        other !== id &&
        acc === account &&
        date === day &&
        cents === total &&
        bankIds(concept).includes(batch[0]),
    )
  )
    return null;
  const items = b.receipts.filter((r) => r.batch === batch[0]);
  const allocated = new Set(
    b.allocations.filter((a) => a[2] === 1).map((a) => a[1]),
  );
  if (
    items.length !== batch[4] ||
    items.reduce((sum, r) => sum + r.cents, 0) !== cents ||
    items.some(
      (r) =>
        r.method !== "Domiciliación" ||
        allocated.has(r.reference) ||
        !["confirmed", "sent", "waiting"].includes(r.status),
    )
  )
    return null;
  return { id: batch[0], items };
}

// Códigos españoles de entidad. El nombre es orientativo, no acredita la cuenta.
const entities: Record<string, string> = {
  "0049": "Santander",
  "0081": "Sabadell",
  "0128": "Bankinter",
  "0182": "BBVA",
  "2100": "CaixaBank",
  "2103": "Unicaja",
  "3058": "Cajamar",
};
export function bankName(iban: string) {
  const key = iban
    .toUpperCase()
    .replace(/\s/g, "")
    .match(/^ES\d{2}(\d{4})/)?.[1];
  return key ? entities[key] || "Entidad " + key : "";
}
