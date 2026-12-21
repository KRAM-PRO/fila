import { useText, translateLabels } from "./language";
import { FormEvent, useState } from "react";
import { CalendarClock, Clock, Download } from "lucide-react";
import { when } from "./model";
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
const baseRoles: Record<string, string> = {
  cajero: "Caja",
  camarero: "Barra",
  cocina: "Cocina",
  acceso: "Control de acceso",
};
const titles = {
  create: "Nuevo turno",
  availability: "Indicar disponibilidad",
  cancel: "Anular turno",
  limit: "Permisos por horario",
};
const local = (t: number) =>
  new Date(t * 1000 - new Date(t * 1000).getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
const hours = (s: number) =>
  Math.floor(s / 3600) + " h " + Math.floor((s % 3600) / 60) + " min";
export function ShiftsPanel(props: PanelProps) {
  const tr = useText();
  const roles = translateLabels(tr, baseRoles);

  const {
    data: {
      shifts: s,
      rights: { admin },
    },
    busy,
    archived,
  } = props;
  const { tab, show, mode, key, button, modal, notice, send } = usePanel(
    props,
    "shifts",
    titles,
  );
  const [day, filter] = useState(""),
    [mine, only] = useState(false);
  const people = names(s.people),
    events = names(s.events),
    now = s.stamp;
  const filtered = s.duties.filter(
    (d) =>
      (!mine || d.assignee === s.me || d.candidate === s.me) &&
      (!day ||
        (local(d.begins).slice(0, 10) <= day &&
          local(d.ends).slice(0, 10) >= day)),
  );
  const stats = s.people.map(([uid, name]) => {
    const shifts = s.duties.filter((d) => d.assignee === uid && !d.cancelled);
    return [
      name,
      shifts.length,
      hours(shifts.reduce((v, d) => v + d.ends - d.begins, 0)),
      hours(
        shifts.reduce((v, d) => v + (d.stopped ? d.stopped - d.started : 0), 0),
      ),
    ] as const;
  });
  function save(e: FormEvent<HTMLFormElement>) {
    const { v } = fields(e),
      role = v("role"),
      uid = v("uid"),
      action = mode;
    const period = {
      begins: Date.parse(v("begins")) / 1000,
      ends: Date.parse(v("ends")) / 1000,
    };
    if (mode === "create")
      send({
        action,
        ...period,
        role,
        uid,
        site: v("site"),
        meeting: v("meeting"),
      });
    if (mode === "availability")
      send({ action, ...period, available: v("value") === "yes" });
    if (mode === "cancel") send({ action, id: key });
    if (mode === "limit")
      send({ action, uid, role, limited: v("limited") === "yes" });
  }
  function act(action: string, id: string, label: string, enter?: boolean) {
    return (
      !archived && (
        <button
          className={action === "clock" ? "primary" : "secondary"}
          disabled={busy}
          onClick={() => send({ action, id, enter })}
        >
          {label}
        </button>
      )
    );
  }
  const soon = s.duties.find(
    (d) => !d.cancelled && !d.stopped && d.assignee === s.me && d.ends > now,
  );
  return (
    <div className="billing ops stack">
      {notice}
      {soon && (
        <div className="note row">
          <Clock size={18} />
          {soon.begins <= now ? tr("En turno") : tr("Próximo turno")} ·{" "}
          {roles[soon.duty_role]} · {when(soon.begins)} – {when(soon.ends)}
        </div>
      )}
      <section className="card">
        {tabs(
          [
            "Calendario",
            "Disponibilidad",
            "Horas",
            ...(admin ? ["Permisos"] : []),
          ],
          tab,
          show,
        )}
        <div className="padding stack">
          {tab === 0 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Turnos del equipo")}</h2>
                {admin && button("create", "", "Nuevo turno", "primary")}
              </div>
              <div className="club-actions">
                <input
                  className="ops-select"
                  aria-label={tr("Día")}
                  type="date"
                  value={day}
                  onChange={(e) => filter(e.target.value)}
                />
                {day && (
                  <button className="link" onClick={() => filter("")}>
                    {tr("Todas las fechas")}
                  </button>
                )}
                <label className="check">
                  <input
                    type="checkbox"
                    checked={mine}
                    onChange={(e) => only(e.target.checked)}
                  />
                  {tr("Solo mis turnos")}
                </label>
              </div>
              {!filtered.length && (
                <p className="empty">
                  {tr("No hay turnos para esta selección.")}
                </p>
              )}
              {filtered.map((d) => {
                const me = d.assignee === s.me,
                  applied = d.candidate === s.me,
                  live = d.begins <= now && now < d.ends,
                  open = !d.cancelled && !d.started && d.ends > now;
                return (
                  <article className="bill-record stack" key={d.id}>
                    <div className="line bill-wrap">
                      <strong>
                        {roles[d.duty_role]} ·{" "}
                        {d.site ? s.sites[d.site] : tr("Todas las ubicaciones")}
                      </strong>
                      <b>
                        {d.cancelled
                          ? tr("Anulado")
                          : d.stopped
                            ? tr("Finalizado")
                            : d.started
                              ? tr("Fichado")
                              : d.ends <= now
                                ? tr("Pasado")
                                : d.offered
                                  ? tr("Busca relevo")
                                  : me
                                    ? tr("Mi turno")
                                    : d.assignee
                                      ? tr("Asignado")
                                      : tr("Vacante")}
                      </b>
                    </div>
                    <div className="row">
                      <CalendarClock size={17} />
                      {when(d.begins)} – {when(d.ends)}
                    </div>
                    {d.meeting && (
                      <span>{events[d.meeting] || "Evento cancelado"}</span>
                    )}
                    {admin && !!d.assignee && (
                      <span>{people[d.assignee] || "Baja del equipo"}</span>
                    )}
                    {d.candidate && open && (
                      <p className="hint">
                        {admin
                          ? people[d.candidate]
                          : applied
                            ? tr("Tu solicitud")
                            : tr("Otra solicitud")}{" "}
                        {tr("· Pendiente de aprobación")}
                      </p>
                    )}
                    {!!d.started && (
                      <small>
                        {tr("Entrada")} {when(d.started)} ·{" "}
                        {d.stopped
                          ? "Salida " + when(d.stopped)
                          : tr("Salida pendiente")}
                      </small>
                    )}
                    <div className="club-actions">
                      {open &&
                        me &&
                        live &&
                        act("clock", d.id, "Fichar entrada", true)}
                      {!!d.started &&
                        !d.stopped &&
                        (me || admin) &&
                        act("clock", d.id, "Fichar salida", false)}
                      {open &&
                        me &&
                        act(
                          "offer",
                          d.id,
                          d.offered ? "Retirar oferta" : "Pedir relevo",
                        )}
                      {open &&
                        !me &&
                        (!d.assignee || !!d.offered) &&
                        !d.candidate &&
                        act("apply", d.id, "Apuntarme")}
                      {open &&
                        applied &&
                        act("withdraw", d.id, "Retirar solicitud")}
                      {open && admin && !!d.candidate && (
                        <>
                          {act("approve", d.id, "Aprobar")}
                          {act("reject", d.id, "Rechazar")}
                        </>
                      )}
                      {open &&
                        admin &&
                        button("cancel", d.id, "Anular", "link")}
                    </div>
                  </article>
                );
              })}
            </>
          )}
          {tab === 1 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Disponibilidad")}</h2>
                {button("availability", "", "Añadir horario", "primary")}
              </div>
              <p className="hint">
                {tr(
                  "Los periodos no disponibles impiden asignar un turno que coincida con ellos.",
                )}
              </p>
              {s.availability.map(([id, uid, a, b, ok]) => (
                <div key={id} className="bill-record">
                  <div>
                    <strong>
                      {people[uid]} ·{" "}
                      {ok ? tr("Disponible") : tr("No disponible")}
                    </strong>
                    <small>
                      {when(a)} – {when(b)}
                    </small>
                  </div>
                  {uid === s.me && act("remove_availability", id, "Quitar")}
                </div>
              ))}
            </>
          )}
          {tab === 2 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Horas por persona")}</h2>
                <button
                  className="secondary"
                  onClick={() =>
                    download(
                      new Blob(
                        [
                          "\ufeff" +
                            [
                              ["Persona", "Turnos", "Previstas", "Fichadas"],
                              ...stats,
                            ]
                              .map((r) =>
                                r
                                  .map(
                                    (v) =>
                                      '"' +
                                      String(v)
                                        .replace(/^([=+@-])/, "'$1")
                                        .replaceAll('"', '""') +
                                      '"',
                                  )
                                  .join(";"),
                              )
                              .join("\r\n"),
                        ],
                        { type: "text/csv" },
                      ),
                      "horas.csv",
                    )
                  }
                >
                  <Download size={17} />
                  CSV
                </button>
              </div>
              <p className="hint">
                {tr(
                  "Solo se suman los fichajes con entrada y salida registradas.",
                )}
              </p>
              {stats.map(([name, count, scheduled, actual], i) => (
                <div className="bill-record" key={i}>
                  <div>
                    <strong>
                      {name} · {count} {tr("turnos")}
                    </strong>
                    <small>
                      {tr("Previstas ·")} {scheduled}
                    </small>
                  </div>
                  <b>{actual}</b>
                </div>
              ))}
            </>
          )}
          {tab === 3 && admin && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Solo en turno")}</h2>
                {button("limit", "", "Configurar")}
              </div>
              <p className="hint">
                {tr(
                  "Limita una función permanente al horario aprobado. Se conserva el acceso de administración. Una asignación también concede esa función temporalmente a quien no la tuviera.",
                )}
              </p>
              {s.limits.map(([uid, r]) => (
                <div className="bill-record" key={uid + r}>
                  <strong>{people[uid]}</strong>
                  <b>{roles[r]}</b>
                </div>
              ))}
            </>
          )}
        </div>
      </section>
      {modal(
        save,
        <>
          {(mode === "create" || mode === "limit") && (
            <>
              {pick(tr("Función"), "role", roles)}
              {pick(
                tr("Persona"),
                "uid",
                mode === "create"
                  ? { "": "Vacante · inscripción voluntaria", ...people }
                  : people,
              )}
            </>
          )}
          {(mode === "create" || mode === "availability") && (
            <>
              {input(
                tr("Desde"),
                "begins",
                local(Math.ceil(now / 3600) * 3600),
                "datetime-local",
              )}
              {input(
                tr("Hasta"),
                "ends",
                local(Math.ceil(now / 3600) * 3600 + 7200),
                "datetime-local",
              )}
            </>
          )}
          {mode === "create" && (
            <>
              {pick(tr("Barra o caja"), "site", {
                "": "Todas las ubicaciones",
                ...s.sites,
              })}
              {pick(tr("Evento"), "meeting", { "": "Sin evento", ...events })}
            </>
          )}
          {mode === "limit" &&
            pick(tr("Acceso"), "limited", {
              yes: "Solo en turnos aprobados",
              no: "Según el rol habitual",
            })}
          {mode === "availability" &&
            pick(tr("Estado"), "value", {
              yes: "Disponible",
              no: "No disponible",
            })}
          {mode === "cancel" && (
            <p>
              {tr("Al anular el turno se retiran sus permisos temporales.")}
            </p>
          )}
        </>,
      )}
    </div>
  );
}
