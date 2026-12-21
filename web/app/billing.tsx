import { Mandates } from "./mandates";
import { navigate } from "./motion";
import { CashDestination } from "./cash-destination";
import { useText, translateLabels } from "./language";
import { useState, FormEvent } from "react";
import {
  Landmark,
  CircleDollarSign,
  FileCheck2,
  ArrowRight,
  ChevronRight,
  Settings2,
  Plus,
  Download,
  FileUp,
  WalletCards,
  ReceiptText,
  HandCoins,
  Check,
} from "lucide-react";
import { Terminal } from "./checkout";
import { TopupAdmin } from "./topups";
import { channelName, paymentStatus } from "./billing-model";
import { AgeEditor, AssignFee, Breakdown, readBands } from "./fee-pricing";
import { OfferedPlans, PlanEditor, PlanChoice } from "./payment-plans";
import { BankInbox } from "./bank-inbox";
import { BankXml } from "./bank-xml";
import {
  batchReview,
  bookings,
  bankName,
  bankCode,
  ruralBank,
} from "./billing-model";
import { Modal, SearchBox } from "./common";
import { money, number, when, code, normalize, Data, Member } from "./model";

import type {
  Quote,
  Receipt,
  Rules,
  Line,
  Rate,
  BillingData,
  BillResult,
} from "./billing-model";
type Props = {
  data: Data;
  documents: (v: object) => Promise<BillResult>;
  submit: (v: object) => Promise<BillResult>;
  busy: boolean;
  archived: boolean;
  pay: (m?: Member) => void;
};
const baseStatuses: Record<string, string> = {
  pending: "Pendiente",
  prepared: "En remesa",
  sent: "Enviado",
  waiting: "En espera",
  confirmed: "Confirmado",
  returned: "Devuelto",
  cancelled: "Anulado",
};
const tabs = ["Recibos", "Tipos de cuota", "Domiciliaciones", "Banco y XML"];
const tabIcons = [ReceiptText, WalletCards, Landmark, FileCheck2];
const labels: Record<string, string> = {
  terminal: "TPV de cuotas",
  rate: "Nuevo tipo de cuota",
  assign: "Asignar tipo de cuota",
  extend: "Prorrogar pago",
  rules: "Reglas de cobro",
  detail: "Detalle del recibo",
  confirm: "Confirmar recibo",
  return: "Devolver o anular",
  retry: "Reintentar recibo",
  account: "Añadir cuenta de cobro",
  mandate: "Registrar mandato",
  revoke: "Revocar mandato",
  batch: "Preparar remesa SEPA",
  send: "Registrar presentación de la remesa",
  cancel: "Anular remesa",
  statement: "Importar Norma 43",
  link: "Conciliar movimiento",
  link_group: "Conciliar remesa",
  booking: "Tipo de apunte SEPA",
};
const waiting = (r: Receipt) =>
  ["pending", "prepared", "sent", "waiting"].includes(r.status);
function date(s: string) {
  return s.split("-").reverse().join("/");
}
function download(id: string, xml: string) {
  const src = URL.createObjectURL(new Blob([xml], { type: "application/xml" })),
    a = document.createElement("a");
  a.href = src;
  a.download = id + ".xml";
  a.click();
  setTimeout(() => URL.revokeObjectURL(src), 10000);
}
export function Schedule({ q }: { q: Quote }) {
  const tr = useText();

  if (!q) return null;
  return (
    <div className="bill-schedule">
      <strong>
        {q.title || "Periodo de cobro"} {tr("· hasta el")} {date(q.due_date)}
      </strong>
      {q.calculation && (
        <details>
          <summary>{tr("Cómo se calculó la cuota")}</summary>
          <Breakdown value={q.calculation} />
        </details>
      )}
      {q.pending > 0 && (
        <p>
          {money(q.pending)} {tr("pendientes de confirmación")}
        </p>
      )}
      {q.late > 0 && (
        <p>
          {tr("Recargo incluido al pagar fuera de plazo ·")} {money(q.late)}
        </p>
      )}
      {q.recovery && (
        <p>
          {q.recovery === "reverse"
            ? tr("Reversión de puntos") + " · −" + number(q.spent) + " pt"
            : q.recovery === "debt"
              ? tr("Deuda pendiente · consumo bloqueado")
              : tr("Puntos retenidos por devolución")}
        </p>
      )}
      {q.blocked && q.left > 0 && (
        <p>{tr("Cobro fuera de plazo. Consulta con administración.")}</p>
      )}
      {q.schedule.length > 0 && (
        <details>
          <summary>
            {q.schedule.length === 1
              ? tr("Pago único")
              : q.schedule.length + " " + tr("plazos")}
            {q.next > 0 ? " · " + tr("siguiente") + " " + money(q.next) : ""}
          </summary>
          {q.schedule.map(([s, c], i) => (
            <div className="line" key={i}>
              <span>
                {i + 1} · {date(s)}
              </span>
              <b>{money(c)}</b>
            </div>
          ))}
        </details>
      )}
    </div>
  );
}
function Field({
  label,
  name,
  type = "text",
  value,
  min = 0,
  max,
  optional = false,
}: {
  label: string;
  name: string;
  type?: string;
  value?: number | string;
  min?: number;
  max?: number;
  optional?: boolean;
}) {
  return (
    <label>
      {label}
      <input
        type={type === "money" ? "number" : type}
        name={name}
        defaultValue={value}
        required={!optional}
        min={["money", "number"].includes(type) ? min : undefined}
        step={type === "money" ? "0.01" : undefined}
        max={max}
        maxLength={180}
      />
    </label>
  );
}
function BankField({ creditor }: { creditor: boolean }) {
  const [code, setCode] = useState("");
  const [bank, setBank] = useState("");
  return (
    <label>
      IBAN
      <input
        name="iban"
        required
        autoComplete="off"
        maxLength={42}
        spellCheck={false}
        onChange={(event) => {
          setCode(bankCode(event.currentTarget.value));
          setBank(bankName(event.currentTarget.value));
        }}
      />
      <small aria-live="polite">
        {bank && code + " · " + bank}
        {creditor && ruralBank(code) && " · Grupo Caja Rural · Ruralvía"}
      </small>
    </label>
  );
}
function Settings({ v, production }: { v: Rules; production?: boolean }) {
  const tr = useText();

  return (
    <>
      <p className="hint">{tr("Las reglas se aplican a recibos nuevos.")}</p>
      <div className="fields">
        {[
          ["cash", "Efectivo"],
          ["tpv", "TPV"],
        ].map(([k, label]) => (
          <label key={k}>
            {tr(label)}
            <select name={k} defaultValue={k === "cash" ? v.cash : v.tpv}>
              <option value="instant">{tr("Inmediato")}</option>
              <option value="manual">{tr("Manual")}</option>
            </select>
          </label>
        ))}
      </div>
      {production ? (
        <input type="hidden" name="gateway" value="local" />
      ) : (
        <label>
          {tr("Simulador TPV")}
          <select name="gateway" defaultValue={v.gateway}>
            <option value="local">{tr("Local")}</option>
            <option value="stripe">{tr("Stripe · simulado")}</option>
            <option value="redsys">{tr("Redsys · simulado")}</option>
            <option value="bizum">{tr("Bizum · simulado")}</option>
          </select>
        </label>
      )}
      <label>
        {tr("Domiciliación")}
        <select name="debit" defaultValue={v.debit}>
          <option value="bank">{tr("Con confirmación bancaria")}</option>
          <option value="sent">{tr("Al marcar el envío")}</option>
          <option value="delay">
            {tr("Tras la confirmación y la espera")}
          </option>
        </select>
      </label>
      <div className="fields">
        <Field
          type="number"
          label={tr("Días de espera")}
          name="delay"
          min={1}
          max={90}
          value={v.delay}
        />
        <Field
          type="money"
          label={tr("Gastos de devolución (€)")}
          name="costs"
          value={v.costs / 100}
        />
      </div>
      <label>
        {tr("Si devuelven un recibo")}
        <select name="returns" defaultValue={v.returns}>
          <option value="freeze">{tr("Retener puntos restantes")}</option>
          <option value="reverse">
            {tr("Revertir y mostrar puntos consumidos")}
          </option>
          <option value="debt">
            {tr("Registrar deuda y bloquear consumos")}
          </option>
        </select>
      </label>
      <label className="check">
        <input type="checkbox" name="mixed" defaultChecked={v.mixed} />
        {tr("Permitir combinar métodos en la cuota")}
      </label>
    </>
  );
}
export function Billing({
  data,
  submit,
  documents,
  busy,
  archived,
  pay,
}: Props) {
  const tr = useText();
  const statuses = translateLabels(tr, baseStatuses);

  const b = data.billing,
    { receipts, accounts, mandates, batches, rates, lines } = b;
  const [tab, setTab] = useState(0),
    [form, open] = useState(""),
    [selected, pick] = useState<Receipt>(),
    [line, choose] = useState<Line>(),
    [target, setTarget] = useState(""),
    [error, err] = useState(""),
    [search, filter] = useState(""),
    [state, setState] = useState(""),
    [limit, more] = useState(25),
    [info, tell] = useState("");
  const rural = (id: string) => ruralBank(b.bankCodes?.[id]);
  const hasRural = accounts.some(([id]) => rural(id));
  const presenting = batches.find(([id]) => id === target);
  const names = new Map(data.members.map((m) => [m.id, m.fullname]));
  const family = (n: number) =>
    "#" + code(n) + " · " + (names.get(n) || "Sin ficha");
  const order = selected
    ? b.orders?.find((o) => o.reference === selected.reference)
    : undefined;
  const pending = receipts.filter(waiting),
    due = data.fees.reduce((s, f) => s + f.due - f.paid, 0),
    unconfirmed = pending.reduce((s, r) => s + r.cents, 0);
  const filtered = receipts.filter(
    (r) =>
      (!state || (state === "open" && waiting(r)) || state === r.status) &&
      normalize(
        family(r.household) + " " + r.reference + " " + r.method,
      ).includes(normalize(search.trim())),
  );
  const actionable = receipts.filter(
    (r) =>
      r.method === "Domiciliación" &&
      r.provider !== "stripe_live_sepa" &&
      r.status === "pending" &&
      mandates.some((m) => m[0] === r.household && !m[4]),
  );
  const accountFor = new Map(
    (b.documents?.entries || [])
      .filter((d) => d.status === "active")
      .map((d) => [d.household, d.account]),
  );
  const batchAccount = target || accounts[0]?.[0];
  const forAccount = actionable.filter(
    (v) =>
      !accountFor.has(v.household) ||
      accountFor.get(v.household) === batchAccount,
  );
  const households = data.members.filter(
    (m) => m.id === m.household && m.enabled,
  );
  const dialog = (name: string, id = "") => {
    err("");
    tell("");
    setTarget(id);
    open(name);
  };
  const change = async (body: object) => {
    err("");
    tell("");
    try {
      const result = await submit(body);
      if (result.xml && result.id) download(result.id, result.xml);
      tell(
        result.added !== undefined
          ? result.added +
              " nuevos · " +
              result.duplicates +
              " duplicados · " +
              result.matched +
              " conciliados"
          : result.xml
            ? b.production
              ? "Remesa XML descargada"
              : "Remesa XML descargada para pruebas"
            : "Cambio guardado",
      );
      open("");
    } catch (e) {
      err((e as Error).message);
    }
  };
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const field = (k: string) => String(f.get(k) || "").trim(),
      n = (k: string) => Number(field(k)),
      c = (k: string) => Math.round(n(k) * 100);
    const action = form,
      reason = field("reason"),
      household = n("household"),
      reference = selected?.reference;
    switch (form) {
      case "rules":
        return change({
          action,
          rules: {
            cash: field("cash"),
            tpv: field("tpv"),
            debit: field("debit"),
            delay: n("delay"),
            gateway: field("gateway"),
            mixed: f.has("mixed"),
            returns: field("returns"),
            costs: c("costs"),
          },
        });
      case "rate":
        return change({
          action,
          rate: {
            title: field("title"),
            base: c("base"),
            adult: c("adult"),
            minor: c("minor"),
            discount: c("discount"),
            discount_bp: c("discount_bp"),
            bands: readBands(f),
            award: n("award"),
            min: n("min"),
            max: n("max"),
            plan: n("plan"),
            plans: f.getAll("plans").map(Number),
            balance_mode: field("balance_mode"),
            opens: field("opens"),
            closes: field("closes"),
            grace: n("grace"),
            penalty: c("penalty"),
            percent: f.has("percent"),
          },
        });
      case "extend":
        return change({ action, household, until: field("until"), reason });
      case "account":
        return change({
          action,
          account: {
            label: field("label"),
            holder: field("holder"),
            iban: field("iban"),
            identifier: field("identifier"),
            booking: field("booking"),
          },
        });
      case "booking":
        return change({ action, account: target, booking: field("booking") });
      case "link_group":
        return change({ action, line: line?.[0], batch: target, reason });
      case "mandate":
        return change({
          action,
          mandate: {
            household,
            holder: field("holder"),
            iban: field("iban"),
            reference: field("reference"),
            signed: field("signed"),
            evidence: field("evidence"),
          },
        });
      case "revoke":
        return change({ action, reference: target });
      case "batch":
        return change({
          action,
          account: field("account"),
          date: field("date"),
          receipts: f.getAll("receipt"),
        });
      case "send":
      case "cancel":
        return change({
          action: "send",
          id: target,
          send: action === "send",
          submission: field("submission") || undefined,
        });
      case "confirm":
        return change({ action, reference, reason, force: f.has("force") });
      case "return":
        return change({
          action,
          reference,
          reason,
          till: field("till") || undefined,
        });
      case "retry":
        return change({ action, reference, reason });
      case "link":
        return change({
          action,
          line: line?.[0],
          reference: field("ref"),
          reason,
        });
      case "statement": {
        const file = f.get("statement") as File;
        if (file.size > 1048576) {
          err("El archivo supera 1 MB.");
          return;
        }
        try {
          const bytes = await file.arrayBuffer();
          let text: string;
          try {
            text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
          } catch {
            text = new TextDecoder("windows-1252").decode(bytes);
          }
          return change({
            action,
            text,
            auto: f.has("auto"),
            account: field("account") === "all" ? undefined : field("account"),
          });
        } catch {
          err("No se pudo leer el extracto.");
        }
      }
    }
  }
  const householdSelect = (
    <label>
      {tr("Responsable")}
      <select name="household" required defaultValue="">
        <option value="" disabled>
          {tr("Elige una cuota")}
        </option>
        {households.map((m) => (
          <option key={m.id} value={m.id}>
            {family(m.id)}
          </option>
        ))}
      </select>
    </label>
  );
  const reason = (
    <Field name="reason" label={tr("Motivo para el registro de actividad")} />
  );
  const action = (key: string, label = labels[key]) => (
    <button
      type="button"
      className="secondary"
      disabled={busy}
      onClick={() => dialog(key)}
    >
      {tr(label)}
    </button>
  );
  const tabsHeader = (
    <div className="billing-tabs">
      {tabs.map((t, i) => {
        const Icon = tabIcons[i];
        return (
          <button
            key={t}
            aria-pressed={tab === i}
            onClick={() => {
              navigate(
                () => {
                  setTab(i);
                  err("");
                  tell("");
                },
                null,
                "billing",
              );
            }}
          >
            <Icon size={16} />
            {tr(t)}
            {tab === i && <span className="bill-cursor" aria-hidden />}
          </button>
        );
      })}
    </div>
  );
  const controls = (mode: string, label: string, disabled = false) => (
    <button
      className="primary"
      disabled={disabled || busy}
      onClick={() => dialog(mode)}
    >
      <Plus size={16} />
      {tr(label)}
    </button>
  );
  const byRef = new Map(receipts.map((r) => [r.reference, r]));
  const allocations = new Map<string, Receipt[]>();
  for (const [id, ref] of b.allocations) {
    const receipt = byRef.get(ref);
    if (!receipt) continue;
    if (!allocations.has(id)) allocations.set(id, []);
    allocations.get(id)!.push(receipt);
  }
  const receiptList = (items: Receipt[]) =>
    items.map((r) => (
      <div className="bill-record" key={r.reference}>
        <div>
          <strong>{family(r.household)}</strong>
          <small>
            {r.reference} · {statuses[r.status]}
          </small>
        </div>
        <b>{money(r.cents)}</b>
      </div>
    ));
  const groupAction = (l: Line) => {
    const review = batchReview(b, l);
    if (review === null)
      return (
        <small>
          {tr("Revisar con el banco · remesa sin coincidencia única")}
        </small>
      );
    return (
      <button
        className="link"
        disabled={busy}
        onClick={() => {
          choose(l);
          if (review) dialog("link_group", review.id);
          else dialog("link");
        }}
      >
        {review
          ? "Revisar remesa · " +
            review.items.length +
            (review.items.length === 1 ? " recibo" : " recibos")
          : tr("Conciliar")}
      </button>
    );
  };
  const empty = (text: string) => <p className="empty">{tr(text)}</p>;
  return (
    <div className="stack billing">
      <div className="bill-stats">
        {(
          [
            [CircleDollarSign, "Pendiente de cobro", money(due - unconfirmed)],
            [HandCoins, "Por confirmar", money(unconfirmed)],
            [
              FileCheck2,
              "Sin conciliar",
              number(lines.filter((l) => !l[5]).length),
            ],
          ] as const
        ).map(([Icon, label, v]) => (
          <div key={String(label)} className="card row">
            <span>
              <Icon size={22} />
            </span>
            <div>
              <small>{tr(String(label))}</small>
              <b>{String(v)}</b>
            </div>
          </div>
        ))}
      </div>
      {!form && error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {info && (
        <p role="status" className="note row">
          <Check size={18} />
          {info}
        </p>
      )}
      <section className="card">
        {tabsHeader}
        {tab === 0 && (
          <>
            <div className="line bill-head">
              <div className="club-actions">
                <SearchBox
                  placeholder={tr("Responsable, método o referencia")}
                  value={search}
                  set={filter}
                />
                <select
                  aria-label={tr("Estado del recibo")}
                  value={state}
                  onChange={(e) => setState(e.target.value)}
                >
                  <option value="">{tr("Todos los estados")}</option>
                  <option value="open">{tr("Por confirmar")}</option>
                  {Object.entries(statuses).map(([v, k]) => (
                    <option value={v} key={v}>
                      {k}
                    </option>
                  ))}
                </select>
              </div>
              {!archived && (
                <div className="club-actions">
                  {(b.production || data.rights.tpv || b.terminal) && (
                    <button className="link" onClick={() => dialog("terminal")}>
                      <WalletCards size={17} />{" "}
                      {b.terminal
                        ? b.production
                          ? tr("TPV · Producción")
                          : b.terminal.adapter === "stripe-test"
                            ? tr("Stripe · Pruebas")
                            : tr("Redsys · Pruebas")
                        : tr("TPV de cuotas")}
                    </button>
                  )}
                  <button className="link" onClick={() => dialog("rules")}>
                    <Settings2 size={17} />
                    {tr("Reglas")}
                  </button>
                  {data.rights.cash &&
                    b.quotes.some((q) => !q.blocked && q.left > 0) && (
                      <button className="primary" onClick={() => pay()}>
                        <Plus size={16} />
                        {tr("Registrar cobro")}
                      </button>
                    )}
                </div>
              )}
            </div>
            {b.production && (
              <TopupAdmin
                billing={b}
                busy={busy}
                archived={archived}
                change={change}
              />
            )}
            {filtered.slice(0, limit).map((r) => (
              <button
                className="bill-receipt"
                key={r.reference}
                aria-haspopup="dialog"
                onClick={(event) => {
                  const amount = event.currentTarget.querySelector("b");
                  navigate(
                    () => {
                      pick(r);
                      dialog("detail");
                    },
                    amount,
                    "receipt",
                  );
                }}
              >
                <span>
                  {names.get(r.household)}
                  <small>
                    #{code(r.household)} · {r.reference}
                  </small>
                </span>
                <span>
                  {r.provider === "stripe_live_sepa"
                    ? tr("Domiciliación SEPA · Stripe")
                    : r.method}
                  <small>{when(r.created)}</small>
                </span>
                <span className={"bill-status " + r.status}>
                  {statuses[r.status]}
                </span>
                <b>{money(r.cents)}</b>
                <ChevronRight size={17} />
              </button>
            ))}
            {!filtered.length && empty("No hay recibos para esta selección.")}
            {filtered.length > limit && (
              <button className="more" onClick={() => more(limit + 50)}>
                {tr("Ver más recibos")}
              </button>
            )}
          </>
        )}
        {tab === 1 && (
          <div className="padding stack">
            <div className="line bill-wrap">
              <h2>{tr("Tipos de cuota")}</h2>
              {!archived && (
                <div className="club-actions">
                  {action("extend", "Prórroga")}
                  {controls("rate", "Nuevo tipo")}
                </div>
              )}
            </div>
            <p className="hint">
              {tr(
                "Asigna un tipo antes del primer cobro. Se calcula según los integrantes activos en ese momento. Las cuotas sin tipo usan el importe de alta y el periodo de cobro de la cábila.",
              )}
            </p>
            {rates.map(({ code, rate: r }) => (
              <div key={code} className="bill-record">
                <div>
                  <strong>
                    {r.title} · {r.award} pt
                    {r.bands?.some((b) => b.bonus > 0) && " + puntos por edad"}
                  </strong>
                  <small>
                    {r.min} {tr("a")} {r.max} {tr("integrantes ·")}{" "}
                    {r.plan === 0
                      ? tr("Aportaciones libres")
                      : r.plan === 1
                        ? tr("Pago único")
                        : r.plan + " plazos"}{" "}
                    · {date(r.opens)} — {date(r.closes)}
                  </small>
                  <small>
                    {money(r.base)} {tr("de base +")} {money(r.adult)}{" "}
                    {tr("por adulto +")} {money(r.minor)} {tr("por menor −")}{" "}
                    {money(r.discount)} {tr("de descuento fijo")}
                    {r.discount_bp
                      ? " · " + number(r.discount_bp / 100) + " % adicional"
                      : ""}
                  </small>
                  <OfferedPlans rate={r} />
                  {r.bands?.map((b) => (
                    <small key={b.from}>
                      {b.from}–{b.to} {tr("años ·")} {money(b.cents)}{" "}
                      {tr("por persona")}
                      {b.bonus > 0 && " · +" + number(b.bonus) + " pt"}
                    </small>
                  ))}
                </div>
                {!archived && (
                  <button
                    className="link"
                    onClick={() => dialog("assign", code)}
                  >
                    {tr("Asignar")} <ArrowRight size={16} />
                  </button>
                )}
              </div>
            ))}
            <h2>{tr("Vencimientos")}</h2>
            {b.quotes
              .filter((q) => q.left > 0)
              .sort((a, b) => a.due_date.localeCompare(b.due_date))
              .map((q) => (
                <div className="bill-record" key={q.household}>
                  <div>
                    <strong>{family(q.household)}</strong>
                    <small>
                      {q.title || "General"} · {date(q.due_date)}{" "}
                      {q.blocked
                        ? tr("· Fuera de plazo")
                        : q.late
                          ? tr("· Con recargo")
                          : ""}
                    </small>
                  </div>
                  {q.calculation && (
                    <details className="bill-schedule">
                      <summary>{tr("Desglose inicial")}</summary>
                      <Breakdown value={q.calculation} />
                    </details>
                  )}
                  {!archived && !!q.choices?.length && (
                    <PlanChoice
                      q={q}
                      submit={submit}
                      busy={busy}
                      name={family(q.household)}
                    />
                  )}
                  <b>{money(q.left)}</b>
                </div>
              ))}
          </div>
        )}
        {tab === 2 && (
          <div className="padding stack">
            <div className="line bill-wrap">
              <h2>{tr("Cuentas de cobro")}</h2>
              {!archived && controls("account", "Añadir cuenta")}
            </div>
            {accounts.map(([id, label, ending, booking]) => (
              <div className="bill-record" key={id}>
                <span className="row">
                  <Landmark size={17} />
                  {label}
                </span>
                <div>
                  <b>•••• {ending}</b>
                  {rural(id) && (
                    <small>
                      {rural(id)} · {b.bankCodes?.[id]}
                    </small>
                  )}
                  <small>{bookings[booking]}</small>
                </div>
                {!archived && (
                  <button
                    className="link"
                    disabled={busy}
                    onClick={() => dialog("booking", id)}
                  >
                    {tr("Cambiar apunte")}
                  </button>
                )}
              </div>
            ))}
            {hasRural && b.production && (
              <details className="bill-schedule">
                <summary>
                  {tr(
                    "Grupo Caja Rural · Cómo presentar la remesa en Ruralvía",
                  )}
                </summary>
                <ol>
                  <li>
                    {tr(
                      "Selecciona la cuenta de cobro y descarga el XML SEPA Core. Confirma con tu caja que admite pain.008.001.08.",
                    )}
                  </li>
                  <li>
                    {tr(
                      "En Ruralvía Empresas abre Cobros y pagos → Cobros → Remesas de recibos (N19). Adjunta el XML y utiliza el identificador de la remesa como descripción.",
                    )}
                  </li>
                  <li>
                    {tr(
                      "Revisa cuenta, fecha, número de recibos e importe antes de firmar. Conserva el justificante y elige Registrar presentación en Filà.",
                    )}
                  </li>
                  <li>
                    {tr(
                      "En Banco y XML importa el extracto Norma 43 de la misma cuenta y revisa los abonos y devoluciones.",
                    )}
                  </li>
                </ol>
                <a
                  className="link"
                  href="https://cajarural.ruralvia.com/sites/default/files/campanas/2023/044-cierre-web-clasica/gestion-ficheros/fichero-19.pdf"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {tr("Manual de Ruralvía Empresas · PDF")}
                </a>
              </details>
            )}
            {!accounts.length && (
              <p className="hint">
                {tr(
                  "Registra una cuenta española para generar remesas y conciliar extractos.",
                )}
              </p>
            )}
            {!archived && (
              <Mandates admin data={data} busy={busy} submit={documents} />
            )}
            <div className="line bill-wrap">
              <h2>{tr("Mandatos")}</h2>
              {!archived &&
                controls("mandate", "Registrar mandato", !data.rights.debit)}
            </div>
            {mandates.map(([h, id, end, signed, revoked]) => (
              <div className="bill-record" key={id}>
                <div>
                  {family(h)}
                  <small>
                    {id} · •••• {end} · {date(signed)}
                  </small>
                </div>
                {revoked ? (
                  <small>{tr("Revocado")}</small>
                ) : (
                  !archived && (
                    <button
                      className="link"
                      onClick={() => dialog("revoke", id)}
                    >
                      {tr("Revocar")}
                    </button>
                  )
                )}
              </div>
            ))}
            <div className="line bill-wrap">
              <h2>{tr("Remesas SEPA")}</h2>
              {!archived &&
                controls(
                  "batch",
                  "Preparar remesa",
                  !accounts.length || !actionable.length || !data.rights.debit,
                )}
            </div>
            <p className="hint">
              {actionable.length} {tr("recibos pendientes con mandato activo.")}{" "}
              {b.production
                ? tr(
                    "Presenta el fichero en tu banca electrónica y registra aquí el justificante.",
                  )
                : tr(
                    "Los archivos de prueba contienen datos de cuentas. No los presentes al banco.",
                  )}
            </p>
            {batches.map(([id, account, d, amount, qty, sent]) => (
              <div className="bill-record" key={id}>
                <div>
                  <strong>
                    {money(amount)} · {qty}{" "}
                    {qty === 1 ? tr("recibo") : tr("recibos")}
                  </strong>
                  <small>
                    {id} · {date(d)} ·{" "}
                    {accounts.find((a) => a[0] === account)?.[1]} ·{" "}
                    {rural(account) && "Ruralvía · N19 · "}
                    {sent < 0
                      ? tr("Anulada")
                      : sent
                        ? b.submissions?.[id]
                          ? "Presentada · " + b.submissions[id].reference
                          : tr("Envío simulado")
                        : tr("Preparada")}
                  </small>
                </div>
                <div className="club-actions">
                  {sent >= 0 && (
                    <button
                      className="link"
                      disabled={busy}
                      onClick={() => change({ action: "download", id })}
                    >
                      <Download size={15} />
                      XML
                    </button>
                  )}
                  {!sent && !archived && (
                    <>
                      <button
                        className="link"
                        onClick={() => dialog("cancel", id)}
                      >
                        {tr("Anular")}
                      </button>
                      <button
                        className="link"
                        disabled={!data.rights.debit}
                        onClick={() => dialog("send", id)}
                      >
                        {b.production
                          ? tr("Registrar presentación")
                          : tr("Simular envío")}
                      </button>
                    </>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
        {tab === 3 && (
          <div className="padding stack">
            <div className="line bill-wrap">
              <h2>{tr("Movimientos bancarios")}</h2>
              {!archived && (
                <div className="club-actions">
                  <BankXml
                    accounts={accounts}
                    family={family}
                    busy={busy}
                    submit={submit}
                    tell={tell}
                  />
                  <button
                    className="primary"
                    disabled={!accounts.length}
                    onClick={() => dialog("statement")}
                  >
                    <FileUp size={17} />
                    {tr("Importar Norma 43")}
                  </button>
                </div>
              )}
            </div>
            <p className="hint">
              {!accounts.length
                ? tr("Primero añade una cuenta en Domiciliaciones. ")
                : ""}
              {tr(
                "Los cargos y abonos se comprueban por separado. Los movimientos ya importados se omiten.",
              )}
            </p>
            {b.production && b.inbox && accounts.length > 0 && (
              <BankInbox
                data={b.inbox}
                accounts={accounts}
                debit={data.rights.debit}
                busy={busy}
                archived={archived}
                submit={submit}
              />
            )}
            {b.incidents.length > 0 && (
              <details className="bill-schedule">
                <summary>
                  {tr("Rechazos y devoluciones pain.002 ·")}{" "}
                  {b.incidents.length}
                </summary>
                {b.incidents.map(([ref, kind, reason, instant]) => (
                  <div key={ref} className="bill-record">
                    <div>
                      <strong>
                        {kind === "return" ? tr("Devolución") : tr("Rechazo")} ·{" "}
                        {reason}
                      </strong>
                      <small>
                        {ref} · {when(instant)}
                      </small>
                    </div>
                    <span>
                      {byRef.has(ref) && family(byRef.get(ref)!.household)}
                    </span>
                  </div>
                ))}
              </details>
            )}
            {!lines.length && empty("Aún no hay extractos en esta temporada.")}
            {lines.map((l) => (
              <div className="bill-record" key={l[0]}>
                <div>
                  <strong>
                    {date(l[2])} · {money(l[3])} ·{" "}
                    {accounts.find((a) => a[0] === l[1])?.[1]}
                  </strong>
                  <small>{l[4] || "Sin concepto"}</small>
                </div>
                {l[5] ? (
                  <details className="bill-schedule">
                    <summary>
                      {tr("Conciliado ·")} {l[5]}
                    </summary>
                    {receiptList(allocations.get(l[0]) ?? [])}
                  </details>
                ) : (
                  !archived && groupAction(l)
                )}
              </div>
            ))}
          </div>
        )}
      </section>
      {form && (
        <Modal
          title={tr(labels[form])}
          close={() => {
            if (!busy) dialog("");
          }}
        >
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {form === "assign" ? (
            <AssignFee
              key={target + "-" + data.revision}
              data={data}
              busy={busy}
              submit={submit}
              target={target}
              done={() => {
                open("");
                tell("Tipo de cuota asignado");
              }}
            />
          ) : form === "terminal" ? (
            <Terminal b={b} busy={busy} change={change} />
          ) : form === "detail" && selected ? (
            <div className="stack">
              <div className="note receipt-detail">
                <strong>{family(selected.household)}</strong>
                <b className="receipt-amount">{money(selected.cents)}</b>
                <p>
                  {selected.method} · {statuses[selected.status]}
                </p>
                <small>
                  {selected.reference} · {when(selected.created)}
                </small>
              </div>
              {order && (
                <p>
                  {tr(channelName[order.channel])} · {order.code} ·{" "}
                  {tr(paymentStatus(order))}
                </p>
              )}
              {selected.reason && <p>{selected.reason}</p>}
              {selected.release_at > 0 && (
                <p>
                  {tr("Fin de la espera ·")} {when(selected.release_at)}
                </p>
              )}
              <Schedule
                q={b.quotes.find((q) => q.household === selected.household)!}
              />
              {!archived && (
                <>
                  {waiting(selected) &&
                    (!order || order.status === "authorized") &&
                    selected.status !== "prepared" &&
                    action(
                      "confirm",
                      selected.status === "waiting"
                        ? "Autorizar excepción"
                        : "Confirmar cobro",
                    )}
                  {(order?.channel !== "stripe_live_sepa" ||
                    !order.debit_phase ||
                    order.debit_phase === "paid") &&
                    ["confirmed", "sent", "waiting", "pending"].includes(
                      selected.status,
                    ) &&
                    action(
                      "return",
                      selected.status === "confirmed"
                        ? "Registrar devolución"
                        : "Anular recibo",
                    )}
                  {selected.method === "Domiciliación" &&
                    selected.provider !== "stripe_live_sepa" &&
                    ["returned", "cancelled"].includes(selected.status) &&
                    action("retry")}
                </>
              )}
            </div>
          ) : (
            <form className="bill-form" onSubmit={save}>
              {form === "rules" && (
                <>
                  {b.terminal && (
                    <p className="note">
                      {b.production
                        ? tr("TPV de producción.")
                        : tr("El TPV de pruebas está activo.")}{" "}
                      {tr(
                        "El ajuste inmediato confirma el recibo al recibir una autorización válida. El ajuste manual requiere además la aprobación de tesorería.",
                      )}
                    </p>
                  )}
                  <Settings v={b.rules} production={b.production} />
                </>
              )}
              {form === "return" && order && (
                <p className="note">
                  {tr(
                    "Comprueba este pedido en el terminal antes de continuar. Esta acción modifica el saldo local de Filà. No ordena una anulación ni una devolución al proveedor.",
                  )}
                </p>
              )}
              {form === "rate" && (
                <>
                  <Field name="title" label={tr("Nombre de la cuota")} />
                  <div className="fields">
                    {(
                      [
                        ["base", "Base (€)", 150],
                        ["adult", "Por adulto (€)", 0],
                        ["minor", "Por menor (€)", 0],
                        ["discount", "Descuento (€)", 0],
                      ] as const
                    ).map(([name, label, v]) => (
                      <Field
                        type="money"
                        key={name}
                        name={name}
                        label={tr(label)}
                        value={v}
                      />
                    ))}
                    <Field
                      name="min"
                      label={tr("Mínimo de personas")}
                      type="number"
                      min={1}
                      max={12}
                      value={1}
                    />
                    <Field
                      name="max"
                      label={tr("Máximo de personas")}
                      type="number"
                      min={1}
                      max={12}
                      value={12}
                    />
                    <Field
                      name="award"
                      label={tr("Puntos")}
                      type="number"
                      value={75}
                    />
                  </div>
                  <label>
                    {tr("Descuento adicional (%)")}
                    <input
                      type="number"
                      step="0.01"
                      min={0}
                      max={100}
                      name="discount_bp"
                      defaultValue="0"
                      required
                    />
                  </label>
                  <small>
                    {tr(
                      "El porcentaje se aplica después del descuento fijo sobre el total familiar.",
                    )}
                  </small>
                  <AgeEditor />
                  <label>
                    {tr("Saldo de puntos")}
                    <select name="balance_mode">
                      <option value="shared">{tr("Común")}</option>
                      <option value="individual">{tr("Individual")}</option>
                      <option value="mixed">{tr("Mixto")}</option>
                    </select>
                  </label>
                  <PlanEditor />
                  <div className="fields">
                    <Field
                      name="opens"
                      label={tr("Desde")}
                      type="date"
                      value={data.season.starts}
                    />
                    <Field
                      name="closes"
                      label={tr("Hasta")}
                      type="date"
                      value={data.season.ends}
                    />
                    <Field
                      name="grace"
                      label={tr("Días de gracia")}
                      type="number"
                      value={0}
                    />
                    <Field
                      name="penalty"
                      label={tr("Recargo (€ o %)")}
                      type="money"
                      value={0}
                    />
                  </div>
                  <label className="check">
                    <input type="checkbox" name="percent" />
                    {tr("Aplicar el recargo como porcentaje")}
                  </label>
                  <p className="hint">
                    {tr(
                      "Sin recargo, el cobro se bloquea después del periodo de gracia. Si hay recargo se aplica una sola vez.",
                    )}
                  </p>
                </>
              )}
              {form === "extend" && (
                <>
                  {householdSelect}
                  <Field
                    name="until"
                    label={tr("Nueva fecha límite")}
                    type="date"
                  />
                  {reason}
                </>
              )}
              {["confirm", "return", "retry"].includes(form) && (
                <>
                  <p>
                    {selected?.reference} · {money(selected!.cents)} ·{" "}
                    {family(selected!.household)}
                  </p>
                  {reason}
                  {form === "confirm" && selected?.rule === "delay" && (
                    <label className="check">
                      <input
                        type="checkbox"
                        name="force"
                        required={selected.status === "waiting"}
                      />
                      {tr("Autorizar el cobro sin esperar los")}{" "}
                      {selected.delay_days} {tr("días")}
                    </label>
                  )}
                  {form === "return" && selected && (
                    <CashDestination
                      data={data}
                      refund={{ kind: "fee", source: selected.reference }}
                    />
                  )}
                  {form === "return" && (
                    <p className="hint">
                      {tr(
                        "Si la cuota se completó se retirará el saldo de cuota disponible. Las consumiciones anteriores se conservan.",
                      )}
                    </p>
                  )}
                </>
              )}
              {(form === "booking" || form === "account") && (
                <>
                  <label>
                    {tr("Apuntes para nuevas remesas")}
                    <select
                      name="booking"
                      defaultValue={
                        accounts.find((a) => a[0] === target)?.[3] ?? "single"
                      }
                    >
                      {Object.entries(bookings).map(([v, label]) => (
                        <option key={v} value={v}>
                          {label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <p className="hint">
                    {tr(
                      "La preferencia se incluye en el XML de las próximas remesas. El banco decide cómo refleja el cobro según el contrato.",
                    )}
                  </p>
                </>
              )}
              {form === "account" && (
                <>
                  <Field name="label" label={tr("Alias de la cuenta")} />
                  <Field
                    name="identifier"
                    label={tr("Identificador de acreedor SEPA")}
                  />
                </>
              )}
              {form === "mandate" && (
                <>
                  {householdSelect}
                  <Field
                    name="reference"
                    label={tr("Referencia de mandato recurrente")}
                  />
                  <Field
                    name="signed"
                    label={tr("Fecha de firma")}
                    type="date"
                  />
                  <Field
                    name="evidence"
                    label={tr("Referencia al documento firmado")}
                  />
                  <p className="hint">
                    {tr(
                      "Conserva el original firmado. Este registro sustituye al mandato activo.",
                    )}
                  </p>
                </>
              )}
              {["account", "mandate"].includes(form) && (
                <>
                  <Field name="holder" label={tr("Titular")} />
                  <BankField creditor={form === "account"} />
                  <p className="hint">
                    {b.production
                      ? form === "account"
                        ? tr(
                            "Comprueba que el identificador de acreedor corresponde a esta cuenta.",
                          )
                        : tr(
                            "Comprueba la firma y conserva el mandato original.",
                          )
                      : tr("Introduce únicamente datos de prueba.")}
                  </p>
                </>
              )}
              {form === "batch" && (
                <>
                  <label>
                    {tr("Cuenta")}
                    <select
                      name="account"
                      required
                      value={batchAccount}
                      onChange={(e) => setTarget(e.target.value)}
                    >
                      {accounts.map(([id, label, end]) => (
                        <option value={id} key={id}>
                          {label} · {end}
                          {rural(id) && " · " + rural(id)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <Field name="date" label={tr("Fecha de cobro")} type="date" />
                  <div className="club-scroll">
                    {!forAccount.length && (
                      <p className="hint">
                        {tr("No hay recibos con mandato para esta cuenta.")}
                      </p>
                    )}
                    {forAccount.map((v) => (
                      <label key={v.reference} className="line check">
                        <input
                          name="receipt"
                          type="checkbox"
                          value={v.reference}
                        />
                        {family(v.household)} · {money(v.cents)}
                      </label>
                    ))}
                  </div>
                  <p className="hint">
                    {b.production
                      ? tr(
                          "Se descargará el XML SEPA Core para presentar en el banco.",
                        )
                      : tr("Se descargará un XML SEPA Core de prueba.")}{" "}
                    {tr("Filà no lo enviará automáticamente.")}
                  </p>
                </>
              )}
              {form === "send" &&
                (b.production ? (
                  <>
                    {presenting && rural(presenting[1]) && (
                      <div className="note">
                        <strong>{rural(presenting[1])} · Ruralvía</strong>
                        <p>
                          {date(presenting[2])} · {presenting[4]}{" "}
                          {tr("recibos ·")} {money(presenting[3])}
                        </p>
                        <p>
                          {tr(
                            "Consulta las remesas enviadas en N19. Si queda alguna firma pendiente, completa la firma antes de registrar el justificante.",
                          )}
                        </p>
                      </div>
                    )}
                    <p>
                      {tr(
                        "Registra la referencia que te ha entregado el banco por la presentación de",
                      )}{" "}
                      {target}
                      {tr(
                        ". Los recibos configurados para confirmarse al envío se aplicarán ahora.",
                      )}
                    </p>
                    <label>
                      {tr("Referencia del justificante bancario")}
                      <input
                        required
                        minLength={4}
                        maxLength={180}
                        name="submission"
                      />
                    </label>
                    <label className="check">
                      <input type="checkbox" required />
                      {tr(
                        "He presentado esta remesa y he revisado sus importes.",
                      )}
                    </label>
                  </>
                ) : (
                  <p>
                    {tr(
                      "Se marcará la remesa como enviada y se aplicará la regla de cada recibo. La simulación no transmite datos a ninguna entidad.",
                    )}
                  </p>
                ))}
              {form === "cancel" && (
                <p>
                  {tr(
                    "Los recibos volverán a estar pendientes para una nueva remesa.",
                  )}
                </p>
              )}
              {form === "revoke" && (
                <p>
                  {tr("El mandato")} {target}{" "}
                  {tr("no se podrá incluir en nuevas remesas.")}
                </p>
              )}
              {form === "statement" && (
                <>
                  <label>
                    {tr("Cuenta del extracto")}
                    <select
                      name="account"
                      required
                      defaultValue={accounts.length === 1 ? accounts[0][0] : ""}
                    >
                      {accounts.length > 1 && (
                        <option value="" disabled>
                          {tr("Elige una cuenta o la opción multicuenta")}
                        </option>
                      )}
                      {accounts.map(([id, label, ending]) => (
                        <option key={id} value={id}>
                          {label} · {ending}
                          {rural(id) && " · " + rural(id)}
                        </option>
                      ))}
                      {accounts.length > 1 && (
                        <option value="all">
                          {tr("Multicuenta · Todas las registradas")}
                        </option>
                      )}
                    </select>
                  </label>
                  {hasRural && b.production && (
                    <p className="hint">
                      {tr(
                        "En Ruralvía solicita el extracto normalizado de la cuenta en Norma 43. Conserva el fichero original, sin convertirlo a Excel o PDF.",
                      )}
                    </p>
                  )}
                  <label>
                    {tr("Cuaderno 43 · euros")}
                    <input name="statement" type="file" required />
                  </label>
                  <label className="check">
                    <input name="auto" type="checkbox" />
                    {tr(
                      "Conciliar automáticamente referencias únicas e importes exactos",
                    )}
                  </label>
                  <p className="hint">
                    {tr(
                      "Esta opción puede confirmar recibos y registrar devoluciones.",
                    )}{" "}
                    {b.production
                      ? tr("Revisa la cuenta y el periodo antes de importar.")
                      : tr(
                          "Utiliza solo extractos ficticios de cuentas registradas.",
                        )}
                  </p>
                </>
              )}
              {form === "link_group" && line && (
                <>
                  <div className="note">
                    <strong>
                      {money(line[3])} · {date(line[2])}
                    </strong>
                    <p>
                      {accounts.find((a) => a[0] === line[1])?.[1]} · {target}
                    </p>
                  </div>
                  <p>
                    {tr(
                      "Se vinculará el apunte a todos estos recibos. Los pendientes se confirmarán según sus reglas de espera y liberación de puntos.",
                    )}
                  </p>
                  {receiptList(receipts.filter((r) => r.batch === target))}
                  {reason}
                </>
              )}
              {form === "link" && line && (
                <>
                  <p className="note">
                    {line[4]} · {money(line[3])}
                  </p>
                  <label>
                    {tr("Recibo del mismo importe")}
                    <select name="ref" required defaultValue="">
                      <option value="">{tr("Selecciona un recibo")}</option>
                      {receipts
                        .filter(
                          (r) =>
                            r.method !== "Efectivo" &&
                            r.provider !== "stripe_live_sepa" &&
                            r.cents === Math.abs(line[3]) &&
                            [
                              "sent",
                              "confirmed",
                              "waiting",
                              ...(line[3] > 0
                                ? ["pending"]
                                : b.incidents.some((i) => i[0] === r.reference)
                                  ? ["returned", "cancelled"]
                                  : []),
                            ].includes(r.status),
                        )
                        .map((r) => (
                          <option value={r.reference} key={r.reference}>
                            {r.reference} · {family(r.household)}
                          </option>
                        ))}
                    </select>
                  </label>
                  {reason}
                </>
              )}
              <button
                className="primary"
                disabled={busy || (form === "batch" && !forAccount.length)}
              >
                {busy
                  ? tr("Guardando…")
                  : form === "batch"
                    ? tr("Generar y descargar XML")
                    : form === "rules"
                      ? tr("Guardar reglas")
                      : tr(labels[form])}
              </button>
            </form>
          )}
        </Modal>
      )}
    </div>
  );
}
