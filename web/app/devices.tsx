import { useState, useEffect, type FormEvent } from "react";
import {
  Download,
  Monitor,
  Printer,
  RefreshCw,
  Send,
  Unplug,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { api, id, when } from "./model";
import { download, fields, pick, type PanelProps } from "./operations";

type Kind = "ticket" | "kitchen" | "display" | "private";
type Device = {
  id: string;
  label: string;
  kind: Kind;
  site: string;
  zone: string;
  width: number;
  automatic: number;
  seen: number;
};
type Doc = "sale" | "visitor" | "entry";
type Request = {
  id: string;
  device: string;
  document: Doc;
  number: number;
  automatic: number;
  state: string;
  created: number;
  changed: number;
};
type Result = { devices: Device[]; jobs: Request[]; now: number };
const kinds: Record<Kind, string> = {
  ticket: "Ticket de venta",
  kitchen: "Comanda por zona",
  private: "QR privado de invitado o entrada",
  display: "Visor",
};
const docs: Record<Doc, string> = {
  visitor: "Monedero de invitado",
  entry: "Entrada",
  sale: "Ticket",
};
const states: Record<string, string> = {
  pending: "En cola",
  taken: "En el agente",
  written: "Enviado al dispositivo",
  failed: "Error de escritura",
  cancelled: "Cancelado",
  expired: "Caducado",
  uncertain: "Sin confirmación",
};
const connected = (d: Device, now: number) => d.seen > 0 && now - d.seen <= 45;
const pathFor = (p: PanelProps) =>
  "/api/devices/" + p.org.org + "/" + p.data.season.yr;

function useList(path: string) {
  const [stamp, update] = useState(0),
    [list, show] = useState<Result>(),
    [error, fail] = useState(""),
    [loading, load] = useState(false);
  useEffect(() => {
    let live = true;
    load(true);
    api<Result>(path)
      .then((value) => {
        if (live) {
          show(value);
          fail("");
        }
      })
      .catch((e: Error) => {
        if (live) fail(e.message);
      })
      .finally(() => {
        if (live) load(false);
      });
    return () => {
      live = false;
    };
  }, [path, stamp]);
  return { list, error, loading, refresh: () => update((v) => v + 1) };
}

function Signal({ device: d, now }: { device: Device; now: number }) {
  const tr = useText();
  return (
    <span className={"device-status" + (connected(d, now) ? " live" : "")}>
      {tr(
        connected(d, now) ? "En línea" : d.seen ? "Sin señal" : "Sin conectar",
      )}
    </span>
  );
}

export function Devices(props: PanelProps) {
  const tr = useText(),
    safe = useText(true);
  const path = pathFor(props);
  const { list, error, refresh, loading } = useList(path);
  const [busy, lock] = useState(false),
    [message, fail] = useState(""),
    [adding, open] = useState(false),
    [kind, select] = useState<Kind>("ticket"),
    [credential, save] = useState<{ blob: Blob; name: string }>(),
    [removing, revoke] = useState<Device>();
  const sites = props.data.inventory?.sites || { main: tr("Barra") };
  const zones = Array.from(
    new Set(
      Object.values(props.data.inventory?.products || {})
        .map((v) => v.zone)
        .filter(Boolean),
    ),
  ).sort();
  const admin = props.data.rights.admin;
  useEffect(() => {
    if (!credential) return;
    const hide = () => {
      if (document.hidden) save(undefined);
    };
    document.addEventListener("visibilitychange", hide);
    return () => document.removeEventListener("visibilitychange", hide);
  }, [credential]);
  async function send(body: object) {
    if (busy) return;
    lock(true);
    fail("");
    try {
      const result = await api<{ config?: { device: string } }>(path, body);
      open(false);
      revoke(undefined);
      if (result.config && !document.hidden)
        save({
          blob: new Blob([JSON.stringify(result.config)], {
            type: "application/json",
          }),
          name: "fila-" + result.config.device + ".json",
        });
      refresh();
    } catch (e) {
      fail((e as Error).message);
    } finally {
      lock(false);
    }
  }
  function register(e: FormEvent<HTMLFormElement>) {
    const { v, n, f } = fields(e);
    void send({
      action: "register",
      kind,
      label: v("label"),
      site: v("site"),
      zone: kind === "kitchen" ? v("zone") : "",
      width: kind === "display" ? 58 : n("width"),
      automatic: kind !== "private" && f.has("automatic"),
    });
  }
  const alert = message && (
    <p role="alert" className="error">
      {safe(message)}
    </p>
  );
  return (
    <section className="stack print-devices">
      <div className="line bill-wrap">
        <h2>{tr("Impresión directa")}</h2>
        <div className="club-actions">
          <button
            type="button"
            className="link"
            disabled={loading || busy}
            onClick={refresh}
          >
            <RefreshCw size={15} />
            {tr("Actualizar")}
          </button>
          {admin && (
            <button
              type="button"
              className="secondary"
              disabled={busy}
              onClick={() => {
                fail("");
                select("ticket");
                open(true);
              }}
            >
              <Printer size={16} />
              {tr("Añadir equipo")}
            </button>
          )}
        </div>
      </div>
      {error && (
        <p role="alert" className="error">
          {tr(error)}
        </p>
      )}
      {!adding && !removing && alert}
      {list && (
        <>
          {list.devices.length === 0 && (
            <p className="hint">
              {tr("Sin equipos vinculados en esta temporada.")}
            </p>
          )}
          <div className="device-grid">
            {list.devices.map((d) => (
              <section className="device-tile" key={d.id}>
                <div className="line bill-wrap">
                  <strong className="row">
                    {d.kind === "display" ? (
                      <Monitor size={18} />
                    ) : (
                      <Printer size={18} />
                    )}
                    {d.label}
                  </strong>
                  <Signal device={d} now={list.now} />
                </div>
                <span>
                  {tr(kinds[d.kind])}
                  {d.kind !== "display" ? " · " + d.width + " mm" : ""}
                </span>
                <small>
                  {sites[d.site] || d.site}
                  {d.zone ? " · " + d.zone : ""} ·{" "}
                  {tr(d.automatic ? "Automático" : "Manual")}
                </small>
                {!!d.seen && (
                  <small>
                    {tr("Último contacto")} · {when(d.seen)}
                  </small>
                )}
                {admin && (
                  <button
                    type="button"
                    disabled={busy}
                    className="link"
                    onClick={() => {
                      fail("");
                      revoke(d);
                    }}
                  >
                    <Unplug size={15} />
                    {tr("Desvincular")}
                  </button>
                )}
              </section>
            ))}
          </div>
          {!!list.devices.length && (
            <p className="hint">
              {tr(
                "El agente confirma el envío al dispositivo. Comprueba el papel antes de repetir una impresión.",
              )}
            </p>
          )}
          {list.jobs.length > 0 && (
            <details
              open={list.jobs.some((j) =>
                ["pending", "taken", "uncertain", "failed"].includes(j.state),
              )}
            >
              <summary>
                {tr("Cola de impresión")} · {list.jobs.length}
              </summary>
              {list.jobs.map((j) => (
                <div
                  className="line bill-wrap device-job"
                  key={j.device + j.id}
                >
                  <div>
                    <strong>
                      {tr(docs[j.document])}
                      {j.number ? " #" + j.number : ""} ·{" "}
                      {list.devices.find((d) => d.id === j.device)?.label}
                    </strong>
                    <small>
                      {when(j.created)} ·{" "}
                      {tr(j.automatic ? "Automático" : "Manual")}
                    </small>
                  </div>
                  <div className="club-actions">
                    <span
                      className={
                        j.state === "failed" || j.state === "uncertain"
                          ? "inv-low"
                          : ""
                      }
                    >
                      {tr(states[j.state])}
                    </span>
                    {j.state === "pending" && (admin || !j.automatic) && (
                      <button
                        type="button"
                        className="link"
                        disabled={busy}
                        onClick={() =>
                          void send({
                            action: "cancel",
                            device: j.device,
                            request: j.id,
                          })
                        }
                      >
                        {tr("Cancelar")}
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </details>
          )}
        </>
      )}
      {adding && (
        <Modal
          title={tr("Añadir equipo")}
          close={() => {
            if (!busy) {
              open(false);
              fail("");
            }
          }}
        >
          <form className="bill-form stack" onSubmit={register}>
            <label>
              {tr("Nombre del equipo")}
              <input
                name="label"
                required
                minLength={2}
                maxLength={70}
                autoComplete="off"
              />
            </label>
            <label>
              {tr("Uso del equipo")}
              <select
                value={kind}
                onChange={(e) => select(e.target.value as Kind)}
              >
                {(Object.keys(kinds) as Kind[]).map((k) => (
                  <option key={k} value={k}>
                    {tr(kinds[k])}
                  </option>
                ))}
              </select>
            </label>
            {pick(tr("Barra"), "site", sites)}
            {kind === "kitchen" && (
              <label>
                {tr("Zona de cocina")}
                <select required name="zone">
                  <option value="">
                    {tr("Elige una zona de los productos")}
                  </option>
                  {zones.map((z) => (
                    <option key={z}>{z}</option>
                  ))}
                </select>
              </label>
            )}
            {kind !== "display" &&
              pick(tr("Ancho"), "width", { "58": "58 mm", "80": "80 mm" })}
            {kind === "private" ? (
              <p className="note">
                {safe(
                  "Solo para impresoras de confianza. Los QR privados se envían manualmente desde caja.",
                )}
              </p>
            ) : (
              <label className="check">
                <input type="checkbox" name="automatic" />
                {safe("Enviar cada nueva venta de esta barra automáticamente")}
              </label>
            )}
            <p className="hint">
              {tr(
                "La credencial se descarga una vez. El agente local elige la conexión física.",
              )}
            </p>
            {alert}
            <button type="submit" className="primary full" disabled={busy}>
              {tr("Crear credencial")}
            </button>
          </form>
        </Modal>
      )}
      {credential && (
        <Modal
          title={tr("Credencial del equipo")}
          close={() => save(undefined)}
        >
          <div className="stack">
            <p className="note">
              {safe(
                "Guarda el archivo ahora y protégelo como una contraseña. Se oculta al cambiar de pestaña. Si lo pierdes, desvincula el equipo y vuelve a crearlo.",
              )}
            </p>
            <button
              type="button"
              className="primary full"
              onClick={() => {
                download(credential.blob, credential.name);
                save(undefined);
              }}
            >
              <Download size={16} />
              {tr("Descargar credencial")}
            </button>
          </div>
        </Modal>
      )}
      {removing && (
        <Modal
          title={tr("Desvincular")}
          close={() => {
            if (!busy) {
              revoke(undefined);
              fail("");
            }
          }}
        >
          <div className="stack">
            <strong>{removing.label}</strong>
            <p>
              {safe(
                "Se anulará la credencial y se cancelará la cola pendiente. El agente puede terminar un trabajo ya recogido.",
              )}
            </p>
            {alert}
            <button
              type="button"
              className="primary full"
              disabled={busy}
              onClick={() =>
                void send({ action: "revoke", device: removing.id })
              }
            >
              {tr("Desvincular")}
            </button>
          </div>
        </Modal>
      )}
    </section>
  );
}

type DirectProps = {
  panel: PanelProps;
  document: Doc;
  reference: string;
  site?: string;
  zone?: string;
  title: string;
};
export function DirectPrint(p: DirectProps) {
  const tr = useText();
  const [open, show] = useState(false);
  if (p.panel.archived || !p.panel.data.offline?.direct) return null;
  return (
    <>
      <button
        type="button"
        className="link"
        disabled={p.panel.busy}
        onClick={() => show(true)}
      >
        <Send size={15} />
        {tr("Enviar a equipo")}
      </button>
      {open && <PrintPicker {...p} close={() => show(false)} />}
    </>
  );
}

function PrintPicker(p: DirectProps & { close: () => void }) {
  const tr = useText(),
    safe = useText(true),
    path = pathFor(p.panel);
  const { list, loading, refresh, error } = useList(path);
  const [selected, select] = useState(""),
    [busy, lock] = useState(false),
    [message, fail] = useState(""),
    [sent, done] = useState(""),
    [request] = useState(id);
  const devices =
    list?.devices.filter((d) =>
      p.document !== "sale"
        ? d.kind === "private"
        : p.site === d.site &&
          (p.zone !== undefined
            ? d.kind === "kitchen" && d.zone === p.zone
            : d.kind === "ticket" || d.kind === "display"),
    ) || [];
  const output =
    devices.find((d) => d.id === selected) ||
    (devices.length === 1 ? devices[0] : undefined);
  const job = list?.jobs.find((j) => j.device === sent && j.id === request);
  useEffect(() => {
    if (
      !sent ||
      loading ||
      error ||
      !job ||
      !["pending", "taken"].includes(job.state)
    )
      return;
    const timer = setTimeout(() => {
      if (!document.hidden) refresh();
    }, 3500);
    return () => clearTimeout(timer);
  }, [sent, loading, list, error]);
  async function send() {
    if (!output || busy || sent) return;
    lock(true);
    fail("");
    try {
      await api(path, {
        action: "queue",
        document: p.document,
        reference: p.reference,
        device: output.id,
        request,
      });
      done(output.id);
      refresh();
    } catch (e) {
      fail((e as Error).message);
    } finally {
      lock(false);
    }
  }
  return (
    <Modal
      title={tr("Enviar a equipo")}
      close={() => {
        if (!busy) p.close();
      }}
    >
      <div className="stack">
        <strong>{p.title}</strong>
        {list &&
          !sent &&
          (devices.length ? (
            <label>
              {tr("Equipo de destino")}
              <select
                value={output?.id || ""}
                disabled={busy}
                onChange={(e) => select(e.target.value)}
              >
                <option value="">{tr("Selecciona un equipo")}</option>
                {devices.map((d) => (
                  <option value={d.id} key={d.id}>
                    {d.label} · {tr(kinds[d.kind])}
                  </option>
                ))}
              </select>
            </label>
          ) : (
            <p className="hint">
              {tr(
                "No hay una salida compatible. Revisa Terminales y red → Equipos.",
              )}
            </p>
          ))}
        {output && list && !sent && (
          <div className="line bill-wrap">
            <span>
              {p.panel.data.inventory?.sites[output.site] || output.site}
              {output.zone ? " · " + output.zone : ""}
            </span>
            <Signal device={output} now={list.now} />
          </div>
        )}
        {!sent && output && (
          <p className="hint">
            {safe(
              p.document === "sale"
                ? "El trabajo caduca en tres minutos. Evita duplicar una salida automática."
                : "El QR da acceso al saldo o a la entrada. Recoge el ticket en persona.",
            )}
          </p>
        )}
        {sent && (
          <div role="status" className="stack">
            <b className="row">
              {tr(job ? states[job.state] : "Solicitud registrada")}
            </b>
            <small>
              {safe(
                "El agente confirma el envío al dispositivo. Comprueba el papel antes de repetir una impresión.",
              )}
            </small>
          </div>
        )}
        {(message || error) && (
          <p role="alert" className="error">
            {safe(message || error)}
          </p>
        )}
        <div className="club-actions">
          <button
            type="button"
            className="link"
            onClick={refresh}
            disabled={loading || busy}
          >
            {tr("Actualizar")}
          </button>
          {sent ? (
            <button type="button" className="primary" onClick={p.close}>
              {tr("Cerrar")}
            </button>
          ) : (
            <button
              type="button"
              className="primary"
              onClick={send}
              disabled={!output || busy || loading || !!error}
            >
              {tr("Enviar")}
            </button>
          )}
        </div>
      </div>
    </Modal>
  );
}
