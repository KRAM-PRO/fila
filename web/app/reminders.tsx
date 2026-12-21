import { useState, type FormEvent } from "react";
import {
  CalendarClock,
  CalendarCheck,
  Coins,
  Clock,
  BellOff,
  BellRing,
} from "lucide-react";
import { useText } from "./language";
import { when } from "./model";
import { Modal } from "./common";
import type { PanelProps } from "./operations";
import type { ReminderKind, ReminderRule } from "./messages-model";

const kinds = ["instalment", "overdue", "expiry", "shift"] as const;
const types = {
  instalment: {
    title: "Vencimiento de cuota",
    icon: CalendarCheck,
    days: 7,
    unit: "Días antes del vencimiento",
    hint: "El titular adulto recibe un aviso por el siguiente plazo que quede sin cubrir. Se descuentan los pagos en trámite.",
  },
  overdue: {
    title: "Plazo pendiente",
    icon: CalendarClock,
    days: 2,
    unit: "Días después del vencimiento",
    hint: "Si el plazo sigue pendiente, se avisa al titular adulto. Al final de la cuota también se respetan los días de gracia.",
  },
  expiry: {
    title: "Caducidad de puntos",
    icon: Coins,
    days: 7,
    unit: "Días antes de caducar",
    hint: "Se agrupan por fecha los puntos de cuota, compras y promociones que todavía se pueden gastar.",
  },
  shift: {
    title: "Próximo turno",
    icon: Clock,
    days: 24,
    unit: "Horas antes del turno",
    hint: "Se avisa a quien tenga asignado cada turno. Los turnos cancelados o ya iniciados quedan fuera.",
  },
};
const routes = {
  inbox: "Buzón interno",
  web: "Aviso del navegador",
  email: "Correo electrónico",
} as const;
type Route = keyof typeof routes;
const names = Object.keys(routes) as Route[];
type Preview = {
  people: number;
  events: number;
  routes: Partial<Record<Route, number>>;
};

export function ReminderChoices({ muted }: { muted: ReminderKind[] }) {
  const tr = useText(true);
  return (
    <>
      <p>
        {tr(
          "Marca los recordatorios que quieres silenciar en esta cábila. Puedes volver a recibirlos desmarcando la casilla.",
        )}
      </p>
      {kinds.map((k) => (
        <label key={k} className="check">
          <input
            name="muted"
            type="checkbox"
            value={k}
            defaultChecked={muted.includes(k)}
          />
          {tr(types[k].title)}
        </label>
      ))}
      <small>
        {tr(
          "El cambio se aplica a todas las temporadas. Los comunicados que redacte la cábila mantienen tus preferencias de canal.",
        )}
      </small>
    </>
  );
}

export function Reminders(props: PanelProps & { refresh: () => void }) {
  const {
    data: { messages: s },
    archived,
    busy,
  } = props;
  const tr = useText(true);
  const [selected, select] = useState<ReminderKind>();
  const [done, saved] = useState("");
  const rule = (k: ReminderKind) =>
    s.reminders?.rules.find((r) => r.kind === k);
  return (
    <>
      <div className="stack">
        <div className="line bill-wrap">
          <h2>
            {tr("Recordatorios por temporada")} · {props.data.season.yr}
          </h2>
          <button
            type="button"
            className="link"
            onClick={props.refresh}
            disabled={busy || !!selected}
          >
            {tr("Actualizar")}
          </button>
        </div>
        <p className="hint">
          {tr(
            "Cada aviso se genera una sola vez por persona y fecha o turno. Filà revisa las reglas activas cada cinco minutos y respeta los canales de cada cuenta.",
          )}
        </p>
        {done && (
          <p role="status" className="note">
            {tr(done)}
          </p>
        )}
        <div className="reminder-grid">
          {kinds.map((k) => {
            const v = types[k],
              Icon = v.icon,
              r = rule(k);
            const stats = s.reminders?.stats.find((row) => row[0] === k);
            const enabled = !!r?.enabled;
            return (
              <article className="reminder-card" key={k}>
                <div className="line">
                  <span className="reminder-icon">
                    <Icon size={20} aria-hidden />
                  </span>
                  <span className={"reminder-state" + (enabled ? " on" : "")}>
                    {enabled ? <BellRing size={14} /> : <BellOff size={14} />}
                    {tr(enabled ? "Activado" : "Desactivado")}
                  </span>
                </div>
                <h3>{tr(v.title)}</h3>
                <p>{tr(v.hint)}</p>
                <div className="reminder-rule">
                  <strong>
                    {tr(v.unit)} · {r?.lead ?? v.days}
                  </strong>
                  <small>
                    {r
                      ? r.channels
                          .split(",")
                          .map((key) => tr(routes[key as Route]))
                          .join(" · ")
                      : tr("Sin configurar")}
                  </small>
                  {enabled && r?.sender && r.sender !== s.sender && (
                    <p className="error">
                      {tr("Revisa el remitente antes de reanudar los correos.")}
                    </p>
                  )}
                </div>
                <div>
                  <small>
                    {tr("Avisos generados")} · {stats?.[1] ?? 0} ·{" "}
                    {tr("Cuentas")} · {stats?.[2] ?? 0}
                  </small>
                  {!!stats && (
                    <small>
                      {tr("Último aviso")} · {when(stats[3])}
                    </small>
                  )}
                  {enabled && (
                    <small>
                      {r?.last_run
                        ? tr("Última revisión") + " · " + when(r.last_run)
                        : tr("Primera revisión pendiente")}
                    </small>
                  )}
                </div>
                {!archived && (
                  <button
                    className="secondary"
                    disabled={busy}
                    onClick={() => {
                      saved("");
                      select(k);
                    }}
                  >
                    {tr(
                      enabled
                        ? "Editar o desactivar"
                        : "Configurar recordatorio",
                    )}
                  </button>
                )}
              </article>
            );
          })}
        </div>
        <small>
          {tr(
            "En Comunicados puedes consultar las lecturas y el resultado por canal. Las fechas de los recordatorios se calculan en UTC.",
          )}
        </small>
      </div>
      {selected && (
        <EditReminder
          key={selected}
          {...props}
          kind={selected}
          rule={rule(selected)}
          close={(msg) => {
            select(undefined);
            if (msg) saved(msg);
          }}
        />
      )}
    </>
  );
}

function EditReminder({
  kind,
  rule,
  close,
  busy,
  data,
  submit,
}: PanelProps & {
  kind: ReminderKind;
  rule?: ReminderRule;
  close: (msg?: string) => void;
}) {
  const tr = useText(true);
  const spec = types[kind];
  const sender = data.messages.sender;
  const [lead, changeLead] = useState(String(rule?.lead ?? spec.days));
  const [chosen, set] = useState<string[]>(
    rule?.channels.split(",") ?? ["inbox"],
  );
  const [preview, review] = useState<Preview>();
  const [stop, pause] = useState(false);
  const [error, warn] = useState("");
  const email = chosen.includes("email");
  const changed = () => {
    review(undefined);
    warn("");
  };
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (busy) return;
    warn("");
    const settings = stop
      ? {
          kind,
          lead: rule!.lead,
          channels: rule!.channels.split(","),
          enabled: false,
        }
      : {
          kind,
          lead: Number(lead),
          channels: chosen,
          sender: email ? sender : "",
          enabled: true,
        };
    try {
      if (!stop && !preview) {
        review(
          (await submit("messages", {
            action: "preview_reminders",
            settings,
          })) as Preview,
        );
        return;
      }
      await submit("messages", {
        action: "reminders",
        settings,
        confirmed: true,
      });
      close(stop ? "Recordatorio desactivado" : "Recordatorio guardado");
    } catch (error) {
      warn((error as Error).message);
    }
  }
  return (
    <Modal
      title={tr(spec.title)}
      close={() => {
        if (!busy) close();
      }}
    >
      <form className="bill-form stack" onSubmit={save}>
        <p className="hint">{tr(spec.hint)}</p>
        {error && (
          <p role="alert" className="error">
            {tr(error)}
          </p>
        )}
        {stop ? (
          <p className="note">
            {tr(
              "Se retirarán los avisos pendientes y los que aún no se han leído. Los ya enviados al proveedor no se pueden recuperar.",
            )}
          </p>
        ) : (
          <>
            <label>
              {tr(spec.unit)}
              <input
                required
                type="number"
                min={1}
                max={kind === "shift" ? 72 : 30}
                step={1}
                value={lead}
                disabled={busy}
                onChange={(e) => {
                  changed();
                  changeLead(e.target.value);
                }}
              />
            </label>
            <fieldset className="stack" disabled={busy}>
              <legend>{tr("Canales")}</legend>
              {names.map((name) => (
                <label key={name} className="check">
                  <input
                    type="checkbox"
                    checked={chosen.includes(name)}
                    disabled={name === "email" && !sender && !email}
                    onChange={(e) => {
                      changed();
                      set(
                        e.target.checked
                          ? [...chosen, name]
                          : chosen.filter((k) => k !== name),
                      );
                    }}
                  />
                  {tr(routes[name])}
                  {name === "email" ? " · Resend" : ""}
                </label>
              ))}
              {email && (
                <small>
                  {sender
                    ? tr("Remitente") + " · " + sender
                    : tr("Revisa el remitente antes de reanudar los correos.")}
                </small>
              )}
            </fieldset>
            <small>
              {tr(
                "Los menores solo pueden recibir avisos en el buzón. Cada cuenta puede silenciar tipos de recordatorio en Preferencias.",
              )}
            </small>
            {preview && (
              <div role="status" className="note reminder-preview">
                <strong>
                  {tr("Destinatarios ahora")} · {preview.people}
                </strong>
                <p>
                  {tr("Avisos previstos")} · {preview.events}
                </p>
                {names
                  .filter((k) => chosen.includes(k))
                  .map((k) => (
                    <p key={k}>
                      {tr(routes[k])} · {preview.routes[k] ?? 0}
                    </p>
                  ))}
                <small>
                  {tr(
                    "Estimación actual sin enviar mensajes. Las altas, los pagos y los cambios de turno pueden modificarla.",
                  )}
                </small>
              </div>
            )}
          </>
        )}
        {(stop || preview) && (
          <label className="check" key={stop ? "stop" : "start"}>
            <input type="checkbox" required disabled={busy} />
            {tr(
              stop
                ? "Confirmo que quiero desactivar este recordatorio."
                : email
                  ? "Autorizo estos avisos recurrentes y los costes de correo de mi proveedor."
                  : "Autorizo estos avisos recurrentes durante la temporada.",
            )}
          </label>
        )}
        <button
          className="primary"
          disabled={busy || (!stop && (!chosen.length || (email && !sender)))}
        >
          {tr(
            busy
              ? "Guardando…"
              : stop
                ? "Desactivar recordatorio"
                : preview
                  ? "Guardar y activar"
                  : "Calcular destinatarios",
          )}
        </button>
        {!!rule?.enabled && (
          <button
            type="button"
            className="link"
            disabled={busy}
            onClick={() => {
              changed();
              pause(!stop);
            }}
          >
            {tr(stop ? "Volver" : "Desactivar recordatorio")}
          </button>
        )}
      </form>
    </Modal>
  );
}
