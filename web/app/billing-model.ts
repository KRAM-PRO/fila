export type Band = { from: number; to: number; cents: number; bonus: number };
export type Calculation = {
  base: number;
  base_award: number;
  lines: { label: string; count: number; cents: number; bonus: number }[];
  discount: number;
  discount_bp: number;
  reduction: number;
  due: number;
  award: number;
};
export type Quote = {
  plan: number;
  choices?: { plan: number; schedule: [string, number][] }[];
  calculation?: Calculation;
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
  plans?: number[];
  bands?: Band[];
  discount_bp?: number;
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
export type Channel =
  | "redsys_card"
  | "redsys_bizum"
  | "stripe_card"
  | "stripe_live_card"
  | "stripe_live_sepa"
  | "redsys_live_card"
  | "redsys_live_bizum";
export type Checkout = {
  sale?: {
    entry?: boolean;
    key: string;
    mobile: boolean;
    points: number;
    expires: number;
    reader?: string | null;
    supervisor?: boolean;
    resumed?: boolean;
  };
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
  debit_phase?:
    | ""
    | "hosted"
    | "submitted"
    | "paid"
    | "failed"
    | "expired"
    | "disputed"
    | "review";
  receipt_status: string;
  resume: string;
};
export function paymentStatus(o: Order) {
  if (o.status === "review") return "Revisar con el proveedor";
  if (o.channel === "stripe_live_sepa") {
    switch (o.debit_phase) {
      case "submitted":
        return o.receipt_status === "confirmed"
          ? "En trámite · Importe adelantado por la cábila"
          : "En trámite · Pendiente del banco";
      case "expired":
        return "Autorización SEPA caducada";
      case "failed":
        return "Cargo SEPA fallido";
      case "disputed":
        return "Devolución bancaria SEPA";
      case "hosted":
        return "Pendiente de autorizar en Stripe";
      case "paid":
        if (o.receipt_status === "waiting")
          return "Cobrado · En periodo de espera";
        break;
    }
  }
  if (o.receipt_status === "returned") return "Devolución registrada en Filà";
  if (o.status === "declined")
    return o.channel?.startsWith("stripe_") ? "Fallido o caducado" : "Denegado";
  if (o.receipt_status === "cancelled" || o.status === "cancelled")
    return "Anulado";
  if (o.status === "authorized")
    return o.receipt_status === "confirmed"
      ? "Cobro confirmado"
      : "Autorizado · falta confirmación manual";
  return "Pendiente de respuesta";
}
export function stripeLink(link: unknown, production = false): link is string {
  if (
    typeof link !== "string" ||
    link.length > 8192 ||
    !link.startsWith("https://checkout.stripe.com/c/pay/")
  )
    return false;
  try {
    const u = new URL(link);
    return (
      u.href === link &&
      (production
        ? /^\/c\/pay\/cs_live_[a-zA-Z0-9_]+$/
        : /^\/c\/pay\/cs_test_[a-zA-Z0-9_]+$/
      ).test(u.pathname)
    );
  } catch {
    return false;
  }
}
export const redsysLive = "https://sis.redsys.es/sis/realizarPago";
export const sandbox = "https://sis-t.redsys.es:25443/sis/realizarPago";
export const channelName: Record<Channel, string> = {
  stripe_card: "Tarjeta · Stripe",
  stripe_live_card: "Tarjeta · Stripe",
  stripe_live_sepa: "Domiciliación SEPA · Stripe",
  redsys_live_card: "Tarjeta · Redsys",
  redsys_live_bizum: "Bizum · Redsys",
  redsys_card: "Tarjeta",
  redsys_bizum: "Bizum",
};
export type Topup = {
  order_code: string;
  channel: Channel;
  purpose: "guest" | "member";
  status:
    | "open"
    | "authorized"
    | "declined"
    | "expired"
    | "review"
    | "closed"
    | "reviewed";
  member: number;
  points: number;
  bonus: number;
  cents: number;
  credited: number;
  created: number;
};
export type TopupResult = {
  receipt: Topup;
  checkout?: Checkout;
  pass?: string;
};
export type InboxMode = "off" | "read" | "credits";
export type BankInboxData = {
  available: boolean;
  channels: {
    account: string;
    mode: InboxMode;
    channel: string;
    changed: number;
    checked: number;
    issue: string;
  }[];
  files: {
    account: string;
    mode: InboxMode;
    checksum: string;
    received: number;
    added: number;
    duplicates: number;
    matched: number;
    issue: string;
  }[];
};
export type BillingData = {
  inbox?: BankInboxData;
  topups?: { members: boolean; guests: boolean; orders: Topup[] };
  submissions?: Record<string, { reference: string; recorded: number }>;
  production?: boolean;
  merchant?: {
    entries?: boolean;
    sepa?: boolean;
    orders?: boolean;
    topups?: boolean;
    id: string;
    adapter: "redsys-live" | "stripe-live";
    origin: string;
    bizum: boolean;
    terminal: string;
    fuc: string;
  } | null;
  terminal?: {
    sepa_available?: boolean;
    sepa_approved?: boolean;
    sepa_active?: boolean;
    topups?: boolean;
    version?: string;
    adapter: "redsys-test" | "stripe-test" | "redsys-live" | "stripe-live";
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
  bankCodes?: Record<string, string>;
  allocations: [string, string, number][];
  incidents: [string, string, string, number][];
  documents?: import("./mandates").Documents | null;
  mandates: [number, string, string, string, number][];
  batches: [string, string, string, number, number, number][];
  lines: Line[];
  rates: { code: string; rate: Rate }[];
};
export type BillResult = {
  calculation?: Calculation;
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
        id.startsWith("DEMO-") ||
        id.startsWith("FILA-") ||
        (id.length === 16 && id.startsWith("F")),
    );
}
export function batchReview(b: BillingData, line: Line) {
  const [id, account, day, cents, note, linked] = line;
  const refs = bankIds(note);
  if (
    linked ||
    !refs.some((r) => r.startsWith("DEMO-") || r.startsWith("FILA-"))
  )
    return;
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
// Grupo Caja Rural and Banco de España directories, linked in docs/bancos.md.
// Ruralvía guidance applies to the collecting account, never the debtor's IBAN.
const rural: Record<string, string> = {
  "3005": "Caja Rural Central",
  "3007": "Caja Rural de Gijón",
  "3008": "Caja Rural de Navarra",
  "3009": "Caja Rural de Extremadura",
  "3016": "Caja Rural de Salamanca",
  "3017": "Caja Rural de Soria",
  "3018": "Caja Rural Regional San Agustín",
  "3023": "Caja Rural Granada",
  "3059": "Caja Rural de Asturias",
  "3060": "Cajaviva Caja Rural",
  "3067": "Caja Rural de Jaén",
  "3070": "Caixa Rural Galega",
  "3076": "Cajasiete",
  "3080": "Caja Rural de Teruel",
  "3085": "Caja Rural de Zamora",
  "3096": "Caixa Rural de l’Alcúdia",
  "3113": "Caja Rural de Alcora",
  "3117": "Caixa Rural d’Algemesí",
  "3127": "Caja Rural de Casas Ibáñez",
  "3130": "Caixa Rural de Almassora",
  "3134": "Caja Rural de Onda",
  "3138": "Ruralnostra",
  "3144": "Caja Rural de Villamalea",
  "3150": "Caja Rural de Albal",
  "3159": "Caixa Popular",
  "3166": "Caixa Rural Les Coves",
  "3174": "Caixa Vinaròs",
  "3187": "Caja Rural del Sur",
  "3190": "Globalcaja",
  "3191": "Caja Rural de Aragón",
};
export function ruralBank(key?: string) {
  return key && Object.hasOwn(rural, key) ? rural[key] : "";
}
const entities: Record<string, string> = {
  ...rural,
  "0198": "Banco Cooperativo Español",
  "3081": "Eurocaja Rural",
  "0049": "Santander",
  "0081": "Sabadell",
  "0128": "Bankinter",
  "0182": "BBVA",
  "2100": "CaixaBank",
  "2103": "Unicaja",
  "3058": "Cajamar",
};
export function bankCode(iban: string) {
  return (
    iban
      .toUpperCase()
      .replace(/\s/g, "")
      .match(/^ES\d{2}(\d{4})/)?.[1] || ""
  );
}
export function bankName(iban: string) {
  const key = bankCode(iban);
  return key ? entities[key] || "Entidad " + key : "";
}
