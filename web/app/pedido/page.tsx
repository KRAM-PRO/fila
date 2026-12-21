"use client";
import { useEffect, useRef, useState } from "react";
import { CheckoutDialog, saleStatus, type SaleResponse } from "../checkout";
import { PublicLanguage, LanguagePicker, useText } from "../language";
import { api } from "../model";
import { Pickup } from "../pickup";

export default function OrderPage() {
  return (
    <PublicLanguage>
      <Order />
    </PublicLanguage>
  );
}
function Order() {
  const tr = useText(true);
  const token = useRef("");
  const [entry, ticket] = useState(false);
  const [message, setMessage] = useState("Consultando tu pedido…");
  const [response, setResponse] = useState<SaleResponse>();
  const [dialog, show] = useState(false);
  const [busy, wait] = useState(false);
  async function load(open: boolean) {
    const [order, key] = token.current.split(".");
    wait(true);
    try {
      const data = await api<SaleResponse>(
        order.length === 9 ? "/api/entrada" : "/api/pedido",
        {
          action: "status",
          order,
          key,
        },
      );
      setResponse(data);
      setMessage(
        order.length === 9 && data.status === "authorized"
          ? "Pago confirmado. Recoge tu entrada en caja."
          : order.length === 9 && data.status === "review"
            ? "Revisión por tesorería"
            : saleStatus[data.status],
      );
      show(open && !!data.checkout);
    } catch {
      setResponse(undefined);
      setMessage(
        order.length === 9
          ? "No se pudo consultar el pago. Solicita el QR en caja."
          : "No se pudo consultar el pedido. Vuelve a escanear el QR de la barra. Si ya pagaste, consulta el cargo antes de continuar.",
      );
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    // Keep the capability in this tab only, outside the URL and persistent storage.
    if (token.current) return;
    const value = location.hash.slice(1);
    const isEntry =
      value.split(".")[0].length === 9 ||
      new URLSearchParams(location.search).has("entrada");
    ticket(isEntry);
    history.replaceState(null, "", "/pedido");
    if (!/^[A-Za-z0-9]{9,10}\.[A-Za-z0-9_-]{43}$/.test(value)) {
      setMessage(
        isEntry
          ? "Vuelve a la ventana de la entrada o consulta en caja. El TPV enviará la confirmación a Filà."
          : "Vuelve a la pestaña del pedido o consulta el estado en la barra. El TPV enviará la confirmación directamente a Filà.",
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
          <LanguagePicker />
        </div>
        <h2>
          {tr(entry ? "Pago de entrada" : "Pedido de barra")} {response?.order}
        </h2>
        <p className="note" role="status">
          {tr(message)}
          {response?.ticket
            ? " · " + tr("Ticket") + " #" + response.ticket
            : ""}
        </p>
        {!entry &&
          response?.status === "authorized" &&
          response.progress &&
          token.current &&
          !dialog && (
            <Pickup
              key={response.order}
              path="/api/pedido"
              request={{
                order: response.order,
                key: token.current.split(".")[1],
              }}
            />
          )}
        {response?.checkout && (
          <button
            className="primary"
            disabled={busy}
            onClick={() => load(true)}
          >
            {tr("Ver el pago")}
          </button>
        )}
        {token.current && (
          <button className="link" disabled={busy} onClick={() => load(false)}>
            {tr("Actualizar estado")}
          </button>
        )}
        {dialog && response?.checkout && (
          <CheckoutDialog
            buyer
            path={entry ? "/api/entrada" : "/api/pedido"}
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
