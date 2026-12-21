import { useText, translateLabels } from "./language";
import { useEffect, useState, useRef, FormEvent } from "react";
import { ScanLine, Wifi, WifiOff, Download } from "lucide-react";
import { Devices } from "./devices";
import { Items, Scanner } from "./forms";
import {
  PanelProps,
  fields,
  check,
  input,
  pick,
  tabs,
  usePanel,
  download,
  names,
} from "./operations";
import { api, id, when, money } from "./model";
import { remaining, type Outcome, type Sale } from "./offline-model";
import { saveDraft, queue, reconcile } from "./offline-queue";
import { activeRule } from "./pos-model";
import { Prepare } from "./sin-red/prepare";
import { forgetStation } from "./sin-red/storage";
import { Receipts, Reviews } from "./offline-review";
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
  resolve: "Cerrar sin venta",
};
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
    [available, connected] = useState(false),
    [ready, checked] = useState(false),
    [automatic, automate] = useState(false),
    [report, receipts] = useState<Outcome[]>([]),
    [meeting, event] = useState(""),
    [site, locate] = useState("main"),
    [pass, identify] = useState(""),
    [camera, scan] = useState(false),
    [cart, basket] = useState<Record<string, number>>({}),
    [working, lock] = useState(false);
  const rule = s.rules[meeting] || s.rules[""] || { mode: "block", cap: 20 };
  const selectedReview = s.reviews.find((v) => v.id === key);
  const preference = "fila-reconnect:" + prefix;
  useEffect(() => {
    const target = new URLSearchParams(location.search);
    if (target.get("pendientes") === "1" && target.get("cabila") === org.org)
      show(1);
  }, [prefix]);
  const running = useRef(false),
    attempted = useRef(false);
  const allowed =
    s.sites[meeting]?.includes(site) &&
    activeRule(pos, site, meeting)?.points !== false;
  const safe = items
    .filter((i) => s.allowed.includes(i.id))
    .map((i) => ({
      ...i,
      stock: remaining(
        pending,
        site,
        i.id,
        inv.locations[site]?.[i.id] ?? i.stock,
      ),
    }));
  const points = safe.reduce((a, i) => a + (cart[i.id] || 0) * i.cost, 0);
  function records() {
    try {
      set(queue(prefix));
    } catch (e) {
      err(tr((e as Error).message));
      terminal("");
    }
  }
  const eligible = pending.filter((v) => v.device === device);
  const pendingReviews = s.reviews.filter((v) => v.state === "pending");
  const maySync =
    available && !!device && (r.bar || r.admin) && !busy && !working;
  useEffect(() => {
    if (!available || !automatic) attempted.current = false;
    if (
      !ready ||
      !automatic ||
      !maySync ||
      !r.bar ||
      archived ||
      mode ||
      attempted.current ||
      document.hidden
    )
      return;
    attempted.current = true;
    const fresh = eligible.filter(
      (v) => !pendingReviews.some((review) => review.id === v.id),
    );
    if (fresh.length) void sync(fresh);
  });

  useEffect(() => {
    try {
      const code = localStorage.getItem("fila-device") || id();
      localStorage.setItem("fila-device", code);
      terminal(code);
      automate(localStorage.getItem(preference) === "1");
      records();
    } catch {
      err(
        "No está disponible el almacenamiento local. No uses este terminal aislado.",
      );
      terminal("");
    }
    let active = true,
      probing = false;
    attempted.current = false;
    checked(false);
    receipts([]);
    const ping = async () => {
      if (document.hidden || probing) return;
      probing = true;
      try {
        await api("/api/health");
        if (active) connected(true);
      } catch {
        if (active) connected(false);
      } finally {
        probing = false;
        if (active) checked(true);
      }
    };
    ping();
    const timer = setInterval(ping, 15000);
    window.addEventListener("storage", records);
    const disconnected = () => {
      attempted.current = false;
      connected(false);
    };
    window.addEventListener("offline", disconnected);
    window.addEventListener("online", ping);
    document.addEventListener("visibilitychange", ping);
    return () => {
      active = false;
      clearInterval(timer);
      window.removeEventListener("storage", records);
      window.removeEventListener("offline", disconnected);
      window.removeEventListener("online", ping);
      document.removeEventListener("visibilitychange", ping);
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
    if (running.current || busy) return;
    running.current = true;
    lock(true);
    err("");
    tell("");
    try {
      if (!device || !pass || /^(G-|E-|T-)/.test(pass))
        throw Error(
          "Usa un carnet fijo de socio y un dispositivo con almacenamiento.",
        );
      if (!allowed)
        throw Error("Esta barra o turno no admite canjes en puntos.");
      await saveDraft({
        scope: s,
        prefix,
        device,
        site,
        meeting,
        pass,
        cart,
        points,
        prices: Object.fromEntries(
          safe.filter((i) => cart[i.id]).map((i) => [i.id, i.cost]),
        ),
        available: Object.fromEntries(
          safe.map((i) => [i.id, inv.locations[site]?.[i.id] ?? i.stock]),
        ),
      });
      records();
      basket({});
      identify("");
      scan(false);
      tell(
        tr(
          "Guardado en este terminal. Falta confirmar el canje en el servidor.",
        ),
      );
    } catch (e) {
      err(tr((e as Error).message));
    } finally {
      running.current = false;
      lock(false);
    }
  }
  async function sync(selected: Sale[]) {
    if (running.current || !maySync || !selected.length) return;
    running.current = true;
    lock(true);
    tell("");
    err("");
    receipts([]);
    try {
      const list = await reconcile(
        prefix,
        s.me,
        device,
        selected,
        (change) => props.submit("offline", change),
        (list) => {
          receipts(list);
          records();
        },
      );
      if (list.some((v) => v.status === "invalid" || v.status === "conflict"))
        tell(
          tr(
            "Hay ventas pendientes de revisión. Consulta el detalle en Pendientes.",
          ),
        );
      else if (list.length)
        tell(
          tr(
            "Sincronización terminada. Consulta los justificantes en Pendientes.",
          ),
        );
    } catch (e) {
      err(tr((e as Error).message));
    } finally {
      records();
      running.current = false;
      lock(false);
    }
  }
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, n } = fields(e),
      action = mode;
    if (["reserve", "release", "resolve", "policy"].includes(action))
      forgetStation();
    if (action === "resolve")
      await send(
        {
          action,
          id: key,
          reason: v("reason"),
          release_hold: v("release_hold") === "1",
        },
        tr("Incidencia cerrada sin venta."),
      );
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
            tr("Incidencias") + " · " + pendingReviews.length,
          ],
          tab,
          show,
        )}
        <div className="padding stack">
          <div className="line bill-wrap">
            <div className="row">
              {available ? <Wifi size={18} /> : <WifiOff size={18} />}
              <strong>
                {!ready
                  ? tr("Conectando…")
                  : available
                    ? tr("Servidor disponible")
                    : tr("Sin conexión")}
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
                    disabled={working || busy}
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
                    disabled={working || busy}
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
                {r.admin &&
                  button("policy", "", "Configurar", "secondary", working)}
              </div>
              {r.bar && device && !archived && (
                <Prepare
                  prefix={prefix}
                  device={device}
                  operator={s.me}
                  site={site}
                  meeting={meeting}
                  busy={busy || working}
                  enabled={!!allowed && available && rule.mode !== "block"}
                  request={(change) => props.submit("offline", change)}
                  onBusy={lock}
                />
              )}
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
                      "Mantén abierta esta pantalla o prepara la reapertura sin red. Solo para socios adultos con carnet fijo sin PIN y artículos sin alcohol. Comprueba la identidad antes de servir.",
                    )}
                  </p>
                  {r.bar && !allowed && (
                    <p className="hint">
                      {tr("Esta barra o turno no admite canjes en puntos.")}
                    </p>
                  )}
                  {r.bar && allowed && !!device && !archived && (
                    <>
                      {rule.mode === "reserve" &&
                        button(
                          "reserve",
                          "",
                          "Reservar antes de desconectar",
                          "secondary",
                          !available || working,
                        )}
                      <Items
                        data={props.data}
                        items={safe}
                        cart={cart}
                        edit={
                          working || busy
                            ? undefined
                            : (i) =>
                                basket({
                                  ...cart,
                                  [i.id]: (cart[i.id] || 0) + 1,
                                })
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
              <div className="line bill-wrap">
                <h2>{tr("Canjes guardados en el dispositivo")}</h2>
                {!!eligible.length && (
                  <button
                    className="primary"
                    disabled={!maySync}
                    onClick={() => sync(eligible)}
                  >
                    {working
                      ? tr("Sincronizando…")
                      : tr("Sincronizar todo") + " · " + eligible.length}
                  </button>
                )}
              </div>
              {r.bar && !archived && device && (
                <label className="check">
                  <input
                    type="checkbox"
                    checked={automatic}
                    onChange={(e) => {
                      const enabled = e.target.checked;
                      try {
                        localStorage.setItem(preference, enabled ? "1" : "0");
                        automate(enabled);
                      } catch {
                        err(
                          tr("No se pudo guardar la preferencia del terminal."),
                        );
                      }
                    }}
                  />
                  {tr(
                    "Sincronizar al abrir el panel o recuperar la conexión. Las incidencias requieren revisión.",
                  )}
                </label>
              )}
              <Receipts results={report} />
              {pending.length !== eligible.length && (
                <p className="hint">
                  {tr(
                    "Hay ventas de otro dispositivo. Sincronízalas desde el terminal original.",
                  )}
                </p>
              )}
              {!pending.length && (
                <p className="empty">{tr("Todo sincronizado.")}</p>
              )}
              {pending.map((a) => (
                <div key={a.id} className="bill-record stack">
                  <strong>
                    {a.points} pt · {inv.sites[a.site] || a.site} ·{" "}
                    {a.id.slice(0, 8)} {a.recorded && " · " + when(a.recorded)}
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
                  {pendingReviews.some((v) => v.id === a.id) && (
                    <p className="error">
                      {tr(pendingReviews.find((v) => v.id === a.id)!.issue)}
                    </p>
                  )}
                  <div className="club-actions">
                    <button
                      className="secondary"
                      disabled={!maySync || device !== a.device}
                      onClick={() => sync([a])}
                    >
                      {tr("Sincronizar")}
                    </button>
                    <button
                      className="link"
                      disabled={
                        busy || working || s.reviews.some((v) => v.id === a.id)
                      }
                      onClick={() => {
                        if (
                          window.confirm(
                            tr(
                              "¿Has revisado el ticket y quieres descartar este canje local? Una reserva asociada debe liberarse aparte.",
                            ),
                          )
                        ) {
                          forgetStation();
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
                    !available ||
                      working ||
                      pending.some((a) => a.hold === h.id) ||
                      pendingReviews.some((v) => v.hold_id === h.id),
                  )}
                </div>
              ))}
            </>
          )}
          {tab === 3 && (
            <>
              {!archived && s.direct && <Devices key={prefix} {...props} />}
              {s.direct ? (
                <details>
                  <summary>{tr("Exportación manual")}</summary>
                  <div className="stack">
                    <Jobs {...props} />
                  </div>
                </details>
              ) : (
                <Jobs {...props} />
              )}
            </>
          )}
          {tab === 4 && (
            <Reviews
              data={props.data}
              resolve={(id) =>
                r.admin &&
                button(
                  "resolve",
                  id,
                  "Cerrar sin venta",
                  "secondary",
                  !available || working,
                )
              }
            />
          )}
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
          {mode === "resolve" && selectedReview && (
            <>
              <strong>
                {selectedReview.points} pt · {selectedReview.id.slice(0, 8)}
              </strong>
              <p>{tr(selectedReview.issue)}</p>
              <p className="hint">
                {tr(
                  "Se cerrará sin cobrar puntos ni descontar stock. El terminal retirará el canje en la próxima sincronización.",
                )}
              </p>
              <label>
                {tr("Motivo del cierre")}
                <input name="reason" minLength={4} maxLength={240} required />
              </label>
              {!!selectedReview.hold_id &&
                s.holds.some(
                  (h) =>
                    h.id === selectedReview.hold_id &&
                    h.device === selectedReview.device &&
                    h.operator === selectedReview.operator &&
                    h.site === selectedReview.site &&
                    h.meeting === selectedReview.meeting,
                ) &&
                check(tr("Liberar también el saldo reservado"), "release_hold")}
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
        mode === "resolve" ? "Cerrar sin venta" : "Guardar",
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
          "Los lectores que emulan un teclado escriben en el campo QR. El cobro por datáfono requiere conexión y se configura en Caja y tickets.",
        )}
      </p>
    </>
  );
}
