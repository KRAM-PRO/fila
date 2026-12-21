import { useText, translateLabels } from "./language";
import { FormEvent, useState } from "react";
import { Download, Printer } from "lucide-react";
import { when, money } from "./model";
import type { Entry } from "./finance-model";
import {
  PanelProps,
  fields,
  input,
  pick,
  tabs,
  usePanel,
  download,
  names,
} from "./operations";
const titles = {
  post: "Nuevo asiento",
  mode: "Modo de trabajo",
  account: "Añadir cuenta",
  budget: "Presupuesto",
  request: "Solicitar reembolso",
  reverse: "Rectificar asiento",
  close: "Cerrar diario",
  reopen: "Reabrir diario",
  sync: "Integrar movimientos",
  approve: "Registrar reembolso",
  reject: "Rechazar reembolso",
};
const sum = (values: Record<string, number>, group: string) =>
  Object.entries(values).reduce(
    (a, [k, n]) => (k.startsWith(group) ? a + n : a),
    0,
  );
const totals = (s: Record<string, number>) => [
  -sum(s, "7"),
  sum(s, "6"),
  -sum(s, "7") - sum(s, "6"),
];
const baseStatus: Record<string, string> = {
  requested: "Pendiente",
  posted: "Registrado",
  rejected: "Rechazado",
};
const labels = ["Ingresos", "Gastos", "Resultado"];
function csv(rows: (string | number)[][], name: string) {
  download(
    new Blob(
      [
        "\ufeff" +
          rows
            .map((r) =>
              r
                .map(
                  (v) =>
                    '"' +
                    String(v)
                      .replace(/^(\s*[+=@-])/, "'$1")
                      .replaceAll('"', '""') +
                    '"',
                )
                .join(";"),
            )
            .join("\r\n"),
      ],
      { type: "text/csv;charset=utf-8" },
    ),
    name + ".csv",
  );
}
export function FinancePanel(props: PanelProps) {
  const tr = useText();
  const status = translateLabels(tr, baseStatus);

  const {
    data: {
      finance: s,
      rights: { admin },
      pos,
      season,
    },
    org,
    archived,
  } = props;
  const { tab, show, mode, key, button, modal, notice, send } = usePanel(
    props,
    "finance",
    titles,
  );
  const [expense, kind] = useState(false),
    [filter, select] = useState("");
  const accounts = s.plan?.accounts || {},
    people = names(s.people || []);
  const list = Object.entries(accounts);
  const opts = Object.fromEntries(list.map(([k, v]) => [k, k + " · " + v]));
  function save(e: FormEvent<HTMLFormElement>) {
    const { v, c } = fields(e),
      action = mode,
      cents = c("amount"),
      label = v("label"),
      code = v("code");
    if (action === "request") send({ action, cents, label });
    if (action === "account") send({ action, label, code });
    if (action === "post") {
      const [debit, credit] = s.plan.double
        ? [v("debit"), v("credit")]
        : expense
          ? [code, v("cash")]
          : [v("cash"), code];
      send({ action, cents, label, debit, credit });
    }
    if (action === "budget") send({ action, code, cents });
    if (action === "mode") send({ action, double: v("double") === "yes" });
    if (action === "reverse" || action === "reopen")
      send({
        action,
        ...(action === "reverse" ? { id: key } : {}),
        reason: v("reason"),
      });
    if (action === "approve" || action === "reject")
      send({ action: "review", id: key, approve: action === "approve" });
    if (action === "sync" || action === "close") send({ action });
  }
  const claim = (
    <div className="stack">
      <div className="line bill-wrap">
        <h2>{tr("Reembolsos")}</h2>
        {!s.closed && button("request", "", "Solicitar", "primary")}
      </div>
      <p className="hint">
        {tr(
          "Otra persona de administración revisa la solicitud y registra el pago. El dinero se entrega por separado.",
        )}
      </p>
      {s.entries
        .filter((e) => !admin || (e.debit === "6291" && !e.source))
        .map((e) => (
          <div key={e.id} className="bill-record stack">
            <div className="line bill-wrap">
              <strong>{e.label}</strong>
              <b>{money(e.cents)}</b>
            </div>
            <small>
              {when(e.instant)} · {admin && people[e.actor] + " · "}
              {status[e.status]}
              {s.entries.some((j) => j.reversal === e.id)
                ? tr(" · Rectificado")
                : ""}
            </small>
            {admin && e.actor !== s.me && e.status === "requested" && (
              <div className="club-actions">
                {button("approve", e.id, "Registrar pago")}
                {button("reject", e.id, "Rechazar", "link")}
              </div>
            )}
          </div>
        ))}
    </div>
  );
  const request = mode === "request" && (
    <>
      {input(tr("Justificante o referencia"), "label")}
      {input(tr("Importe (€)"), "amount", "", "money", false, 0.01)}
    </>
  );
  if (!admin)
    return (
      <div className="billing ops stack">
        {notice}
        <section className="card padding">{claim}</section>
        {modal(save, request)}
      </div>
    );
  const entries = s.entries.filter(
    (e) =>
      e.status === "posted" &&
      (!filter || e.debit === filter || e.credit === filter),
  );
  const comparisons = totals(s.previous),
    stats = totals(s.summary);
  const budget = list
    .filter(([k]) => /^[67]/.test(k))
    .map(([k, label]) => {
      const expected = s.plan.budgets[k] || 0,
        actual = (s.summary[k] || 0) * (k.startsWith("7") ? -1 : 1);
      return { k, label, expected, actual };
    });
  const body = (e: Entry) => (
    <div className="bill-record stack" key={e.id || e.source}>
      <div className="line bill-wrap">
        <strong>{e.label}</strong>
        <b>{money(e.cents)}</b>
      </div>
      <small>
        {!!e.instant && when(e.instant) + " · "}
        {s.plan.double
          ? e.debit + " (debe) · " + e.credit + " (haber)"
          : accounts[e.debit] + " / " + accounts[e.credit]}
      </small>
      {!s.closed &&
        e.id &&
        !e.source &&
        !e.reversal &&
        !s.entries.some((j) => j.reversal === e.id) &&
        button("reverse", e.id, "Rectificar", "link")}
    </div>
  );
  return (
    <div className="billing ops stack">
      {notice}
      {s.closed && (
        <p className="note">
          {tr(
            "Diario cerrado. Las nuevas operaciones quedan pendientes de integrar.",
          )}
        </p>
      )}
      <section className="card">
        {tabs(
          [
            "Resumen",
            "Diario",
            "Presupuestos",
            "Cuentas",
            "Reembolsos",
            "Asamblea",
          ],
          tab,
          show,
        )}
        <div className="padding stack">
          {(tab === 0 || tab === 5) && (
            <div className={"stack" + (tab === 5 ? " assembly-report" : "")}>
              {tab === 5 && org.kit.report && (
                <strong className="kit-report-title">{org.kit.report}</strong>
              )}
              <div className="line bill-wrap">
                <h2>
                  {tab === 5
                    ? org.label + " · " + (season.yr - 1) + " / " + season.yr
                    : tr("Balance del ejercicio")}
                </h2>
                {tab === 0 &&
                  !s.closed &&
                  button(
                    "post",
                    "",
                    s.plan.double ? "Nuevo asiento" : "Anotar movimiento",
                    "primary",
                  )}
                {tab === 5 && (
                  <button className="secondary" onClick={() => window.print()}>
                    <Printer size={16} /> {tr("Imprimir")}
                  </button>
                )}
              </div>
              <div className="visit-stats ledger-stats">
                {stats.map((n, i) => (
                  <div key={i}>
                    <small>{tr(labels[i])}</small>
                    <b>{money(n)}</b>
                    <small>
                      {tr("Anterior ·")} {money(comparisons[i])}
                    </small>
                  </div>
                ))}
              </div>
              {!!s.delta.length && (
                <p className="note">
                  {tr("Hay")} {s.delta.length}{" "}
                  {tr(
                    "ajustes pendientes de integrar en el diario. Este balance aún no los incluye.",
                  )}
                </p>
              )}
              {tab === 5 ? (
                <>
                  {budget
                    .filter((b) => b.actual || b.expected)
                    .map((b) => (
                      <div className="bill-record" key={b.k}>
                        <strong>{b.label}</strong>
                        <span>
                          {money(b.actual)} {tr("de")} {money(b.expected)}
                        </span>
                      </div>
                    ))}
                  <p className="hint">
                    {s.closed ? tr("Cerrado") : tr("Provisional")}{" "}
                    {tr(
                      "· Importes en euros. La comparación usa el diario de la temporada anterior.",
                    )}
                  </p>
                </>
              ) : (
                <>
                  {!!s.delta.length && (
                    <details>
                      <summary>{tr("Ver importes pendientes")}</summary>
                      {s.delta.map(body)}
                    </details>
                  )}
                  <div className="club-actions">
                    {s.closed ? (
                      button("reopen", "", "Reabrir con motivo")
                    ) : (
                      <>
                        {" "}
                        {!!s.delta.length &&
                          button("sync", "", "Integrar movimientos")}
                        {button("close", "", "Cerrar diario", "link")}
                      </>
                    )}
                  </div>
                  <h2>{tr("Tesorería")}</h2>
                  {["570", "572", "400"].map((k) => (
                    <div className="bill-record" key={k}>
                      <strong>{accounts[k]}</strong>
                      <b>
                        {money((s.summary[k] || 0) * (k === "400" ? -1 : 1))}
                      </b>
                    </div>
                  ))}
                  {s.banks.map(([label, total, count], i) => (
                    <p key={i}>
                      {label} · {count} {tr("apuntes de extracto · variación")}{" "}
                      {money(total)}
                    </p>
                  ))}
                  {pos?.tills?.map((t) => (
                    <p className="hint" key={t.id}>
                      {tr("Caja")}{" "}
                      {props.data.inventory?.sites?.[t.site] || t.site} ·{" "}
                      {t.closed
                        ? "Arqueo " + money(t.counted)
                        : "Abierta · esperado " + money(t.expected)}
                    </p>
                  ))}
                  {s.seals.map(([id, t, reopened, reason]) => (
                    <p key={id} className="hint">
                      {tr("Cierre")} {when(t)}{" "}
                      {reopened
                        ? "· Reapertura " + when(reopened) + " · " + reason
                        : ""}
                    </p>
                  ))}
                </>
              )}
            </div>
          )}
          {tab === 1 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Diario")}</h2>
                {!s.closed && button("post", "", "Nuevo asiento", "primary")}
              </div>
              <div className="club-actions">
                <select
                  aria-label={tr("Cuenta")}
                  className="ops-select"
                  value={filter}
                  onChange={(e) => select(e.target.value)}
                >
                  <option value="">{tr("Todas las cuentas")}</option>
                  {list.map(([k, v]) => (
                    <option key={k} value={k}>
                      {k} · {v}
                    </option>
                  ))}
                </select>
                <button
                  className="secondary"
                  onClick={() =>
                    csv(
                      [
                        [
                          "ID",
                          "Fecha",
                          "Concepto",
                          "Debe",
                          "Haber",
                          "Céntimos",
                          "Origen",
                          "Rectifica",
                        ],
                        ...entries.map((e) => [
                          e.id,
                          new Date(e.instant * 1000).toISOString(),
                          e.label,
                          e.debit,
                          e.credit,
                          e.cents,
                          e.source,
                          e.reversal,
                        ]),
                      ],
                      "diario",
                    )
                  }
                >
                  <Download size={16} />
                  CSV
                </button>
              </div>
              {!entries.length && (
                <p className="empty">{tr("Todavía no hay asientos.")}</p>
              )}
              {entries.map(body)}
            </>
          )}
          {tab === 2 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Previsto y real")}</h2>
                {!s.closed && button("budget", "", "Presupuestar")}
              </div>
              {budget.map(({ k, label, expected, actual }) => (
                <div className="bill-record" key={k}>
                  <div>
                    <strong>{label}</strong>
                    <small>
                      {money(expected)} → {money(actual)}
                    </small>
                  </div>
                  <b>{money(actual - expected)}</b>
                </div>
              ))}
              <button
                className="secondary"
                onClick={() =>
                  csv(
                    [
                      [
                        "Cuenta",
                        "Nombre",
                        "Presupuesto (ct)",
                        "Real (ct)",
                        "Desviación (ct)",
                      ],
                      ...budget.map((b) => [
                        b.k,
                        b.label,
                        b.expected,
                        b.actual,
                        b.actual - b.expected,
                      ]),
                    ],
                    "presupuesto",
                  )
                }
              >
                <Download size={16} />
                CSV
              </button>
            </>
          )}
          {tab === 3 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Plan contable")}</h2>
                {!s.closed && button("account", "", "Nueva cuenta")}
              </div>
              {!s.closed &&
                button(
                  "mode",
                  "",
                  s.plan.double ? "Partida doble" : "Modo simplificado",
                )}
              {list.map(([k, name]) => (
                <div className="bill-record" key={k}>
                  <strong>
                    {k} · {name}
                  </strong>
                  <span>{money(s.summary[k] || 0)}</span>
                </div>
              ))}
            </>
          )}
          {tab === 4 && claim}
        </div>
      </section>
      {modal(
        save,
        <>
          {request}
          {mode === "account" && (
            <>
              {input(tr("Código"), "code")}
              {input(tr("Nombre"), "label")}
            </>
          )}
          {mode === "budget" && (
            <>
              {pick(
                tr("Cuenta"),
                "code",
                Object.fromEntries(budget.map((b) => [b.k, b.label])),
              )}
              {input(tr("Importe previsto (€)"), "amount", "", "money")}
            </>
          )}
          {mode === "mode" &&
            pick(
              tr("Presentación"),
              "double",
              { no: "Simplificada", yes: "Partida doble" },
              s.plan.double ? "yes" : "no",
            )}
          {mode === "post" && (
            <>
              {input(tr("Concepto"), "label")}
              {s.plan.double ? (
                <>
                  {pick(tr("Debe"), "debit", opts, "572")}
                  {pick(tr("Haber"), "credit", opts, "742")}
                </>
              ) : (
                <>
                  <label>
                    {tr("Operación")}
                    <select
                      value={expense ? "out" : "in"}
                      onChange={(e) => kind(e.target.value === "out")}
                    >
                      <option value="in">{tr("Ingreso")}</option>
                      <option value="out">{tr("Gasto")}</option>
                    </select>
                  </label>
                  {pick(
                    tr("Cuenta"),
                    "code",
                    Object.fromEntries(
                      budget
                        .filter((b) => b.k.startsWith(expense ? "6" : "7"))
                        .map((b) => [b.k, b.label]),
                    ),
                  )}
                  {pick(tr("Tesorería"), "cash", {
                    "570": "Caja",
                    "572": "Banco",
                  })}
                </>
              )}
              {input(tr("Importe (€)"), "amount", "", "money", false, 0.01)}
              <p className="hint">
                {tr(
                  "Usa este formulario para operaciones externas. Las cuotas, compras y ventas de Filà se integran desde Resumen.",
                )}
              </p>
            </>
          )}
          {["reverse", "reopen"].includes(mode) &&
            input(tr("Motivo"), "reason")}
          {mode === "close" && (
            <p>
              {tr(
                "Se integrarán las diferencias y quedará cerrado el diario. Las operaciones posteriores requerirán una reapertura para incorporarlas.",
              )}
            </p>
          )}
          {mode === "sync" && (
            <p>
              {tr(
                "Se registrarán los ajustes de cuotas confirmadas, ventas, recargas, entradas y compras. Los pagos a proveedores se asignan al banco.",
              )}
            </p>
          )}
          {["approve", "reject"].includes(mode) && (
            <p>
              {s.entries.find((e) => e.id === key)?.label} ·{" "}
              {mode === "approve"
                ? tr(
                    "Se anotará la salida en el banco. No se realizará una transferencia.",
                  )
                : tr("La solicitud quedará rechazada.")}
            </p>
          )}
        </>,
      )}
    </div>
  );
}
