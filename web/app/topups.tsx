import { useText } from "./language";
import { useState, useEffect, useRef } from "react";
import { Check, CreditCard, Copy, RefreshCw, ShieldCheck } from "lucide-react";
import { api, id, money, when } from "./model";
import { CheckoutDialog } from "./checkout";
import { channelName } from "./billing-model";
import type { Topup, TopupResult, BillingData } from "./billing-model";

export const privateKey = () => (id() + id()).replaceAll("-", "");
export const topupPath = (org: string) =>
  "/api/topups/" + encodeURIComponent(org);
export const topupStatus = {
  open: "Pendiente de confirmación",
  authorized: "Puntos abonados",
  declined: "Pago denegado",
  expired: "Pedido caducado",
  review: "Revisión por tesorería",
  closed: "Cerrado sin abono",
  reviewed: "Revisión cerrada por tesorería",
};

export function topupMethods(t?: {
  adapter: string;
  bizum: boolean;
}): Record<string, string> {
  if (t?.adapter === "stripe-live")
    return { stripe_live_card: "Tarjeta · Stripe" };
  if (t?.adapter === "redsys-live")
    return {
      redsys_live_card: "Tarjeta · Redsys",
      ...(t.bizum ? { redsys_live_bizum: "Bizum" } : {}),
    };
  return {};
}
export type Recovery = { order: string; key?: string; initial?: TopupResult };
export function TopupPanel({
  org,
  access,
  done,
  close,
}: {
  org: string;
  access: Recovery;
  done: (result: TopupResult) => void;
  close: () => void;
}) {
  const tr = useText(true);

  const { order, key, initial } = access;
  const [info, setInfo] = useState(initial),
    [error, err] = useState(""),
    [pay, open] = useState(false),
    [busy, wait] = useState(false),
    [copied, mark] = useState(false);
  const loading = useRef(false),
    notified = useRef(false);
  const update = useRef(done);
  update.current = done;
  const active = info?.receipt.status === "open" || !info;
  const path = topupPath(org);
  async function refresh() {
    if (loading.current) return;
    loading.current = true;
    wait(true);
    err("");
    try {
      const next = await api<TopupResult>(path, {
        action: "status",
        order,
        key,
      });
      setInfo(next);
      if (next.receipt.status !== "open") {
        open(false);
        if (!notified.current) {
          notified.current = true;
          update.current(next);
        }
      }
    } catch (e) {
      err((e as Error).message);
    } finally {
      loading.current = false;
      wait(false);
    }
  }
  useEffect(() => {
    if (!active) {
      if (initial && !notified.current) {
        notified.current = true;
        update.current(initial);
      }
      return;
    }
    let ignore = false;
    const check = () => {
      if (!ignore && !document.hidden) void refresh();
    };
    if (!initial || initial.receipt.status !== "open") check();
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, 8000);
    return () => {
      ignore = true;
      clearInterval(timer);
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [order, key, org, active]);
  const r = info?.receipt;
  return (
    <section
      className="card padding stack topup-receipt"
      aria-label={tr("Pedido de recarga")}
    >
      <div className="line bill-wrap">
        <strong className="row">
          <CreditCard size={18} /> {tr("Pedido")} {order}
        </strong>
        <button
          type="button"
          className="link"
          disabled={busy}
          onClick={() => void refresh()}
        >
          <RefreshCw size={15} />
          {tr("Actualizar")}
        </button>
      </div>
      {r && (
        <>
          <div className="line bill-wrap">
            <b>
              {money(r.cents)} · {tr(channelName[r.channel])}
            </b>
            <span>{r.points + r.bonus} pt</span>
          </div>
          <div className="note" role="status">
            {tr(topupStatus[r.status])}
            {r.status === "review" &&
              r.credited === 1 &&
              " · Los puntos ya se acreditaron una vez."}
          </div>
          {r.status === "open" && (
            <>
              {key && (
                <>
                  <p className="hint">
                    {tr(
                      "Guarda este enlace privado antes de pagar. Te permitirá recuperar el QR y gastar el saldo. No lo compartas.",
                    )}
                  </p>
                  <button
                    type="button"
                    className="link"
                    onClick={async () => {
                      try {
                        await navigator.clipboard.writeText(location.href);
                        mark(true);
                      } catch {
                        window.prompt("Enlace privado", location.href);
                      }
                    }}
                  >
                    {copied ? <Check size={16} /> : <Copy size={16} />}
                    {copied
                      ? tr("Enlace copiado")
                      : tr("Copiar enlace de recuperación")}
                  </button>
                </>
              )}
              {info?.checkout ? (
                <button
                  type="button"
                  className="primary full"
                  disabled={busy}
                  onClick={() => open(true)}
                >
                  {tr("Pagar")} {money(r.cents)}
                </button>
              ) : (
                <p className="hint">
                  {tr(
                    "Este pedido ya no admite un nuevo pago. Consulta su estado con la cábila.",
                  )}
                </p>
              )}
              <small>
                {tr(
                  "Si ya has pagado, espera la confirmación del comercio. Conserva el número de pedido.",
                )}
              </small>
            </>
          )}
          {r.status === "review" && (
            <p className="hint">
              {tr(
                "Contacta con la cábila e indica este pedido antes de realizar otro pago.",
              )}
            </p>
          )}
          {!!key && !!r.credited && !info?.pass && (
            <p className="hint">
              {tr("El carnet no está disponible. Contacta con la cábila.")}
            </p>
          )}
          {!!r.bonus && (
            <small>
              {tr("Incluye")} {r.bonus} {tr("puntos de bonificación.")}
            </small>
          )}
        </>
      )}
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {(!key ||
        (!active &&
          r?.status !== "review" &&
          (!r?.credited || info?.pass))) && (
        <button className="link" type="button" onClick={close}>
          {key ? tr("Volver al monedero") : tr("Cerrar")}
        </button>
      )}
      {pay && info?.checkout && r && (
        <CheckoutDialog
          checkout={info.checkout}
          path={path}
          topup={{ key, points: r.points + r.bonus }}
          close={() => {
            open(false);
            void refresh();
          }}
        />
      )}
    </section>
  );
}

export function TopupAdmin({
  billing: b,
  busy,
  archived,
  change,
}: {
  billing: BillingData;
  busy: boolean;
  archived: boolean;
  change: (v: object) => Promise<unknown>;
}) {
  const tr = useText(true);

  const [selected, select] = useState<Topup>(),
    [filter, search] = useState("");
  const t = b.terminal,
    p = b.topups;
  if (!p || (!t && !p.orders.length)) return null;
  const active = t?.version && t.topups;
  const urgent = p.orders.filter((r) => r.status === "review").length;
  return (
    <details className="topup-admin">
      <summary>
        <ShieldCheck size={17} /> {tr("Recargas por TPV")}
        {urgent ? " · " + urgent + " en revisión" : ""}
      </summary>
      <div className="stack">
        {active && !archived ? (
          <form
            key={String(t?.version) + p.members + p.guests}
            className="stack"
            onSubmit={(e) => {
              e.preventDefault();
              const f = new FormData(e.currentTarget);
              void change({
                action: "topup_access",
                version: t?.version,
                members: f.has("members"),
                guests: f.has("guests"),
              });
            }}
          >
            <p>
              {tr(
                "Autoriza cobros reales de puntos con el comercio actual durante esta temporada.",
              )}
            </p>
            <label className="check">
              <input
                name="members"
                type="checkbox"
                defaultChecked={p.members}
              />
              {tr("Socios · paquetes o importe libre")}
            </label>
            <label className="check">
              <input name="guests" type="checkbox" defaultChecked={p.guests} />
              {tr("Invitados · tienda pública sin cuenta")}
            </label>
            <small>
              {tr(
                "Los socios necesitan TPV activo como método de la temporada y una tarifa de recarga. Publica el QR de la tienda desde Invitados.",
              )}
            </small>
            <button type="submit" className="secondary" disabled={busy}>
              {tr("Guardar permisos de recarga")}
            </button>
          </form>
        ) : (
          !archived && (
            <p className="hint">
              {tr(
                "El operador debe habilitar las recargas en la configuración privada del comercio y activar esa versión del TPV.",
              )}
            </p>
          )
        )}
        {p.orders.length > 0 && (
          <>
            <label>
              {tr("Pedidos de recarga")}
              <input
                type="search"
                placeholder={tr("Número de pedido")}
                value={filter}
                onChange={(e) => search(e.target.value)}
              />
            </label>
            <small>
              {tr(
                "Hasta 100 pedidos. Se muestran primero las incidencias y las operaciones pendientes.",
              )}
            </small>
            {p.orders
              .filter((r) =>
                r.order_code
                  .toLowerCase()
                  .includes(filter.trim().toLowerCase()),
              )
              .map((r) => (
                <div className="bill-record" key={r.order_code}>
                  <div>
                    <strong>
                      {r.order_code} ·{" "}
                      {r.member ? "Socio #" + r.member : tr("Invitado")}
                    </strong>
                    <small>
                      {when(r.created)} · {tr(channelName[r.channel])} ·{" "}
                      {money(r.cents)} · {r.points + r.bonus} pt
                    </small>
                    <small>
                      {tr(topupStatus[r.status])}
                      {r.credited ? tr(" · Acreditado") : ""}
                    </small>
                  </div>
                  {(r.status === "review" ||
                    (!archived && r.status === "open")) && (
                    <button className="link" onClick={() => select(r)}>
                      {tr("Revisar cierre")}
                    </button>
                  )}
                </div>
              ))}
            {selected && (
              <form
                className="stack"
                onSubmit={async (e) => {
                  e.preventDefault();
                  const f = new FormData(e.currentTarget);
                  await change({
                    action: "close_topup",
                    order: selected.order_code,
                    reason: f.get("reason"),
                  });
                  select(undefined);
                }}
              >
                <strong>
                  {tr("Cerrar pedido")} {selected.order_code} ·{" "}
                  {money(selected.cents)}
                </strong>
                <p>
                  {tr(
                    "El cierre conserva los puntos ya acreditados y libera la reserva pendiente. No devuelve dinero ni cancela un enlace del proveedor.",
                  )}
                </p>
                <label className="check">
                  <input type="checkbox" required />
                  {tr(
                    "He contrastado el pedido y el saldo con el comercio. Se han completado las devoluciones que correspondan.",
                  )}
                </label>
                <label>
                  {tr("Justificante o motivo")}
                  <input name="reason" required minLength={4} maxLength={180} />
                </label>
                <div className="club-actions">
                  <button type="submit" className="primary" disabled={busy}>
                    {tr("Cerrar sin modificar el saldo")}
                  </button>
                  <button type="button" onClick={() => select(undefined)}>
                    {tr("Volver")}
                  </button>
                </div>
              </form>
            )}
          </>
        )}
      </div>
    </details>
  );
}
