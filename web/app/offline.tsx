import { useText, translateLabels } from "./language";
import { useEffect, useState, FormEvent } from "react";
import { ScanLine, Wifi, WifiOff, Download } from "lucide-react";
import { Items, Scanner } from "./forms";
import {
  PanelProps,
  fields,
  input,
  pick,
  tabs,
  usePanel,
  download,
  names,
} from "./operations";
import { api, id, when, money } from "./model";
import { checkSale, Sale } from "./offline-model";
import type { Line } from "./pos-model";
const baseModes = {
  block: "Bloqueado",
  risk: "Riesgo limitado",
  reserve: "Reserva exclusiva",
};
const titles = {
  policy: "Política del terminal",
  reserve: "Reservar saldo",
  release: "Liberar reserva",
  discard: "Resolver incidencia",
};
function queue(prefix: string): Sale[] {
  return Object.keys(localStorage)
    .filter((k) => k.startsWith(prefix))
    .sort()
    .map((k) => JSON.parse(localStorage.getItem(k)!));
}
async function fingerprint(pass: string) {
  const bytes = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(pass),
  );
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}
export function OfflinePanel(props: PanelProps) {
  const tr = useText();
  const modes = translateLabels(tr, baseModes);

  const {
    data: { offline: s, rights: r, inventory: inv, items, pos, season },
    busy,
    org,
    archived,
  } = props;
  const { tab, show, mode, key, modal, button, notice, send, tell, err } =
    usePanel(props, "offline", titles);
  const prefix = ["fila-q", org.org, season.yr, s.me, ""].join(":");
  const [device, terminal] = useState(""),
    [pending, set] = useState<Sale[]>([]),
    [available, connected] = useState(true),
    [meeting, event] = useState(""),
    [site, locate] = useState("main"),
    [pass, identify] = useState(""),
    [camera, scan] = useState(false),
    [cart, basket] = useState<Record<string, number>>({}),
    [working, lock] = useState(false);
  const rule = s.rules[meeting] || s.rules[""] || { mode: "block", cap: 20 };
  const safe = items
    .filter((i) => s.allowed.includes(i.id))
    .map((i) => ({ ...i, stock: inv.locations[site]?.[i.id] ?? i.stock }));
  const points = safe.reduce((a, i) => a + (cart[i.id] || 0) * i.cost, 0);
  const records = () => set(queue(prefix));
  useEffect(() => {
    try {
      const code = localStorage.getItem("fila-device") || id();
      localStorage.setItem("fila-device", code);
      terminal(code);
      records();
    } catch {
      err(
        "No está disponible el almacenamiento local. No uses este terminal aislado.",
      );
      terminal("");
    }
    let active = true;
    const ping = async () => {
      try {
        await api("/api/health");
        if (active) connected(true);
      } catch {
        if (active) connected(false);
      }
    };
    ping();
    const timer = setInterval(ping, 15000);
    window.addEventListener("storage", records);
    return () => {
      active = false;
      clearInterval(timer);
      window.removeEventListener("storage", records);
    };
  }, [prefix]);
  const scanner = (
    <>
      <label>
        {tr("QR fijo")}
        <input
          required
          placeholder={tr("Escanea o pega el código")}
          value={pass}
          onChange={(e) => identify(e.target.value.trim())}
        />
      </label>
      <button type="button" className="link" onClick={() => scan(!camera)}>
        <ScanLine size={17} />
        {camera ? tr("Cerrar cámara") : tr("Usar cámara")}
      </button>
      {camera && (
        <Scanner
          onRead={(v) => {
            identify(v);
            scan(false);
          }}
        />
      )}
    </>
  );
  async function add(e: FormEvent) {
    e.preventDefault();
    lock(true);
    err("");
    tell("");
    try {
      if (!device || !pass || /^(G-|E-|T-)/.test(pass))
        throw Error(
          "Usa un carnet fijo de socio y un dispositivo con almacenamiento.",
        );
      const fp = await fingerprint(pass);
      function store() {
        const sale = checkSale(s, queue(prefix), {
          id: id(),
          site,
          device,
          meeting,
          points,
          fingerprint: fp,
          cart,
          hold: "",
        });
        localStorage.setItem(prefix + sale.id, JSON.stringify(sale));
        records();
        basket({});
        identify("");
        scan(false);
        tell(
          "Guardado en este terminal. Falta confirmar el canje en el servidor.",
        );
      }
      if (navigator.locks) await navigator.locks.request(prefix, store);
      else store();
    } catch (e) {
      err((e as Error).message);
    } finally {
      lock(false);
    }
  }
  async function sync(sale: Sale) {
    if (
      await send({ action: "sync", sale }, "Canje confirmado en el servidor.")
    ) {
      localStorage.removeItem(prefix + sale.id);
      records();
    }
  }
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, n } = fields(e),
      action = mode;
    if (action === "policy")
      await send({ action, meeting, rule: { mode: v("mode"), cap: n("cap") } });
    if (action === "release") await send({ action, id: key });
    if (
      action === "reserve" &&
      (await send({
        action,
        site,
        meeting,
        pass,
        points: n("points"),
        device,
        pin: "",
      }))
    ) {
      identify("");
      scan(false);
    }
  }
  return (
    <div className="billing ops stack">
      {notice}
      <section className="card">
        {tabs(
          [
            "Terminal aislado",
            tr("Pendientes") + " · " + pending.length,
            "Reservas",
            "Equipos",
          ],
          tab,
          show,
        )}
        <div className="padding stack">
          <div className="line bill-wrap">
            <div className="row">
              {available ? <Wifi size={18} /> : <WifiOff size={18} />}
              <strong>
                {available ? tr("Servidor disponible") : tr("Sin conexión")}
              </strong>
            </div>
            <small>
              {tr("Dispositivo ·")} {device.slice(0, 8)}
            </small>
          </div>
          {tab === 0 && (
            <>
              <div className="club-actions">
                <label>
                  {tr("Evento")}
                  <select
                    className="ops-select"
                    value={meeting}
                    onChange={(e) => {
                      event(e.target.value);
                      basket({});
                    }}
                  >
                    <option value="">{tr("General")}</option>
                    {s.events.map(([k, t]) => (
                      <option key={k} value={k}>
                        {t}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {tr("Barra")}
                  <select
                    className="ops-select"
                    value={site}
                    onChange={(e) => {
                      locate(e.target.value);
                      basket({});
                    }}
                  >
                    {Object.entries(inv.sites).map(([k, t]) => (
                      <option value={k} key={k}>
                        {t}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              <div className="line bill-wrap">
                <h2>
                  {modes[rule.mode]}{" "}
                  {rule.mode !== "block" && "· " + rule.cap + " pt"}
                </h2>
                {r.admin && button("policy", "", "Configurar")}
              </div>
              {rule.mode === "block" ? (
                <p className="hint">
                  {tr(
                    "No se permiten canjes aislados. Usa el terminal de barra conectado al servidor.",
                  )}
                </p>
              ) : (
                <>
                  <p className="hint">
                    {tr(
                      "Mantén esta pantalla abierta. Solo para socios adultos con carnet fijo sin PIN y artículos sin alcohol. Comprueba la identidad antes de servir. La sincronización puede detectar conflictos de precio, permisos, saldo o stock.",
                    )}
                  </p>
                  {r.bar && !!device && !archived && (
                    <>
                      {rule.mode === "reserve" &&
                        button(
                          "reserve",
                          "",
                          "Reservar antes de desconectar",
                          "secondary",
                          !available,
                        )}
                      <Items
                        data={props.data}
                        items={safe}
                        cart={cart}
                        edit={(i) =>
                          basket({ ...cart, [i.id]: (cart[i.id] || 0) + 1 })
                        }
                      />
                      {!!points && (
                        <form className="stack" onSubmit={add}>
                          <div className="line">
                            <strong>{points} pt</strong>
                            <button
                              className="link"
                              type="button"
                              onClick={() => basket({})}
                            >
                              {tr("Vaciar")}
                            </button>
                          </div>
                          {scanner}
                          <button
                            className="primary"
                            disabled={working || busy}
                          >
                            {tr("Guardar para sincronizar")}
                          </button>
                        </form>
                      )}
                    </>
                  )}
                </>
              )}
            </>
          )}
          {tab === 1 && (
            <>
              <h2>{tr("Canjes guardados en el dispositivo")}</h2>
              {!pending.length && (
                <p className="empty">{tr("Todo sincronizado.")}</p>
              )}
              {pending.map((a) => (
                <div key={a.id} className="bill-record stack">
                  <strong>
                    {a.points} pt · {inv.sites[a.site]} · {a.id.slice(0, 8)}
                  </strong>
                  <small>
                    {Object.entries(a.cart)
                      .map(
                        ([k, q]) =>
                          q +
                          " × " +
                          (items.find((i) => i.id === k)?.label || k),
                      )
                      .join(", ")}
                  </small>
                  <div className="club-actions">
                    <button
                      className="secondary"
                      disabled={!available || archived || busy}
                      onClick={() => sync(a)}
                    >
                      {tr("Sincronizar")}
                    </button>
                    <button
                      className="link"
                      disabled={busy}
                      onClick={() => {
                        if (
                          window.confirm(
                            "¿Has revisado el ticket y quieres descartar este canje local? Una reserva asociada debe liberarse aparte.",
                          )
                        ) {
                          localStorage.removeItem(prefix + a.id);
                          records();
                        }
                      }}
                    >
                      {tr("Descartar")}
                    </button>
                  </div>
                </div>
              ))}
            </>
          )}
          {tab === 2 && (
            <>
              <h2>{tr("Saldo reservado")}</h2>
              <p className="hint">
                {tr(
                  "Cada reserva admite una venta. El sobrante vuelve a su origen al confirmar. Libera las reservas no utilizadas antes del cierre.",
                )}
              </p>
              {s.holds.map((h) => (
                <div className="bill-record" key={h.id}>
                  <div>
                    <strong>
                      {h.points} pt · {inv.sites[h.site]}
                    </strong>
                    <small>
                      {when(h.created)} · {h.device.slice(0, 8)}
                    </small>
                  </div>
                  {button(
                    "release",
                    h.id,
                    "Liberar",
                    "link",
                    !available || pending.some((a) => a.hold === h.id),
                  )}
                </div>
              ))}
            </>
          )}
          {tab === 3 && <Jobs {...props} />}
        </div>
      </section>
      {modal(
        save,
        <>
          {mode === "policy" && (
            <>
              {pick(
                "Política para " +
                  (names(s.events)[meeting] || "toda la cábila"),
                "mode",
                modes,
                rule.mode,
              )}
              {input(
                tr("Máximo de puntos"),
                "cap",
                rule.cap,
                "number",
                false,
                1,
              )}
              <p className="hint">
                {tr(
                  "En modo riesgo se acumulan por operador y evento durante 24 horas. En modo reserva el límite se aplica a cada autorización previa.",
                )}
              </p>
            </>
          )}
          {mode === "release" && (
            <p>
              {tr("Confirma que no hay una venta pendiente para esta reserva.")}
            </p>
          )}
          {mode === "reserve" && (
            <>
              {scanner}
              {input(
                tr("Puntos que se dejarán de poder usar en otros terminales"),
                "points",
                rule.cap,
                "number",
                false,
                1,
              )}
            </>
          )}
        </>,
      )}
    </div>
  );
}
function Jobs({ org, data: { pos, rights: r } }: PanelProps) {
  const tr = useText();

  const [width, size] = useState(58),
    [selected, choose] = useState("");
  const t = pos.tickets.find((t) => t.id === selected) || pos.tickets[0];
  const lines: Line[] = t ? JSON.parse(t.detail) : [];
  function exportJob(kind: string) {
    const header = t ? org.label + " · " + t.number : org.label;
    const amount = t
      ? t.points + " pt · " + money(t.cents).replace("€", "EUR")
      : "";
    const raw =
      kind === "drawer"
        ? []
        : kind === "display"
          ? [header, amount]
          : [
              header,
              ...lines.map(
                (l) =>
                  l.quantity +
                  " x " +
                  l.label +
                  (kind === "kitchen"
                    ? " " + l.zone + " " + (l.allergens || "")
                    : ""),
              ),
              kind === "ticket" ? amount : t.note,
              "Sin valor fiscal",
              ...(kind === "ticket" && org.kit.ticket ? [org.kit.ticket] : []),
            ];
    download(
      new Blob(
        [
          JSON.stringify({
            kind,
            width,
            lines: raw.map((x) => x.replace(/[\x00-\x1f]/g, " ")),
          }),
        ],
        { type: "application/json" },
      ),
      "fila-" + kind + ".json",
    );
  }
  return (
    <>
      <h2>{tr("Agente de equipos")}</h2>
      <p className="hint">
        {tr(
          "Descarga el trabajo para el agente Rust de la cábila. El agente genera una vista previa hasta que el operador elija un dispositivo local. La descarga no abre el cajón ni envía datos a una impresora.",
        )}
      </p>
      <div className="club-actions">
        <label>
          {tr("Ancho")}
          <select value={width} onChange={(e) => size(+e.target.value)}>
            <option value={58}>58 mm</option>
            <option value={80}>80 mm</option>
          </select>
        </label>
        {t && (
          <label>
            {tr("Ticket")}
            <select value={t.id} onChange={(e) => choose(e.target.value)}>
              {pos.tickets.map((v) => (
                <option key={v.id} value={v.id}>
                  {tr("N.º")} {v.number}
                  {v.voided ? tr(" · Anulado") : ""}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      <div className="club-actions">
        {t && !t.voided && (
          <>
            {(r.cash || r.admin || r.bar) && (
              <button className="secondary" onClick={() => exportJob("ticket")}>
                <Download size={16} />
                {tr("Ticket")}
              </button>
            )}
            <button className="secondary" onClick={() => exportJob("kitchen")}>
              {tr("Cocina")}
            </button>
            {(r.cash || r.admin || r.bar) && (
              <button
                className="secondary"
                onClick={() => exportJob("display")}
              >
                {tr("Visor")}
              </button>
            )}
          </>
        )}
        {r.cash && (
          <button className="secondary" onClick={() => exportJob("drawer")}>
            {tr("Cajón")}
          </button>
        )}
      </div>
      <p className="hint">
        {tr(
          "Los lectores que emulan un teclado escriben en el campo QR. Este programa no procesa pagos de datáfono.",
        )}
      </p>
    </>
  );
}
