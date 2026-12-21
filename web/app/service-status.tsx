import { useState } from "react";
import {
  Activity,
  CircleAlert,
  CircleCheck,
  Clock3,
  Power,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { api, number, when } from "./model";

const tasks = {
  collections: [
    "Cobros y reservas",
    "Revisa domiciliaciones en espera, recargas y reservas por TPV cada minuto.",
  ],
  campaigns: [
    "Programación de avisos",
    "Prepara campañas pendientes cada 30 segundos.",
  ],
  retention: [
    "Plazos de conservación",
    "Retira documentos caducados y trabajos antiguos cada hora.",
  ],
  bank: [
    "Recepción de Norma 43",
    "Revisa las carpetas bancarias habilitadas cada minuto.",
  ],
  channels: [
    "Servicio de comunicaciones",
    "Registra las consultas autenticadas a la cola. Si pasan cinco minutos sin consultas, revisa fila-canales.timer.",
  ],
};
const taskStates = {
  ok: "Al día",
  waiting: "Sin actividad todavía",
  running: "En curso",
  failed: "Último ciclo con error",
  late: "Sin actividad reciente",
  off: "Desactivado",
};
type ActivityData = {
  last_start: number;
  last_end: number;
  last_success: number;
  runs: number;
  errors: number;
  consecutive: number;
};
export type Tasks = {
  at: number;
  rows: {
    task: keyof typeof tasks;
    state: keyof typeof taskStates;
    activity: ActivityData;
  }[];
};

export function ServerTasks({ snapshot }: { snapshot: Tasks }) {
  const alert = snapshot.rows.some(
    (row) => row.state === "late" || row.state === "failed",
  );
  return (
    <section className="card padding stack">
      <div className="line">
        <h2 className="row">
          <Activity size={18} />
          Tareas del servidor
        </h2>
        <small>{when(snapshot.at)}</small>
      </div>
      <p className="hint">
        Actividad desde el arranque. Un ciclo completado indica que el servidor
        atendió la tarea. La entrega de un aviso o un pago depende también del
        proveedor.
      </p>
      {alert && (
        <p className="note" role="status">
          Revisa el registro del servicio afectado y actualiza el panel para
          consultar el siguiente ciclo.
        </p>
      )}
      <div className="task-grid">
        {snapshot.rows.map(({ task, state, activity: a }) => {
          const Icon =
            state === "off"
              ? Power
              : state === "failed" || state === "late"
                ? CircleAlert
                : state === "ok"
                  ? CircleCheck
                  : Clock3;
          return (
            <article className="task-card" data-state={state} key={task}>
              <div className="row">
                <Icon size={17} aria-hidden />
                <strong>{tasks[task][0]}</strong>
              </div>
              <b>{taskStates[state]}</b>
              <small>{tasks[task][1]}</small>
              {state !== "off" && (
                <div>
                  <small>
                    {a.last_start
                      ? "Último inicio · " + when(a.last_start)
                      : "Sin inicio registrado"}
                  </small>
                  <small>
                    {a.last_success
                      ? "Último ciclo correcto · " + when(a.last_success)
                      : "Sin ciclos correctos"}
                  </small>
                  <small>
                    {number(a.runs)} ciclos · {number(a.errors)} errores
                    {a.consecutive > 0 &&
                      " · " + number(a.consecutive) + " seguidos"}
                  </small>
                </div>
              )}
            </article>
          );
        })}
      </div>
    </section>
  );
}

const services = {
  fees: [
    "TPV de cuotas",
    "Consulta los recibos en Cobros y banco y contrasta los cargos pendientes en el comercio.",
  ],
  topups: [
    "Recargas por TPV",
    "Revisa las recargas con incidencias o con más de 24 horas en espera antes de añadir puntos.",
  ],
  orders: [
    "Pedidos por TPV",
    "En Caja y tickets, comprueba los pedidos en revisión o con el plazo vencido. Consulta el datáfono antes de repetir un cobro.",
  ],
  bank: [
    "Carpetas Norma 43",
    "Comprueba los permisos y la última lectura en Cobros y banco. Se señalan las carpetas con errores o sin lectura durante cinco minutos.",
  ],
  statements: [
    "Extractos bancarios",
    "Consulta los extractos con incidencias registrados en las últimas 24 horas. Revisa la cuenta antes de presentar un fichero nuevo.",
  ],
  printing: [
    "Impresoras y visores",
    "Consulta las últimas 24 horas en Terminales y red. Comprueba los trabajos fallidos, vencidos o sin respuesta antes de reimprimir.",
  ],
  offline: [
    "Canjes sin conexión",
    "En Terminales y red, revisa las reservas abiertas y los conflictos recibidos. Las ventas que sigan solo en un dispositivo no aparecen aquí.",
  ],
  messages: [
    "Envíos de campañas",
    "En Comunicaciones, revisa las entregas pendientes y en revisión. Comprueba el proveedor antes de repetir un envío.",
  ],
  push: [
    "Avisos web",
    "Se incluyen avisos pendientes, avisos fuera de plazo y fallos de las últimas 24 horas. Revisa el canal Web Push.",
  ],
  apple: [
    "Apple Wallet",
    "Consulta las actualizaciones pendientes o en revisión de los dispositivos registrados en Apple Wallet.",
  ],
  google: [
    "Google Wallet",
    "Consulta las actualizaciones de pases pendientes o en revisión en Google Wallet.",
  ],
  sessions: [
    "Sesiones sin actualizar",
    "Las sesiones activas que confirmaron una versión anterior se actualizan al volver a cargar la temporada.",
  ],
};
const channels = {
  mobile: "Pedidos desde el móvil",
  bar: "QR de pago en la barra",
  reader: "Datáfono",
  members: "Recargas de socios",
  guests: "Recargas de invitados",
};
export type Overview = {
  at: number;
  year: number;
  merchant:
    | ({ provider: "stripe" | "redsys" | "sandbox" } & Record<
        keyof typeof channels,
        boolean
      >)
    | null;
  rows: { service: keyof typeof services; pending: number; review: number }[];
};

export function ServiceStatus({ snapshot }: { snapshot: Overview }) {
  const tr = useText(true);
  const [filter, choose] = useState(false);
  const flags = snapshot.merchant;
  const enabled = (
    Object.keys(channels) as Array<keyof typeof channels>
  ).filter((key) => flags?.[key]);
  const rows = snapshot.rows
    .filter((s) => !filter || s.review || s.pending)
    .sort((a, b) => b.review - a.review || b.pending - a.pending);
  const attention = snapshot.rows.filter((s) => s.review > 0).length;
  return (
    <div className="stack services-view">
      <div className="line">
        <strong>
          {tr("Temporada")} {snapshot.year}
        </strong>
        <small>
          {tr("Consulta")} · {when(snapshot.at)}
        </small>
      </div>
      <div className="note">
        <strong className="row">
          <ShieldCheck size={17} />
          {tr("Permisos de cobro guardados")}
        </strong>
        {flags ? (
          <p>
            {flags.provider === "stripe"
              ? "Stripe"
              : flags.provider === "redsys"
                ? "Redsys"
                : tr("Simulador local")}{" "}
            ·{" "}
            {[tr("Cuotas"), ...enabled.map((k) => tr(channels[k]))].join(" · ")}
          </p>
        ) : (
          <p>{tr("Sin comercio activado")}</p>
        )}
        <small>
          {tr("Estos permisos no comprueban la conexión con el proveedor.")}
        </small>
      </div>
      <div className="line">
        <strong>
          {tr("Servicios por revisar")} · {attention}
        </strong>
        <label className="check">
          <input
            type="checkbox"
            checked={filter}
            onChange={(e) => choose(e.target.checked)}
          />
          {tr("Solo con actividad")}
        </label>
      </div>
      <div className="queue-list">
        {rows.map(({ service, pending, review }) => {
          const [title, hint] = services[service];
          const Icon = review ? CircleAlert : pending ? Clock3 : CircleCheck;
          return (
            <details key={service}>
              <summary>
                <span className="row">
                  <Icon size={16} aria-hidden />
                  {tr(title)}
                </span>
                <span className="queue-counts">
                  {!!review && (
                    <strong className="queue-concern">
                      {tr("Revisar")} · {number(review)}
                    </strong>
                  )}
                  {!!pending && (
                    <small>
                      {tr("Pendientes")} · {number(pending)}
                    </small>
                  )}
                  {!pending && !review && <small>{tr("Sin pendientes")}</small>}
                </span>
              </summary>
              <p className="hint">{tr(hint)}</p>
            </details>
          );
        })}
        {!rows.length && <p className="hint">{tr("Sin pendientes")}</p>}
      </div>
      <small>
        {tr(
          "Solo se muestran recuentos del servidor. Una cola vacía también puede indicar que el servicio está desactivado.",
        )}
      </small>
    </div>
  );
}

export function LocalServices({ org }: { org: string }) {
  const tr = useText(true);
  const [report, set] = useState<Overview>();
  const [error, warn] = useState("");
  const [busy, wait] = useState(false);
  async function load() {
    wait(true);
    warn("");
    try {
      set(
        await api<Overview>("/api/platform/support/" + org, {
          action: "overview",
        }),
      );
    } catch (e) {
      set(undefined);
      warn(tr((e as Error).message));
    } finally {
      wait(false);
    }
  }
  return (
    <div>
      <button className="secondary" disabled={busy} onClick={load}>
        <Activity size={16} />
        {tr("Estado de servicios")}
      </button>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {report && (
        <Modal
          title={tr("Estado de servicios")}
          close={() => {
            if (!busy) set(undefined);
          }}
        >
          <div className="stack">
            <ServiceStatus snapshot={report} />
            <button
              type="button"
              className="secondary"
              disabled={busy}
              onClick={load}
            >
              <RefreshCw size={16} />
              {tr("Actualizar")}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
