import { LanguagePicker, useText } from "./language";
import { useState, useEffect, FormEvent } from "react";
import { TillSummary, CountCash } from "./till-summary";
import { navigate } from "./motion";
import { ZoomCode } from "./zoom-code";
import {
  QrCode,
  Plus,
  Minus,
  Printer,
  ChefHat,
  ScanLine,
  Send,
  Clock3,
  Receipt,
  WalletCards,
  Trash2,
  Store,
  ArrowRight,
} from "lucide-react";
import { Items, Scanner, Save } from "./forms";
import { Data, Item, id, money, when, memberLabel, number, api } from "./model";
import { SaleOrders } from "./sale-orders";
import { Modal } from "./common";
import { DirectPrint } from "./devices";
import {
  PanelProps,
  usePanel,
  tabs,
  pick,
  input,
  check,
  fields,
  names,
  upload,
} from "./operations";
import {
  Ticket,
  Job,
  Line,
  Conversion,
  activeRule,
  linePrice,
} from "./pos-model";
const statuses: Record<string, string> = {
  queued: "Recibida",
  working: "En preparación",
  ready: "Lista",
  served: "Entregada",
  cancelled: "Anulada",
};
const titles: Record<string, string> = {
  integration: "Configurar arqueo",
  open: "Abrir caja",
  close: "Cerrar y arquear",
  refund: "Devolver venta",
  order_access: "Activar cobros de pedidos",
  close_order: "Revisar el pedido en el TPV",
  rules: "Reglas de venta",
  override: "Conversión por artículo",
  guest: "Precio de invitado",
  photo: "Foto de la carta",
  step: "Modificar comanda",
};
function total(p: number, c: number) {
  return (
    [p ? p + " pt" : "", c ? money(c) : ""].filter(Boolean).join(" + ") ||
    "0 pt"
  );
}
function choices(data: Data) {
  return names([
    ["", "Sin evento"],
    ...(data.club.events || [])
      .filter((e) => !e.cancelled)
      .map((e) => [e.id, e.title] as [string, string]),
  ]);
}
function Menu({
  label,
  value,
  opts,
  set,
}: {
  label: string;
  value: string;
  opts: Record<string, string>;
  set: (v: string) => void;
}) {
  return (
    <select
      className="ops-select"
      aria-label={label}
      value={value}
      onChange={(e) => set(e.target.value)}
    >
      {Object.entries(opts).map(([v, t]) => (
        <option key={v} value={v}>
          {t}
        </option>
      ))}
    </select>
  );
}
export function Terminal({
  org,
  refresh,
  data,
  save,
  busy,
  archived,
  mobile = false,
}: {
  data: Data;
  save: Save;
  busy: boolean;
  archived: boolean;
  mobile?: boolean;
  org: string;
  refresh: () => void;
}) {
  const tr = useText();

  const params = new URLSearchParams(location.search);
  const { inventory: inv, pos, rights: r } = data;
  const [site, select] = useState(
      mobile && inv?.sites[params.get("barra") || ""]
        ? params.get("barra")!
        : "main",
    ),
    [event, setEvent] = useState(""),
    [method, pay] = useState("Puntos"),
    [bizum, useBizum] = useState(false),
    [useReader, route] = useState(false),
    [cart, set] = useState<Record<string, number>>({}),
    [applied, apply] = useState<Record<string, number>>({}),
    [pass, identify] = useState(""),
    [pin, setPin] = useState(""),
    [camera, scan] = useState(false),
    [key, renew] = useState(id),
    [note, write] = useState(""),
    [place, seat] = useState(mobile ? params.get("mesa") || "" : ""),
    [filter, category] = useState("");
  const [checked, verify] = useState(false),
    [guestPass, chooseGuest] = useState("");
  if (!inv?.sites)
    return <p className="empty">{tr("Todavía no hay productos.")}</p>;
  const rule = activeRule(pos, site, event);
  const gateway = pos.gateway;
  const reader =
    !mobile && gateway?.physical ? gateway.readers?.[site] : undefined;
  const physical = !!reader && (useReader || !gateway?.bar);
  const live = data.local && (physical || gateway?.[mobile ? "mobile" : "bar"]);
  const mobileMember = data.members.find((v) => v.id === r.member);
  const code = mobile
    ? guestPass || mobileMember?.pass || data.visitors?.visitors[0]?.pass || ""
    : pass;
  const isGuest = code.startsWith("G-");
  const m = data.members.find((v) => v.pass && v.pass === code);
  const methods = [
    rule.points && "Puntos",
    !mobile && rule.cash && "Efectivo",
    rule.card && (r.tpv || live) && !(mobile && m?.minor) && "TPV",
  ].filter((v): v is string => !!v);
  const how = methods.includes(method) ? method : methods[0];
  const channel =
    how === "TPV" && live
      ? physical
        ? "stripe_terminal"
        : gateway?.adapter === "stripe-live"
          ? "stripe_live_card"
          : bizum && gateway?.bizum
            ? "redsys_live_bizum"
            : "redsys_live_card"
      : undefined;
  const items = data.items.map((i) => ({
    ...i,
    cost: (isGuest ? pos.config.guest[i.id]?.[0] : undefined) ?? i.cost,
    stock:
      mobile && inv.locations[site]?.[i.id]
        ? 999
        : (inv.locations[site]?.[i.id] ?? i.stock),
  }));
  const lines = items.filter((i) => cart[i.id]);
  const shares = Object.fromEntries(
    lines.map((i) => [
      i.id,
      how === "Puntos"
        ? cart[i.id] * i.cost
        : rule.points
          ? applied[i.id] || 0
          : 0,
    ]),
  );
  const points = Object.values(shares).reduce((a, b) => a + b, 0);
  const prices = lines.map((i) =>
    linePrice(
      cart[i.id],
      i.cost,
      (isGuest ? pos.config.guest[i.id]?.[1] : undefined) ??
        inv.products[i.id].price,
      shares[i.id],
      pos.config.overrides["sku:" + i.id] ||
        pos.config.overrides["cat:" + i.category] ||
        rule,
    ),
  );
  const cents = prices.reduce((a, b) => a + b, 0);
  const warning = !how
    ? "No hay un método de pago disponible."
    : m?.minor && lines.some((i) => i.category === "Alcohol")
      ? "Venta de alcohol bloqueada para menores."
      : m && data.purse?.balances[m.id]?.blocked
        ? "Carnet bloqueado."
        : m && data.purse?.balances[m.id]?.total < points
          ? "Puntos insuficientes."
          : prices.includes(-1)
            ? "Revisa la combinación de euros y puntos."
            : how !== "Puntos" && !cents && lines.length
              ? "Elige el pago por puntos."
              : cents > 0 && !mobile && !pos.open?.includes(site)
                ? "Abre una caja en esta ubicación."
                : "";
  function token(v: string) {
    identify(v.trim());
    verify(false);
    setPin("");
    scan(false);
    renew(id());
  }
  function adjust(i: Item, q: number) {
    const next = { ...cart };
    next[i.id] = (next[i.id] || 0) + q;
    if (!next[i.id]) delete next[i.id];
    set(next);
    apply({ ...applied, [i.id]: 0 });
    renew(id());
  }
  function clear() {
    set({});
    apply({});
    token("");
    write("");
  }
  async function charge(e: FormEvent) {
    e.preventDefault();
    if (warning || !code || !lines.length || archived) return;
    if (
      await save(
        {
          action: "sale",
          cart,
          pass: code,
          pin,
          key,
          site,
          options: {
            checked,
            method: how,
            channel,
            applied: shares,
            expected: cents,
            expected_points: points,
            meeting: event,
            mobile,
            place,
            note,
          },
        },
        (channel
          ? "Pedido por TPV"
          : mobile
            ? "Pedido enviado"
            : "Venta registrada") +
          " · " +
          total(points, cents),
      )
    )
      clear();
  }
  const recent = pos.tickets.filter(
    (t) =>
      t.channel === "mobile" &&
      pos.jobs.some(
        (j) => j.ticket === t.id && !["cancelled", "served"].includes(j.status),
      ),
  );
  return (
    <div className="stack ops pos">
      <div className="line bill-wrap">
        <div className="club-actions">
          <Menu
            label={tr("Barra")}
            value={site}
            opts={inv.sites}
            set={(v) => {
              select(v);
              clear();
            }}
          />
          {data.club.events?.length ? (
            <Menu
              label={tr("Evento")}
              value={event}
              opts={choices(data)}
              set={(v) => {
                setEvent(v);
                clear();
              }}
            />
          ) : null}
        </div>
        {!mobile && (
          <span className="hint row">
            <Store size={17} />
            {pos.open?.includes(site) ? tr("Caja abierta") : tr("Caja cerrada")}
          </span>
        )}
      </div>
      {data.local && (
        <SaleOrders
          org={org}
          yr={data.season.yr}
          refresh={refresh}
          orders={(pos.orders || []).filter(
            (p) => p.own && !!p.mobile === mobile,
          )}
        />
      )}
      {mobile &&
        recent.map((t) => (
          <div className="note" key={t.id}>
            <b>
              {tr("Pedido #")}
              {t.number}
            </b>
            {pos.jobs
              .filter((j) => j.ticket === t.id)
              .map((j) => (
                <p key={j.zone}>
                  {j.zone} · {tr(statuses[j.status])}
                </p>
              ))}
          </div>
        ))}
      {mobile && !!data.visitors?.visitors.length && (
        <label>
          {tr("Monedero")}
          <select
            value={code}
            onChange={(e) => {
              chooseGuest(e.target.value);
              clear();
            }}
          >
            {mobileMember?.pass && (
              <option value={mobileMember.pass}>{tr("Mi carnet")}</option>
            )}
            {data.visitors.visitors.map((g, i) => (
              <option key={g.pass} value={g.pass}>
                {tr("Invitado")} {i + 1} · {g.balance} pt
              </option>
            ))}
          </select>
        </label>
      )}
      {mobile && !rule.mobile ? (
        <p className="note">
          {tr(
            "Los pedidos móviles no están disponibles en esta ubicación y evento.",
          )}
        </p>
      ) : (
        <div className="bar">
          <div className="stack">
            <div className="club-actions product-filters">
              {["", "Comida", "Bebida", "Alcohol"].map((s) => (
                <button
                  key={s}
                  onClick={() => category(s)}
                  aria-pressed={filter === s}
                >
                  {tr(s || "Todos")}
                </button>
              ))}
            </div>
            <Items
              data={data}
              guest={mobile}
              visitor={isGuest}
              items={items.filter((i) => !filter || i.category === filter)}
              cart={cart}
              edit={archived || busy ? undefined : (i) => adjust(i, 1)}
            />
          </div>
          <form onSubmit={charge} className="card padding basket stack">
            <div className="line">
              <h2>{tr("Pedido")}</h2>
              {!!lines.length && (
                <button type="button" className="link" onClick={clear}>
                  <Trash2 size={16} />
                  {tr("Vaciar")}
                </button>
              )}
            </div>
            {!lines.length && (
              <div className="pos-empty">
                <Receipt size={32} />
                <span>{tr("Selecciona los productos")}</span>
              </div>
            )}
            {lines.map((i) => (
              <div className="pos-line" key={i.id}>
                <div className="line">
                  <b>{i.label}</b>
                  <div className="row qty">
                    <button
                      type="button"
                      aria-label={"Quitar " + i.label}
                      onClick={() => adjust(i, -1)}
                    >
                      <Minus size={16} />
                    </button>
                    {cart[i.id]}
                    <button
                      type="button"
                      aria-label={"Añadir " + i.label}
                      disabled={i.stock <= cart[i.id]}
                      onClick={() => adjust(i, 1)}
                    >
                      <Plus size={16} />
                    </button>
                  </div>
                </div>
                {how !== "Puntos" && rule.points && (
                  <label className="line split-input">
                    {tr("Aplicar puntos · máx.")} {cart[i.id] * i.cost}
                    <input
                      type="number"
                      min={0}
                      max={cart[i.id] * i.cost}
                      value={applied[i.id] || 0}
                      onChange={(e) => {
                        apply({ ...applied, [i.id]: +e.target.value });
                        renew(id());
                      }}
                    />
                  </label>
                )}
              </div>
            ))}
            <div className="pos-methods">
              {methods.map((v) => (
                <button
                  type="button"
                  key={v}
                  aria-pressed={how === v}
                  onClick={() => {
                    pay(v);
                    renew(id());
                  }}
                >
                  {v}
                </button>
              ))}
            </div>
            {channel && reader && gateway?.bar && (
              <label>
                {tr("Cobro con tarjeta")}
                <select
                  value={physical ? "reader" : "qr"}
                  onChange={(e) => {
                    route(e.target.value === "reader");
                    renew(id());
                  }}
                >
                  <option value="qr">{tr("QR para pagar en el móvil")}</option>
                  <option value="reader">
                    {tr("Datáfono")} · {reader}
                  </option>
                </select>
              </label>
            )}
            {channel && gateway?.bizum && (
              <label>
                {tr("Forma de pago")}
                <select
                  value={bizum ? "bizum" : "card"}
                  onChange={(e) => {
                    useBizum(e.target.value === "bizum");
                    renew(id());
                  }}
                >
                  <option value="card">{tr("Tarjeta · Redsys")}</option>
                  <option value="bizum">Bizum</option>
                </select>
              </label>
            )}
            <div className="line pos-total">
              <strong>{tr("Total")}</strong>
              <b>{prices.includes(-1) ? "—" : total(points, cents)}</b>
            </div>
            {!!lines.length && (
              <>
                {rule.table && (
                  <label>
                    {tr("Mesa")} {rule.pickup ? tr("· vacío para recoger") : ""}
                    <input
                      value={place}
                      required={mobile && !rule.pickup}
                      maxLength={64}
                      onChange={(e) => {
                        seat(e.target.value);
                        renew(id());
                      }}
                    />
                  </label>
                )}
                <label>
                  {tr("Indicaciones")}
                  <input
                    placeholder={tr("Ej. Sin hielo")}
                    value={note}
                    maxLength={240}
                    onChange={(e) => {
                      write(e.target.value);
                      renew(id());
                    }}
                  />
                </label>
                {!mobile && (
                  <>
                    <button
                      type="button"
                      className="secondary"
                      onClick={() => scan(!camera)}
                    >
                      <QrCode size={18} />
                      {camera ? tr("Cerrar cámara") : tr("Escanear QR")}
                    </button>
                    {camera && <Scanner onRead={token} />}
                    <input
                      aria-label={tr("Código del carnet")}
                      placeholder={tr("Escanea o pega el código")}
                      value={pass}
                      onChange={(e) => token(e.target.value)}
                    />
                    {r.admin && !data.local && r.wallet && (
                      <select
                        aria-label={tr("Carnet de prueba")}
                        value={m?.pass || ""}
                        onChange={(e) => token(e.target.value)}
                      >
                        <option value="">{tr("Usar carnet de prueba")}</option>
                        {data.members
                          .filter((v) => v.pass)
                          .map((v) => (
                            <option value={v.pass} key={v.id}>
                              {memberLabel(v)}
                            </option>
                          ))}
                      </select>
                    )}
                  </>
                )}
                {isGuest &&
                  !mobile &&
                  data.visitors?.config.guests.age === "each" &&
                  lines.some((i) => i.category === "Alcohol") && (
                    <label className="check">
                      <input
                        type="checkbox"
                        required
                        checked={checked}
                        onChange={(e) => verify(e.target.checked)}
                      />
                      {tr("He comprobado que es mayor de edad")}
                    </label>
                  )}
                {code && !isGuest && (
                  <input
                    type="password"
                    autoComplete="new-password"
                    aria-label={tr("PIN del carnet")}
                    placeholder={tr("PIN si lo requiere el carnet")}
                    maxLength={6}
                    inputMode="numeric"
                    value={pin}
                    onChange={(e) => setPin(e.target.value)}
                  />
                )}
                {m && (
                  <p className="hint">
                    {m.fullname} · {data.purse?.balances[m.id]?.total} pt
                  </p>
                )}
                {how === "TPV" && (
                  <p className="hint">
                    {channel
                      ? tr(
                          "Se reservan los productos y los puntos hasta que el TPV confirme el pago.",
                        ) +
                        " " +
                        tr(
                          physical
                            ? "Confirma el importe antes de enviarlo al datáfono."
                            : mobile
                              ? "Paga en la pasarela del comercio."
                              : "El cliente pagará en su móvil.",
                        )
                      : tr("Tarjeta simulada. Sin cargo real.")}
                  </p>
                )}
                {warning && <p className="error">{warning}</p>}
                <button
                  type="submit"
                  className="primary full"
                  disabled={busy || !code || !!warning || archived}
                >
                  {mobile ? <Send size={18} /> : <ScanLine size={18} />}
                  {channel
                    ? physical
                      ? tr("Reservar para datáfono")
                      : mobile
                        ? tr("Reservar y pagar")
                        : tr("Mostrar QR de pago")
                    : mobile
                      ? tr("Enviar pedido")
                      : tr("Cobrar")}{" "}
                  · {total(points, cents)}
                </button>
              </>
            )}
          </form>
        </div>
      )}
    </div>
  );
}
function convertFields(p: Conversion) {
  return (
    <>
      {pick(
        "Pagos mixtos",
        "mixed",
        {
          proportional: "Proporcional",
          fixed: "Equivalencia fija",
          none: "Sin mezclar en una unidad",
        },
        p.mixed,
      )}
      <div className="fields">
        {input("Euros por punto", "rate", p.rate / 100, "money", false, 0.01)}
        {pick(
          "Redondeo",
          "round",
          { nearest: "Al más cercano", up: "Al alza", down: "A la baja" },
          p.round,
        )}
      </div>
    </>
  );
}
function receipt(t: Ticket, org: string, footer: string, production: boolean) {
  const lines: Line[] = JSON.parse(t.detail);
  return (
    <div className="ticket-copy stack">
      <strong>
        {org} · Ticket #{t.number}
      </strong>
      <small>
        {when(t.instant)} · {t.place || "Recogida"}
      </small>
      {lines.map((i) => (
        <div className="line" key={i.sku}>
          <span>
            {i.quantity} × {i.label}
          </span>
          <b>{total(i.points, i.cents)}</b>
        </div>
      ))}
      <b>
        {total(t.points, t.cents)} · {t.method}
        {t.method === "TPV" && !production ? " simulado" : ""}
      </b>
      {t.voided > 0 && <strong>Devuelto · {t.reason}</strong>}
      <small>Ticket interno · Sin valor fiscal</small>
      {footer && <p className="kit-footer">{footer}</p>}
    </div>
  );
}
export function Counter(props: PanelProps & { refresh: () => void }) {
  const tr = useText();

  const { data, org, archived } = props,
    { pos, rights: r, inventory: inv } = data;
  const { tab, show, mode, key, open, button, modal, send, notice, err } =
    usePanel(props, "pos", titles);
  const [site, select] = useState("*"),
    [event, setEvent] = useState(""),
    [view, inspect] = useState(""),
    [summary, display] = useState(""),
    [table, seat] = useState(""),
    [scope, choose] = useState("cat:Comida");
  const sites = inv?.sites || { main: "Almacén principal" };
  const skuList = names(data.items.map((i) => [i.id, i.label]));
  const scopes = names([
    ..."Comida,Bebida,Alcohol"
      .split(",")
      .map((k) => ["cat:" + k, k] as [string, string]),
    ...data.items.map((i) => ["sku:" + i.id, i.label] as [string, string]),
  ]);
  const rule = activeRule(pos, site, event),
    till = pos.tills.find((t) => t.id === key);
  const detailed = pos.tickets.find((t) => t.id === view);
  const drawer = pos.tills.find((t) => t.id === summary);
  const selectedSite = site === "*" ? "main" : site;
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, n, c, f } = fields(e),
      action = mode;
    const conversion = {
      mixed: v("mixed"),
      round: v("round"),
      rate: c("rate"),
    };
    switch (action) {
      case "rules":
        await send({
          action,
          site,
          meeting: event,
          rule: {
            ...conversion,
            points: f.has("points"),
            cash: f.has("cash"),
            card: f.has("card"),
            kitchen: f.has("kitchen"),
            mobile: f.has("mobile"),
            table: f.has("table"),
            pickup: f.has("pickup"),
            limit: n("limit"),
            starts: v("starts"),
            ends: v("ends"),
          },
        });
        break;
      case "override":
        await send({
          action,
          scope,
          conversion: f.has("clear") ? null : conversion,
        });
        break;
      case "guest":
        await send({
          action,
          sku: v("sku"),
          points: n("points"),
          cents: c("cents"),
        });
        break;
      case "photo": {
        try {
          const value = f.has("clear")
            ? ""
            : await upload(f.get("photo") as File);
          await send({ action, sku: v("sku"), value });
        } catch (e) {
          err((e as Error).message);
        }
        break;
      }
      case "integration":
        await send({ action, enabled: f.has("integrated") });
        break;
      case "open":
        await send({ action, site: v("site"), cents: c("cents") });
        break;
      case "close":
        await send({ action, id: key, cents: c("cents"), note: v("note") });
        break;
      case "order_access":
        await send(
          {
            action,
            version: key,
            mobile: f.has("mobile"),
            bar: f.has("bar"),
            physical: f.has("physical"),
          },
          "Permisos de cobro guardados",
        );
        break;
      case "close_order":
        await send(
          { action, order: key, reason: v("reason") },
          "Pedido revisado",
        );
        break;
      case "refund":
        await send({
          action,
          id: key,
          reason: v("reason"),
          restock: f.has("restock"),
          external: f.has("external"),
        });
        break;
    }
  }
  return (
    <div className="stack billing ops">
      {notice}
      <section className="card">
        {tabs(
          [
            ...(r.cash || r.admin ? ["Cajas"] : []),
            "Tickets",
            ...(r.admin ? ["Configuración", "QR de mesa"] : []),
          ],
          tab,
          (index) => navigate(() => show(index), null, "billing"),
        )}
        <div className="padding stack">
          {(r.cash || r.admin) && tab === 0 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Cajas")}</h2>
                <div className="line bill-wrap">
                  {r.admin && button("integration")}
                  {r.cash && button("open", "", "Abrir caja", "primary")}
                </div>
              </div>
              {r.admin && data.local && (
                <SaleOrders
                  orders={pos.orders || []}
                  refresh={props.refresh}
                  org={org.org}
                  yr={data.season.yr}
                  close={
                    archived ? undefined : (code) => open("close_order", code)
                  }
                />
              )}
              <p className="hint">
                {tr(
                  pos.config.integrated
                    ? "Arqueo integrado activo. Asigna el efectivo de cuotas, recargas y entradas a una caja abierta."
                    : "Los nuevos cobros de cuotas, recargas y entradas se gestionan fuera de caja.",
                )}{" "}
                {tr(
                  "Pulsa el importe previsto para ver el desglose de cada apertura.",
                )}
              </p>
              {!pos.tills.length && (
                <p className="empty">
                  {tr("Todavía no hay aperturas en esta temporada.")}
                </p>
              )}
              {pos.tills.map((t) => (
                <div key={t.id} className="bill-record">
                  <div>
                    <strong>
                      {sites[t.site] || t.site} ·{" "}
                      {t.closed ? tr("Cerrada") : tr("Abierta")}
                    </strong>
                    <small>
                      {when(t.opened)}
                      {t.closed ? " → " + when(t.closed) : ""} {tr("· Fondo")}{" "}
                      {money(t.float_cents)}
                    </small>
                  </div>
                  <div>
                    <button
                      className="till-amount"
                      type="button"
                      aria-haspopup="dialog"
                      onClick={(event) =>
                        navigate(
                          () => display(t.id),
                          event.currentTarget.querySelector("b"),
                          "receipt",
                        )
                      }
                    >
                      <b>{money(t.expected)}</b> {tr("previstos")}{" "}
                      <Receipt size={16} aria-hidden />
                    </button>
                    <small>
                      {t.closed
                        ? tr("Efectivo contado") +
                          " " +
                          money(t.counted) +
                          " · " +
                          tr("Diferencia") +
                          " " +
                          money(t.counted - t.expected)
                        : tr("En curso")}
                    </small>
                  </div>
                  {t.closed ? (
                    <small>{t.note}</small>
                  ) : (
                    t.available && button("close", t.id, "Arquear", "link")
                  )}
                </div>
              ))}
            </>
          )}
          {tab === (r.cash || r.admin ? 1 : 0) && (
            <>
              <h2>{tr("Tickets de venta")}</h2>
              {!pos.tickets.length && (
                <p className="empty">{tr("Todavía no hay ventas.")}</p>
              )}
              {pos.tickets.map((t) => (
                <div key={t.id} className="bill-record">
                  <div>
                    <strong>
                      #{t.number} · {sites[t.site]} · {t.place || "Recogida"}
                    </strong>
                    <small>
                      {when(t.instant)} · {t.method} ·{" "}
                      {t.voided
                        ? tr("Devuelto")
                        : t.channel === "mobile"
                          ? tr("Móvil")
                          : tr("Barra")}
                    </small>
                  </div>
                  <b>{total(t.points, t.cents)}</b>
                  <div className="club-actions">
                    <button className="link" onClick={() => inspect(t.id)}>
                      <Printer size={16} />
                      {tr("Ticket")}
                    </button>
                    {r.admin &&
                      !t.voided &&
                      button("refund", t.id, "Devolver", "link")}
                  </div>
                </div>
              ))}
            </>
          )}
          {r.admin && tab === 2 && (
            <>
              <h2>{tr("Venta y pedidos")}</h2>
              {data.local && (
                <div className="note stack">
                  <strong>{tr("Pedidos por TPV")}</strong>
                  {pos.gateway ? (
                    <>
                      <span>
                        {pos.gateway.adapter === "stripe-live"
                          ? "Stripe"
                          : "Redsys"}{" "}
                        {tr("· Móvil")}{" "}
                        {pos.gateway.mobile ? tr("activo") : tr("inactivo")} ·
                        QR {pos.gateway.bar ? tr("activo") : tr("inactivo")}
                        {!!Object.keys(pos.gateway.readers || {}).length && (
                          <>
                            {" "}
                            · {tr("Datáfono")}{" "}
                            {tr(pos.gateway.physical ? "activo" : "inactivo")}
                          </>
                        )}
                      </span>
                      <p>
                        {tr(
                          "Los permisos se aplican a esta temporada. Selecciona también TPV en las reglas de cada ubicación.",
                        )}
                      </p>
                      {button(
                        "order_access",
                        pos.gateway.version,
                        "Configurar cobros",
                      )}
                    </>
                  ) : (
                    <p>
                      {tr(
                        "Solicita al operador que habilite pedidos en el comercio y activa esa versión del TPV en Recibos.",
                      )}
                    </p>
                  )}
                  <details>
                    <summary>
                      {tr("Identificadores de ubicación para Stripe Terminal")}
                    </summary>
                    <div className="stack">
                      {Object.entries(sites).map(([id, label]) => (
                        <label key={id}>
                          {label}
                          <input
                            readOnly
                            value={id}
                            onFocus={(event) => event.target.select()}
                          />
                        </label>
                      ))}
                    </div>
                  </details>
                </div>
              )}
              <div className="club-actions">
                <Menu
                  label={tr("Ubicación")}
                  opts={{ "*": "Todas las ubicaciones", ...sites }}
                  value={site}
                  set={select}
                />
                <Menu
                  label={tr("Evento")}
                  opts={{ ...choices(data), "": "Todos los eventos" }}
                  value={event}
                  set={setEvent}
                />
              </div>
              <div className="note stack">
                <strong>
                  {[
                    rule.points && "Puntos",
                    rule.cash && "Efectivo",
                    rule.card && "TPV",
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </strong>
                <p>
                  {rule.kitchen ? tr("Con comandas") : tr("Venta directa")}{" "}
                  {tr("· Pedidos móviles")}{" "}
                  {rule.mobile ? tr("activos") : tr("inactivos")}{" "}
                  {tr("· Límite de")} {rule.limit} {tr("comandas")}
                </p>
              </div>
              <div className="club-actions">
                {button("rules", "", "Cambiar reglas")}
                {button("override", "", "Conversión")}
                {button("guest", "", "Tarifa de invitado")}
                {button("photo", "", "Foto de producto")}
              </div>
              <p className="hint">
                {tr(
                  "La combinación de barra y evento tiene prioridad. Después se aplican el evento, la barra y el valor general. El artículo prevalece sobre su categoría al convertir puntos.",
                )}
              </p>
            </>
          )}
          {r.admin && tab === 3 && (
            <>
              <h2>{tr("Pedido en mesa")}</h2>
              <Menu
                label={tr("Barra")}
                value={selectedSite}
                opts={sites}
                set={select}
              />
              <label>
                {tr("Número o nombre de mesa")}
                <input
                  maxLength={60}
                  value={table}
                  onChange={(e) => seat(e.target.value)}
                />
              </label>
              {table && (
                <>
                  <div className="ticket-copy stack">
                    <strong>
                      {org.label} · {sites[selectedSite]}
                    </strong>
                    <h2>{table}</h2>
                    <ZoomCode
                      size={168}
                      title={tr("Pedido en mesa")}
                      label={table}
                      detail={org.label + " · " + sites[selectedSite]}
                      value={
                        location.origin +
                        "/?cabila=" +
                        encodeURIComponent(org.org) +
                        "&barra=" +
                        encodeURIComponent(selectedSite) +
                        "&mesa=" +
                        encodeURIComponent(table)
                      }
                    />
                  </div>
                  <p className="hint">
                    {tr(
                      "En modo local, la dirección solo funciona en este equipo. Activa los pedidos móviles y el servicio en mesa para esta barra.",
                    )}
                  </p>
                  <button className="secondary" onClick={() => window.print()}>
                    {tr("Imprimir QR")}
                  </button>
                </>
              )}
            </>
          )}
        </div>
      </section>
      {drawer && (
        <Modal title={tr("Desglose de caja")} close={() => display("")}>
          <TillSummary
            print
            till={drawer}
            name={org.label}
            site={sites[drawer.site] || drawer.site}
          />
          <button
            type="button"
            className="secondary full"
            onClick={() => window.print()}
          >
            <Printer size={16} />
            {tr("Imprimir")}
          </button>
        </Modal>
      )}
      {detailed && (
        <Modal title={tr("Ticket de venta")} close={() => inspect("")}>
          {receipt(detailed, org.label, org.kit.ticket, data.local)}
          {!detailed.voided && (
            <DirectPrint
              key={detailed.id}
              panel={props}
              document="sale"
              reference={detailed.id}
              site={detailed.site}
              title={tr("Ticket") + " #" + detailed.number}
            />
          )}
          <button className="primary full" onClick={() => window.print()}>
            {tr("Imprimir")}
          </button>
        </Modal>
      )}
      {modal(
        save,
        <>
          {mode === "integration" && (
            <>
              {check(
                tr("Arqueo integrado"),
                "integrated",
                pos.config.integrated,
              )}
              <p>
                {tr(
                  "Exige una caja abierta al cobrar cuotas, recargas y entradas en efectivo durante esta temporada.",
                )}
              </p>
              <p className="hint">
                {tr(
                  "El cambio solo afecta a cobros nuevos. Las devoluciones de importes ya anotados seguirán necesitando una caja.",
                )}
              </p>
            </>
          )}
          {mode === "open" && (
            <>
              {pick(tr("Ubicación"), "site", sites, selectedSite)}
              {input(tr("Fondo inicial (€)"), "cents", 0, "money")}
            </>
          )}
          {mode === "close" && till && (
            <>
              <TillSummary
                till={till}
                name={org.label}
                site={sites[till.site] || till.site}
              />
              <CountCash expected={till.expected} />
            </>
          )}
          {mode === "order_access" && pos.gateway && (
            <>
              <p>
                {tr(
                  "Elige dónde aceptar pagos reales con el comercio activo. Deja todos los canales sin marcar para desactivar los pedidos por TPV. Revisa antes las reservas en curso.",
                )}
              </p>
              {check(
                tr("Pedidos desde el móvil"),
                "mobile",
                pos.gateway.mobile,
              )}
              {check(tr("QR de pago en la barra"), "bar", pos.gateway.bar)}
              {!!Object.keys(pos.gateway.readers || {}).length && (
                <>
                  {check(
                    tr("Datáfonos Stripe Terminal"),
                    "physical",
                    !!pos.gateway.physical,
                  )}
                  {Object.entries(pos.gateway.readers || {}).map(
                    ([id, label]) => (
                      <small key={id}>
                        {sites[id] || id} · {label}
                      </small>
                    ),
                  )}
                </>
              )}
              <label className="check">
                <input type="checkbox" required />
                {tr("Confirmo los permisos de cobro para esta temporada.")}
              </label>
            </>
          )}
          {mode === "close_order" && (
            <>
              <strong>
                {tr("Pedido")} {key}
              </strong>
              <p>
                {tr(
                  "Comprueba el estado en el comercio. El cierre libera las reservas pendientes y conserva los tickets ya emitidos. No anula el cargo ni el enlace del proveedor.",
                )}
              </p>
              {input(tr("Resultado de la revisión"), "reason")}
              <label className="check">
                <input type="checkbox" required />
                {tr("He revisado el pedido y resuelto el cobro en el TPV.")}
              </label>
            </>
          )}
          {mode === "refund" && (
            <>
              {input(tr("Motivo de devolución"), "reason")}
              {check(tr("Reponer el stock sin consumir"), "restock")}
              {data.local &&
                pos.tickets.find((t) => t.id === key)?.method === "TPV" && (
                  <label className="check">
                    <input type="checkbox" required name="external" />
                    {tr("Ya he devuelto el importe en la pasarela.")}
                  </label>
                )}
              <p className="hint">
                {tr(
                  "La devolución es completa. El ajuste se registra en Filà. Entrega el importe que corresponda por separado.",
                )}
              </p>
            </>
          )}
          {mode === "rules" && (
            <>
              <strong>
                {sites[site] || "Todas las ubicaciones"} ·{" "}
                {event ? choices(data)[event] : tr("Todos los eventos")}
              </strong>
              <div className="club-actions">
                {check(tr("Puntos"), "points", rule.points)}
                {check(tr("Efectivo"), "cash", rule.cash)}
                {check(tr("TPV"), "card", rule.card)}
              </div>
              {convertFields(rule)}
              {check(
                tr("Enviar ventas de barra a cocina"),
                "kitchen",
                rule.kitchen,
              )}
              {check(tr("Admitir pedidos móviles"), "mobile", rule.mobile)}
              <div className="club-actions">
                {check(tr("A mesa"), "table", rule.table)}
                {check(tr("Para recoger"), "pickup", rule.pickup)}
              </div>
              {input(
                tr("Máximo de pedidos en preparación"),
                "limit",
                rule.limit,
                "number",
                false,
                1,
              )}
              {input(
                tr("Inicio opcional"),
                "starts",
                rule.starts,
                "datetime-local",
                true,
              )}
              {input(
                tr("Fin opcional"),
                "ends",
                rule.ends,
                "datetime-local",
                true,
              )}
            </>
          )}
          {mode === "override" && (
            <>
              <Menu
                label={tr("Producto o categoría")}
                value={scope}
                opts={scopes}
                set={choose}
              />
              <div key={scope} className="stack">
                {convertFields(pos.config.overrides[scope] || rule)}
              </div>
              {check(tr("Quitar la excepción"), "clear")}
            </>
          )}
          {mode === "guest" && (
            <>
              {pick(tr("Producto"), "sku", skuList)}
              {input(tr("Puntos"), "points", 1, "number", false, 1)}
              {input(tr("Precio (€)"), "cents", 1, "money")}
            </>
          )}
          {mode === "photo" && (
            <>
              {pick(tr("Producto"), "sku", skuList)}
              <input
                name="photo"
                type="file"
                accept="image/png,image/jpeg,image/webp"
              />
              {check(tr("Retirar la imagen"), "clear")}
            </>
          )}
        </>,
      )}
    </div>
  );
}
export function Kitchen(props: PanelProps & { refresh: () => void }) {
  const tr = useText();

  const { data, org, busy, archived, refresh } = props,
    { pos } = data;
  const { notice, send, mode, modal, open } = usePanel(props, "pos", titles);
  const [filter, zone] = useState(""),
    [chosen, choose] = useState<Job>(),
    [clock, time] = useState(Date.now() / 1000),
    [print, setPrint] = useState("");
  useEffect(() => {
    const timer = setInterval(() => {
      time(Date.now() / 1000);
      if (!mode && !busy && !archived && !document.hidden) refresh();
    }, 12000);
    return () => clearInterval(timer);
  }, [mode, busy, archived, refresh]);
  const actions: Record<string, string> = {
    queued: "working",
    working: "ready",
    ready: "served",
  };
  const rows = pos.jobs.filter(
    (j) => actions[j.status] && (!filter || j.zone === filter),
  );
  const zones = Array.from(new Set(pos.jobs.map((j) => j.zone)));
  return (
    <div className="ops stack">
      <div className="line bill-wrap">
        <Menu
          label={tr("Zona de cocina")}
          opts={names([
            ["", "Todas las zonas"],
            ...zones.map((k) => [k, k] as [string, string]),
          ])}
          value={filter}
          set={zone}
        />
        <div className="club-actions">
          <a
            className="link"
            href={"/recogida?cabila=" + org.org}
            target="_blank"
            rel="noreferrer"
          >
            {tr("Pantalla de recogida")}
          </a>
          <button type="button" className="secondary" onClick={refresh}>
            {tr("Actualizar")}
          </button>
        </div>
      </div>
      {notice}
      {!rows.length && (
        <section className="card padding">
          <p className="empty">{tr("No hay comandas pendientes.")}</p>
        </section>
      )}
      <div className="kitchen-grid">
        {rows.map((j) => {
          const t = pos.tickets.find((t) => t.id === j.ticket)!;
          const lines = (JSON.parse(t.detail) as Line[]).filter(
            (l) => l.zone === j.zone,
          );
          const age = Math.max(0, Math.floor((clock - t.instant) / 60));
          const code = j.ticket + j.zone;
          return (
            <section
              key={code}
              className={
                "card padding stack kitchen-ticket " +
                j.status +
                (print === code ? " ticket-copy" : "")
              }
            >
              <div className="line">
                <strong>
                  #{t.number} · {t.place || "Recogida"}
                </strong>
                <span className="row">
                  <Clock3 size={15} />
                  {age} min
                </span>
              </div>
              <div className="line">
                <span>{j.zone}</span>
                <b>{tr(statuses[j.status])}</b>
              </div>
              {lines.map((l) => (
                <div className="kitchen-line" key={l.sku}>
                  <b>
                    {l.quantity} × {l.label}
                  </b>
                  {l.allergens && (
                    <p>
                      {tr("Alérgenos ·")} {l.allergens}
                    </p>
                  )}
                </div>
              ))}
              {t.note && <p className="note">{t.note}</p>}
              {j.note && <p>{j.note}</p>}
              {!archived && (
                <div className="club-actions">
                  <button
                    type="button"
                    className="link"
                    onClick={() => {
                      choose(j);
                      open("step");
                    }}
                  >
                    {tr("Modificar")}
                  </button>
                  <DirectPrint
                    key={code}
                    panel={props}
                    document="sale"
                    reference={t.id}
                    site={t.site}
                    zone={j.zone}
                    title={j.zone + " · #" + t.number}
                  />
                  <button
                    type="button"
                    className="link"
                    onClick={() => {
                      setPrint(code);
                      setTimeout(() => {
                        window.print();
                        setPrint("");
                      }, 100);
                    }}
                  >
                    <Printer size={16} />
                    {tr("Imprimir")}
                  </button>
                </div>
              )}
              {!archived &&
                (data.rights.admin ||
                  data.rights.kitchen ||
                  j.status === "ready") && (
                  <button
                    className="primary"
                    disabled={busy}
                    onClick={() =>
                      send({
                        action: "step",
                        id: j.ticket,
                        zone: j.zone,
                        status: actions[j.status],
                        note: j.note,
                      })
                    }
                  >
                    {tr(statuses[actions[j.status]])}
                    <ArrowRight size={17} />
                  </button>
                )}
            </section>
          );
        })}
      </div>
      {modal(
        (e) => {
          const { v } = fields(e);
          if (chosen)
            send({
              action: "step",
              id: chosen.ticket,
              zone: chosen.zone,
              status: chosen.status === "ready" ? "working" : chosen.status,
              note: v("note"),
            });
        },
        <>
          {input(
            tr("Notas de preparación"),
            "note",
            chosen?.note || "",
            "text",
            true,
          )}
          {chosen?.status === "ready" && <p>{tr("Volverá a preparación.")}</p>}
        </>,
      )}
    </div>
  );
}
export function Board() {
  const tr = useText();

  const [orders, put] = useState<[number, string][]>([]),
    [offline, down] = useState(false);
  useEffect(() => {
    const org = new URLSearchParams(location.search).get("cabila");
    const fetchBoard = async () => {
      try {
        const r = await api<{ orders: [number, string][] }>(
          "/api/board/" + encodeURIComponent(org || ""),
        );
        put(r.orders);
        down(false);
      } catch {
        down(true);
      }
    };
    fetchBoard();
    const timer = setInterval(fetchBoard, 5000);
    return () => clearInterval(timer);
  }, []);
  return (
    <main className="pickup">
      <div className="row">
        <h1>{tr("Recogida · Filà")}</h1>
        <LanguagePicker />
      </div>
      {offline && <p>{tr("Sin conexión · Reintentando")}</p>}
      {["ready", "working"].map((k) => (
        <section key={k}>
          <h2>{k === "ready" ? tr("Pedidos listos") : tr("En preparación")}</h2>
          <div>
            {orders
              .filter(([, state]) => state === k)
              .map(([n]) => (
                <b key={n}>#{n}</b>
              ))}
          </div>
        </section>
      ))}
    </main>
  );
}
