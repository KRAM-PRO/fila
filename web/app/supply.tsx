import { useEffect, useState, useRef, type ReactNode } from "react";
import { History, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import { Modal, SearchBox } from "./common";
import { useText, translateLabels } from "./language";
import { api, money, normalize, number, when } from "./model";
import { navigate } from "./motion";
import { input, pick } from "./operations";
import type { Inventory, Purchase, PurchaseProgress } from "./inventory-model";

const states = {
  open: "Pedido",
  partial: "Entrega parcial",
  received: "Recibido",
  closed: "Liquidado",
  cancelled: "Cancelado",
};
const filters = {
  all: "Todos los pedidos",
  incoming: "Por recibir",
  payable: "Por pagar",
  overdue: "Vencidos",
  recover: "A recuperar",
  containers: "Retornables y fianzas",
};
type Filter = keyof typeof filters;
const outstanding = (d: PurchaseProgress) => d.containers - d.empties - d.lost;
const matches = (filter: Filter, d: PurchaseProgress) =>
  ({
    all: true,
    incoming: d.remaining > 0,
    payable: d.balance > 0,
    overdue: d.overdue,
    recover: d.balance < 0,
    containers: outstanding(d) > 0 || d.deposit_due > 0,
  })[filter];
const date = (s: string) => s.split("-").reverse().join("/");
const rows = (items: [string, number][]) =>
  items.map(([name, value]) => (
    <div className="point-split" key={name}>
      <span>{name}</span>
      <b>{money(value)}</b>
    </div>
  ));

export function Purchases({
  inv,
  endpoint,
  children,
  tools,
}: {
  inv: Inventory;
  endpoint: string;
  children: ReactNode;
  tools: (v: Purchase, d: PurchaseProgress) => ReactNode;
}) {
  const tr = useText(true),
    status = translateLabels(tr, states),
    labels = translateLabels(tr, filters);
  const {
    book: { orders, sites, skus, vendors },
    purchases,
  } = inv;
  const [filter, select] = useState<Filter>("all"),
    [query, search] = useState(""),
    [focus, detail] = useState("");
  const selected = orders.find((v) => v.id === focus);
  const visible = orders.filter((v) =>
    normalize(
      [
        vendors[v.supplier],
        skus[v.sku].label,
        sites[v.site],
        v.note,
        v.invoice,
      ].join(" "),
    ).includes(normalize(query)),
  );
  const list = visible
    .filter((v) => matches(filter, purchases[v.id]))
    .reverse();
  const totals = visible.map((v) => purchases[v.id]);
  const cards: [Filter, number][] = [
    ["incoming", totals.reduce((n, d) => n + d.committed, 0)],
    ["payable", totals.reduce((n, d) => n + Math.max(0, d.balance), 0)],
    ["recover", totals.reduce((n, d) => n + Math.max(0, -d.balance), 0)],
    ["containers", totals.reduce((n, d) => n + d.deposit_due, 0)],
  ];
  const late = totals.filter((d) => d.overdue).length;
  return (
    <>
      <div className="line bill-wrap">
        <h2>{tr("Compras de la temporada")}</h2>
        <SearchBox
          placeholder="Proveedor, artículo, factura o último albarán"
          value={query}
          set={search}
        />
      </div>
      <div className="supply-cards">
        {cards.map(([k, n]) => (
          <button
            type="button"
            key={k}
            aria-pressed={filter === k}
            onClick={() => select(filter === k ? "all" : k)}
          >
            <span>
              {tr(k === "containers" ? "Fianza pendiente" : filters[k])}{" "}
              <ChevronRight size={14} />
            </span>
            <b>{money(n)}</b>
          </button>
        ))}
      </div>
      <div className="line bill-wrap">
        <select
          value={filter}
          aria-label={tr("Filtrar pedidos")}
          className="ops-select"
          onChange={(e) => select(e.target.value as Filter)}
        >
          {Object.entries(labels).map(([v, name]) => (
            <option key={v} value={v}>
              {name} · {totals.filter((d) => matches(v as Filter, d)).length}
            </option>
          ))}
        </select>
        {late > 0 && (
          <button className="link" onClick={() => select("overdue")}>
            <span className="bill-status returned">
              {tr("Vencidos")} · {late}
            </span>
          </button>
        )}
      </div>
      {children}
      {!list.length && orders.length > 0 && (
        <p className="empty">{tr("Sin pedidos para esta selección.")}</p>
      )}
      {list.map((v) => {
        const d = purchases[v.id];
        return (
          <article className="bill-record stack" key={v.id}>
            <div className="line bill-wrap">
              <div>
                <strong>
                  {vendors[v.supplier]} · {skus[v.sku].label}
                </strong>
                <small>
                  {sites[v.site]} · {v.units} × {money(v.price)} ·{" "}
                  {when(v.created)}
                </small>
              </div>
              <button
                className="link supply-link"
                onClick={(e) =>
                  navigate(
                    () => detail(v.id),
                    e.currentTarget.querySelector<HTMLElement>("b"),
                    "purchase",
                  )
                }
              >
                <History size={16} /> <span>{tr("Historial")}</span>{" "}
                <b>{money(Math.abs(d.balance))}</b>
              </button>
            </div>
            <div className="supply-progress">
              <progress
                value={d.received}
                max={v.units}
                aria-label={tr("Envases recibidos")}
              />
              <span>
                {d.received} / {v.units} · {status[v.state]}
              </span>
              {d.cancelled > 0 && (
                <span>
                  {tr("Cancelados")} · {d.cancelled}
                </span>
              )}
              {d.balance !== 0 && (
                <span
                  className={
                    "bill-status " +
                    (d.overdue ? "returned" : d.balance < 0 ? "confirmed" : "")
                  }
                >
                  {tr(
                    d.balance < 0
                      ? "A recuperar"
                      : d.overdue
                        ? "Vencido"
                        : "Por pagar",
                  )}{" "}
                  {money(Math.abs(d.balance))}
                  {d.due_date && d.balance > 0 && " · " + date(d.due_date)}
                </span>
              )}
              {outstanding(d) > 0 && (
                <span>
                  {tr("Retornables pendientes")} · {outstanding(d)}
                </span>
              )}
            </div>
            {tools(v, d)}
          </article>
        );
      })}
      {selected && (
        <Timeline
          v={selected}
          inv={inv}
          endpoint={endpoint}
          close={() => detail("")}
        />
      )}
    </>
  );
}

type EventItem = {
  id: string;
  kind: string;
  instant: number;
  actor: string;
  details: {
    balance: number;
    due_date: string;
    total: number;
    units: number;
    note: string;
    code: string;
    until: string;
    containers: number;
    reason: string;
    mime: string;
    invoice: string;
    reference: string;
    returned: number;
    returned_value: number;
    credit: number;
    paid: number;
    refunded: number;
    empties: number;
    lost: number;
    forfeited: number;
    lots?: Inventory["book"]["lots"];
  };
};
function Timeline({
  v,
  inv,
  endpoint,
  close,
}: {
  v: Purchase;
  inv: Inventory;
  endpoint: string;
  close: () => void;
}) {
  const tr = useText(true),
    d = inv.purchases[v.id],
    { vendors, skus, sites } = inv.book;
  const [events, set] = useState<EventItem[]>(),
    [error, fail] = useState("");
  const title = translateLabels(tr, {
    order: "Pedido",
    delivery: "Albarán",
    cancel: "Cancelación del resto",
    attachment: "Documento",
    settle: "Liquidación",
  });
  useEffect(() => {
    let active = true;
    api<{ events: EventItem[] }>(endpoint + v.id, { history: true })
      .then((data) => {
        if (active) set(data.events);
      })
      .catch((e) => {
        if (active) fail(e.message);
      });
    return () => {
      active = false;
    };
  }, [endpoint, v.id]);
  return (
    <Modal title={tr("Historial del pedido")} close={close}>
      <div className="stack supply-log">
        <div className="line bill-wrap">
          <div>
            <strong>
              {vendors[v.supplier]} · {skus[v.sku].label}
            </strong>
            <small>
              {tr(d.balance < 0 ? "A recuperar" : "Por pagar")} ·{" "}
              {sites[v.site]}
            </small>
          </div>
          <b className="purchase-amount">{money(Math.abs(d.balance))}</b>
        </div>
        <div className="wallet-detail">
          {rows([
            [tr("Valor de las entregas"), d.billed],
            [tr("Abono por sobrantes"), -d.returned_value],
            [tr("Fianza abonada"), -v.credit],
            [tr("Pagado"), -v.paid],
            [tr("Reintegrado"), d.refunded],
          ])}
        </div>
        {error ? (
          <p className="error" role="alert">
            {error}
          </p>
        ) : !events ? (
          <p role="status">{tr("Cargando…")}</p>
        ) : (
          <>
            {d.legacy && (
              <small>
                {tr("El historial comienza con la actualización de Filà.")}
              </small>
            )}
            {events.map(({ id, actor, instant, kind, details: a }) => (
              <div className="supply-event" key={id}>
                <strong>
                  {title[kind]} {a.note || a.reason || a.mime || a.reference}
                </strong>
                <small>
                  {when(instant)} · {actor}
                </small>
                {a.units > 0 && (
                  <span>
                    {a.units} {tr("Envases")}{" "}
                    {a.total !== undefined && " · " + money(a.total)}
                  </span>
                )}
                {a.code && (
                  <span>
                    {tr("Lote")} {a.code}
                  </span>
                )}
                {a.until && (
                  <span>
                    {tr("Caducidad")} {date(a.until)}
                  </span>
                )}
                {a.containers > 0 && (
                  <span>
                    {tr("Retornables")} · {a.containers}
                  </span>
                )}
                {a.invoice && (
                  <span>
                    {tr("Factura")} {a.invoice}
                  </span>
                )}
                {a.due_date && (
                  <span>
                    {tr("Vencimiento")} {date(a.due_date)}
                  </span>
                )}
                {a.returned > 0 && (
                  <span>
                    {tr("Sobrantes")} · {a.returned} · {money(a.returned_value)}
                  </span>
                )}
                {a.lots?.map((l, i) => (
                  <small key={i}>
                    {sites[l.site]} · {l.code || tr("Sin lote")} ·{" "}
                    {number(l.quantity)} {skus[v.sku].unit}
                  </small>
                ))}
                {a.empties > 0 && (
                  <span>
                    {tr("Retornables devueltos")} · {a.empties}
                  </span>
                )}
                {a.lost > 0 && (
                  <span>
                    {tr("Retornables perdidos")} · {a.lost}
                  </span>
                )}
                {a.credit > 0 && (
                  <span>
                    {tr("Fianza abonada")} · {money(a.credit)}
                  </span>
                )}
                {a.forfeited > 0 && (
                  <span>
                    {tr("Fianza perdida")} · {money(a.forfeited)}
                  </span>
                )}
                {a.paid > 0 && (
                  <span>
                    {tr("Pagado")} · {money(a.paid)}
                  </span>
                )}
                {a.refunded > 0 && (
                  <span>
                    {tr("Reintegrado")} · {money(a.refunded)}
                  </span>
                )}
                <b>
                  {tr("Saldo")} · {money(a.balance)}
                </b>
              </div>
            ))}
          </>
        )}
      </div>
    </Modal>
  );
}

export function Settlement({ inv, v }: { inv: Inventory; v: Purchase }) {
  const tr = useText(true),
    d = inv.purchases[v.id],
    { lots, sites, skus } = inv.book;
  const [amounts, update] = useState({
    returned: 0,
    goods: 0,
    paid: 0,
    credit: 0,
    refunded: 0,
  });
  const due = d.balance - amounts.goods - amounts.credit;
  const net = due - amounts.paid + amounts.refunded;
  const invalid =
    amounts.goods > d.goods_limit ||
    amounts.goods > amounts.returned * v.price ||
    amounts.credit > d.deposit_due ||
    amounts.paid > Math.max(0, due) ||
    amounts.refunded > Math.max(0, -due);
  const options = new Map<
    string,
    { site: string; code: string; quantity: number }
  >();
  for (const lot of lots) {
    if (
      lot.sku !== v.sku ||
      (d.legacy ? !!lot.purchase : lot.purchase !== v.id)
    )
      continue;
    const key = JSON.stringify([lot.site, lot.delivery || ""]);
    const current = options.get(key);
    if (current) current.quantity += lot.quantity;
    else
      options.set(key, {
        site: sites[lot.site],
        code: d.legacy
          ? tr("Sin trazabilidad anterior")
          : lot.code || tr("Sin lote"),
        quantity: lot.quantity,
      });
  }
  const sources = Object.fromEntries(
    Array.from(options, ([key, l]) => [
      key,
      l.site +
        " · " +
        l.code +
        " · " +
        number(l.quantity) +
        " " +
        skus[v.sku].unit +
        " · " +
        JSON.parse(key)[1].slice(0, 6),
    ]),
  );
  const euros = (label: string, id: string) =>
    input(tr(label) + " (€)", id, 0, "money");
  return (
    <div
      className="stack"
      onChange={(e) => {
        const f = new FormData((e.target as HTMLInputElement).form!);
        const cents = (k: string) => Math.round(Number(f.get(k)) * 100);
        const returned = Number(f.get("returned"));
        update({
          returned,
          goods: f.get("returned_value")
            ? cents("returned_value")
            : returned * v.price,
          paid: cents("paid"),
          credit: cents("credit"),
          refunded: cents("refunded"),
        });
      }}
    >
      <div className="fields">
        {input(tr("Referencia de factura"), "invoice", v.invoice, "text", true)}
        {input(tr("Vencimiento"), "due_date", d.due_date, "date", true)}
      </div>
      {input(tr("Referencia única de la operación"), "reference")}
      {outstanding(d) > 0 && (
        <>
          <strong>
            {tr("Retornables pendientes")} · {outstanding(d)}
          </strong>
          <div className="fields">
            {input(tr("Retornables devueltos"), "empties", 0, "number")}
            {input(tr("Retornables perdidos"), "lost", 0, "number")}
          </div>
        </>
      )}
      {d.deposit_due > 0 && (
        <>
          <strong>
            {tr("Fianza pendiente")} · {money(d.deposit_due)}
          </strong>
          <div className="fields">
            {euros("Fianza abonada", "credit")}
            {euros("Fianza perdida", "forfeited")}
          </div>
        </>
      )}
      {d.received > v.returned && options.size > 0 && (
        <details>
          <summary>{tr("Devolver sobrantes")}</summary>
          {pick(tr("Ubicación y lote"), "source", sources)}
          <div className="fields">
            {input(tr("Envases a devolver"), "returned", 0, "number")}
            {input(
              tr("Abono por sobrantes") + " (€)",
              "returned_value",
              "",
              "money",
              true,
            )}
          </div>
          <small>
            {tr("Sin importe se aplica el precio original por envase.")}
          </small>
        </details>
      )}
      <div className="fields">
        {euros("Nuevo pago", "paid")}
        {euros("Reintegro recibido", "refunded")}
      </div>
      <div aria-live="polite" className={invalid ? "error" : "note"}>
        {invalid
          ? tr("Revisa los importes y los límites del pedido.")
          : tr(net < 0 ? "A recuperar" : "Por pagar") +
            " · " +
            money(Math.abs(net))}
      </div>
      <small>
        {tr(
          "Registra solo los movimientos nuevos. Filà no ordena pagos al banco.",
        )}
      </small>
    </div>
  );
}

export function DocumentZoom({
  index,
  endpoint,
}: {
  index: number;
  endpoint: string;
}) {
  const tr = useText(true);
  const [button, open] = useState<HTMLButtonElement>();
  const [url, setImage] = useState(""),
    [error, fail] = useState(""),
    [zoom, setZoom] = useState(false);
  const viewport = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!button) return;
    let active = true;
    const hide = () => {
      if (document.hidden) open(undefined);
    };
    document.addEventListener("visibilitychange", hide);
    api<{ mime: string; data: string }>(endpoint, { ocr: false })
      .then(({ mime, data }) => {
        if (!active) return;
        if (!["image/jpeg", "image/png"].includes(mime)) throw Error();
        setImage("data:" + mime + ";base64," + data);
      })
      .catch(() => {
        if (active) fail("No se pudo abrir la imagen.");
      });
    return () => {
      active = false;
      document.removeEventListener("visibilitychange", hide);
      setImage("");
      fail("");
      setZoom(false);
    };
  }, [button, endpoint]);
  const label = tr("Documento") + " " + index;
  const action = tr(zoom ? "Ajustar imagen" : "Ampliar imagen");
  function toggle(x = 0.5, y = 0.5) {
    setZoom(!zoom);
    requestAnimationFrame(() => {
      const box = viewport.current;
      if (!box) return;
      box.scrollLeft = zoom ? 0 : box.scrollWidth * x - box.clientWidth / 2;
      box.scrollTop = zoom ? 0 : box.scrollHeight * y - box.clientHeight / 2;
    });
  }
  return (
    <>
      <button
        className="link"
        type="button"
        onClick={(e) => open(e.currentTarget)}
        aria-label={tr("Ampliar imagen") + " · " + label}
      >
        <ZoomIn size={15} />
        {tr("Ampliar imagen")}
      </button>
      {button && (
        <Modal title={label} zoomFrom={button} close={() => open(undefined)}>
          {error ? (
            <p role="alert" className="error">
              {tr(error)}
            </p>
          ) : url ? (
            <div className="stack">
              <button className="link" type="button" onClick={() => toggle()}>
                {zoom ? <ZoomOut size={18} /> : <ZoomIn size={18} />}
                {action}
              </button>
              <div
                ref={viewport}
                className="supply-view"
                tabIndex={0}
                role="region"
                aria-label={label}
              >
                <button
                  type="button"
                  aria-label={action}
                  aria-pressed={zoom}
                  onClick={(e) => {
                    if (e.detail === 0) return toggle();
                    const rect = e.currentTarget.getBoundingClientRect();
                    toggle(
                      (e.clientX - rect.left) / rect.width,
                      (e.clientY - rect.top) / rect.height,
                    );
                  }}
                >
                  <img
                    alt={label}
                    src={url}
                    onError={() => fail("No se pudo abrir la imagen.")}
                  />
                </button>
              </div>
            </div>
          ) : (
            <p className="supply-loading" role="status">
              {tr("Cargando…")}
            </p>
          )}
        </Modal>
      )}
    </>
  );
}
