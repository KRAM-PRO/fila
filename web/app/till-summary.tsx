import { useState } from "react";
import { money, when } from "./model";
import type { Till } from "./pos-model";
import { useText } from "./language";

const labels = {
  bar: "Barra tras devoluciones",
  fee: "Cuotas en efectivo",
  member: "Recargas de socios",
  guest: "Recargas de invitados",
  entry: "Entradas",
  refund: "Cuotas y entradas devueltas",
  expense: "Reembolsos de gastos",
} as const;

export function TillSummary({
  till,
  site,
  name,
  print,
}: {
  till: Till;
  site: string;
  name: string;
  print?: boolean;
}) {
  const tr = useText(true);
  return (
    <div className={print ? "ticket-copy till-sheet" : "till-sheet"}>
      <strong>
        {name} · {site}
      </strong>
      <small>
        {tr(till.closed ? "Caja cerrada" : "Caja abierta")} ·{" "}
        {when(till.opened)}
        {till.closed ? " → " + when(till.closed) : ""}
      </small>
      <dl>
        <div className="till-row">
          <dt>{tr("Fondo inicial")}</dt>
          <dd>{money(till.float_cents)}</dd>
        </div>
        {(Object.keys(labels) as (keyof typeof labels)[]).map((key) =>
          key === "bar" || till.breakdown[key] ? (
            <div className="till-row" key={key}>
              <dt>{tr(labels[key])}</dt>
              <dd>{money(till.breakdown[key] || 0)}</dd>
            </div>
          ) : null,
        )}
      </dl>
      <div className="till-total">
        <strong>{tr("Efectivo previsto")}</strong>
        <b className="receipt-amount">{money(till.expected)}</b>
      </div>
      {till.closed > 0 && (
        <>
          <dl>
            <dt>{tr("Efectivo contado")}</dt>
            <dd>{money(till.counted)}</dd>
            <dt>{tr("Diferencia")}</dt>
            <dd>
              <strong>{money(till.counted - till.expected)}</strong>
            </dd>
          </dl>
          {till.note && <p>{till.note}</p>}
        </>
      )}
    </div>
  );
}

export function CountCash({ expected }: { expected: number }) {
  const tr = useText(true);
  const [count, write] = useState("");
  const diff = Math.round(Number(count) * 100) - expected;
  return (
    <>
      <label>
        {tr("Efectivo contado (€)")}
        <input
          name="cents"
          type="number"
          inputMode="decimal"
          step="0.01"
          min="0"
          max="10000000"
          required
          value={count}
          onChange={(e) => write(e.target.value)}
        />
      </label>
      <output className="till-diff" aria-live="polite">
        {count &&
          (diff === 0
            ? tr("La caja cuadra")
            : tr(diff < 0 ? "Falta efectivo" : "Sobra efectivo") +
              " · " +
              money(Math.abs(diff)))}
      </output>
      <label>
        {tr("Justificación del descuadre")}
        <input
          name="note"
          minLength={diff !== 0 ? 4 : undefined}
          required={diff !== 0}
          maxLength={300}
        />
      </label>
    </>
  );
}
