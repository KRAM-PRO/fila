import type { ReactNode } from "react";
import { useText } from "./language";
import { when, type Data } from "./model";
import type { Outcome } from "./offline-model";
import { CheckCircle2, CircleAlert } from "lucide-react";

const receiptLabels = {
  confirmed: "Confirmado",
  repeated: "Ticket recuperado",
  dismissed: "Cerrado sin venta",
  conflict: "Requiere revisión",
  invalid: "Sin confirmar",
};
export function Receipts({ results }: { results: Outcome[] }) {
  const tr = useText();
  if (!results.length) return null;
  const count = results.filter(
    (v) => v.status === "confirmed" || v.status === "repeated",
  ).length;
  return (
    <details className="offline-results" open>
      <summary>
        {tr("Último envío")} · {count} {tr("con ticket")} / {results.length}
      </summary>
      {results.map((v) => {
        const alert = v.status === "conflict" || v.status === "invalid";
        const Icon = alert ? CircleAlert : CheckCircle2;
        return (
          <div key={v.id} className="offline-receipt">
            <Icon size={17} aria-hidden="true" />
            <div>
              <strong>
                {v.id.slice(0, 8)} · {tr(receiptLabels[v.status])}
              </strong>
              {v.ticket && (
                <span>
                  {" "}
                  · {tr("Ticket")} {v.ticket}
                </span>
              )}
              {!!v.message && <small>{tr(v.message)}</small>}
            </div>
          </div>
        );
      })}
    </details>
  );
}
export function Reviews({
  data,
  resolve,
}: {
  data: Data;
  resolve: (id: string) => ReactNode;
}) {
  const tr = useText();
  const { offline: s, inventory: inv, items } = data;
  const labels = new Map(items.map((v) => [v.id, v.label]));
  const events = new Map(s.events);
  return (
    <>
      <h2>{tr("Incidencias de sincronización")}</h2>
      <p className="hint">
        {tr(
          "Corrige la causa y reintenta el canje desde el terminal original. Si no corresponde cobrarlo, administración puede cerrar la incidencia con un motivo.",
        )}
      </p>
      {!s.reviews.length && (
        <p className="empty">{tr("No hay incidencias registradas.")}</p>
      )}
      {s.reviews.length === 200 && (
        <small>
          {tr("Se muestran hasta 200 incidencias, primero las pendientes.")}
        </small>
      )}
      {s.reviews.map((v) => (
        <article className="bill-record stack offline-review" key={v.id}>
          <div className="line bill-wrap">
            <strong>
              {inv.sites[v.site] || v.site} ·{" "}
              {events.get(v.meeting) || v.meeting || tr("General")} · {v.points}{" "}
              pt
            </strong>
            <span>
              {v.state === "pending"
                ? tr("Requiere revisión")
                : v.state === "posted"
                  ? tr("Ticket") + " " + v.number
                  : tr("Cerrado sin venta")}
            </span>
          </div>
          <div>
            {Object.entries(v.basket)
              .map(([k, q]) => q + " × " + (labels.get(k) || k))
              .join(", ")}
          </div>
          <small>
            {when(v.updated)} · {tr("Dispositivo ·")} {v.device.slice(0, 8)} ·{" "}
            {tr("Canje")} {v.id.slice(0, 8)} · {tr("Intentos fallidos")}{" "}
            {v.attempts}
          </small>
          <p>{tr(v.issue)}</p>
          {v.reason && (
            <p>
              {tr("Motivo del cierre")} · {v.reason}
            </p>
          )}
          {v.state === "pending" && (
            <div className="club-actions">{resolve(v.id)}</div>
          )}
        </article>
      ))}
    </>
  );
}
