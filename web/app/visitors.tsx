import { LanguagePicker, useText, translateLabels } from "./language";
import { FormEvent, useState, useEffect } from "react";
import { CashDestination, CashMethod } from "./cash-destination";
import { ZoomCode } from "./zoom-code";
import {
  ScanLine,
  Printer,
  Copy,
  WalletCards,
  Ticket,
  LogIn,
  LogOut,
  Check,
  LockKeyhole,
} from "lucide-react";
import { api, id, money, when } from "./model";
import {
  TopupPanel,
  topupPath,
  topupMethods,
  privateKey,
  type Recovery,
} from "./topups";
import { CheckoutDialog, saleStatus, type SaleResponse } from "./checkout";
import type { TopupResult, Checkout } from "./billing-model";
import type { GuestCard } from "./visitor-model";
import {
  PanelProps,
  download,
  fields,
  input,
  pick,
  check,
  tabs,
  usePanel,
} from "./operations";
import { Modal } from "./common";
import { DirectPrint } from "./devices";
import { Scanner } from "./forms";
import { identity } from "./branding";

function paper(
  card: GuestCard,
  name: string,
  org: string,
  footer: string,
  tr: (s: string) => string,
) {
  const event = card.pass.startsWith("E-");
  return (
    <div className="ticket-copy visitor-print">
      <strong>{name}</strong>
      <p>
        {event ? tr("Entrada") + " · " + card.name : tr("Monedero de invitado")}
      </p>
      <ZoomCode
        key={card.code}
        value={card.pass}
        size={146}
        title={event ? tr("Entrada") : tr("Monedero de invitado")}
        label={name}
        detail={event ? card.label : card.balance + " pt"}
      />
      <b>{event ? card.label : card.balance + " pt"}</b>
      <small>
        {event ? money(card.cents || 0) : "#" + (card.code || "")} ·{" "}
        {tr("Uso interno")}
      </small>
      {!event && (
        <>
          <small>{tr("Consulta de saldo")}</small>
          <ZoomCode
            value={
              location.origin + "/invitado?cabila=" + org + "#" + card.pass
            }
            title={tr("Consulta de saldo")}
            label={name}
            size={88}
          />
        </>
      )}
      {!!footer && <span className="kit-footer">{footer}</span>}
    </div>
  );
}
function GuestPass({
  ticket = false,
  card,
  name,
  org,
  footer = card.kit?.ticket || "",
}: {
  footer?: string;
  ticket?: boolean;
  card: GuestCard;
  name: string;
  org: string;
}) {
  const tr = useText();

  const [width, size] = useState(58),
    [copied, mark] = useState(false);
  const event = card.pass.startsWith("E-");
  return (
    <div className="stack">
      <div className={width === 58 ? "thermal-small" : "thermal-wide"}>
        {paper(card, name, org, footer, tr)}
      </div>
      <div className="club-actions">
        <button
          className="link"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(card.pass);
              mark(true);
            } catch {
              window.prompt("Código", card.pass);
            }
          }}
        >
          <Copy size={16} />
          {copied ? tr("Copiado") : tr("Copiar código")}
        </button>
        <select
          aria-label={tr("Ancho del ticket")}
          className="ops-select"
          value={width}
          onChange={(e) => size(+e.target.value)}
        >
          <option value={58}>58 mm</option>
          <option value={80}>80 mm</option>
        </select>
        {ticket && (
          <button
            className="secondary"
            type="button"
            onClick={() => {
              const link =
                location.origin + "/invitado?cabila=" + org + "#" + card.pass;
              const lines = [
                name,
                event ? "Entrada - " + card.name : "Monedero de invitado",
                event
                  ? card.label || "Acceso"
                  : card.balance + " pt " + (card.code || ""),
                "Uso interno · QR privado",
                ...(footer ? [footer] : []),
              ];
              const job = {
                kind: "ticket",
                width,
                lines: lines.map((v) =>
                  v.replace(/[\x00-\x1f\x7f]/g, " ").slice(0, 90),
                ),
                qr: card.pass,
                ...(!event && link.startsWith("https://") && link.length <= 180
                  ? { wallet_url: link }
                  : {}),
              };
              download(
                new Blob([JSON.stringify(job)], { type: "application/json" }),
                event ? "entrada.json" : "monedero.json",
              );
            }}
          >
            {tr("Exportar ESC/POS")}
          </button>
        )}
        <button className="secondary" onClick={() => window.print()}>
          <Printer size={16} />
          {tr("Imprimir")}
        </button>
      </div>
      {ticket && (
        <small>
          {tr(
            "El archivo de impresión incluye el QR privado. Entrégalo solo al agente local y retíralo después de imprimir.",
          )}
        </small>
      )}
      {!event && (
        <p className="hint">
          {tr(
            "El primer QR sirve para consumir. El segundo abre este mismo saldo. Guarda ambos en privado.",
          )}
        </p>
      )}
      {card.history?.length > 0 && (
        <details>
          <summary>{tr("Movimientos")}</summary>
          {card.history.map(([time, pt, cents, method], i) => (
            <div className="point-split" key={i}>
              <span>
                {method} {cents ? money(cents) : ""}
                <small>{when(time)}</small>
              </span>
              <b>{pt} pt</b>
            </div>
          ))}
        </details>
      )}
    </div>
  );
}
export function GuestShop() {
  const tr = useText();

  const [org, choose] = useState(""),
    [data, set] = useState<GuestCard>(),
    [error, err] = useState(""),
    [busy, wait] = useState(false),
    [key, renew] = useState(id),
    [recovery, selectOrder] = useState<Recovery>(),
    [secret, rotate] = useState(privateKey),
    [previous, remember] = useState(""),
    [returning, showReturn] = useState(false),
    [amount, setAmount] = useState(10);
  async function order(e: FormEvent<HTMLFormElement>) {
    const { c, v } = fields(e);
    if (!data || busy) return;
    if (!data.online) return load(org, data.pass, c("amount"), v("contact"));
    wait(true);
    err("");
    try {
      const result = await api<TopupResult>(topupPath(org), {
        action: "guest",
        pass: data.pass || "",
        cents: c("amount"),
        rate: data.rate,
        yr: data.online.yr,
        contact: v("contact"),
        channel: v("channel"),
        key: secret,
      });
      const code = result.receipt.order_code;
      const hash = new URLSearchParams({ pedido: code, clave: secret });
      if (data.pass) hash.set("monedero", data.pass);
      history.replaceState(null, "", "#" + hash.toString());
      selectOrder({ order: code, key: secret, initial: result });
      rotate(privateKey());
    } catch (e) {
      err((e as Error).message);
    } finally {
      wait(false);
    }
  }
  async function clearOrder() {
    const pass = data?.pass || previous;
    selectOrder(undefined);
    history.replaceState(
      null,
      "",
      location.pathname + location.search + (pass ? "#" + pass : ""),
    );
    await load(org, pass);
  }
  async function load(o: string, pass: string, cents = 0, contact = "") {
    if (busy) return;
    wait(true);
    err("");
    try {
      const result = await api<GuestCard>(
        "/api/visitor/" + encodeURIComponent(o),
        { pass, cents, contact, key },
      );
      const code = result.pass || pass;
      set({ ...result, pass: code });
      if (code && !location.hash.startsWith("#pedido="))
        history.replaceState(null, "", "#" + code);
      renew(id());
    } catch (e) {
      err((e as Error).message);
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    const o = new URLSearchParams(location.search).get("cabila") || "";
    choose(o);
    if (!o) {
      err(tr("Abre el enlace de tu cábila."));
      return;
    }
    if (new URLSearchParams(location.search).has("retorno")) {
      showReturn(true);
      return;
    }
    const hash = location.hash.slice(1);
    if (hash.startsWith("pedido=")) {
      const params = new URLSearchParams(hash);
      const order = params.get("pedido") || "",
        key = params.get("clave") || "";
      if (!/^[a-zA-Z0-9]{11}$/.test(order) || !/^[a-f0-9]{64}$/.test(key)) {
        err(
          tr("Enlace de pedido incompleto. Abre tu enlace privado original."),
        );
        return;
      }
      selectOrder({ order, key });
      const old = params.get("monedero") || "";
      remember(/^G-[a-zA-Z0-9_-]{43}$/.test(old) ? old : "");
    } else load(o, hash);
  }, []);
  return (
    <main
      className="guest-shop kit-surface"
      style={identity(data?.accent || "#126653")}
      data-font={data?.kit?.font}
      data-bg={data?.kit?.backdrop}
    >
      <section className="card padding stack">
        <div className="row">
          <img alt="" src={data?.icon || "/fila.svg"} width={34} height={34} />
          <h1>{data?.name || "Filà"}</h1>
          <LanguagePicker />
        </div>
        <h2>{tr("Invitados")}</h2>
        {data?.kit?.welcome && (
          <p className="kit-greeting">{data.kit.welcome}</p>
        )}
        {returning && (
          <p className="note">
            {tr(
              "Vuelve a la pestaña del pedido o abre tu enlace privado. Allí verás el estado del pago y el QR cuando el comercio confirme el cobro.",
            )}
          </p>
        )}
        {recovery && (
          <TopupPanel
            key={recovery.order}
            org={org}
            access={recovery}
            done={(r) => {
              if (r.pass) {
                history.replaceState(null, "", "#" + r.pass);
                selectOrder(undefined);
                void load(org, r.pass);
              }
            }}
            close={clearOrder}
          />
        )}
        {error && <p className="error">{error}</p>}
        {data && !recovery && (
          <>
            {data.pass ? (
              <>
                <GuestPass card={data} name={data.name || ""} org={org} />
                <button
                  className="link"
                  onClick={() => load(org, data.pass)}
                  disabled={busy}
                >
                  {tr("Actualizar saldo")}
                </button>
              </>
            ) : (
              <p>
                {tr("Compra puntos de invitado y utiliza tu QR en la barra.")}
              </p>
            )}
            {data.web ? (
              <form className="stack" onSubmit={order}>
                <label>
                  {tr("Importe (€) ·")} {data.rate} {tr("pt por euro")}
                  <input
                    type="number"
                    min={1}
                    max={10000}
                    step={1}
                    name="amount"
                    required
                    defaultValue="10"
                    onChange={(e) => setAmount(Number(e.currentTarget.value))}
                  />
                </label>
                {data.online && (
                  <>
                    {pick(
                      tr("Método de pago"),
                      "channel",
                      translateLabels(tr, topupMethods(data.online)),
                    )}
                    {Number.isInteger(amount) &&
                      amount > 0 &&
                      amount <= 10000 && (
                        <div className="note">
                          <strong>
                            {amount * (data.rate || 0)} {tr("puntos ·")}{" "}
                            {money(amount * 100)}
                          </strong>
                        </div>
                      )}
                  </>
                )}
                {!data.pass &&
                  input(tr("Correo opcional"), "contact", "", "email", true)}
                <p className="hint">
                  {data.online
                    ? tr(
                        "Revisarás el importe y guardarás tu enlace privado antes de ir al proveedor de pago.",
                      )
                    : tr(
                        "TPV simulado. No se realizará ningún cargo. Conserva el enlace de esta página después de comprar.",
                      )}
                </p>
                <button className="primary" disabled={busy}>
                  {data.online
                    ? tr("Preparar pago")
                    : data.pass
                      ? tr("Recargar")
                      : tr("Comprar puntos")}
                </button>
              </form>
            ) : (
              <p className="hint">
                {tr("Las compras por web están desactivadas. Acude a caja.")}
              </p>
            )}
          </>
        )}
      </section>
    </main>
  );
}
const titles = {
  policy: "Reglas de invitados",
  door: "Reglas de acceso",
  purchase: "Comprar o recargar",
  link: "Vincular con mi cuenta",
  verify: "Verificar edad",
  lookup: "Consultar monedero",
  block: "Bloquear monedero",
  reserve_entry: "Reservar entrada",
  close_entry: "Cerrar pedido de entrada",
  issue: "Emitir entrada",
  hold_refund: "Bloquear entrada",
  release_refund: "Desbloquear entrada",
  revoke: "Anular entrada",
};
type Response = GuestCard & { inside: number };
export function VisitorsPanel(
  props: PanelProps & { gate?: boolean; refresh?: () => void },
) {
  const tr = useText();

  const { data, org, busy, archived, gate } = props,
    { visitors: v, rights: r } = data;
  const {
    tab,
    show,
    mode,
    key,
    open,
    button,
    modal,
    notice,
    send,
    err,
    alert,
  } = usePanel(props, "visitors", titles);
  const [checkout, pay] = useState<Checkout>();
  const [meeting, choose] = useState(""),
    [card, set] = useState<GuestCard>(),
    [pass, identify] = useState(""),
    [camera, scan] = useState(false),
    [enter, direction] = useState(true),
    [feedback, report] = useState("");
  const selected =
      v.events.find((a) => a.id === meeting) ||
      v.events.find((a) => !!v.config.rules[a.id]) ||
      v.events[0],
    p = v.config.guests;
  const door = v.config.rules[selected?.id];
  const revoking = v.tickets.find((t) => t.id === key);
  const gateway = v.admissions?.gateway;
  const online = gateway?.events.includes(selected?.id);
  const history = v.admissions?.orders || [];
  const pending = history.filter(
    (o) => o.status === "open" || o.status === "review",
  );
  const own = pending.find(
    (o) => o.meeting === selected?.id && o.own && o.status === "open",
  );
  const adult =
    !r.member ||
    data.members.some((m) => m.id === r.member && m.enabled && !m.minor);
  const closing = history.find((o) => o.order_code === key);
  const canBuy = r.cash || (adult && (r.guest || (r.wallet && !!r.member)));
  const tabsVisible = [
    ...(v.guest_enabled && (r.cash || r.admin || r.guest) ? ["Invitados"] : []),
    ...(v.entry_enabled ||
    (r.admin && (pending.length || v.tickets.some((t) => !!t.held)))
      ? ["Entradas"]
      : []),
  ];
  const guests = tabsVisible[tab] === "Invitados";
  const external = location.origin + "/invitado?cabila=" + org.org;
  const scanner = (
    <>
      <label>
        {tr("Código QR")}
        <input
          value={pass}
          required={mode !== "purchase"}
          placeholder={
            mode === "purchase"
              ? tr("Vacío para crear otro monedero")
              : tr("Escanea o pega el código")
          }
          onChange={(e) => identify(e.target.value.trim())}
        />
      </label>
      <button type="button" className="link" onClick={() => scan(!camera)}>
        <ScanLine size={17} />
        {camera ? tr("Cerrar cámara") : tr("Usar cámara")}
      </button>
      {camera && (
        <Scanner
          onRead={(s) => {
            identify(s);
            scan(false);
          }}
        />
      )}
    </>
  );
  async function payment(body: object) {
    const value = (await send(body, "")) as SaleResponse | null;
    if (value?.checkout) pay(value.checkout);
    else if (value?.status)
      err(
        tr(
          value.status === "review"
            ? "Revisión por tesorería"
            : saleStatus[value.status],
        ),
      );
  }
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, n, f, c } = fields(e),
      action = mode;
    let change: object = { action, pass };
    switch (mode) {
      case "policy":
        change = {
          action,
          guests: {
            rate: n("rate"),
            cap: c("cap"),
            age: v("age"),
            web: f.has("web"),
            verify_hours: n("hours"),
          },
        };
        break;
      case "reserve_entry":
        return payment({
          action,
          purchase: {
            key,
            meeting: selected.id,
            terminal: gateway?.version,
            description: v("description"),
            cents: door.price,
            channel: v("channel"),
          },
        });
      case "hold_refund":
      case "release_refund":
        change = {
          action: "hold_refund",
          id: key,
          hold: mode === "hold_refund",
        };
        break;
      case "close_entry":
        change = { action, order: key, reason: v("reason") };
        break;
      case "door":
        change = {
          action,
          terminal: f.has("entries") ? gateway?.version : undefined,
          meeting: selected.id,
          rule: {
            price: c("price"),
            paid: f.has("paid"),
            pass_only: f.has("pass_only"),
            reentry: f.has("reentry"),
            advance: f.has("advance"),
          },
        };
        break;
      case "purchase":
        change = {
          action,
          pass,
          cents: c("amount"),
          method: v("method"),
          till: v("till") || undefined,
          contact: v("contact"),
          link: r.guest && !r.cash && !pass,
        };
        break;
      case "verify":
        change = { action, pass, age: v("age") };
        break;
      case "issue":
        change = {
          action,
          meeting: selected.id,
          description: v("description"),
          method: v("method"),
          till: v("till") || undefined,
        };
        break;
      case "revoke":
        change = {
          action,
          id: key,
          till: v("till") || undefined,
          refund: v("refund") || undefined,
        };
        break;
    }
    const result = (await send(change)) as Response | null;
    if (result) {
      if (result.pass) set(result);
      identify("");
      scan(false);
    }
  }
  const eventPicker = selected ? (
    <div className="stack">
      <label>
        {tr("Evento")}
        <select
          value={selected.id}
          onChange={(e) => {
            choose(e.target.value);
            report("");
            err("");
          }}
        >
          {v.events.map((m) => (
            <option key={m.id} value={m.id}>
              {m.title} · {m.begins.slice(0, 10)}
            </option>
          ))}
        </select>
      </label>
      <p className="hint">
        {selected.begins.replace("T", " ")} —{" "}
        {selected.finishes.replace("T", " ")}
      </p>
      {(gate || r.admin || r.cash) && (
        <div className="visit-stats">
          <div>
            <small>{tr("Dentro")}</small>
            <b>
              {selected.inside} / {selected.capacity || "∞"}
            </b>
          </div>
          <div>
            <small>{tr("Accesos")}</small>
            <b>{selected.visits}</b>
          </div>
          <div>
            <small>{tr("Emitidas")}</small>
            <b>{selected.issued}</b>
            {!!selected.held && (
              <small>
                +{selected.held} {tr("en espera del TPV")}
              </small>
            )}
          </div>
        </div>
      )}
    </div>
  ) : (
    <p className="empty">{tr("No hay eventos con acceso disponible.")}</p>
  );
  if (gate)
    return (
      <section className="card padding stack gate-visit">
        <h2>{tr("Control de aforo")}</h2>
        {eventPicker}
        {door && !archived && (
          <form
            className="stack"
            onSubmit={async (e) => {
              e.preventDefault();
              report("");
              err("");
              const result = (await send({
                action: "scan",
                pass,
                meeting: selected.id,
                enter,
              })) as Response | null;
              if (result)
                report(
                  (enter ? "Entrada registrada" : "Salida registrada") +
                    " · " +
                    result.label +
                    " · " +
                    result.inside +
                    " dentro",
                );
              identify("");
              scan(false);
            }}
          >
            <div className="pos-methods">
              {[true, false].map((t) => (
                <button
                  type="button"
                  key={String(t)}
                  aria-pressed={enter === t}
                  onClick={() => {
                    direction(t);
                    report("");
                    err("");
                  }}
                >
                  {t ? <LogIn size={16} /> : <LogOut size={16} />}
                  {t ? tr("Entrada") : tr("Salida")}
                </button>
              ))}
            </div>
            {scanner}
            <button className="primary" disabled={!pass || busy}>
              {tr("Registrar")} {enter ? tr("entrada") : tr("salida")}
            </button>
            {alert}
            {feedback && (
              <strong role="status" className="note row">
                <Check size={18} />
                {feedback}
              </strong>
            )}
          </form>
        )}
        {selected && !door && (
          <p className="hint">
            {tr("Activa el acceso en Invitados y entradas.")}
          </p>
        )}
      </section>
    );
  return (
    <div className="billing ops stack">
      {notice}
      {checkout && (
        <CheckoutDialog
          path="/api/entrada"
          checkout={checkout}
          close={() => {
            pay(undefined);
            props.refresh?.();
          }}
        />
      )}
      <section className="card">
        {tabs(tabsVisible, tab, (i) => {
          show(i);
          identify("");
          scan(false);
        })}
        <div className="padding stack">
          {guests ? (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Monederos de invitado")}</h2>
                {r.admin && button("policy", "", "Reglas")}
              </div>
              <p className="hint">
                {tr("Un euro equivale a")} {p.rate} pt.{" "}
                {v.online || (p.web && r.tpv)
                  ? tr("Compra web habilitada.")
                  : tr("Compra web desactivada.")}{" "}
                {data.local
                  ? tr(
                      "Registra el importe recibido en caja antes de entregar el QR.",
                    )
                  : tr("Los cobros son simulados.")}
              </p>
              <div className="club-actions">
                {(r.cash || (r.guest && r.tpv && p.web)) &&
                  button("purchase", "", "Comprar o recargar", "primary")}
                {(r.guest || r.cash) && button("lookup", "", "Consultar QR")}
                {r.guest && button("link", "", "Vincular")}
                {r.cash && button("verify", "", "Comprobar edad")}
                {(r.admin || r.guest) &&
                  button("block", "", "Bloquear", "link")}
              </div>
              {v.visitors.map((a, i) => (
                <div className="bill-record" key={a.pass}>
                  <strong>
                    {tr("Monedero")} {i + 1} · {a.balance} pt
                  </strong>
                  <button
                    className="link"
                    onClick={async () => {
                      const result = (await send({
                        action: "lookup",
                        pass: a.pass,
                      })) as GuestCard | null;
                      if (result) set(result);
                    }}
                  >
                    {tr("Ver QR")}
                  </button>
                  {v.online && (
                    <a
                      className="link"
                      href={external + "#" + a.pass}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      {tr("Recargar por TPV")}
                    </a>
                  )}
                </div>
              ))}
              {(v.online || (p.web && r.tpv)) && (
                <div className="guest-link">
                  <ZoomCode
                    size={110}
                    title={tr("Compra sin cuenta")}
                    value={external}
                  />
                  <div>
                    <strong>{tr("Compra sin cuenta")}</strong>
                    <p className="hint">
                      {v.online
                        ? tr(
                            "Comparte este QR para comprar puntos. Cada invitado recibirá su propio enlace privado.",
                          )
                        : tr(
                            "Este QR abre la tienda en el equipo de la demostración.",
                          )}
                    </p>
                    <a
                      className="link"
                      target="_blank"
                      rel="noreferrer"
                      href={external}
                    >
                      {tr("Abrir tienda de invitados")}
                    </a>
                  </div>
                </div>
              )}
            </>
          ) : (
            <>
              {eventPicker}
              {selected && (
                <div className="club-actions">
                  {r.admin && r.gate && button("door", "", "Configurar acceso")}
                  {door &&
                    v.entry_enabled &&
                    (door.price === 0 || r.cash || r.admin || r.tpv) &&
                    (r.cash || r.wallet || r.guest || r.admin) &&
                    button(
                      "issue",
                      "",
                      "Emitir entrada",
                      online ? "secondary" : "primary",
                    )}
                  {door && online && canBuy && !archived && (
                    <button
                      className="primary"
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        own
                          ? payment({
                              action: "resume_entry",
                              order: own.order_code,
                            })
                          : open("reserve_entry", id())
                      }
                    >
                      <Ticket size={17} />
                      {tr(
                        own
                          ? "Continuar pago"
                          : r.cash
                            ? "Cobrar con QR"
                            : "Comprar entrada",
                      )}{" "}
                      · {money(door.price)}
                    </button>
                  )}
                </div>
              )}
              {door && (
                <p className="hint">
                  {money(door.price)} ·{" "}
                  {door.pass_only ? tr("Exige entrada") : tr("Admite carnet")} ·{" "}
                  {door.reentry ? tr("Con reentrada") : tr("Un solo acceso")}
                </p>
              )}
              {door && door.price > 0 && !online && !r.cash && !r.tpv && (
                <p className="hint">
                  {tr("Consulta la venta de entradas en caja.")}
                </p>
              )}
              {pending.length > 0 && (
                <div className="entry-orders">
                  <div className="line bill-wrap">
                    <h3>{tr("Pagos de entradas")}</h3>
                    <button
                      className="link"
                      disabled={busy}
                      onClick={props.refresh}
                    >
                      {tr("Actualizar estado")}
                    </button>
                  </div>
                  {pending.map((o) => (
                    <div key={o.order_code} className="bill-record">
                      <div>
                        <strong>
                          {v.events.find((m) => m.id === o.meeting)?.title ||
                            o.yr}{" "}
                          · {money(o.cents)}
                        </strong>
                        <small>
                          {o.order_code} ·{" "}
                          {tr(
                            o.status === "review"
                              ? "Revisión por tesorería"
                              : saleStatus[o.status],
                          )}
                        </small>
                        <small>
                          {o.status === "open"
                            ? tr("Reserva hasta") + " " + when(o.expires)
                            : tr(
                                o.pass_id
                                  ? "Ya se emitió una entrada."
                                  : "Sin entrada emitida.",
                              )}
                        </small>
                      </div>
                      <div className="club-actions">
                        {!!o.own &&
                          o.status === "open" &&
                          canBuy &&
                          !archived && (
                            <button
                              className="link"
                              disabled={busy}
                              onClick={() =>
                                payment({
                                  action: "resume_entry",
                                  order: o.order_code,
                                })
                              }
                            >
                              {tr("Ver el pago")}
                            </button>
                          )}
                        {r.admin &&
                          button(
                            "close_entry",
                            o.order_code,
                            "Revisar",
                            "link",
                          )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
              {history.some(
                (o) =>
                  o.meeting === selected?.id &&
                  !["open", "review"].includes(o.status),
              ) && (
                <details className="entry-history">
                  <summary>{tr("Historial de pagos de entradas")}</summary>
                  {history
                    .filter(
                      (o) =>
                        o.meeting === selected?.id &&
                        !["open", "review"].includes(o.status),
                    )
                    .map((o) => (
                      <div className="bill-record" key={o.order_code}>
                        <span>
                          {o.order_code} · {money(o.cents)}
                        </span>
                        <small>
                          {tr(o.revoked ? "Anulada" : saleStatus[o.status])}
                        </small>
                      </div>
                    ))}
                </details>
              )}
              {v.tickets
                .filter((a) => a.meeting === selected?.id)
                .map((a) => (
                  <div key={a.id} className="bill-record">
                    <div>
                      <strong>{a.label}</strong>
                      <small>
                        {a.method} · {money(a.cents)}
                        {a.order && " · " + a.order}
                      </small>
                    </div>
                    {a.revoked ? (
                      <small>
                        {tr("Anulada")}
                        {a.refund && " · " + a.refund}
                      </small>
                    ) : (
                      <div className="club-actions">
                        {!!a.pass && (
                          <button
                            className="link"
                            onClick={() =>
                              set({
                                ...a,
                                name: selected.title,
                                history: [],
                                balance: 0,
                                code: "",
                              })
                            }
                          >
                            {tr("Ver QR")}
                          </button>
                        )}
                        {!!a.held && (
                          <small>{tr("Bloqueada por devolución")}</small>
                        )}
                        {a.used ? (
                          <small>{tr("Entrada utilizada")}</small>
                        ) : (
                          r.admin &&
                          (a.order ? (
                            a.held ? (
                              <>
                                {button(
                                  "release_refund",
                                  a.id,
                                  "Desbloquear entrada",
                                  "link",
                                )}
                                {button(
                                  "revoke",
                                  a.id,
                                  "Registrar devolución",
                                  "secondary",
                                )}
                              </>
                            ) : (
                              button(
                                "hold_refund",
                                a.id,
                                "Preparar devolución",
                                "link",
                              )
                            )
                          ) : (
                            button("revoke", a.id, "Anular", "link")
                          ))
                        )}
                      </div>
                    )}
                  </div>
                ))}
            </>
          )}
        </div>
      </section>
      {card && (
        <Modal
          title={
            card.pass.startsWith("E-")
              ? tr("Entrada")
              : tr("Monedero de invitado")
          }
          close={() => set(undefined)}
        >
          <GuestPass
            card={card}
            name={org.label}
            org={org.org}
            footer={org.kit.ticket}
            ticket={r.cash || r.admin}
          />
          {r.cash && (
            <DirectPrint
              panel={props}
              document={card.pass.startsWith("E-") ? "entry" : "visitor"}
              reference={card.pass}
              title={
                card.pass.startsWith("E-")
                  ? tr("Entrada")
                  : tr("Monedero de invitado")
              }
            />
          )}
        </Modal>
      )}
      {modal(
        save,
        <>
          {mode === "policy" && (
            <>
              {input(tr("Puntos por euro"), "rate", p.rate, "number", false, 1)}
              {input(
                tr("Límite (€) · 0 sin límite"),
                "cap",
                p.cap / 100,
                "money",
              )}
              {pick(
                tr("Alcohol"),
                "age",
                {
                  block: "Bloquear",
                  each: "Comprobar en cada venta",
                  desk: "Verificar en caja o con pulsera",
                },
                p.age,
              )}
              {input(
                tr("Vigencia de la comprobación (horas)"),
                "hours",
                p.verify_hours,
                "number",
                false,
                1,
              )}
              {r.tpv &&
                check(tr("Admitir compra web por TPV simulado"), "web", p.web)}
              {data.local && (
                <p className="hint">
                  {tr(
                    "La venta de puntos por Internet se autoriza en Cobros y banco → Recibos → Recargas por TPV.",
                  )}
                </p>
              )}
            </>
          )}
          {mode === "door" && (
            <>
              {input(
                tr("Precio (€) · 0 para acceso gratuito"),
                "price",
                (door?.price || 0) / 100,
                "money",
              )}
              {check(
                tr("Exigir cuota al día al usar carnet"),
                "paid",
                door?.paid,
              )}
              {check(tr("Solo con entrada"), "pass_only", door?.pass_only)}
              {check(
                tr("Permitir reentrada tras salir"),
                "reentry",
                door?.reentry,
              )}
              {check(tr("Venta anticipada"), "advance", door?.advance)}
              {gateway && (
                <>
                  {check(
                    tr("Autorizar el TPV para las entradas de este evento"),
                    "entries",
                    online,
                  )}
                  <small className="hint">
                    {tr(
                      "Solo para entradas de pago. Cada reserva retiene una plaza durante",
                    )}{" "}
                    {gateway.minutes} min.
                  </small>
                </>
              )}
            </>
          )}
          {mode === "reserve_entry" && door && gateway && (
            <>
              <div className="note stack">
                <strong>
                  {selected.title} · {money(door.price)}
                </strong>
                <span>{selected.begins.replace("T", " ")}</span>
                <small>
                  {tr("Plazo para pagar")} · {gateway.minutes} min
                </small>
              </div>
              {input(tr("Nombre o referencia"), "description")}
              {pick(
                tr("Método de pago"),
                "channel",
                translateLabels(tr, topupMethods(gateway)),
              )}
              <p className="hint">
                {tr(
                  r.cash
                    ? "Muestra el QR de pago al cliente. Cuando el comercio confirme el cobro podrás imprimir la entrada."
                    : "La entrada aparecerá en tu cuenta cuando el comercio confirme el pago.",
                )}
              </p>
            </>
          )}
          {mode === "close_entry" && closing && (
            <>
              <strong>
                {closing.order_code} · {money(closing.cents)}
              </strong>
              <p>
                {tr(
                  closing.status === "open"
                    ? "Confirma con el comercio que no hay un cargo en curso. Cerrar libera la plaza."
                    : "Revisa el cargo y cualquier devolución con el comercio antes de cerrar.",
                )}
              </p>
              <p className="note">
                {tr(
                  "El cierre no devuelve dinero ni modifica las entradas emitidas.",
                )}
              </p>
              {input(tr("Motivo y referencia del comercio"), "reason")}
            </>
          )}
          {["lookup", "link", "verify", "block", "purchase"].includes(mode) &&
            scanner}
          {mode === "verify" &&
            pick(tr("Comprobación presencial"), "age", {
              unknown: "Sin verificar",
              minor: "Menor",
              adult: "Mayor de edad",
              band: "Pulsera de mayor de edad",
            })}
          {mode === "block" && (
            <p className="hint">
              {tr("Se bloqueará el consumo y la recarga de este QR.")}
            </p>
          )}
          {mode === "purchase" && (
            <>
              {input(tr("Importe (€)"), "amount", 10, "number", false, 1)}
              <CashMethod
                data={data}
                label={
                  data.local ? tr("Método de pago") : tr("Método simulado")
                }
                methods={{
                  ...(r.cash ? { Efectivo: "Efectivo" } : {}),
                  ...(r.tpv ? { TPV: "TPV" } : {}),
                }}
              />
              {!pass &&
                input(tr("Correo opcional"), "contact", "", "email", true)}
            </>
          )}
          {mode === "issue" && door && (
            <>
              {input(tr("Nombre o referencia"), "description")}
              <CashMethod
                data={data}
                label={
                  data.local ? tr("Método de pago") : tr("Método simulado")
                }
                methods={{
                  ...(door.price > 0
                    ? {
                        ...(r.cash ? { Efectivo: "Efectivo" } : {}),
                        ...(r.tpv ? { TPV: "TPV" } : {}),
                      }
                    : { Gratis: "Gratis" }),
                  ...(r.admin ? { Invitación: "Invitación" } : {}),
                }}
              />
            </>
          )}
          {(mode === "hold_refund" || mode === "release_refund") &&
            revoking && (
              <>
                <strong>
                  {revoking.label} · {revoking.order} · {money(revoking.cents)}
                </strong>
                <p className="note">
                  {tr(
                    mode === "hold_refund"
                      ? "El QR quedará bloqueado mientras tramitas la devolución en el comercio. La plaza seguirá ocupada."
                      : "Desbloquea el QR solo si el comercio ha descartado la devolución. La entrada volverá a ser válida.",
                  )}
                </p>
              </>
            )}
          {mode === "revoke" && (
            <>
              {revoking && (
                <strong>
                  {revoking.label} · {tr(revoking.method)} ·{" "}
                  {money(revoking.cents)}
                </strong>
              )}
              {revoking && revoking.order ? (
                <>
                  <p className="note">
                    {tr(
                      "El QR está bloqueado. Registra la referencia solo si el comercio ha completado la devolución total.",
                    )}
                  </p>
                  {input(tr("Referencia de devolución del TPV"), "refund")}
                </>
              ) : (
                <CashDestination
                  data={data}
                  refund={{ kind: "entry", source: key }}
                />
              )}
              <p>
                {tr(
                  "El QR dejará de permitir el acceso. Solo se pueden anular entradas sin uso.",
                )}
              </p>
            </>
          )}
        </>,
        mode === "reserve_entry"
          ? "Reservar entrada"
          : mode === "close_entry"
            ? "Confirmar cierre"
            : "Guardar",
      )}
    </div>
  );
}
