import { useText } from "./language";
import { ZoomCode } from "./zoom-code";
import { ReaderPayment } from "./reader-payment";
import { useEffect, useState, FormEvent } from "react";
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
  redsysLive,
  stripeLink,
} from "./billing-model";

function LiveTerminal({
  b,
  busy,
  change,
}: {
  b: BillingData;
  busy: boolean;
  change: (v: object) => Promise<unknown>;
}) {
  const tr = useText(true);

  const t = b.terminal,
    m = b.merchant;
  const version = t?.version;
  const [disable, toggle] = useState(false);
  const current = !!m && m.id === version;
  const target = disable ? version : m?.id;
  return (
    <div className="stack">
      <form
        className="bill-form"
        onSubmit={(e) => {
          e.preventDefault();
          if (target)
            void change({
              action: "live_terminal",
              version: target,
              enable: !disable,
            });
        }}
      >
        <div className="note">
          <strong>
            {t
              ? (t.adapter === "stripe-live" ? "Stripe Checkout" : "Redsys") +
                " · Producción"
              : tr("TPV de cuotas desactivado")}
          </strong>
          <p>
            {t
              ? tr("Los pedidos emitidos mantienen su configuración original.")
              : tr(
                  "El administrador del servidor debe proporcionar el comercio de esta cábila.",
                )}
          </p>
          {t?.webhookUrl && (
            <label>
              {tr("Notificaciones de Stripe")}
              <input
                readOnly
                value={t.webhookUrl}
                onFocus={(e) => e.target.select()}
              />
            </label>
          )}
        </div>
        {disable ? (
          <p>
            {tr(
              "Se bloquearán los nuevos pagos con tarjeta y Bizum. Los pedidos emitidos pueden seguir recibiendo avisos.",
            )}
          </p>
        ) : m ? (
          <div className="stack">
            <strong>
              {m.adapter === "stripe-live"
                ? tr("Stripe Checkout · Tarjeta")
                : "Redsys · " +
                  m.fuc +
                  " · Terminal " +
                  m.terminal +
                  (m.bizum ? " · Bizum" : "")}
            </strong>
            <label>
              {m.adapter === "stripe-live"
                ? tr("URL de notificaciones")
                : tr("Origen de notificaciones")}
              <input
                readOnly
                value={
                  m.adapter === "stripe-live"
                    ? m.origin + "/api/payments/stripe/" + m.id
                    : m.origin
                }
                onFocus={(e) => e.target.select()}
              />
            </label>
            <p className="hint">
              {tr(
                "Este comercio admite cargos reales. Tras conectarlo, selecciona TPV en los métodos de pago de la temporada.",
              )}{" "}
              {m.sepa &&
                tr(
                  "La domiciliación SEPA requiere autorización por temporada.",
                )}{" "}
              {m.topups &&
                "Las recargas requieren autorización adicional en Recibos. "}
              {m.orders &&
                "Los pedidos se autorizan en la configuración de caja. "}
              {m.entries &&
                tr(
                  "Las entradas se autorizan por evento en Invitados y entradas.",
                )}
              {!m.entries &&
                !m.orders &&
                !m.topups &&
                "El operador ha limitado el comercio a las cuotas."}
            </p>
          </div>
        ) : (
          <p className="hint">
            {tr(
              "Falta la configuración privada del servidor o no se puede leer. Los nuevos pedidos están bloqueados.",
            )}
          </p>
        )}
        {target && (!current || disable) && (
          <>
            <label key={String(disable) + target} className="check">
              <input type="checkbox" required />
              {disable
                ? tr("Confirmo la desconexión del TPV.")
                : tr(
                    "Confirmo que el comercio pertenece a la cábila y autorizo el uso del TPV para cobros reales.",
                  )}
            </label>
            <button className="primary" disabled={busy}>
              {disable
                ? tr("Desconectar TPV")
                : t
                  ? tr("Cambiar comercio")
                  : tr("Activar TPV de cuotas")}
            </button>
          </>
        )}
        {version && (
          <button
            type="button"
            className="link"
            disabled={busy}
            onClick={() => toggle(!disable)}
          >
            {disable ? tr("Volver") : tr("Desconectar el comercio")}
          </button>
        )}
      </form>
      {t?.sepa_available && version && !disable && (
        <form
          className="bill-form"
          key={version + String(t.sepa_approved)}
          onSubmit={(e) => {
            e.preventDefault();
            void change({
              action: "sepa_access",
              version,
              enable: !t.sepa_approved,
            });
          }}
        >
          <div className="note">
            <strong>{tr("Domiciliación SEPA · Stripe")}</strong>
            <p>
              {tr(
                "Solo para cuotas de socios adultos. El socio autoriza cada cargo en Stripe. Las remesas bancarias se gestionan por separado.",
              )}
            </p>
            <p>{tr("Activa Domiciliación en los métodos de la temporada.")}</p>
            {t.sepa_approved && (
              <p>
                {tr(
                  "Desactivar impide crear nuevos cargos. Los enlaces emitidos siguen vigentes hasta que caduquen.",
                )}
              </p>
            )}
          </div>
          <label className="check">
            <input type="checkbox" required />
            {tr(
              t.sepa_approved
                ? "Confirmo la desactivación de SEPA online."
                : "Autorizo los cargos SEPA reales de esta temporada.",
            )}
          </label>
          <button
            className="primary"
            disabled={busy || (!current && !t.sepa_approved)}
          >
            {tr(
              t.sepa_approved
                ? "Desactivar SEPA online"
                : "Activar SEPA online",
            )}
          </button>
        </form>
      )}
    </div>
  );
}

export function Terminal({
  b,
  busy,
  change,
}: {
  b: BillingData;
  busy: boolean;
  change: (v: object) => Promise<unknown>;
}) {
  const tr = useText(true);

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
  if (b.production) return <LiveTerminal b={b} busy={busy} change={change} />;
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
              ? tr("Stripe · entorno de pruebas")
              : tr("Redsys · entorno de pruebas")
            : tr("Simulador local")}
        </strong>
        <p>
          {t
            ? activeStripe
              ? tr("Tarjeta mediante Stripe Checkout")
              : "Comercio " +
                t.fuc +
                " · Terminal " +
                t.terminal +
                (t.bizum ? " · Tarjeta y Bizum" : " · Tarjeta")
            : tr("El TPV de cuotas funciona sin contactar con un proveedor.")}
        </p>
      </div>
      {t && !edit && !disable ? (
        <>
          {activeStripe && (
            <label>
              {tr("URL de notificaciones")}
              <input
                readOnly
                value={t.webhookUrl || ""}
                onFocus={(e) => e.target.select()}
              />
            </label>
          )}
          <p>
            {tr("El servicio de pruebas notificará el resultado a")}{" "}
            <strong>{t.origin}</strong>
            {tr(". Los cambios de clave solo afectan a pedidos nuevos.")}
          </p>
          <button
            type="button"
            className="secondary"
            onClick={() => show(true)}
          >
            {tr("Cambiar configuración")}
          </button>
          <button type="button" className="link" onClick={() => toggle(true)}>
            {tr("Volver al simulador local")}
          </button>
        </>
      ) : disable ? (
        <>
          <p>
            {tr(
              "Los nuevos TPV de cuota se simularán en este equipo. Las respuestas a pedidos anteriores seguirán verificándose con su configuración original.",
            )}
          </p>
          <button className="primary" disabled={busy}>
            {tr("Confirmar cambio al simulador")}
          </button>
        </>
      ) : (
        <>
          <label>
            {tr("Proveedor de pruebas")}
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
              <option value="redsys-test">
                {tr("Redsys · Tarjeta y Bizum")}
              </option>
              <option value="stripe-test">
                {tr("Stripe Checkout · Tarjeta")}
              </option>
            </select>
          </label>
          <p className="hint">
            {tr(
              "Usa exclusivamente datos de un comercio de pruebas. Para recibir notificaciones necesitas un servidor HTTPS accesible desde",
            )}{" "}
            {stripe ? "Stripe" : "Redsys"}
            {tr(". No se realizará un cargo real.")}
          </p>
          <label>
            {tr("Origen HTTPS de notificaciones")}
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
                {tr("URL para registrar en Stripe")}
                <input
                  readOnly
                  value={origin.trim() ? webhook : ""}
                  placeholder={tr("Introduce el origen HTTPS")}
                  onFocus={(e) => e.target.select()}
                />
              </label>
              <p className="hint">
                {tr(
                  "Registra esta dirección en el entorno de pruebas para los eventos de Checkout de sesión completada, caducada y de pago asíncrono aprobado o fallido. Copia aquí el secreto de firma.",
                )}
              </p>
              <label>
                {tr("Secreto de firma del webhook")}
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
                {tr("Clave de API de pruebas")}
                <input
                  name="key"
                  type="password"
                  placeholder={tr("rk_test_… o sk_test_…")}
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
                  {tr("Comercio (FUC)")}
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
                {tr("Clave de firma de pruebas")}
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
                {tr("Ofrecer Bizum en este terminal")}
              </label>
            </div>
          )}
          <p className="hint">
            {tr(
              "Las claves se guardan cifradas en el servidor. Esta configuración solo afecta al pago de cuotas por TPV.",
            )}
          </p>
          <button className="primary" disabled={busy}>
            {t
              ? tr("Actualizar TPV de pruebas")
              : stripe
                ? tr("Activar Stripe de pruebas")
                : tr("Activar Redsys de pruebas")}
          </button>
        </>
      )}
    </form>
  );
}

function StripeSession({
  body,
  path,
  production,
}: {
  path: string;
  body?: object;
  production: boolean;
}) {
  const tr = useText(true);

  const [link, setLink] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function create() {
    setBusy(true);
    setError("");
    try {
      const result = await api<{ url: string }>(path, body ?? {});
      if (!stripeLink(result.url, production))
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
        <ExternalLink size={16} />{" "}
        {production ? tr("Pagar en Stripe") : tr("Abrir Stripe de pruebas")}
      </a>
    );
  return (
    <>
      <p className="hint">
        {tr(
          "Al crear la sesión se enviarán a Stripe el importe, la referencia del pedido y la dirección de retorno. Si ya hay un enlace, se recuperará el mismo.",
        )}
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
        {busy
          ? tr("Consultando Stripe…")
          : production
            ? tr("Obtener enlace de pago")
            : tr("Obtener enlace de prueba")}
      </button>
    </>
  );
}

export const saleStatus: Record<string, string> = {
  open: "En espera del TPV",
  authorized: "Pago confirmado",
  declined: "Pago rechazado",
  closed: "Pedido cerrado",
  expired: "Reserva caducada",
  review: "Consúltalo con la barra",
  reviewed: "Incidencia revisada",
  unavailable: "Cobro desactivado",
};
export type SaleResponse = {
  progress?: string;
  checkout?: Checkout;
  order: string;
  status: string;
  ticket: number;
};
export function CheckoutDialog({
  buyer = false,
  topup,
  checkout,
  path,
  close,
}: {
  checkout: Checkout;
  buyer?: boolean;
  topup?: { key?: string; points: number };
  path: string;
  close: () => void;
}) {
  const tr = useText(true);

  const { fields, sale, order } = checkout;
  const [receipt, update] = useState<SaleResponse>();
  const [issue, warn] = useState(false);
  const finished = receipt && receipt.status !== "open";
  useEffect(() => {
    if (!sale || finished) return;
    let stopped = false;
    let timer: number;
    async function read() {
      try {
        const r = await api<SaleResponse>(
          sale!.entry ? "/api/entrada" : "/api/pedido",
          {
            action: "watch",
            order,
            key: sale!.key,
          },
        );
        if (stopped) return;
        update((old) => (old && old.status !== "open" ? old : r));
        warn(false);
        if (r.status !== "open") return;
      } catch {
        if (stopped) return;
        warn(true);
      }
      if (!stopped && Date.now() < sale!.expires * 1000 + 60000)
        timer = window.setTimeout(read, 5000);
    }
    timer = window.setTimeout(read, 3500);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [order, sale, finished]);
  const stripe = checkout.channel.startsWith("stripe_");
  const production = checkout.channel.includes("_live_");
  const target = production ? redsysLive : sandbox;
  // Only a fixed provider endpoint may receive the three signed fields.
  return (
    <Modal
      title={
        sale?.entry
          ? tr("Pago de entrada")
          : sale
            ? tr("Pago del pedido")
            : topup
              ? tr("Recarga de puntos")
              : tr("Pago de cuota")
      }
      close={close}
    >
      <div className="stack">
        <div className="note">
          <strong>
            {sale?.reader
              ? "Stripe Terminal"
              : tr(channelName[checkout.channel])}{" "}
            · {money(checkout.cents)}
          </strong>
          <p>
            {production
              ? tr("Pago real")
              : stripe
                ? tr("Entorno de pruebas")
                : tr("Redsys de pruebas")}{" "}
            {tr("· Pedido")} {checkout.order}
          </p>
        </div>
        {sale && (
          <div role="status" className="stack">
            {finished && receipt ? (
              <>
                <h2>
                  {tr(
                    sale.reader && receipt.status === "declined"
                      ? "Cobro cancelado"
                      : sale.entry && receipt.status === "review"
                        ? "Revisión por tesorería"
                        : saleStatus[receipt.status],
                  )}
                  {receipt.ticket > 0 ? " · Ticket #" + receipt.ticket : ""}
                </h2>
                <p>
                  {sale.entry
                    ? tr(
                        receipt.status === "authorized"
                          ? buyer
                            ? "Pago confirmado. Recoge tu entrada en caja."
                            : sale.mobile
                              ? "Cierra esta ventana para ver el QR de acceso."
                              : "Cierra esta ventana para imprimir la entrada."
                          : "Si ves un cargo, consulta a la organización antes de repetir el pago.",
                      )
                    : receipt.status === "authorized"
                      ? tr("Pedido registrado. Puedes cerrar esta ventana.")
                      : tr(
                          "Si ves un cargo, consulta a la barra antes de volver a pagar.",
                        )}
                </p>
              </>
            ) : (
              <>
                <strong>
                  {tr("Reserva hasta")} {when(sale.expires)}
                  {sale.points > 0 ? " · " + sale.points + " puntos" : ""}
                </strong>
                {!sale.reader && (
                  <p>
                    {sale.entry
                      ? tr(
                          !sale.mobile && !buyer
                            ? "El cliente puede escanear este QR para pagar. Entrega la entrada cuando se confirme el cobro."
                            : "Este pago reserva una entrada. Espera la confirmación antes de cerrar.",
                        )
                      : !sale.mobile && !buyer
                        ? tr(
                            "Pide al cliente que escanee este QR con su móvil. Espera la confirmación antes de servir.",
                          )
                        : tr(
                            "Comprueba el importe y paga una sola vez. Vuelve aquí para ver tu ticket.",
                          )}
                  </p>
                )}
                {stripe && !sale.reader && (
                  <small>
                    {tr(
                      "Abre la sesión de Stripe en los primeros 7 minutos. Una sesión creada se puede recuperar hasta su caducidad.",
                    )}
                  </small>
                )}
                {issue && (
                  <p className="error">
                    {tr(
                      "No llega la respuesta del TPV. Consulta el estado antes de cobrar de nuevo.",
                    )}
                  </p>
                )}
              </>
            )}
          </div>
        )}
        {!sale && (
          <p>
            {checkout.channel === "stripe_live_sepa"
              ? tr(
                  "El banco puede tardar varios días. Si figura en trámite, evita repetir el pago.",
                )
              : topup
                ? "Se añadirán " +
                  topup.points +
                  " puntos cuando el TPV confirme el pago."
                : tr(
                    "El importe queda reservado hasta que llegue la respuesta del TPV.",
                  )}{" "}
            {tr("Vuelve aquí para consultar el resultado.")}{" "}
            {production
              ? tr("Comprueba el importe antes de autorizar el cargo.")
              : tr("Utiliza únicamente datos de prueba.")}
          </p>
        )}
        {sale?.reader ? (
          !finished &&
          !buyer && (
            <ReaderPayment
              key={order}
              checkout={checkout}
              onResult={(r) => {
                update((old) => (old && old.status !== "open" ? old : r));
                warn(false);
              }}
            />
          )
        ) : sale && (finished || issue) ? null : sale &&
          !sale.mobile &&
          !buyer ? (
          <div
            style={{
              alignSelf: "center",
              padding: 5,
              maxWidth: "100%",
              background: "white",
              borderRadius: 16,
              margin: "0 auto",
            }}
          >
            <ZoomCode
              value={location.origin + "/pedido#" + order + "." + sale.key}
              size={210}
              key={order}
              label={money(checkout.cents)}
              detail={tr("· Pedido") + " " + order}
              title={tr(
                sale.entry
                  ? "Pagar entrada en el móvil"
                  : "Pagar este pedido en el móvil",
              )}
            />
          </div>
        ) : stripe ? (
          <StripeSession
            key={path + checkout.order}
            path={path}
            production={production}
            body={
              sale
                ? { action: "stripe", order, key: sale.key }
                : topup
                  ? { action: "stripe", order: checkout.order, key: topup.key }
                  : undefined
            }
          />
        ) : checkout.action === target &&
          fields?.Ds_SignatureVersion === "HMAC_SHA512_V2" ? (
          <form
            className="bill-form"
            action={target}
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
              <ExternalLink size={16} />{" "}
              {production
                ? tr("Continuar al pago")
                : tr("Abrir TPV de pruebas")}
            </button>
          </form>
        ) : (
          <p className="error" role="alert">
            {tr("No se pudo verificar el destino del TPV.")}
          </p>
        )}
        <button type="button" className="link" onClick={close}>
          {sale && (buyer || finished)
            ? tr("Cerrar")
            : tr("Cerrar y consultar el estado")}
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
  const tr = useText(true);

  const [all, more] = useState(false);
  if (!orders.length) return null;
  const todo = orders.filter(
    (o) =>
      o.status === "review" ||
      o.receipt_status === "pending" ||
      o.debit_phase === "submitted" ||
      o.receipt_status === "waiting",
  );
  const pending = new Set(todo);
  const history = orders.filter((o) => !pending.has(o));
  return (
    <section className="card padding stack">
      <div className="line bill-wrap">
        <h2 className="row">
          <CreditCard size={18} />{" "}
          {tr(
            orders.some((o) => o.channel === "stripe_live_sepa")
              ? "Pagos de cuota ·"
              : "TPV de cuotas ·",
          )}{" "}
          {orders[0].channel.includes("_live_")
            ? tr("Producción")
            : tr("Pruebas")}
        </h2>
        <button className="link" disabled={busy} onClick={refresh}>
          <RefreshCw size={15} /> {tr("Actualizar")}
        </button>
      </div>
      {[
        ...todo,
        ...history.slice(0, all ? undefined : Math.max(0, 2 - todo.length)),
      ].map((o) => (
        <div className="bill-record" key={o.reference}>
          <div>
            <strong>
              {tr(channelName[o.channel])} · {money(o.cents)}
            </strong>
            <small>
              {o.code} · {when(o.created)} · {o.reference}
            </small>
          </div>
          <span>{tr(paymentStatus(o))}</span>
          {o.resume && (
            <button
              className="link"
              disabled={busy}
              onClick={() =>
                resume(
                  {
                    action: "payment",
                    method:
                      o.channel === "stripe_live_sepa"
                        ? "Domiciliación"
                        : "TPV",
                    member: o.member,
                    key: o.resume,
                    channel: o.channel,
                    cents: o.cents,
                  },
                  "Pedido recuperado",
                )
              }
            >
              {tr("Retomar pago")}
            </button>
          )}
        </div>
      ))}
      {history.length > Math.max(0, 2 - todo.length) && (
        <button className="link" onClick={() => more(!all)}>
          {all ? tr("Ver menos") : tr("Ver historial")}
        </button>
      )}
    </section>
  );
}
