export type Who = {
  uid: string;
  email: string;
  name: string;
  root: boolean;
  terminal: boolean;
};
export type Rights = {
  supervised?: boolean;
  admin: boolean;
  catalog: boolean;
  settings: boolean;
  enrol: boolean;
  cash: boolean;
  bar: boolean;
  wallet: boolean;
  gate: boolean;
  kitchen: boolean;
  guest: boolean;
  debit: boolean;
  tpv: boolean;
  fee_tpv: boolean;
  locale: string;
  labels: Record<string, string>;
  roles: string[];
  member: number;
};
export type BrandKit = {
  edition: number;
  font: string;
  backdrop: string;
  motif: string;
  card_color: string;
  card_title: string;
  welcome: string;
  ticket: string;
  signature: string;
  report: string;
};
export type LanguageOption = { name: string; base: "es" | "va" | "en" };
export type LanguageSettings = {
  choice: string;
  options: Record<string, LanguageOption>;
  terms: Record<string, string>;
};
export type Org = {
  languages: LanguageSettings;
  showcase?: { role: string; member: number };
  send_invite: boolean;
  kit: BrandKit;
  rights: Rights;
  years: number[];
  active: number;
  org: string;
  label: string;
  accent: string;
  emblem: string;
  revision: string;
};
export type Index = {
  local: boolean;
  paused: number;
  family_pending?: number;
  orgs: Org[];
  current: number;
  user: Who;
};
export type Member = {
  id: number;
  household: number;
  fullname: string;
  minor: number;
  enabled: number;
  pass: string;
};
export type Fee = {
  household: number;
  due: number;
  paid: number;
  award: number;
  balance: number;
};
export type Entry = {
  request_id: string;
  member_id: number;
  method: string;
  detail: string;
  instant: number;
  cents: number;
  points: number;
};
export type Item = {
  id: string;
  cost: number;
  stock: number;
  label: string;
  category: string;
};
export type Season = {
  yr: number;
  starts: string;
  ends: string;
  methods: string;
};
export type Data = {
  local: boolean;
  billing: import("./billing-model").BillingData;
  purse: import("./purse").Purse;
  inventory: import("./inventory-model").Inventory;
  shifts: import("./shifts-model").State;
  finance: import("./finance-model").State;
  messages: import("./messages-model").State;
  offline: import("./offline-model").State;
  visitors: import("./visitor-model").Visitors;
  pos: import("./pos-model").Pos;
  club: Club;
  revision: number;
  supportPending: boolean;
  notices: { id: string; title: string; body: string; expires: number }[];
  rights: Rights;
  season: Season;
  members: Member[];
  fees: Fee[];
  items: Item[];
  entries: Entry[];
};
export const money = (c: number) =>
  new Intl.NumberFormat("es-ES", {
    style: "currency",
    currency: "EUR",
    minimumFractionDigits: c % 100 ? 2 : 0,
    maximumFractionDigits: 2,
    useGrouping: "always",
  }).format(c === 0 ? 0 : c / 100);
export const number = (n: number) =>
  n.toLocaleString("es-ES", { useGrouping: "always" });
export const code = (id: number) => String(id).padStart(3, "0");
export const when = (n: number) =>
  new Intl.DateTimeFormat("es-ES", {
    day: "2-digit",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  }).format(new Date(n * 1000));
export const normalize = (s: string) =>
  s
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
export const states = ["Al día", "Parciales", "Sin pagar"];
export const state = (f: Fee) => (f.paid === f.due ? 0 : f.paid > 0 ? 1 : 2);
export const labelYear = (yr: number) => yr - 1 + " / " + yr;
export const memberLabel = (m: Member) =>
  code(m.id) + " · " + m.fullname + (m.minor ? " · Menor" : "");
export const id = () => crypto.randomUUID();
export const sum = (fees: Fee[], key: keyof Fee) =>
  fees.reduce((n, f) => n + f[key], 0);
export async function api<T>(url: string, body?: object): Promise<T> {
  const res = await fetch(url, {
    cache: "no-store",
    ...(body
      ? {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            "x-fila-client": "web",
          },
          body: JSON.stringify(body),
        }
      : {}),
  });
  if (!res.ok) {
    if (res.status === 401) window.dispatchEvent(new Event("fila-logout"));
    const data = await res.json().catch(() => ({}));
    throw Error(
      data.error ||
        "No se pudo completar la operación. Comprueba el servidor y los datos.",
    );
  }
  return res.json();
}
export type Term = {
  yr: number;
  begins: string;
  finishes: string;
  members: number;
  families: number;
  paid: number;
  due: number;
  consumed: number;
  posted: number;
  income: number;
  expenses: number;
  events: number;
};
export type Meeting = {
  id: string;
  title: string;
  place: string;
  begins: string;
  finishes: string;
  capacity: number;
  cancelled: number;
  taken: number;
  booked: number[];
  ended: boolean;
};
export type Application = {
  id: string;
  email: string;
  people: [string, boolean][];
  created: number;
};
export type Club = {
  supervision?: import("./supervision").Supervision | null;
  manual: boolean;
  policy?: { manual: number; imports: number; invites: number; code: string };
  calendar?: Term[];
  contacts?: [number, string][];
  renewable?: [number, string, number, number][];
  requests?: Application[];
  events?: Meeting[];
};
export type ClubProps = {
  data: Data;
  org: Org;
  busy: boolean;
  submit: (body: object, msg: string, year?: number) => Promise<void>;
};

export function yearBook(t: Term) {
  return t.posted > 0
    ? {
        income: t.income,
        expenses: t.expenses,
        result: t.income - t.expenses,
      }
    : null;
}

export function seasonsCsv(terms: Term[]) {
  const euros = (n: number) => (n / 100).toFixed(2).replace(".", ",");
  const rows = terms.map((t) => {
    const f = yearBook(t);
    return [
      labelYear(t.yr),
      t.members,
      t.families,
      euros(t.paid),
      t.consumed,
      t.posted,
      ...(f
        ? [euros(f.income), euros(f.expenses), euros(f.result)]
        : ["", "", ""]),
    ].join(";");
  });
  return (
    "\ufeff" +
    [
      "Temporada;Socios activos;Cuotas;Cuotas cobradas (EUR);Consumo (pt);Asientos;Ingresos (EUR);Gastos (EUR);Resultado (EUR)",
      ...rows,
    ].join("\r\n")
  );
}
