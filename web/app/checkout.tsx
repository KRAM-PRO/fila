import { useState, FormEvent } from "react";
import { CreditCard, ExternalLink, RefreshCw } from "lucide-react";
import { Modal } from "./common";
import { api, id, money, when } from "./model";
import {
  BillingData,
  Checkout,
  Order,
  channelName,
  paymentStatus,
  sandbox,
  stripeLink,
} from "./billing-model";

export function Terminal({
  b,
  busy,
  change,
}: {
  b: BillingData;
  busy: boolean;
  change: (v: object) => Promise<unknown>;
}) {
  const [edit, show] = useState(false);
  const t = b.terminal;
  const [adapter, setAdapter] = useState(t?.adapter ?? "redsys-test");
  const [endpoint] = useState(id);
  const [origin, setOrigin] = useState(t?.origin ?? "");
  const stripe = adapter === "stripe-test";
  const webhook =
    origin.trim().replace(/\/$/, "") + "/api/payments/stripe/" + endpoint;
  const activeStripe = t?.adapter === "stripe-test";
  const [disable, toggle] = useState(false);
  const save = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const get = (k: string) => String(f.get(k) || "").trim();
    await change({
      action: "terminal",
      config: disable
        ? null
        : {
            adapter,
            ...(stripe ? { endpoint, webhook: get("webhook") } : {}),
            fuc: get("fuc"),
            terminal: get("terminal"),
            origin: get("origin").replace(/\/$/, ""),
            key: get("key"),
            bizum: f.has("bizum"),
          },
    });
  };
  return (
    <form className="bill-form" autoComplete="off" onSubmit={save}>
      <div className="note">
        <strong>
          {t
            ? activeStripe
              ? "Stripe · entorno de pruebas"
              : "Redsys · entorno de pruebas"
            : "Simulador local"}
        </strong>
        <p>
          {t
            ? activeStripe
              ? "Tarjeta mediante Stripe Checkout"
              : "Comercio " +
                t.fuc +
                " · Terminal " +
                t.terminal +
                (t.bizum ? " · Tarjeta y Bizum" : " · Tarjeta")
            : "El TPV de cuotas funciona sin contactar con un proveedor."}
        </p>
      </div>
      {t && !edit && !disable ? (
        <>
          {activeStripe && (
            <label>
              URL de notificaciones
              <input
                readOnly
                value={t.webhookUrl || ""}
                onFocus={(e) => e.target.select()}
              />
            </label>
          )}
          <p>
            El servicio de pruebas notificará el resultado a{" "}
            <strong>{t.origin}</strong>. Los cambios de clave solo afectan a
            pedidos nuevos.
          </p>
          <button
            type="button"
            className="secondary"
            onClick={() => show(true)}
          >
            Cambiar configuración
          </button>
          <button type="button" className="link" onClick={() => toggle(true)}>
            Volver al simulador local
          </button>
        </>
      ) : disable ? (
        <>
          <p>
            Los nuevos TPV de cuota se simularán en este equipo. Las respuestas
            a pedidos anteriores seguirán verificándose con su configuración
            original.
          </p>
          <button className="primary" disabled={busy}>
            Confirmar cambio al simulador
          </button>
        </>
      ) : (
        <>
          <label>
            Proveedor de pruebas
            <select
              value={adapter}
              onChange={(e) =>
                setAdapter(
                  e.target.value === "stripe-test"
                    ? "stripe-test"
                    : "redsys-test",
                )
              }
            >
              <option value="redsys-test">Redsys · Tarjeta y Bizum</option>
              <option value="stripe-test">Stripe Checkout · Tarjeta</option>
            </select>
          </label>
          <p className="hint">
            Usa exclusivamente datos de un comercio de pruebas. Para recibir
            notificaciones necesitas un servidor HTTPS accesible desde{" "}
            {stripe ? "Stripe" : "Redsys"}. No se realizará un cargo real.
          </p>
          <label>
            Origen HTTPS de notificaciones
            <input
              type="url"
              name="origin"
              placeholder="https://pagos.ejemplo.es"
              required
              value={origin}
              onChange={(e) => setOrigin(e.target.value)}
            />
          </label>
          {stripe ? (
            <div className="stack" key="stripe">
              <label>
                URL para registrar en Stripe
                <input
                  readOnly
                  value={origin.trim() ? webhook : ""}
                  placeholder="Introduce el origen HTTPS"
                  onFocus={(e) => e.target.select()}
                />
              </label>
              <p className="hint">
                Registra esta dirección en el entorno de pruebas para los
                eventos de Checkout de sesión completada, caducada y de pago
                asíncrono aprobado o fallido. Copia aquí el secreto de firma.
              </p>
              <label>
                Secreto de firma del webhook
                <input
                  name="webhook"
                  type="password"
                  placeholder="whsec_…"
                  required
                  minLength={16}
                  maxLength={206}
                  autoComplete="new-password"
                />
              </label>
              <label>
                Clave de API de pruebas
                <input
                  name="key"
                  type="password"
                  placeholder="rk_test_… o sk_test_…"
                  required
                  minLength={16}
                  maxLength={128}
                  autoComplete="new-password"
                />
              </label>
            </div>
          ) : (
            <div className="stack" key="redsys">
              <div className="fields">
                <label>
                  Comercio (FUC)
                  <input
                    name="fuc"
                    inputMode="numeric"
                    pattern="[0-9]{9}"
                    required
                    defaultValue={t?.fuc}
                    maxLength={9}
                  />
                </label>
                <label>
                  Terminal
                  <input
                    name="terminal"
                    inputMode="numeric"
                    pattern="[0-9]{1,3}"
                    required
                    defaultValue={t?.terminal || "001"}
                    maxLength={3}
                  />
                </label>
              </div>
              <label>
                Clave de firma de pruebas
                <input
                  name="key"
                  type="password"
                  autoComplete="new-password"
                  required
                  minLength={16}
                  maxLength={128}
                />
              </label>
              <label className="check">
                <input name="bizum" type="checkbox" defaultChecked={t?.bizum} />
                Ofrecer Bizum en este terminal
              </label>
            </div>
          )}
          <p className="hint">
            Las claves se guardan cifradas en el servidor. Esta configuración
            solo afecta al pago de cuotas por TPV.
          </p>
          <button className="primary" disabled={busy}>
            {t
              ? "Actualizar TPV de pruebas"
              : stripe
                ? "Activar Stripe de pruebas"
                : "Activar Redsys de pruebas"}
          </button>
        </>
      )}
    </form>
  );
}

function StripeSession({ path }: { path: string }) {
  const [link, setLink] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function create() {
    setBusy(true);
    setError("");
    try {
      const result = await api<{ url: string }>(path, {});
      if (!stripeLink(result.url))
        throw Error("No se pudo verificar el enlace de Stripe.");
      setLink(result.url);
    } catch (e) {
      setError(
        e instanceof Error
          ? e.message
          : "No se pudo preparar la sesión de Stripe.",
      );
    } finally {
      setBusy(false);
    }
  }
  if (link)
    return (
      <a
        className="primary"
        href={link}
        target="_blank"
        rel="noopener noreferrer"
      >
        <ExternalLink size={16} /> Abrir Stripe de pruebas
      </a>
    );
  return (
    <>
      <p className="hint">
        Al crear la sesión se enviarán a Stripe el importe, la referencia del
        pedido y la dirección de retorno. Si ya hay un enlace, se recuperará el
        mismo.
      </p>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <button
        className="primary"
        type="button"
        disabled={busy}
        onClick={create}
      >
        {busy ? "Consultando Stripe…" : "Obtener enlace de prueba"}
      </button>
    </>
  );
}

export function CheckoutDialog({
  checkout,
  path,
  close,
}: {
  checkout: Checkout;
  path: string;
  close: () => void;
}) {
  const { fields } = checkout;
  const stripe = checkout.channel === "stripe_card";
  // Only a fixed provider endpoint may receive the three signed fields.
  return (
    <Modal title="Pago de cuota" close={close}>
      <div className="stack">
        <div className="note">
          <strong>
            {channelName[checkout.channel]} · {money(checkout.cents)}
          </strong>
          <p>
            {stripe ? "Entorno" : "Redsys"} de pruebas · Pedido {checkout.order}
          </p>
        </div>
        <p>
          El importe queda reservado hasta que llegue la respuesta del TPV.
          Vuelve aquí para consultar el resultado. Utiliza únicamente datos de
          prueba.
        </p>
        {stripe ? (
          <StripeSession key={path} path={path} />
        ) : checkout.action === sandbox &&
          fields?.Ds_SignatureVersion === "HMAC_SHA512_V2" ? (
          <form
            className="bill-form"
            action={sandbox}
            method="post"
            target="_blank"
            rel="noopener noreferrer"
          >
            <input
              type="hidden"
              name="Ds_SignatureVersion"
              value={fields.Ds_SignatureVersion}
            />
            <input
              type="hidden"
              name="Ds_MerchantParameters"
              value={fields.Ds_MerchantParameters}
            />
            <input
              type="hidden"
              name="Ds_Signature"
              value={fields.Ds_Signature}
            />
            <button className="primary">
              <ExternalLink size={16} /> Abrir TPV de pruebas
            </button>
          </form>
        ) : (
          <p className="error" role="alert">
            No se pudo verificar el destino del TPV.
          </p>
        )}
        <button type="button" className="link" onClick={close}>
          Cerrar y consultar el estado
        </button>
      </div>
    </Modal>
  );
}
export function Orders({
  orders,
  busy,
  resume,
  refresh,
}: {
  orders: Order[];
  busy: boolean;
  resume: (v: object, msg: string) => Promise<boolean>;
  refresh: () => void;
}) {
  const [all, more] = useState(false);
  if (!orders.length) return null;
  const todo = orders.filter(
    (o) => o.status === "review" || o.receipt_status === "pending",
  );
  const pending = new Set(todo);
  const history = orders.filter((o) => !pending.has(o));
  return (
    <section className="card padding stack">
      <div className="line bill-wrap">
        <h2 className="row">
          <CreditCard size={18} /> TPV de cuotas · Pruebas
        </h2>
        <button className="link" disabled={busy} onClick={refresh}>
          <RefreshCw size={15} /> Actualizar
        </button>
      </div>
      {[
        ...todo,
        ...history.slice(0, all ? undefined : Math.max(0, 2 - todo.length)),
      ].map((o) => (
        <div className="bill-record" key={o.reference}>
          <div>
            <strong>
              {channelName[o.channel]} · {money(o.cents)}
            </strong>
            <small>
              {o.code} · {when(o.created)} · {o.reference}
            </small>
          </div>
          <span>{paymentStatus(o)}</span>
          {o.resume && (
            <button
              className="link"
              disabled={busy}
              onClick={() =>
                resume(
                  {
                    action: "payment",
                    method: "TPV",
                    member: o.member,
                    key: o.resume,
                    channel: o.channel,
                    cents: o.cents,
                  },
                  "Pedido recuperado",
                )
              }
            >
              Retomar pago
            </button>
          )}
        </div>
      ))}
      {history.length > Math.max(0, 2 - todo.length) && (
        <button className="link" onClick={() => more(!all)}>
          {all ? "Ver menos" : "Ver historial"}
        </button>
      )}
    </section>
  );
}
