import { useText } from "./language";
import { useState, FormEvent } from "react";
import {
  Download,
  CalendarDays,
  CalendarPlus,
  Clock3,
  ArrowRight,
  Plus,
  Users,
  Check,
  PenLine,
  MapPin,
  CalendarCheck2,
  ArrowUpRight,
  ArrowDownRight,
} from "lucide-react";
import {
  ClubProps,
  Term,
  Meeting,
  Member,
  number,
  money,
  labelYear,
  yearBook,
  seasonsCsv,
  code,
} from "./model";
import { Modal, Avatar, SearchBox, matches } from "./common";
import { download } from "./operations";
import { Scene } from "./scene";
const day = (s: string) =>
  new Date(s.slice(0, 10) + "T12:00").toLocaleDateString("es-ES", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
function hours(m: Meeting) {
  return (
    m.begins.slice(11) +
    " – " +
    (m.begins.slice(0, 10) === m.finishes.slice(0, 10)
      ? ""
      : day(m.finishes) + " · ") +
    m.finishes.slice(11)
  );
}
function following(s: string) {
  const d = new Date(s + "T00:00Z");
  d.setUTCDate(d.getUTCDate() + 1);
  return d.toISOString().slice(0, 10);
}
function Comparison({ term, terms }: { term: Term; terms: Term[] }) {
  const tr = useText();

  const [yr, choose] = useState(terms[0]?.yr);
  const [book, selectBook] = useState(false);
  const other = terms.find((t) => t.yr === yr) ?? terms[0];
  const currentBook = yearBook(term),
    oldBook = other ? yearBook(other) : null;
  const exportHistory = () => {
    const history = [term, ...terms].sort((a, b) => b.yr - a.yr);
    download(
      new Blob([seasonsCsv(history)], { type: "text/csv;charset=utf-8" }),
      "temporadas-" + term.yr + ".csv",
    );
  };
  const stats = [
    ["members", "Socios activos"],
    ["families", "Cuotas"],
    ["paid", "Cobrado"],
    ["consumed", "Consumo (pt)"],
  ] as const;
  return (
    <section className="card padding season-compare">
      <div className="line">
        <h2>{other ? tr("Comparativa") : tr("Cifras de la temporada")}</h2>
        {other && (
          <select
            aria-label={tr("Comparar con")}
            value={other.yr}
            onChange={(e) => choose(+e.target.value)}
          >
            {terms.map((t) => (
              <option key={t.yr} value={t.yr}>
                {labelYear(t.yr)}
              </option>
            ))}
          </select>
        )}
      </div>
      <div className="line season-switch">
        <div role="group" aria-label={tr("Indicadores")}>
          <button aria-pressed={!book} onClick={() => selectBook(false)}>
            {tr("Actividad")}
          </button>
          <button aria-pressed={book} onClick={() => selectBook(true)}>
            {tr("Tesorería")}
          </button>
        </div>
        <button
          className="link"
          aria-label={tr("Descargar histórico de temporadas en CSV")}
          title={tr("Descargar todas las temporadas en CSV")}
          onClick={exportHistory}
        >
          <Download size={15} />
          CSV
        </button>
      </div>
      {book ? (
        <>
          <div className="year-book">
            <div className="year-row year-titles">
              <span>{tr("Diario")}</span>
              <span>{labelYear(term.yr)}</span>
              {other && <span>{labelYear(other.yr)}</span>}
            </div>
            {(
              [
                ["income", "Ingresos"],
                ["expenses", "Gastos"],
                ["result", "Resultado"],
              ] as const
            ).map(([k, label]) => {
              const diff =
                currentBook && oldBook ? currentBook[k] - oldBook[k] : null;
              return (
                <div key={k} className="year-row">
                  <span>{label}</span>
                  <strong>
                    {currentBook ? money(currentBook[k]) : "—"}
                    {diff !== null && (
                      <small>
                        {diff === 0
                          ? tr("Sin cambios")
                          : (diff > 0 ? "+" : "") + money(diff)}
                      </small>
                    )}
                  </strong>
                  {other && <span>{oldBook ? money(oldBook[k]) : "—"}</span>}
                </div>
              );
            })}
          </div>
          <div className="hint">
            {!currentBook || (other && !oldBook)
              ? tr("La raya indica que ese diario no tiene asientos. ")
              : null}
            {tr(
              "Solo se incluyen asientos registrados. Los movimientos pendientes de integrar se consultan en Tesorería.",
            )}
          </div>
        </>
      ) : (
        <>
          <div className="season-cols">
            {stats.map(([k, label]) => {
              const format = k === "paid" ? money : number;
              const diff = term[k] - (other?.[k] || 0);
              return (
                <div key={k}>
                  <small>{label}</small>
                  <strong>{format(term[k])}</strong>
                  {other && (
                    <small
                      className={
                        diff > 0 ? "gain" : diff < 0 ? "season-loss" : ""
                      }
                    >
                      {diff > 0 ? (
                        <ArrowUpRight size={14} />
                      ) : diff < 0 ? (
                        <ArrowDownRight size={14} />
                      ) : null}
                      {diff === 0
                        ? tr("Sin cambios")
                        : (diff > 0 ? "+" : "") + format(diff)}
                    </small>
                  )}
                </div>
              );
            })}
          </div>
          {other && (
            <div className="hint">
              {tr("En")} {labelYear(other.yr)} · {other.members}{" "}
              {tr("socios ·")} {other.families} {tr("cuotas ·")}{" "}
              {money(other.paid)} · {number(other.consumed)} pt
            </div>
          )}
        </>
      )}
    </section>
  );
}
type Dialog = "dates" | "next" | "activate" | "event" | "cancel" | "places";
function EventForm({
  meeting,
  term,
  busy,
  submit,
}: {
  meeting?: Meeting;
  term: Term;
  busy: boolean;
  submit: (v: object, msg: string) => void;
}) {
  const tr = useText();

  const today = new Date(),
    date = new Date(today.getTime() - today.getTimezoneOffset() * 60000)
      .toISOString()
      .slice(0, 10);
  const suggested =
    date >= term.begins && date <= term.finishes ? date : term.begins;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        submit(
          {
            action: "event",
            event: {
              id: meeting?.id,
              title: f.get("title"),
              place: f.get("place"),
              begins: f.get("begins"),
              finishes: f.get("finishes"),
              capacity: Number(f.get("capacity")),
            },
          },
          meeting ? "Evento actualizado" : "Evento creado",
        );
      }}
    >
      <label>
        {tr("Nombre del evento")}
        <input
          name="title"
          defaultValue={meeting?.title}
          placeholder={tr("Cena de gala")}
          minLength={2}
          maxLength={90}
          required
        />
      </label>
      <label>
        {tr("Lugar")}
        <input
          name="place"
          defaultValue={meeting?.place}
          maxLength={120}
          placeholder={tr("Sede de la cábila")}
        />
      </label>
      <label>
        {tr("Inicio")}
        <input
          name="begins"
          required
          type="datetime-local"
          min={term.begins + "T00:00"}
          max={term.finishes + "T23:59"}
          defaultValue={meeting?.begins || suggested + "T18:00"}
        />
      </label>
      <label>
        {tr("Fin")}
        <input
          name="finishes"
          required
          type="datetime-local"
          min={term.begins + "T00:00"}
          max={term.finishes + "T23:59"}
          defaultValue={meeting?.finishes || suggested + "T21:00"}
        />
      </label>
      <label>
        {tr("Aforo")}
        <input
          name="capacity"
          type="number"
          min={0}
          max={1000000}
          defaultValue={meeting?.capacity ?? 0}
          required
        />
        <small>
          {tr("Introduce 0 para admitir reservas sin límite de plazas.")}
        </small>
      </label>
      <button className="primary" disabled={busy}>
        {tr("Guardar evento")}
      </button>
    </form>
  );
}
function Places({
  m,
  members,
  admin,
  own,
  readOnly,
  busy,
  save,
}: {
  m: Meeting;
  members: Member[];
  admin: boolean;
  own: number;
  readOnly: boolean;
  busy: boolean;
  save: (v: object, msg: string) => void;
}) {
  const tr = useText();

  const [search, filter] = useState(""),
    [only, toggle] = useState(admin && m.taken > 0);
  const full = !!m.capacity && m.taken >= m.capacity;
  const list = members.filter(
    (p) =>
      (admin || p.id === own || (p.household === own && p.minor)) &&
      matches(p, search) &&
      (m.booked.includes(p.id) || (!only && !readOnly && p.enabled)),
  );
  return (
    <div className="stack">
      <div className="note">
        <strong>{m.title}</strong>
        <p>
          {day(m.begins)} · {hours(m)}
        </p>
        {m.taken} {m.capacity ? "de " + m.capacity + " plazas" : tr("reservas")}
        {full ? tr(" · Completo") : ""}
      </div>
      {admin && (
        <>
          <SearchBox value={search} set={filter} />
          {!readOnly && (
            <label className="check">
              <input
                type="checkbox"
                checked={only}
                onChange={(e) => toggle(e.target.checked)}
              />
              {tr("Solo personas con reserva")}
            </label>
          )}
        </>
      )}
      <div className="club-scroll">
        {!list.length && (
          <p className="hint">{tr("No hay inscripciones que mostrar.")}</p>
        )}
        {list.map((p) => {
          const booked = m.booked.includes(p.id);
          return (
            <div className="line" key={p.id}>
              <div className="row">
                <Avatar m={p} />
                <div>
                  {p.fullname}
                  <small>
                    #{code(p.id)} {p.minor ? tr("· Menor") : ""}
                  </small>
                </div>
              </div>
              {readOnly || (!admin && p.id === own && !!p.minor) ? (
                <small>
                  {booked ? tr("Con plaza") : tr("Consultar al responsable")}
                </small>
              ) : (
                <button
                  className="link"
                  disabled={busy || (!booked && full)}
                  onClick={() =>
                    save(
                      {
                        action: "reserve",
                        id: m.id,
                        member: p.id,
                        going: !booked,
                      },
                      booked ? "Reserva cancelada" : "Plaza reservada",
                    )
                  }
                >
                  {booked
                    ? tr("Liberar")
                    : full
                      ? tr("Completo")
                      : tr("Reservar")}
                </button>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
export function Calendar({
  data,
  org,
  busy,
  submit,
  goYear,
}: { goYear: (y: number) => void } & ClubProps) {
  const tr = useText();

  const { yr } = data.season,
    admin = data.rights.admin,
    active = yr === org.active,
    draft = yr > org.active,
    closed = yr < org.active;
  const terms = data.club.calendar || [],
    term = terms.find((t) => t.yr === yr),
    next = terms.find((t) => t.yr > org.active);
  const [modal, open] = useState<Dialog>(),
    [error, err] = useState(""),
    [id, select] = useState(""),
    [filter, set] = useState("");
  const all = data.club.events || [],
    meeting = all.find((m) => m.id === id);
  const events = all.filter((m) =>
    filter === "open"
      ? !m.ended && !m.cancelled
      : filter === "booked"
        ? !!m.booked.length && !m.cancelled
        : true,
  );
  const show = (mode?: Dialog, m?: Meeting) => {
    err("");
    select(m?.id || "");
    open(mode);
  };
  async function save(change: object, message: string, year?: number) {
    err("");
    try {
      await submit(change, message, year);
      if (modal !== "places") show();
    } catch (e) {
      err((e as Error).message);
    }
  }
  function dates(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget),
      create = modal === "next";
    save(
      {
        action: "season",
        create,
        begins: f.get("begins"),
        finishes: f.get("finishes"),
      },
      create ? "Temporada en preparación" : "Calendario actualizado",
      create ? yr + 1 : undefined,
    );
  }
  const titles = {
    dates: "Fechas de la temporada",
    next: "Preparar temporada",
    activate: "Abrir temporada",
    event: meeting ? "Editar evento" : "Nuevo evento",
    cancel: "Cancelar evento",
    places: admin ? "Inscripciones" : "Mis reservas",
  };
  return (
    <div className="stack agenda">
      {admin && term && (
        <div className="season-head">
          <section className="season-cover">
            <Scene />
            <div className="season-info">
              <div className="row">
                <CalendarDays size={17} />
                {closed
                  ? tr("Histórico")
                  : draft
                    ? tr("En preparación")
                    : tr("Temporada activa")}
              </div>
              <strong>{labelYear(yr)}</strong>
              <p>
                {day(term.begins)} — {day(term.finishes)}
              </p>
              <div className="club-actions">
                {!closed && (
                  <button onClick={() => show("dates")}>
                    <PenLine size={15} />
                    {tr("Editar fechas")}
                  </button>
                )}
                {active && !next && (
                  <button onClick={() => show("next")}>
                    <CalendarPlus size={16} />
                    {tr("Preparar siguiente")}
                  </button>
                )}
                {active && next && (
                  <button onClick={() => goYear(next.yr)}>
                    {tr("Ver siguiente")} <ArrowRight size={16} />
                  </button>
                )}
                {!active && (
                  <button onClick={() => goYear(org.active)}>
                    {tr("Volver a la activa")} <ArrowRight size={16} />
                  </button>
                )}
              </div>
            </div>
          </section>
          {draft ? (
            <section className="card padding stack">
              <h2>{tr("Preparar la apertura")}</h2>
              <p className="hint">
                {tr(
                  "Puedes organizar eventos antes de abrir la temporada. Las cuotas y las ventas siguen en la actual hasta que confirmes el cambio.",
                )}
              </p>
              <button className="primary" onClick={() => show("activate")}>
                {tr("Abrir temporada")} <ArrowRight size={16} />
              </button>
            </section>
          ) : (
            <Comparison
              key={org.org + "-" + term.yr}
              term={term}
              terms={terms.filter((t) => t.yr !== yr && t.yr <= org.active)}
            />
          )}
        </div>
      )}
      <section className="card">
        <div className="line padding agenda-title">
          <h2>
            {tr("Agenda")}{" "}
            <span className="muted">
              · {events.length}{" "}
              {events.length === 1 ? tr("evento") : tr("eventos")}
            </span>
          </h2>
          <div className="club-actions">
            {active && (
              <select
                aria-label={tr("Filtrar eventos")}
                value={filter}
                onChange={(e) => set(e.target.value)}
              >
                <option value="">{tr("Todos")}</option>
                <option value="open">{tr("En curso y próximos")}</option>
                <option value="booked">
                  {admin ? tr("Con reservas") : tr("Mis reservas")}
                </option>
              </select>
            )}
            {admin && !closed && (
              <button className="primary" onClick={() => show("event")}>
                <Plus size={17} />
                {tr("Nuevo evento")}
              </button>
            )}
          </div>
        </div>
        {!events.length && (
          <div className="empty">
            <CalendarCheck2 />
            <p>{tr("Sin eventos para esta selección.")}</p>
          </div>
        )}
        {events.map((m) => {
          const month = new Date(m.begins)
            .toLocaleDateString("es-ES", { month: "short" })
            .replace(".", "");
          return (
            <div key={m.id} className="agenda-row">
              <time dateTime={m.begins}>
                <span>{month}</span>
                {m.begins.slice(8, 10)}
              </time>
              <div className="agenda-copy">
                <strong>{m.title}</strong>
                <div className="muted">
                  <span>
                    <Clock3 size={14} />
                    {hours(m)}
                  </span>
                  {m.place && (
                    <span>
                      <MapPin size={14} />
                      {m.place}
                    </span>
                  )}
                </div>
              </div>
              <div className="agenda-slots">
                <span>
                  <Users size={15} />
                  {m.taken}
                  {m.capacity ? " / " + m.capacity : tr(" reservas")}
                </span>
                {!!m.capacity && <progress value={m.taken} max={m.capacity} />}
              </div>
              <div className="agenda-actions">
                {m.cancelled ? (
                  <span className="pill">{tr("Cancelado")}</span>
                ) : (
                  <>
                    {(m.ended || closed) && (
                      <span className="muted">{tr("Finalizado")}</span>
                    )}
                    {!draft && (
                      <button
                        className="secondary"
                        onClick={() => show("places", m)}
                      >
                        {admin ? (
                          tr("Inscripciones")
                        ) : m.booked.length ? (
                          <>
                            <Check size={16} />
                            {tr("Mi reserva")}
                          </>
                        ) : m.ended || closed ? (
                          tr("Ver reservas")
                        ) : (
                          tr("Reservar")
                        )}
                      </button>
                    )}
                    {admin && !closed && (
                      <button
                        className="icon"
                        aria-label={"Editar " + m.title}
                        onClick={() => show("event", m)}
                      >
                        <PenLine size={17} />
                      </button>
                    )}
                  </>
                )}
              </div>
            </div>
          );
        })}
      </section>
      {modal && (
        <Modal
          title={titles[modal]}
          close={() => {
            if (!busy) show();
          }}
        >
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {term && (modal === "dates" || modal === "next") && (
            <form onSubmit={dates}>
              <p className="hint">
                {modal === "next"
                  ? tr(
                      "La siguiente temporada quedará en preparación. Puedes abrirla más adelante.",
                    )
                  : tr(
                      "Estas fechas delimitan los eventos. El plazo de pago se ajusta por separado en Configuración.",
                    )}
              </p>
              <label>
                {tr("Inicio de temporada")}
                <input
                  name="begins"
                  type="date"
                  required
                  defaultValue={
                    modal === "next" ? following(term.finishes) : term.begins
                  }
                />
              </label>
              <label>
                {tr("Fin de temporada")}
                <input
                  name="finishes"
                  type="date"
                  required
                  defaultValue={
                    modal === "next"
                      ? Number(term.finishes.slice(0, 4)) +
                        1 +
                        term.finishes.slice(4)
                      : term.finishes
                  }
                />
              </label>
              <button className="primary" disabled={busy}>
                {modal === "next"
                  ? tr("Preparar temporada")
                  : tr("Guardar fechas")}
              </button>
            </form>
          )}
          {modal === "activate" && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const f = new FormData(e.currentTarget);
                save(
                  {
                    action: "activate",
                    renew: f.has("renew"),
                    catalog: f.has("catalog"),
                  },
                  "Nueva temporada abierta",
                );
              }}
            >
              <p className="note">
                {tr("Se cerrará")} {labelYear(org.active)}
                {tr(
                  ". El histórico quedará disponible para consulta. Se invalidarán los enlaces de alta e invitaciones de socio pendientes.",
                )}
              </p>
              <label className="check">
                <input type="checkbox" name="renew" defaultChecked />
                {tr(
                  "Renovar socios activos y mantener importes y puntos de sus cuotas",
                )}
              </label>
              <label className="check">
                <input type="checkbox" name="catalog" defaultChecked />
                {tr("Copiar catálogo con stock a cero")}
              </label>
              <p className="hint">
                {tr(
                  "No se trasladan pagos, saldos ni reservas. El plazo inicial de pago coincidirá con la nueva temporada.",
                )}
              </p>
              <label className="check">
                <input type="checkbox" required />
                {tr("Confirmo el cierre definitivo de la temporada anterior")}
              </label>
              <button className="primary" disabled={busy}>
                {tr("Abrir")} {labelYear(yr)}
              </button>
            </form>
          )}
          {modal === "event" && term && (
            <>
              <EventForm
                term={term}
                busy={busy}
                meeting={meeting}
                submit={save}
              />
              {meeting && (
                <button
                  className="link more"
                  disabled={busy}
                  onClick={() => show("cancel", meeting)}
                >
                  {tr("Cancelar evento")}
                </button>
              )}
            </>
          )}
          {modal === "cancel" && meeting && (
            <div className="stack">
              <p>
                {tr("Se cancelará")} {meeting.title}{" "}
                {tr(
                  "y se cerrarán las inscripciones. Se conservará el registro de las",
                )}{" "}
                {meeting.taken} {tr("reservas.")}
              </p>
              <button
                className="primary"
                disabled={busy}
                onClick={() =>
                  save({ action: "cancel", id: meeting.id }, "Evento cancelado")
                }
              >
                {tr("Confirmar cancelación")}
              </button>
            </div>
          )}
          {modal === "places" && meeting && (
            <Places
              m={meeting}
              members={data.members}
              own={data.rights.member}
              admin={admin}
              readOnly={closed || meeting.ended || !!meeting.cancelled}
              save={save}
              busy={busy}
            />
          )}
        </Modal>
      )}
    </div>
  );
}
