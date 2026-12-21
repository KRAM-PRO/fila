import { useState, FormEvent } from "react";
import { CreditCard, ExternalLink, RefreshCw } from "lucide-react";
import { Modal } from "./common";
import { money, when } from "./model";
import {
  BillingData,
  Checkout,
  Order,
  channelName,
  paymentStatus,
  sandbox,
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
        <strong>{t ? "Redsys · entorno de pruebas" : "Simulador local"}</strong>
        <p>
          {t
            ? "Comercio " +
              t.fuc +
              " · Terminal " +
              t.terminal +
              (t.bizum ? " · Tarjeta y Bizum" : " · Tarjeta")
            : "El TPV de cuotas funciona sin contactar con un proveedor."}
        </p>
      </div>
      {t && !edit && !disable ? (
        <>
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
          <p className="hint">
            Usa exclusivamente datos de un comercio de pruebas. Para recibir
            notificaciones necesitas un servidor HTTPS accesible desde Redsys.
            No se realizará un cargo real.
          </p>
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
          <label>
            Origen HTTPS de notificaciones
            <input
              type="url"
              name="origin"
              placeholder="https://pagos.ejemplo.es"
              required
              defaultValue={t?.origin}
            />
          </label>
          <label className="check">
            <input name="bizum" type="checkbox" defaultChecked={t?.bizum} />
            Ofrecer Bizum en este terminal
          </label>
          <p className="hint">
            La clave se guarda cifrada en el servidor. Esta configuración solo
            afecta al pago de cuotas por TPV.
          </p>
          <button className="primary" disabled={busy}>
            {t ? "Actualizar TPV de pruebas" : "Activar Redsys de pruebas"}
          </button>
        </>
      )}
    </form>
  );
}

export function CheckoutDialog({
  checkout,
  close,
}: {
  checkout: Checkout;
  close: () => void;
}) {
  const { fields } = checkout;
  // Only a fixed provider endpoint may receive the three signed fields.
  return (
    <Modal title="Pago de cuota" close={close}>
      <div className="stack">
        <div className="note">
          <strong>
            {channelName[checkout.channel]} · {money(checkout.cents)}
          </strong>
          <p>Redsys de pruebas · Pedido {checkout.order}</p>
        </div>
        <p>
          El importe queda reservado hasta que llegue la respuesta del TPV.
          Vuelve aquí para consultar el resultado. Utiliza únicamente datos de
          prueba.
        </p>
        {checkout.action === sandbox &&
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
