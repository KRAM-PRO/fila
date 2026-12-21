import { useText } from "./language";
import { useState } from "react";
import { CreditCard, RefreshCw } from "lucide-react";
import { CheckoutDialog, saleStatus, type SaleResponse } from "./checkout";
import { channelName, type Checkout } from "./billing-model";
import { api, money, when } from "./model";
import type { PaymentOrder } from "./pos-model";

export function SaleOrders({
  orders,
  org,
  yr,
  close,
  refresh,
}: {
  orders: PaymentOrder[];
  org: string;
  yr: number;
  close?: (order: string) => void;
  refresh?: () => void;
}) {
  const tr = useText();

  const [checkout, set] = useState<Checkout>();
  const [error, warn] = useState("");
  const [busy, wait] = useState(false);
  const [all, more] = useState(false);
  if (!orders.length) return null;
  const pending = orders.filter((p) => ["review", "open"].includes(p.status));
  const rows = all ? orders : pending.length ? pending : orders.slice(0, 2);
  async function resume(order: string) {
    warn("");
    wait(true);
    try {
      const r = await api<SaleResponse>("/api/pedido", {
        action: "resume",
        org,
        yr,
        order,
      });
      if (r.checkout) set(r.checkout);
      else {
        warn(saleStatus[r.status] || "Consulta el estado en la barra.");
        refresh?.();
      }
    } catch (e) {
      warn((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <section className="card padding stack billing">
      <div className="line bill-wrap">
        <h2 className="row">
          <CreditCard size={18} />
          {tr("Pedidos por TPV")}
        </h2>
        {refresh && (
          <button type="button" className="link" onClick={refresh}>
            <RefreshCw size={15} />
            {tr("Actualizar")}
          </button>
        )}
      </div>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {rows.map((p) => (
        <div key={p.order_code} className="bill-record">
          <div>
            <strong>
              {p.mobile ? tr("Móvil") : tr("Barra")} · {money(p.cents)}
              {p.points ? " + " + p.points + " pt" : ""}
            </strong>
            <small>
              {p.reader
                ? tr("Datáfono") + " · " + p.reader
                : tr(channelName[p.channel])}{" "}
              · {p.order_code} · {when(p.created)}
            </small>
            {p.status === "open" && (
              <small>
                {tr("Reserva hasta")} {when(p.expires)}
              </small>
            )}
            {p.issue && <p className="error">{p.issue}</p>}
          </div>
          <span>
            {tr(
              p.reader && p.status === "declined"
                ? "Cobro cancelado"
                : saleStatus[p.status],
            )}
            {p.ticket ? " · Ticket #" + p.ticket : ""}
          </span>
          {p.reader && p.status === "open" && (!!p.own || !!close) ? (
            <div className="stack">
              <button
                type="button"
                className="link"
                disabled={busy}
                onClick={() => resume(p.order_code)}
              >
                {tr("Consultar datáfono")}
              </button>
              {close && p.expires <= Date.now() / 1000 && (
                <button
                  type="button"
                  className="link"
                  disabled={busy}
                  onClick={() => close(p.order_code)}
                >
                  {tr("Revisar y cerrar")}
                </button>
              )}
            </div>
          ) : close && ["open", "review"].includes(p.status) ? (
            <button
              type="button"
              className="link"
              onClick={() => close(p.order_code)}
            >
              {tr("Revisar y cerrar")}
            </button>
          ) : (
            !close &&
            p.status === "open" &&
            !!p.own && (
              <button
                type="button"
                disabled={busy}
                className="link"
                onClick={() => resume(p.order_code)}
              >
                {p.mobile ? tr("Retomar pago") : tr("Mostrar QR")}
              </button>
            )
          )}
        </div>
      ))}
      {(all || orders.length > rows.length) && (
        <button type="button" className="link" onClick={() => more(!all)}>
          {all ? tr("Ver menos") : tr("Ver historial")}
        </button>
      )}
      {checkout && (
        <CheckoutDialog
          path="/api/pedido"
          checkout={checkout}
          close={() => {
            set(undefined);
            refresh?.();
          }}
        />
      )}
    </section>
  );
}
