import { useState } from "react";
import { CreditCard, RefreshCw } from "lucide-react";
import { useText } from "./language";
import { api, money } from "./model";
import type { Checkout } from "./billing-model";
import type { SaleResponse } from "./checkout";

const prompts = {
  new: "Confirma el importe y el lector antes de enviar el pedido.",
  waiting:
    "El lector espera la tarjeta. Espera al número de ticket antes de servir.",
  ready:
    "El pago sigue pendiente. Puedes presentar otra tarjeta en el mismo pedido o cancelar el cobro.",
  processing: "Stripe está procesando el pago. No vuelvas a cobrar.",
  cancel_on_reader:
    "Pulsa Cancelar en el datáfono. Después confirma aquí la cancelación del cobro.",
  check: "Consulta el mismo pago antes de continuar.",
  done: "Actualizando el pedido…",
};
type Phase = keyof typeof prompts;

export function ReaderPayment({
  checkout,
  onResult,
}: {
  checkout: Checkout;
  onResult: (result: SaleResponse) => void;
}) {
  const tr = useText(true);
  const sale = checkout.sale!;
  const [phase, set] = useState<Phase>(sale.resumed ? "check" : "new"),
    [busy, wait] = useState(false),
    [error, warn] = useState(""),
    [cancel, ask] = useState(false);
  const late = Date.now() / 1000 >= sale.expires - 45;
  async function act(operation: "send" | "sync" | "cancel") {
    if (busy) return;
    wait(true);
    warn("");
    ask(false);
    try {
      const answer = await api<SaleResponse & { phase: Phase }>("/api/pedido", {
        action: "reader",
        order: checkout.order,
        operation,
      });
      set(answer.phase);
      onResult(answer);
    } catch (e) {
      set("check");
      warn((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <section className="stack">
      <strong className="row">
        <CreditCard size={18} />
        {tr("Datáfono")} · {sale.reader}
      </strong>
      <p className="hint" role="status">
        {tr(busy ? "Consultando Stripe…" : prompts[phase])}
      </p>
      {error && (
        <p role="alert" className="error">
          {tr(error)}
        </p>
      )}
      {late && (
        <p className="note">
          {tr(
            "Ha terminado el plazo de envío. Consulta el pago y resuelve cualquier cargo antes de repetir la venta.",
          )}
        </p>
      )}
      {cancel ? (
        <div className="stack">
          <p className="note">
            {tr(
              "Si se ha presentado la tarjeta, espera a que termine el pago. La cancelación no devuelve un cargo confirmado.",
            )}
          </p>
          <div className="club-actions">
            <button
              type="button"
              className="secondary"
              onClick={() => ask(false)}
            >
              {tr("Volver")}
            </button>
            <button
              type="button"
              className="primary"
              onClick={() => void act("cancel")}
            >
              {tr("Confirmar cancelación")}
            </button>
          </div>
        </div>
      ) : (
        <>
          {!late &&
            !sale.supervisor &&
            (phase === "new" || phase === "ready") && (
              <button
                type="button"
                disabled={busy}
                className="primary full"
                onClick={() => void act("send")}
              >
                {tr("Enviar al datáfono")} · {money(checkout.cents)}
              </button>
            )}
          <div className="club-actions">
            <button
              type="button"
              disabled={busy}
              className="secondary"
              onClick={() => void act("sync")}
            >
              <RefreshCw size={16} />
              {tr("Consultar pago")}
            </button>
            <button
              type="button"
              disabled={busy}
              className="link"
              onClick={() => ask(true)}
            >
              {tr("Cancelar cobro")}
            </button>
          </div>
        </>
      )}
      <small>
        {tr(
          "Cerrar la ventana conserva el pedido. Puedes retomarlo desde Pedidos por TPV.",
        )}
      </small>
    </section>
  );
}
