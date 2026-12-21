import { useText } from "./language";
import { useEffect, useState, FormEvent } from "react";
import {
  Boxes,
  PackageSearch,
  TriangleAlert,
  Truck,
  ChevronRight,
  Paperclip,
  Download,
} from "lucide-react";
import { api, money, number, when, normalize } from "./model";
import {
  input,
  pick,
  check,
  tabs,
  fields,
  usePanel,
  upload,
  download,
  names,
  PanelProps,
} from "./operations";
import { Purchases, Settlement } from "./supply";
import { DocumentReader } from "./document-reader";
import type { DocumentFields } from "./document-fields";
import { DocumentZoom } from "./document-zoom";
import { SearchBox } from "./common";

const titles = {
  site: "Nueva ubicación",
  vendor: "Nuevo proveedor",
  material: "Nuevo ingrediente",
  spec: "Coste, precio y receta",
  move: "Movimiento de almacén",
  order: "Pedido a proveedor",
  receive: "Registrar albarán",
  settle: "Liquidación de pedido",
  cancel_remainder: "Cancelar lo pendiente",
  attach: "Adjuntar documento",
};
const date = (t: number) =>
  new Date((t - 1) * 1000).toLocaleDateString("es-ES", { timeZone: "UTC" });
const euros = (label: string, name: string, value = 0) =>
  input(label + " (€)", name, value / 100, "money");
export function InventoryPanel(props: PanelProps) {
  const tr = useText();

  const { data, org, archived } = props;
  const inv = data.inventory,
    {
      book: { skus, sites, vendors, lots, orders },
      locations,
      costs,
      events,
    } = inv;
  const { mode, key, tab, show, open, err, send, notice, modal, button } =
    usePanel(props, "inventory", titles);
  const [site, select] = useState("main"),
    [filter, setFilter] = useState(""),
    [suggested, suggest] = useState<DocumentFields>(),
    [kind, move] = useState("in"),
    [alert, alerts] = useState(false);
  useEffect(() => {
    if (!mode) suggest(undefined);
  }, [mode]);
  const all = Object.entries(skus).sort((a, b) =>
    a[1].label.localeCompare(b[1].label),
  );
  const stock = locations[site] || {},
    sku = skus[key],
    order = orders.find((a) => a.id === key);
  const materials = names(
    all
      .filter(([, a]) => a.controlled && !Object.keys(a.recipe).length)
      .map(([k, a]) => [k, a.label + " · " + a.unit]),
  );
  const low = all.filter(([k, a]) => a.controlled && stock[k] <= a.minimum);
  const usage = Object.fromEntries(
    inv.site_usage
      .filter(([place]) => place === site)
      .map(([, id, n]) => [id, n]),
  );
  const inbound: Record<string, number> = {};
  for (const a of orders) {
    if (a.site === site)
      inbound[a.sku] =
        (inbound[a.sku] || 0) + inv.purchases[a.id].remaining * a.size;
  }
  const progress = order && inv.purchases[order.id];
  const soon = lots.filter(
    (l) =>
      l.site === site &&
      l.expires > 0 &&
      l.expires < Date.now() / 1000 + 86400 * 7,
  );
  const rows = (alert ? low : all).filter(([, a]) =>
    normalize(a.label + " " + a.category).includes(normalize(filter)),
  );
  const availableOrders = orders.filter(
    (a) => !["closed", "cancelled"].includes(a.state),
  );
  const admin = data.rights.admin;
  const batch = (
    <div className="fields">
      {input(
        tr("Lote"),
        "code",
        mode === "receive" ? suggested?.code : "",
        "text",
        true,
      )}
      {input(
        tr("Caducidad"),
        "until",
        mode === "receive" ? suggested?.until : "",
        "date",
        true,
      )}
    </div>
  );
  async function save(e: FormEvent<HTMLFormElement>) {
    const { f, v, n, c } = fields(e),
      action = mode;
    try {
      switch (mode) {
        case "site":
        case "vendor":
          await send({ action, label: v("label") });
          break;
        case "material":
          await send({
            action,
            label: v("label"),
            unit: v("unit"),
            pack: n("pack"),
            cost: c("cost"),
            alcohol: f.has("alcohol"),
          });
          break;
        case "spec":
          await send({
            action,
            sku: key,
            minimum: n("minimum"),
            pack: n("pack"),
            cost: c("cost"),
            price: c("price"),
            controlled: f.has("controlled"),
            recipe: Object.fromEntries(
              Object.keys(materials)
                .filter((k) => n("qty" + k) > 0)
                .map((k) => [k, n("qty" + k)]),
            ),
            zone: v("zone"),
            allergens: v("allergens"),
          });
          break;
        case "move":
          await send({
            action,
            site,
            sku: v("sku"),
            quantity: n("quantity"),
            to: v("to"),
            kind,
            reason: v("reason"),
            code: v("code"),
            until: v("until"),
          });
          break;
        case "order":
          await send({
            action,
            site,
            supplier: v("supplier"),
            sku: v("sku"),
            units: n("units"),
            price: c("price"),
            deposit: c("deposit"),
            discount: c("discount"),
            shipping: c("shipping"),
            tax: c("tax"),
            due_date: v("due_date"),
          });
          break;
        case "receive":
          await send({
            action,
            order: key,
            note: v("note"),
            units: n("units"),
            containers: n("containers"),
            code: v("code"),
            until: v("until"),
          });
          break;
        case "cancel_remainder":
          await send({ action, order: key, reason: v("reason") });
          break;
        case "settle": {
          const [place, delivery] = v("source")
            ? JSON.parse(v("source"))
            : ["", ""];
          await send({
            action,
            order: key,
            invoice: v("invoice"),
            paid: c("paid"),
            credit: c("credit"),
            returned: n("returned"),
            adjustment: {
              reference: v("reference"),
              due_date: v("due_date"),
              empties: n("empties"),
              lost: n("lost"),
              forfeited: c("forfeited"),
              refunded: c("refunded"),
              returned_value: v("returned_value") ? c("returned_value") : null,
              site: place,
              delivery,
            },
          });
          break;
        }
        case "attach": {
          const file = f.get("file") as File;
          await send({
            action,
            order: key,
            mime: file.type,
            base64: await upload(file),
          });
          break;
        }
      }
    } catch (e) {
      err((e as Error).message);
    }
  }
  async function file(id: string) {
    err("");
    try {
      const response = await api<{ data: string; mime: string }>(
        "/api/inventory/" + org.org + "/" + data.season.yr + "/" + id,
        { ocr: false },
      );
      const bytes = Uint8Array.from(atob(response.data), (c) =>
        c.charCodeAt(0),
      );
      download(
        new Blob([bytes], { type: response.mime }),
        id + "." + response.mime.split("/")[1],
      );
    } catch (e) {
      err((e as Error).message);
    }
  }
  const switchSite = (
    <select
      className="ops-select"
      value={site}
      onChange={(e) => select(e.target.value)}
      aria-label={tr("Ubicación")}
    >
      {Object.entries(sites).map(([k, t]) => (
        <option key={k} value={k}>
          {t}
        </option>
      ))}
    </select>
  );
  return (
    <div className="stack billing ops">
      <div className="bill-stats">
        {(
          [
            [Boxes, "Referencias", all.length],
            [TriangleAlert, "Bajo mínimos", low.length],
            [
              admin ? Truck : PackageSearch,
              admin ? "Pedidos abiertos" : "Lotes por revisar",
              admin ? availableOrders.length : soon.length,
            ],
          ] as const
        ).map(([Icon, t, n]) => (
          <div key={t} className="card row">
            <span>
              <Icon size={22} />
            </span>
            <div>
              <small>{tr(t)}</small>
              <b>{n}</b>
            </div>
          </div>
        ))}
      </div>
      {notice}
      <section className="card">
        {tabs(
          [
            "Existencias",
            "Recetas y costes",
            "Lotes",
            "Movimientos",
            ...(admin ? ["Proveedores"] : []),
          ],
          tab,
          (t) => {
            show(t);
            err("");
          },
        )}
        <div className="padding stack">
          <div className="line bill-wrap">
            <div className="club-actions">
              {switchSite}
              {button("site", "", "Añadir ubicación", "link")}
            </div>
            <div className="club-actions">
              {tab < 2 && button("material", "", "Ingrediente")}
              {tab !== 4 &&
                button(
                  "move",
                  "",
                  "Mover stock",
                  "primary",
                  !Object.keys(materials).length,
                )}
              {tab === 4 && (
                <>
                  {button("vendor", "", "Proveedor")}
                  {button(
                    "order",
                    "",
                    "Pedido",
                    "primary",
                    !Object.keys(vendors).length ||
                      !Object.keys(materials).length,
                  )}
                </>
              )}
            </div>
          </div>
          {tab < 2 && (
            <>
              <div className="line bill-wrap">
                <SearchBox
                  placeholder={tr("Buscar artículo o ingrediente")}
                  value={filter}
                  set={setFilter}
                />
                <button
                  className="link"
                  aria-pressed={alert}
                  onClick={() => alerts(!alert)}
                >
                  {alert ? tr("Ver todos") : tr("Solo bajo mínimos")}
                </button>
              </div>
              {tab === 0 && !!soon.length && (
                <button className="note row" onClick={() => show(2)}>
                  <TriangleAlert size={18} />
                  {soon.length}{" "}
                  {tr("lotes caducados o a siete días de caducar")}
                  <ChevronRight size={16} />
                </button>
              )}
              {!rows.length && (
                <p className="empty">
                  {tr("No hay referencias para esta selección.")}
                </p>
              )}
              {rows.map(([k, a]) => {
                const qty = stock[k],
                  recipe = Object.keys(a.recipe).length,
                  low = a.controlled && qty <= a.minimum;
                const need = Math.max(
                  0,
                  Math.ceil(
                    (((usage[k] || 0) * 7) / 30 +
                      a.minimum -
                      qty -
                      (inbound[k] || 0)) /
                      a.pack,
                  ),
                );
                return (
                  <div key={k} className="inv-line">
                    <div>
                      <strong>{a.label}</strong>
                      <small>
                        {recipe
                          ? "Receta · " + recipe + " ingredientes"
                          : a.category +
                            " · " +
                            a.pack +
                            " " +
                            a.unit +
                            " por envase"}
                      </small>
                    </div>
                    {tab === 0 ? (
                      <>
                        <div>
                          <b className={low ? "inv-low" : ""}>
                            {a.controlled
                              ? number(qty) + " " + a.unit
                              : tr("Sin control")}
                          </b>
                          <small>
                            {low
                              ? tr("Bajo mínimos")
                              : a.controlled
                                ? "Mínimo " + a.minimum
                                : tr("Venta libre")}
                          </small>
                        </div>
                        <div>
                          <strong>
                            {recipe
                              ? tr("Preparación")
                              : need
                                ? tr("Pedir") + " " + need + " " + tr("env.")
                                : tr("Cubierto")}
                          </strong>
                          <small>
                            {recipe
                              ? tr("Según ingredientes")
                              : tr("Previsión · 7 días")}
                            {!!inbound[k] && (
                              <>
                                <br />
                                {tr("En camino")} · {number(inbound[k])}{" "}
                                {a.unit}
                              </>
                            )}
                          </small>
                        </div>
                      </>
                    ) : (
                      <>
                        <div>
                          <strong>{money(costs[k])}</strong>
                          <small>
                            {tr("Coste por")} {a.unit}
                          </small>
                        </div>
                        <div>
                          <b>
                            {k.startsWith("mat-")
                              ? money(a.cost)
                              : money(a.price - costs[k])}
                          </b>
                          <small>
                            {k.startsWith("mat-")
                              ? tr("Por envase")
                              : tr("Margen por venta")}
                          </small>
                        </div>
                      </>
                    )}
                    {!archived && (
                      <button
                        className="link"
                        onClick={() => {
                          move("in");
                          open(tab === 0 && materials[k] ? "move" : "spec", k);
                        }}
                      >
                        {tab === 0 && materials[k] ? tr("Mover") : tr("Ficha")}
                        <ChevronRight size={16} />
                      </button>
                    )}
                  </div>
                );
              })}
            </>
          )}
          {tab === 2 && (
            <>
              <p className="hint">
                {tr(
                  "Los lotes caducados solo se incluyen en el recuento físico y en las mermas. Se consumen primero los más próximos a vencer.",
                )}
              </p>
              {lots
                .filter((a) => a.site === site)
                .sort(
                  (a, b) => (a.expires || Infinity) - (b.expires || Infinity),
                )
                .map((a, i) => (
                  <div className="bill-record" key={i}>
                    <div>
                      <strong>{skus[a.sku].label}</strong>
                      <small>{a.code || "Sin referencia"}</small>
                    </div>
                    <b>
                      {a.quantity} {skus[a.sku].unit}
                    </b>
                    <span className={soon.includes(a) ? "inv-low" : ""}>
                      {a.expires
                        ? (a.expires <= Date.now() / 1000
                            ? "Caducado · "
                            : "Hasta ") + date(a.expires)
                        : tr("Sin fecha")}
                    </span>
                  </div>
                ))}
              {!lots.some((a) => a.site === site) && (
                <p className="empty">{tr("Aquí todavía no hay lotes.")}</p>
              )}
            </>
          )}
          {tab === 3 && (
            <>
              {events
                .filter((v) => v.site === site)
                .map((a, i) => (
                  <div className="bill-record" key={i}>
                    <div>
                      <strong>
                        {skus[a.sku].label} · {a.reason}
                      </strong>
                      <small>
                        {when(a.instant)} · {a.operation.slice(0, 8)}
                      </small>
                    </div>
                    <b>
                      {a.quantity > 0 ? "+" : ""}
                      {a.quantity} {skus[a.sku].unit}
                    </b>
                  </div>
                ))}
              {!events.some((a) => a.site === site) && (
                <p className="empty">
                  {tr("No hay movimientos recientes en esta ubicación.")}
                </p>
              )}
            </>
          )}
          {tab === 4 && admin && (
            <>
              <Purchases
                inv={inv}
                endpoint={
                  "/api/inventory/" + org.org + "/" + data.season.yr + "/"
                }
                tools={(v, d) => (
                  <>
                    <details>
                      <summary>{tr("Desglose y documentos")}</summary>
                      <p>
                        {tr("Total")} {money(v.total)} {tr("· Fianza")}{" "}
                        {money(v.deposit)} {tr("· Transporte")}{" "}
                        {money(v.shipping)} {tr("· Impuestos")} {money(v.tax)}{" "}
                        {tr("· Descuento")} {money(v.discount)}
                      </p>
                      <p>
                        {tr("Valor de las entregas")} {money(d.billed)} ·{" "}
                        {tr("Por recibir")} {money(d.committed)} ·{" "}
                        {tr("Fianza pendiente")} {money(d.deposit_due)}
                      </p>
                      <p>
                        {tr("Pagado")} {money(v.paid)} · {tr("Reintegrado")}{" "}
                        {money(d.refunded)} · {tr("Sobrantes")} {v.returned} ·{" "}
                        {tr("Abono por sobrantes")} {money(d.returned_value)}
                      </p>
                      <p>
                        {tr("Último albarán")} {v.note || "—"} · {tr("Factura")}{" "}
                        {v.invoice || "—"} · {tr("Vencimiento")}{" "}
                        {d.due_date || "—"}
                      </p>
                      {v.docs.map((k, i) => (
                        <div key={k} className="club-actions">
                          <button className="link" onClick={() => file(k)}>
                            <Download size={15} />
                            {tr("Documento")} {i + 1}
                          </button>
                          {inv.document_images.includes(k) && (
                            <DocumentZoom
                              index={i + 1}
                              endpoint={
                                "/api/inventory/" +
                                org.org +
                                "/" +
                                data.season.yr +
                                "/" +
                                k
                              }
                            />
                          )}
                          <DocumentReader
                            key={org.org + "-" + data.season.yr + "-" + k}
                            index={i + 1}
                            endpoint={
                              "/api/inventory/" +
                              org.org +
                              "/" +
                              data.season.yr +
                              "/" +
                              k
                            }
                            image={inv.document_images.includes(k)}
                            driver={inv.reader}
                            order={v}
                            supplier={
                              vendors[v.supplier] + " · " + skus[v.sku].label
                            }
                            progress={d}
                            prepare={
                              archived || props.busy
                                ? undefined
                                : (next, fields) => {
                                    suggest(fields);
                                    open(next, v.id);
                                  }
                            }
                          />
                        </div>
                      ))}
                    </details>
                    <div className="club-actions">
                      {d.remaining > 0 && button("receive", v.id, "Recibir")}
                      {d.received > 0 &&
                        button(
                          "settle",
                          v.id,
                          v.state === "closed" ? "Registrar abono" : "Liquidar",
                        )}
                      {d.remaining > 0 &&
                        button(
                          "cancel_remainder",
                          v.id,
                          "Cancelar lo pendiente",
                          "link",
                        )}
                      {!archived && (
                        <button
                          className="link"
                          onClick={() => open("attach", v.id)}
                        >
                          <Paperclip size={15} />
                          {tr("Adjuntar")}
                        </button>
                      )}
                    </div>
                  </>
                )}
              >
                {!Object.keys(vendors).length && (
                  <p className="note">
                    {tr("Añade un proveedor para preparar el primer pedido.")}
                  </p>
                )}
                {Object.entries(vendors).map(([k, t]) => (
                  <details key={k}>
                    <summary>
                      {t} · {orders.filter((v) => v.supplier === k).length}{" "}
                      {tr("pedidos")}
                    </summary>
                    {all.map(([id, item]) => {
                      const prices = orders.filter(
                        (v) =>
                          v.sku === id &&
                          v.supplier === k &&
                          v.state !== "cancelled",
                      );
                      if (!prices.length) return null;
                      const last = prices[prices.length - 1],
                        best = Math.min(
                          ...orders
                            .filter(
                              (v) => v.sku === id && v.state !== "cancelled",
                            )
                            .map((v) => v.price / v.size),
                        );
                      return (
                        <div className="point-split" key={id}>
                          <span>
                            {item.label} · {money(last.price)} / {last.size}{" "}
                            {item.unit}
                          </span>
                          <b>
                            {tr("Mejor precio equivalente ·")}{" "}
                            {money(Math.round(best * last.size))}
                          </b>
                        </div>
                      );
                    })}
                  </details>
                ))}
              </Purchases>
            </>
          )}
        </div>
      </section>
      {modal(
        save,
        <>
          {["site", "vendor", "material"].includes(mode) &&
            input(tr("Nombre"), "label")}
          {mode === "material" && (
            <>
              {pick(tr("Unidad base"), "unit", {
                ud: "Unidad",
                ml: "Mililitro",
                g: "Gramo",
              })}
              {input(tr("Contenido del envase"), "pack", 1, "number", false, 1)}
              {euros(tr("Coste del envase"), "cost")}
              {check(tr("Contiene alcohol"), "alcohol")}
            </>
          )}
          {mode === "spec" && sku && (
            <>
              <strong>{sku.label}</strong>
              <div className="fields">
                {input(
                  "Mínimo (" + sku.unit + ")",
                  "minimum",
                  sku.minimum,
                  "number",
                )}
                {input(
                  "Envase (" + sku.unit + ")",
                  "pack",
                  sku.pack,
                  "number",
                  false,
                  1,
                )}
                {euros(tr("Coste del envase"), "cost", sku.cost)}
                {!key.startsWith("mat-") &&
                  euros(tr("Precio de venta"), "price", sku.price)}
              </div>
              {check(tr("Controlar stock"), "controlled", sku.controlled)}
              {!key.startsWith("mat-") && (
                <>
                  {input(tr("Zona de preparación"), "zone", sku.zone)}
                  {input(
                    tr("Alérgenos"),
                    "allergens",
                    sku.allergens,
                    "text",
                    true,
                  )}
                  <h3>{tr("Receta")}</h3>
                  <p className="hint">
                    {tr(
                      "Introduce las cantidades para una ración. Deja todas a cero para descontar el propio producto.",
                    )}
                  </p>
                  <div className="club-scroll fields">
                    {Object.entries(materials)
                      .filter(([k]) => k !== key)
                      .map(([k, t]) =>
                        input(t, "qty" + k, sku.recipe[k] || 0, "number"),
                      )}
                  </div>
                </>
              )}
            </>
          )}
          {mode === "move" && (
            <>
              <strong>{sites[site]}</strong>
              {pick(tr("Referencia"), "sku", materials, key || undefined)}
              <label>
                {tr("Operación")}
                <select value={kind} onChange={(e) => move(e.target.value)}>
                  <option value="in">{tr("Entrada")}</option>
                  <option value="move">{tr("Traspaso")}</option>
                  <option value="count">{tr("Recuento físico")}</option>
                  <option value="waste">{tr("Merma")}</option>
                </select>
              </label>
              {kind === "move" &&
                pick(
                  tr("Destino"),
                  "to",
                  names(Object.entries(sites).filter(([k]) => k !== site)),
                )}
              {input(
                kind === "count"
                  ? tr("Existencias físicas totales")
                  : tr("Cantidad en unidades base"),
                "quantity",
                1,
                "number",
                false,
                kind === "count" ? 0 : 1,
              )}
              {input(tr("Motivo"), "reason")}
              {["in", "count"].includes(kind) && batch}
            </>
          )}
          {mode === "order" && (
            <>
              <p className="note">
                {tr("Destino ·")} {sites[site]}
              </p>
              {pick(tr("Proveedor"), "supplier", vendors)}
              {pick(
                tr("Artículo"),
                "sku",
                names(
                  Object.keys(materials).map((k) => [
                    k,
                    materials[k] + " · " + tr("Envase de") + " " + skus[k].pack,
                  ]),
                ),
              )}
              <div className="fields">
                {input(tr("Envases"), "units", 1, "number", false, 1)}
                {euros(tr("Precio por envase"), "price")}
                {euros(tr("Fianza"), "deposit")}
                {euros(tr("Descuento"), "discount")}
                {euros(tr("Transporte"), "shipping")}
                {euros(tr("Impuestos"), "tax")}
                {input(tr("Vencimiento"), "due_date", "", "date", true)}
              </div>
            </>
          )}
          {order && progress && (
            <>
              <p className="note">
                {vendors[order.supplier]} · {order.units} ×{" "}
                {skus[order.sku].label} · {sites[order.site]}
                <br />
                {tr("Envases recibidos")} {progress.received}/{order.units} ·{" "}
                {tr(progress.balance < 0 ? "A recuperar" : "Por pagar")}{" "}
                {money(Math.abs(progress.balance))}
              </p>
              {suggested && (mode === "receive" || mode === "settle") && (
                <p className="note">
                  {tr(
                    "Revisa las sugerencias del documento antes de guardar. Confirma los envases y los importes por separado.",
                  )}
                </p>
              )}
              {mode === "receive" && (
                <>
                  {input(tr("Referencia de albarán"), "note", suggested?.note)}
                  <div className="fields">
                    <label>
                      {tr("Envases de esta entrega")}
                      <input
                        type="number"
                        min={1}
                        max={progress.remaining}
                        defaultValue={suggested ? "" : progress.remaining}
                        name="units"
                        required
                      />
                    </label>
                    {input(tr("Retornables"), "containers", 0, "number")}
                  </div>
                  {batch}
                  <small>
                    {tr(
                      "Usa una entrada por lote. El resto quedará pendiente.",
                    )}
                  </small>
                </>
              )}
              {mode === "cancel_remainder" && (
                <>
                  <p>
                    {tr("Envases que se cancelarán")} · {progress.remaining}
                  </p>
                  {input(tr("Motivo"), "reason")}
                </>
              )}
              {mode === "settle" && (
                <Settlement inv={inv} v={order} suggested={suggested} />
              )}
            </>
          )}
          {mode === "attach" && (
            <label>
              {tr("PDF o imagen de hasta 1,4 MB")}
              <input
                name="file"
                type="file"
                required
                accept="application/pdf,image/jpeg,image/png"
              />
            </label>
          )}
        </>,
      )}
    </div>
  );
}
