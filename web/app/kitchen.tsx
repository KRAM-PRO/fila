import {
  useState,
  useRef,
  useEffect,
  type FormEvent,
  type MouseEvent,
} from "react";
import {
  ArrowRight,
  BellRing,
  CheckCheck,
  ChefHat,
  Clock3,
  History,
  Pencil,
  Printer,
} from "lucide-react";
import { Modal, SearchBox } from "./common";
import { useText } from "./language";
import { DirectPrint } from "./devices";
import { api, normalize, when } from "./model";
import { usePanel, type PanelProps } from "./operations";
import { navigate } from "./motion";
import { stationRows, statuses, type StationRow, type Line } from "./pos-model";

const stages: Record<string, string> = {
  queued: "working",
  working: "ready",
  ready: "served",
};
const titles: Record<string, string> = {
  history: "Historial de comanda",
  amend: "Corregir indicaciones",
  confirm: "Revisar cambios",
};
const filters = {
  active: "Activas",
  pending: "Por confirmar",
  ready: "Lista",
  done: "Finalizadas",
};
type Filter = keyof typeof filters;
function products(row: StationRow) {
  return (JSON.parse(row.ticket.detail) as Line[]).filter(
    (l) => l.zone === row.job.zone,
  );
}
function target(row: StationRow, sku: string, all: string) {
  return sku ? products(row).find((l) => l.sku === sku)?.label || sku : all;
}
function elapsed(from: number, to: number) {
  const total = Math.max(0, Math.floor(to - from));
  return total < 60 ? total + " s" : Math.floor(total / 60) + " min";
}
function Instructions({ row }: { row: StationRow }) {
  const { job, prep, ticket } = row;
  const tr = useText(true);
  return (
    <>
      {products(row).map((l) => (
        <div className="kitchen-line" key={l.sku}>
          <b>
            {l.quantity} × {l.label}
          </b>
          {l.allergens && (
            <p>
              {tr("Alérgenos ·")} {l.allergens}
            </p>
          )}
          {Object.hasOwn(prep.items, l.sku) && (
            <div className="prep-instruction">{prep.items[l.sku]}</div>
          )}
        </div>
      ))}
      {ticket.note && (
        <div className="prep-order">
          <small>{tr("Pedido original")}</small>
          <div>{ticket.note}</div>
        </div>
      )}
      {job.note && (
        <div className="prep-instruction">
          <small>{tr("Toda la zona")}</small>
          <div>{job.note}</div>
        </div>
      )}
    </>
  );
}

type EventItem = {
  at: number;
  from?: string;
  to: string;
  note?: string;
  before?: string;
  seq?: number;
  sku?: string;
  kind: string;
  mine?: boolean;
  actor?: string;
};
function Timeline({ row, path }: { row: StationRow; path: string }) {
  const tr = useText(true);
  const [events, show] = useState<EventItem[]>(),
    [failed, fail] = useState(false);
  const { job } = row;
  useEffect(() => {
    let active = true;
    api<{ steps: EventItem[] }>(path, { id: job.ticket, zone: job.zone })
      .then((res) => {
        if (active) show(res.steps);
      })
      .catch(() => {
        if (active) fail(true);
      });
    return () => {
      active = false;
    };
  }, [job.ticket, job.zone, path]);
  if (failed)
    return (
      <p className="error" role="alert">
        {tr("No se pudo consultar el historial.")}
      </p>
    );
  if (!events) return <p role="status">{tr("Cargando…")}</p>;
  const first = events[0].at;
  return (
    <ol className="prep-history">
      {events.map((event, i) => {
        const edit = event.kind === "edit",
          confirm = event.kind === "confirm";
        return (
          <li key={i}>
            <div className="line bill-wrap">
              <b>
                {tr(
                  edit
                    ? "Corrección"
                    : confirm
                      ? "Confirmada por cocina"
                      : statuses[event.to],
                )}{" "}
                {(edit || confirm) && "· v" + event.seq}
              </b>
              <small>
                {when(event.at)} · +{elapsed(first, event.at)}
              </small>
            </div>
            {edit && (
              <div>
                <small>
                  {target(row, event.sku || "", tr("Toda la zona"))}
                </small>
                <div>
                  {tr("Antes")} · {event.before || tr("Sin indicaciones")}
                </div>
                <div>
                  {tr("Ahora")} · <b>{event.note || tr("Sin indicaciones")}</b>
                </div>
                {event.from !== event.to && (
                  <small>
                    {tr(statuses[event.from!])} → {tr(statuses[event.to])}
                  </small>
                )}
              </div>
            )}
            {!edit && !confirm && event.note && <div>{event.note}</div>}
            {(event.actor || event.mine) && (
              <small>{event.actor || tr("Mi cuenta")}</small>
            )}
          </li>
        );
      })}
    </ol>
  );
}

function Edit({
  row,
  submit,
  busy,
}: {
  row: StationRow;
  submit: (sku: string, note: string) => void;
  busy: boolean;
}) {
  const tr = useText(true);
  const [sku, set] = useState("");
  const current = sku
    ? Object.hasOwn(row.prep.items, sku)
      ? row.prep.items[sku]
      : ""
    : row.job.note;
  const [note, write] = useState(row.job.note);
  function apply(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    submit(sku, note.trim());
  }
  return (
    <form className="bill-form stack" onSubmit={apply}>
      <label>
        {tr("Aplicar a")}
        <select
          value={sku}
          onChange={(e) => {
            const v = e.target.value;
            set(v);
            write(
              v
                ? Object.hasOwn(row.prep.items, v)
                  ? row.prep.items[v]
                  : ""
                : row.job.note,
            );
          }}
        >
          <option value="">{tr("Toda la zona")}</option>
          {products(row).map((l) => (
            <option value={l.sku} key={l.sku}>
              {l.quantity} × {l.label}
            </option>
          ))}
        </select>
      </label>
      {products(row)
        .filter((l) => (!sku || l.sku === sku) && !!l.allergens)
        .map((l) => (
          <div key={l.sku} className="kitchen-line">
            <p>
              {l.label} · {tr("Alérgenos ·")} {l.allergens}
            </p>
          </div>
        ))}
      {row.ticket.note && (
        <div className="prep-order">
          {tr("Pedido original")} · {row.ticket.note}
        </div>
      )}
      <label>
        {tr("Notas de preparación")}
        <input
          type="text"
          maxLength={280}
          value={note}
          onChange={(e) => write(e.target.value)}
        />
      </label>
      <small>
        {tr(
          "Las indicaciones solo afectan a esta zona. Para retirar una indicación, deja el campo vacío.",
        )}
      </small>
      <small>
        {tr(
          "Se mantiene la venta original. Si cambia un producto o la cantidad, tramita la devolución en caja.",
        )}
      </small>
      {row.job.status === "ready" && (
        <p className="note">{tr("Volverá a preparación.")}</p>
      )}
      <button
        className="primary"
        type="submit"
        disabled={busy || current === note.trim()}
      >
        {tr("Enviar corrección")}
      </button>
    </form>
  );
}

function Review({
  row,
  busy,
  submit,
}: {
  row: StationRow;
  busy: boolean;
  submit: () => void;
}) {
  const tr = useText(true);
  const [seen, mark] = useState(false);
  return (
    <>
      <b>{tr("Cambios por confirmar")}</b>
      {row.prep.pending.map((p) => (
        <div className="prep-change" key={p.seq}>
          <small>
            v{p.seq} · {target(row, p.sku, tr("Toda la zona"))} · {when(p.at)}
          </small>
          <div>
            {tr("Antes")} · {p.before || tr("Sin indicaciones")}
          </div>
          <div>
            {tr("Ahora")} · <b>{p.note || tr("Sin indicaciones")}</b>
          </div>
        </div>
      ))}
      <strong>{tr("Indicaciones actuales")}</strong>
      <Instructions row={row} />
      {row.prep.can_prepare ? (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={seen}
              onChange={(e) => mark(e.target.checked)}
            />
            {tr("He revisado las indicaciones vigentes de esta zona.")}
          </label>
          <button
            type="button"
            className="primary"
            disabled={!seen || busy}
            onClick={submit}
          >
            <CheckCheck size={18} />
            {tr("Confirmar en cocina")} · v{row.prep.version}
          </button>
        </>
      ) : (
        <p className="note">{tr("Pendiente de confirmación en cocina")}</p>
      )}
    </>
  );
}

export function Kitchen(props: PanelProps & { refresh: () => void }) {
  const tr = useText(true);
  const { data, busy, archived, org, refresh } = props;
  const { mode, open, notice, alert, send } = usePanel(props, "pos", titles);
  const [site, select] = useState(""),
    [zone, filter] = useState(""),
    [query, search] = useState("");
  const [view, setView] = useState<Filter>("active"),
    [max, more] = useState(48);
  const [chosen, choose] = useState<StationRow>(),
    [clock, time] = useState(Date.now() / 1000),
    [print, setPrint] = useState("");
  const latest = useRef(refresh);
  useEffect(() => {
    latest.current = refresh;
  }, [refresh]);
  useEffect(() => {
    if (mode || busy || archived || print) return;
    function update() {
      if (!document.hidden) {
        time(Date.now() / 1000);
        latest.current();
      }
    }
    const timer = setInterval(update, 12000);
    document.addEventListener("visibilitychange", update);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", update);
    };
  }, [mode, busy, archived, print]);
  const rows = stationRows(data.pos.tickets, data.pos.jobs);
  const sites = Array.from(new Set(rows.map((r) => r.ticket.site)));
  const zones = Array.from(
    new Set(
      rows
        .filter((r) => !site || r.ticket.site === site)
        .map((r) => r.job.zone),
    ),
  );
  const q = normalize(query.trim().replace(/^#/, ""));
  const available = rows.filter(
    ({ ticket: t, job: j }) =>
      (!site || t.site === site) &&
      (!zone || j.zone === zone) &&
      normalize(t.number + " " + t.place).includes(q),
  );
  const groups = {
    active: available.filter((r) => !r.done),
    pending: available.filter((r) => r.pending),
    ready: available.filter((r) => r.job.status === "ready"),
    done: available.filter((r) => r.done),
  };
  const visible = groups[view];
  function detail(
    e: MouseEvent<HTMLButtonElement>,
    r: StationRow,
    action: string,
  ) {
    const el = e.currentTarget
      .closest("section")
      ?.querySelector<HTMLElement>(".kitchen-number");
    navigate(
      () => {
        choose(r);
        open(action);
      },
      el,
      "kitchen",
    );
  }
  const subject = (row: StationRow) => ({
    id: row.ticket.id,
    zone: row.job.zone,
    version: row.prep.version,
  });
  const transition = (row: StationRow, status: string) =>
    send({ action: "step", ...subject(row), status, note: row.job.note });
  const name = (row: StationRow) =>
    data.inventory.sites[row.ticket.site] || row.ticket.site;
  const label = (row: StationRow) => row.ticket.place || tr("Recogida");
  return (
    <div className="ops stack prep">
      <div className="line bill-wrap">
        <div className="club-actions">
          <select
            className="ops-select"
            value={site}
            aria-label={tr("Barra")}
            onChange={(e) => {
              select(e.target.value);
              filter("");
            }}
          >
            <option value="">{tr("Todas las barras")}</option>
            {sites.map((s) => (
              <option key={s} value={s}>
                {data.inventory.sites[s] || s}
              </option>
            ))}
          </select>
          <select
            className="ops-select"
            value={zone}
            aria-label={tr("Zona de cocina")}
            onChange={(e) => filter(e.target.value)}
          >
            <option value="">{tr("Todas las zonas")}</option>
            {zones.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
        </div>
        <div className="club-actions">
          <a
            className="link"
            href={"/recogida?cabila=" + org.org}
            target="_blank"
            rel="noreferrer"
          >
            {tr("Pantalla de recogida")}
          </a>
          <button
            type="button"
            className="secondary"
            disabled={busy}
            onClick={refresh}
          >
            {tr("Actualizar")}
          </button>
        </div>
      </div>
      <div className="prep-filters">
        <div className="product-filters">
          {(Object.keys(filters) as Filter[]).map((k) => (
            <button
              type="button"
              key={k}
              aria-pressed={k === view}
              className={
                k === "pending" && groups.pending.length ? "prep-notify" : ""
              }
              onClick={() => {
                setView(k);
                more(48);
              }}
            >
              {k === "pending" && <BellRing size={14} />} {tr(filters[k])}{" "}
              <b aria-live={k === "pending" ? "polite" : undefined}>
                {groups[k].length}
              </b>
            </button>
          ))}
        </div>
        <SearchBox
          value={query}
          set={search}
          placeholder="Buscar número o mesa"
        />
      </div>
      {notice}
      {!visible.length && (
        <section className="card padding">
          <p className="empty">
            {tr(
              rows.length
                ? "No hay comandas con estos filtros."
                : "No hay comandas pendientes.",
            )}
          </p>
        </section>
      )}
      <div className="kitchen-grid" key={view}>
        {visible.slice(0, max).map((row) => {
          const { ticket: t, job: j, prep: p, done, pending } = row;
          const code = JSON.stringify([j.ticket, j.zone]);
          const next = stages[j.status];
          return (
            <section
              key={code}
              className={
                "card padding stack kitchen-ticket " +
                j.status +
                (pending ? " prep-alert" : "") +
                (print === code ? " ticket-copy" : "")
              }
            >
              <div className="line">
                <strong>
                  <span className="kitchen-number">#{t.number}</span> ·{" "}
                  {label(row)}
                </strong>
                <span className="row prep-age">
                  <Clock3 size={15} />
                  {elapsed(t.instant, done ? j.changed : clock)}
                </span>
              </div>
              <div className="line bill-wrap">
                <small>
                  {name(row)} · {j.zone}
                </small>
                <b>{tr(statuses[j.status])}</b>
              </div>
              {!done && (
                <small className="prep-time">
                  {tr("En este estado")} · {elapsed(j.changed, clock)}
                </small>
              )}
              {p.version > 0 && (
                <div
                  className={"prep-version" + (pending ? " prep-change" : "")}
                  key={p.version}
                  role="status"
                >
                  <b>
                    v{p.version} ·{" "}
                    {tr(
                      pending
                        ? "Corrección pendiente"
                        : p.confirmed === p.version
                          ? "Cocina ha confirmado los cambios"
                          : "Corrección",
                    )}
                  </b>
                  <small>{when(p.edited)}</small>
                  <span className="prep-print">
                    {tr("Sustituye la comanda anterior de esta zona.")}
                  </span>
                </div>
              )}
              <Instructions row={row} />
              {pending && !archived && (
                <button
                  type="button"
                  className="primary"
                  disabled={busy}
                  onClick={(e) => detail(e, row, "confirm")}
                >
                  <BellRing size={18} />
                  {tr("Revisar cambios")} · {p.pending.length}
                </button>
              )}
              <div className="club-actions prep-tools">
                {!done && !archived && (
                  <button
                    className="link"
                    type="button"
                    disabled={busy}
                    onClick={(e) => detail(e, row, "amend")}
                  >
                    <Pencil size={15} />
                    {tr("Corregir")}
                  </button>
                )}
                <button
                  type="button"
                  className="link"
                  onClick={(e) => detail(e, row, "history")}
                >
                  <History size={15} />
                  {tr("Ver historial")}
                </button>
                {!archived && !done && (
                  <>
                    <DirectPrint
                      panel={props}
                      document="sale"
                      reference={t.id}
                      site={t.site}
                      zone={j.zone}
                      title={j.zone + " · #" + t.number}
                    />
                    <button
                      type="button"
                      className="link"
                      onClick={() => {
                        setPrint(code);
                        setTimeout(() => {
                          window.print();
                          setPrint("");
                        }, 100);
                      }}
                    >
                      <Printer size={16} />
                      {tr("Imprimir")}
                    </button>
                    {j.status === "ready" && p.can_prepare && (
                      <button
                        type="button"
                        className="link"
                        disabled={busy}
                        onClick={() => transition(row, "working")}
                      >
                        <ChefHat size={16} />
                        {tr("Volver a preparar")}
                      </button>
                    )}
                  </>
                )}
              </div>
              {!archived &&
                !done &&
                !pending &&
                next &&
                (p.can_prepare || j.status === "ready") && (
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={() => transition(row, next)}
                  >
                    {tr(statuses[next])}
                    <ArrowRight size={17} />
                  </button>
                )}
            </section>
          );
        })}
      </div>
      {visible.length > max && (
        <button
          className="secondary"
          type="button"
          onClick={() => more(max + 48)}
        >
          {tr("Mostrar más")}
        </button>
      )}
      {chosen && mode && (
        <Modal
          title={tr(titles[mode])}
          close={() => {
            if (!busy) {
              open("");
              choose(undefined);
            }
          }}
        >
          <div className="stack prep-detail">
            <div className="prep-heading">
              <b className="kitchen-number">#{chosen.ticket.number}</b>
              <div>
                <strong>
                  {name(chosen)} · {chosen.job.zone}
                </strong>
                <small>
                  {label(chosen)} · {tr(statuses[chosen.job.status])}
                </small>
              </div>
            </div>
            {alert}
            {mode === "history" && (
              <Timeline
                row={chosen}
                path={"/api/pos/" + org.org + "/" + data.season.yr + "/history"}
              />
            )}
            {mode === "amend" && (
              <Edit
                row={chosen}
                busy={busy}
                submit={(sku, note) =>
                  send(
                    {
                      action: "amend",
                      ...subject(chosen),
                      status: chosen.job.status,
                      sku,
                      note,
                    },
                    "Corrección enviada a cocina",
                  )
                }
              />
            )}
            {mode === "confirm" && (
              <Review
                row={chosen}
                busy={busy}
                submit={() =>
                  send(
                    { action: "confirm_changes", ...subject(chosen) },
                    "Cambios confirmados",
                  )
                }
              />
            )}
          </div>
        </Modal>
      )}
    </div>
  );
}
