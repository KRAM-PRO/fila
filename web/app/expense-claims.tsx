import { useState, type FormEvent } from "react";
import {
  CheckCircle2,
  ChevronRight,
  Clock3,
  Download,
  FileText,
} from "lucide-react";
import { useText, translateLabels } from "./language";
import { api, money, normalize, when, type Data } from "./model";
import type { Claim, ExpensePayment } from "./finance-model";
import { Modal, SearchBox } from "./common";
import { csv } from "./finance-csv";
import { DocumentZoom } from "./document-zoom";
import { navigate } from "./motion";
import {
  input,
  fields,
  usePanel,
  download,
  upload,
  names,
  type PanelProps,
} from "./operations";

const titles = {
  request: "Solicitar reembolso",
  withdraw: "Retirar solicitud",
  approve: "Aprobar reembolso",
  reject: "Rechazar reembolso",
  pay_claim: "Registrar pago",
  undo_payment: "Rectificar pago",
  reverse: "Anular aprobación",
};
const status = {
  requested: "Por revisar",
  approved: "Aprobado",
  partial: "Pago parcial",
  paid: "Pagado",
  rejected: "Rechazado",
  withdrawn: "Retirado",
  reversed: "Rectificado",
};
function PendingPayment({
  claim,
  data,
  reversal,
}: {
  claim: Claim;
  data: Data;
  reversal?: ExpensePayment;
}) {
  const tr = useText(true);
  const [selected, select] = useState("bank");
  const method = reversal?.method || selected;
  const integrated = reversal ? !!reversal.till : !!data.pos?.config.integrated;
  const tills = data.pos?.tills.filter((t) => t.available) || [];
  const [amount, enter] = useState(String(claim.pending / 100));
  const rest = claim.pending - Math.round(Number(amount) * 100);
  return (
    <>
      {reversal ? (
        <>
          <p>
            {tr("Pago registrado")} · {when(reversal.instant)} ·{" "}
            {money(reversal.cents)} ·{" "}
            {tr(reversal.method === "cash" ? "Efectivo" : "Banco")}
          </p>
          <p>{tr("El importe volverá a quedar pendiente de pago.")}</p>
          {input(tr("Motivo"), "reason")}
        </>
      ) : (
        <>
          <div className="fields">
            <label>
              {tr("Importe (€)")}
              <input
                type="number"
                min="0.01"
                max={claim.pending / 100}
                step="0.01"
                value={amount}
                name="amount"
                required
                onChange={(e) => enter(e.target.value)}
              />
            </label>
            <label>
              {tr("Medio de pago")}
              <select
                name="method"
                value={method}
                onChange={(e) => select(e.target.value)}
              >
                <option value="bank">{tr("Banco")}</option>
                <option value="cash">{tr("Efectivo")}</option>
              </select>
            </label>
          </div>
          <label>
            {tr("Referencia única del pago")}
            <input required maxLength={100} name="reference" />
          </label>
          <p role="status" className={rest < 0 ? "error" : "hint"}>
            {rest < 0
              ? tr("El importe supera el saldo pendiente.")
              : tr("Pendiente tras el pago") + " · " + money(rest)}
          </p>
        </>
      )}
      {method === "cash" &&
        (integrated ? (
          <label>
            {tr(reversal ? "Caja que recupera el dinero" : "Caja del pago")}
            <select name="till" defaultValue="" required>
              <option value="" disabled>
                {tr(
                  tills.length ? "Selecciona la caja" : "Sin caja disponible",
                )}
              </option>
              {tills.map((t) => (
                <option key={t.id} value={t.id}>
                  {data.inventory?.sites?.[t.site] || t.site} ·{" "}
                  {tr("Efectivo previsto")} {money(t.expected)}
                </option>
              ))}
            </select>
            {!tills.length && (
              <small>
                {tr(
                  "Abre una caja en tu turno desde Caja y tickets para continuar.",
                )}
              </small>
            )}
          </label>
        ) : (
          <p className="note">
            {tr("Este movimiento de efectivo queda fuera del arqueo.")}
          </p>
        ))}
      <label className="check">
        <input type="checkbox" required />
        {tr(
          reversal
            ? "Confirmo que el dinero está de nuevo en la cábila."
            : "Confirmo que ya se ha entregado el dinero al solicitante.",
        )}
      </label>
      <small>
        {tr("Filà registra el movimiento y no ejecuta transferencias.")}
      </small>
    </>
  );
}
function ProofLink({ endpoint, claim }: { endpoint: string; claim: Claim }) {
  const tr = useText(true);
  const [error, fail] = useState(""),
    [busy, set] = useState(false);
  if (!claim.mime) return null;
  async function save() {
    set(true);
    fail("");
    try {
      const { mime, data } = await api<{ mime: string; data: string }>(
        endpoint,
        {},
      );
      const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      download(
        new Blob([bytes], { type: mime }),
        "reembolso-" + claim.id + "." + mime.split("/")[1],
      );
    } catch (e) {
      fail((e as Error).message);
    } finally {
      set(false);
    }
  }
  return (
    <div className="club-actions">
      <button className="link" type="button" disabled={busy} onClick={save}>
        <Download size={16} />
        {tr("Descargar justificante")}
      </button>
      {claim.mime.startsWith("image/") && (
        <DocumentZoom endpoint={endpoint} index={1} />
      )}
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
    </div>
  );
}
export function ExpenseClaims(props: PanelProps) {
  const tr = useText(true),
    statuses = translateLabels(tr, status);
  const { data, org, archived, busy } = props;
  const {
    finance: s,
    rights: { admin },
    season,
  } = data;
  const { claims } = s;
  const people = names(s.people || []);
  const { key, mode, open, err, button, modal, notice, send } = usePanel(
    props,
    "finance",
    titles,
  );
  const [filter, select] = useState("all"),
    [query, search] = useState(""),
    [reading, hold] = useState(false);
  const active = claims.find(
    (a) => a.id === key || a.payments.some((p) => p.id === key),
  );
  const payment = active?.payments.find((p) => p.id === key);
  const visible = claims.filter((a) =>
    normalize(
      [a.label, people[a.actor || ""], ...a.payments.map((p) => p.memo)].join(
        " ",
      ),
    ).includes(normalize(query)),
  );
  const list = visible.filter(
    (a) =>
      filter === "all" ||
      (filter === "pending" ? a.pending > 0 : a.status === filter),
  );
  const requested = visible.filter((a) => a.status === "requested");
  const pending = visible.reduce((n, a) => n + a.pending, 0);
  const total = visible.reduce((n, a) => n + a.paid, 0);
  const mutable = !s.closed && !archived;
  const endpoint = (a: Claim) =>
    "/api/finance/" + org.org + "/" + season.yr + "/" + a.id;
  async function submit(e: FormEvent<HTMLFormElement>) {
    const { f, v, c } = fields(e);
    if (reading || busy) return;
    const cents = c("amount"),
      reason = v("reason"),
      till = v("till") || null;
    if (mode === "request") {
      hold(true);
      try {
        const file = f.get("proof") as File;
        const proof = file?.size
          ? { mime: file.type, base64: await upload(file) }
          : null;
        await send({ action: mode, cents, label: v("label"), proof });
      } catch (e) {
        err((e as Error).message);
      } finally {
        hold(false);
      }
    } else if (mode === "approve" || mode === "reject") {
      await send({
        action: "review",
        id: key,
        approve: mode === "approve",
        reason,
      });
    } else if (mode === "pay_claim") {
      await send({
        action: mode,
        id: key,
        cents,
        method: v("method"),
        reference: v("reference"),
        till,
      });
    } else if (mode === "undo_payment") {
      await send({ action: mode, id: key, till, reason });
    } else if (mode === "withdraw") {
      await send({ action: mode, id: key });
    } else if (mode === "reverse") {
      await send({ action: mode, id: key, reason });
    }
  }
  const actions = (a: Claim) =>
    mutable && (
      <div className="club-actions">
        {a.status === "requested" &&
          (a.own
            ? button("withdraw", a.id, "Retirar solicitud", "link")
            : admin && (
                <>
                  {button("approve", a.id, "Aprobar")}
                  {button("reject", a.id, "Rechazar", "link")}
                </>
              ))}
        {admin &&
          !a.own &&
          a.pending > 0 &&
          button("pay_claim", a.id, "Registrar pago")}
        {admin &&
          !a.own &&
          (a.status === "approved" || (a.legacy && a.status === "paid")) &&
          button(
            "reverse",
            a.id,
            a.legacy ? "Rectificar" : "Anular aprobación",
            "link",
          )}
      </div>
    );
  const summary = (a: Claim) => (
    <div className="receipt-detail">
      <strong>{a.label}</strong>
      <b className="receipt-amount">{money(a.cents)}</b>
      <small>
        {when(a.instant)} · {admin && people[a.actor || ""] + " · "}
        {statuses[a.status]}
      </small>
      {a.pending > 0 && (
        <b>
          {tr("Por pagar")} · {money(a.pending)}
        </b>
      )}
    </div>
  );
  return (
    <div className="stack claims">
      {notice}
      <div className="line bill-wrap">
        <h2>{tr("Reembolsos")}</h2>
        <div className="club-actions">
          {admin && list.length > 0 && (
            <button
              type="button"
              className="secondary"
              onClick={() =>
                csv(
                  [
                    [
                      "ID",
                      "Solicitud (UTC)",
                      "Solicitante",
                      "Concepto",
                      "Estado",
                      "Importe (ct)",
                      "Pagado (ct)",
                      "Pendiente (ct)",
                      "Revisión (UTC)",
                      "Revisado por",
                      "Justificante",
                    ],
                    ...list.map((a) => [
                      a.id,
                      new Date(a.instant * 1000).toISOString(),
                      people[a.actor || ""] || "",
                      a.label,
                      statuses[a.status],
                      a.cents,
                      a.paid,
                      a.pending,
                      a.reviewed
                        ? new Date(a.reviewed * 1000).toISOString()
                        : "",
                      people[a.reviewer || ""] || "",
                      a.mime,
                    ]),
                  ],
                  "reembolsos-" + season.yr,
                )
              }
            >
              <Download size={16} />
              CSV
            </button>
          )}
          {mutable && button("request", "", "Solicitar", "primary")}
        </div>
      </div>
      <p className="hint">
        {tr(
          "La aprobación registra el gasto. Cada pago se anota al entregar el dinero.",
        )}
      </p>
      {claims.length > 0 && (
        <>
          <div className="line bill-wrap">
            <SearchBox
              placeholder={
                admin ? "Concepto, persona o referencia" : "Buscar por concepto"
              }
              value={query}
              set={search}
            />
            <select
              aria-label={tr("Filtrar reembolsos")}
              className="ops-select"
              value={filter}
              onChange={(e) => select(e.target.value)}
            >
              <option value="all">{tr("Todas las solicitudes")}</option>
              <option value="pending">{tr("Por pagar")}</option>
              {Object.entries(statuses).map(([v, t]) => (
                <option key={v} value={v}>
                  {t}
                </option>
              ))}
            </select>
          </div>
          <div className="claim-totals supply-cards">
            <button
              aria-pressed={filter === "requested"}
              onClick={() =>
                select(filter === "requested" ? "all" : "requested")
              }
            >
              <span>
                {tr("Por revisar")} <FileText size={16} />
              </span>
              <b>{requested.length}</b>
            </button>
            <button
              aria-pressed={filter === "pending"}
              onClick={() => select(filter === "pending" ? "all" : "pending")}
            >
              <span>
                {tr("Por pagar")} <Clock3 size={16} />
              </span>
              <b>{money(pending)}</b>
            </button>
            <div>
              <span>
                {tr("Pagado")} <CheckCircle2 size={16} />
              </span>
              <b>{money(total)}</b>
            </div>
          </div>
        </>
      )}
      {list.length === 0 && (
        <p className="empty">{tr("No hay reembolsos para mostrar.")}</p>
      )}
      {list.map((a) => (
        <article key={a.id} className="bill-record stack">
          <button
            type="button"
            className="claim-item"
            aria-label={
              tr("Detalle del reembolso") +
              " · " +
              a.label +
              " · " +
              money(a.cents)
            }
            onClick={(e) =>
              navigate(
                () => open("detail", a.id),
                e.currentTarget.querySelector<HTMLElement>("b"),
                "receipt",
              )
            }
          >
            <span>
              <strong>{a.label}</strong>
              <small>
                {admin && people[a.actor || ""] + " · "}
                {when(a.instant)}
              </small>
            </span>
            <span
              className={
                "bill-status " +
                (a.status === "paid"
                  ? "confirmed"
                  : ["reversed", "rejected", "withdrawn"].includes(a.status)
                    ? "cancelled"
                    : "")
              }
            >
              {statuses[a.status]}
            </span>
            <span>
              <b>{money(a.cents)}</b>
              {a.status === "partial" && (
                <small>
                  {tr("Por pagar")} {money(a.pending)}
                </small>
              )}
            </span>
            <ChevronRight size={17} />
          </button>
          {actions(a)}
        </article>
      ))}
      {mode === "detail" && active && (
        <Modal title={tr("Detalle del reembolso")} close={() => open("")}>
          <div className="stack">
            {summary(active)}
            <ProofLink claim={active} endpoint={endpoint(active)} />
            {active.reviewed > 0 && (
              <div className="wallet-detail">
                <strong>
                  {tr(active.status === "withdrawn" ? "Retirada" : "Revisión")}
                </strong>
                <small>
                  {when(active.reviewed)}{" "}
                  {active.reviewer && " · " + people[active.reviewer]}
                </small>
                {active.decision && <p>{active.decision}</p>}
              </div>
            )}
            {active.legacy && (
              <p className="note">
                {tr(
                  "Esta solicitud se registró con el sistema anterior de pago al aprobar.",
                )}
              </p>
            )}
            {active.payments.length > 0 && (
              <h3>
                {tr("Pagos")} · {money(active.paid)}
              </h3>
            )}
            {active.payments.map((p) => (
              <div key={p.id} className="wallet-detail">
                <div className="point-split">
                  <strong>
                    {tr(p.cents < 0 ? "Rectificación" : "Pago registrado")} ·{" "}
                    {tr(p.method === "cash" ? "Efectivo" : "Banco")}
                  </strong>
                  <b>{money(p.cents)}</b>
                </div>
                <small>
                  {when(p.instant)} {p.actor && " · " + people[p.actor]}
                </small>
                {p.memo && <span>{p.memo}</span>}
                {p.reversed && <span>{tr("Rectificado")}</span>}
                {mutable &&
                  admin &&
                  !active.own &&
                  !p.reversed &&
                  p.cents > 0 &&
                  button("undo_payment", p.id, "Rectificar pago", "link")}
              </div>
            ))}
            {actions(active)}
          </div>
        </Modal>
      )}
      {mode !== "detail" &&
        modal(
          submit,
          <>
            {mode === "request" && (
              <>
                {input(tr("Concepto"), "label")}
                {input(tr("Importe (€)"), "amount", "", "money", false, 0.01)}
                <label>
                  {tr("Justificante opcional")}
                  <input
                    type="file"
                    name="proof"
                    accept="image/png,image/jpeg,application/pdf"
                  />
                  <small>{tr("PDF o imagen de hasta 1,4 MB")}</small>
                </label>
              </>
            )}
            {active && (
              <>
                {summary(active)}
                {(mode === "approve" || mode === "reject") && (
                  <>
                    <ProofLink claim={active} endpoint={endpoint(active)} />
                    {mode === "approve" && (
                      <p className="note">
                        {tr("Quedará aprobado y pendiente de pago.")}
                      </p>
                    )}
                    {input(
                      tr(
                        mode === "approve"
                          ? "Observaciones para el solicitante"
                          : "Motivo del rechazo",
                      ),
                      "reason",
                      "",
                      "text",
                      mode === "approve",
                    )}
                  </>
                )}
                {mode === "withdraw" && (
                  <p>
                    {tr("Se retirará la solicitud sin registrar un gasto.")}
                  </p>
                )}
                {mode === "reverse" && (
                  <>
                    {input(tr("Motivo"), "reason")}
                    <p>
                      {tr(
                        "Se registrará el asiento inverso y se conservará el original.",
                      )}
                    </p>
                  </>
                )}
                {(mode === "pay_claim" ||
                  (mode === "undo_payment" && payment)) && (
                  <PendingPayment
                    data={data}
                    claim={active}
                    reversal={payment}
                  />
                )}
              </>
            )}
          </>,
          titles[mode as keyof typeof titles] || "Guardar",
        )}
    </div>
  );
}
