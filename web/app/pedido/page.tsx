"use client";
import { useEffect, useRef, useState } from "react";
import { CheckoutDialog, saleStatus, type SaleResponse } from "../checkout";
import { api } from "../model";

export default function OrderPage() {
  const token = useRef("");
  const [message, setMessage] = useState("Consultando tu pedido…");
  const [response, setResponse] = useState<SaleResponse>();
  const [dialog, show] = useState(false);
  const [busy, wait] = useState(false);
  async function load(open: boolean) {
    const [order, key] = token.current.split(".");
    wait(true);
    try {
      const data = await api<SaleResponse>("/api/pedido", {
        action: "status",
        order,
        key,
      });
      setResponse(data);
      setMessage(
        saleStatus[data.status] +
          (data.ticket ? " · Ticket #" + data.ticket : ""),
      );
      show(open && !!data.checkout);
    } catch {
      setResponse(undefined);
      setMessage(
        "No se pudo consultar el pedido. Vuelve a escanear el QR de la barra. Si ya pagaste, consulta el cargo antes de continuar.",
      );
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    // Keep the capability in this tab only, outside the URL and persistent storage.
    if (token.current) return;
    const value = location.hash.slice(1);
    history.replaceState(null, "", "/pedido");
    if (!/^[A-Za-z0-9]{10}\.[A-Za-z0-9_-]{43}$/.test(value)) {
      setMessage(
        "Vuelve a la pestaña del pedido o consulta el estado en la barra. El TPV enviará la confirmación directamente a Filà.",
      );
      return;
    }
    token.current = value;
    void load(true);
  }, []);
  return (
    <main className="guest-shop">
      <section className="card padding stack">
        <div className="row">
          <img alt="" src="/fila.svg" width={34} height={34} />
          <h1>Filà</h1>
        </div>
        <h2>Pedido de barra {response?.order}</h2>
        <p className="note" role="status">
          {message}
        </p>
        {response?.checkout && (
          <button
            className="primary"
            disabled={busy}
            onClick={() => load(true)}
          >
            Ver el pago
          </button>
        )}
        {token.current && (
          <button className="link" disabled={busy} onClick={() => load(false)}>
            Actualizar estado
          </button>
        )}
        {dialog && response?.checkout && (
          <CheckoutDialog
            buyer
            path="/api/pedido"
            checkout={response.checkout}
            close={() => {
              show(false);
              void load(false);
            }}
          />
        )}
      </section>
    </main>
  );
}
