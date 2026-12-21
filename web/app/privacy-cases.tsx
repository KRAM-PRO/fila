import { useState, useEffect, type FormEvent } from "react";
import {
  ArrowLeft,
  ChevronRight,
  Download,
  FileLock2,
  Plus,
  RefreshCw,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { api, type Org } from "./model";
import { download } from "./privacy-approval";

const labels = {
  documents: "Campos, documentos, autorizaciones y justificantes",
  contact:
    "Correo de mi ficha en todas las temporadas e invitaciones vinculadas",
  photo: "Foto del carnet",
  alerts: "Teléfono de avisos, dispositivos web y permisos de avisos externos",
  other: "Otros datos que debe revisar la cábila",
};
const outcomes = {
  done: "Atendida",
  partial: "Atendida parcialmente",
  declined: "No atendida",
};
type Topic = keyof typeof labels;
type Common = {
  id: string;
  org: string;
  created: number;
  reviewed: number;
  closed: number;
  expires: number;
  result: "" | keyof typeof outcomes;
};
type Item = Common & { name: string; label: string; topics: string };
type Receipt = Common & {
  topics: Topic[];
  applied: Topic[];
  reply: string;
  note: string;
};
type Detail = { record: Receipt; ticket?: string; allowed?: Topic[] };
const endpoint = "/api/privacy-cases";
function stamp(at: number) {
  return new Date(at * 1000).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
function status(item: Common) {
  return item.result
    ? outcomes[item.result]
    : item.reviewed
      ? "En revisión"
      : "Recibida";
}
function PersonalRequest({
  org,
  busy,
  submit,
}: {
  org: Org;
  busy: boolean;
  submit: (value: object) => void;
}) {
  const tr = useText(true);
  const [picked, set] = useState<Topic[]>([]);
  function send(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    submit({
      action: "ask",
      org: org.org,
      topics: picked,
      note: String(form.get("note") || "").trim(),
    });
  }
  return (
    <form className="stack case-form" onSubmit={send}>
      <strong>
        {tr("Nueva solicitud de supresión")} · {org.label}
      </strong>
      <p className="hint">
        {tr(
          "Elige los datos que quieres suprimir en esta cábila. La administración revisará la solicitud antes de aplicar cambios.",
        )}
      </p>
      {(Object.keys(labels) as Topic[]).map(
        (k) =>
          (org.rights.member > 0 || !["contact", "photo"].includes(k)) && (
            <label className="check" key={k}>
              <input
                type="checkbox"
                checked={picked.includes(k)}
                onChange={(e) =>
                  set(
                    e.target.checked
                      ? [...picked, k]
                      : picked.filter((i) => i !== k),
                  )
                }
              />
              {tr(labels[k])}
            </label>
          ),
      )}
      {picked.includes("documents") && (
        <small>
          {tr(
            "No podrás enviar nuevas respuestas hasta retirar la solicitud o recibir una resolución.",
          )}
        </small>
      )}
      {picked.includes("alerts") && (
        <small>
          {tr(
            "El buzón interno y la actualización de saldos en Wallet se mantienen. Los avisos ya enviados pueden llegar.",
          )}
        </small>
      )}
      <label>
        {tr(
          "Explica tu solicitud sin incluir datos bancarios, claves ni documentos",
        )}
        <textarea
          name="note"
          rows={4}
          maxLength={2000}
          required={picked.includes("other")}
          minLength={picked.includes("other") ? 10 : undefined}
        />
      </label>
      <small>
        {tr(
          "Tu cuenta, tus cuotas y el historial de operaciones se conservan. Puedes pedir una revisión adicional en Otros datos.",
        )}
      </small>
      <button className="primary" disabled={busy || !picked.length}>
        {tr("Enviar solicitud")}
      </button>
    </form>
  );
}

function Resolution({
  detail,
  busy,
  submit,
}: {
  detail: Detail;
  busy: boolean;
  submit: (body: object) => void;
}) {
  const tr = useText(true);
  const { record: r, allowed = [], ticket } = detail;
  function send(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const values = new FormData(e.currentTarget);
    const applied = values.getAll("applied");
    if (
      !confirm(
        tr(
          applied.length
            ? "¿Aplicar las medidas seleccionadas y cerrar la solicitud? Los borrados son irreversibles."
            : "¿Cerrar sin aplicar medidas y entregar la explicación al titular?",
        ),
      )
    )
      return;
    submit({
      action: "resolve",
      org: r.org,
      id: r.id,
      ticket,
      applied,
      days: Number(values.get("days")),
      reply: String(values.get("reply")).trim(),
      confirmed: values.has("confirmed"),
    });
  }
  return (
    <form className="case-form stack" onSubmit={send}>
      <strong>{tr("Medidas que vas a aplicar")}</strong>
      <p className="hint">
        {tr(
          "Marca solo lo que proceda. Los datos sin marcar se conservarán. La revisión caduca a los 15 minutos.",
        )}
      </p>
      {r.topics.map((k) => (
        <label className="check" key={k}>
          <input
            type="checkbox"
            name="applied"
            value={k}
            disabled={!allowed.includes(k)}
          />
          {tr(
            k === "other"
              ? "Confirmo que he completado otras actuaciones y las describo abajo."
              : labels[k],
          )}
        </label>
      ))}
      {allowed.length < r.topics.length && (
        <p className="note">
          {tr(
            "Ha cambiado la vinculación de la cuenta. Las opciones desactivadas requieren revisión manual.",
          )}
        </p>
      )}
      <label>
        {tr(
          "Explica qué has suprimido, qué conservas y por qué (20–2000 caracteres)",
        )}
        <textarea
          name="reply"
          rows={5}
          minLength={20}
          maxLength={2000}
          required
        />
      </label>
      <label>
        {tr("Días de conservación de la solicitud y su respuesta")}
        <input
          name="days"
          type="number"
          defaultValue={90}
          min={1}
          max={3650}
          required
        />
      </label>
      <label className="check">
        <input name="confirmed" required type="checkbox" />
        {tr(
          "He revisado la identidad, el alcance y la respuesta que recibirá el titular.",
        )}
      </label>
      <button disabled={busy} className="primary">
        {tr("Resolver solicitud")}
      </button>
    </form>
  );
}

export function PrivacyCases({
  org,
  changed,
  queue = false,
}: {
  org?: Org;
  changed?: () => void;
  queue?: boolean;
}) {
  const tr = useText(true);
  const [admin, manage] = useState(queue && !!org?.rights.admin);
  const [rows, set] = useState<Item[]>();
  const [detail, view] = useState<Detail>();
  const [creating, create] = useState(false);
  const [busy, wait] = useState(false);
  const [error, warn] = useState("");
  const [message, tell] = useState("");
  const [search, query] = useState("");
  const [closed, archive] = useState(false);
  const [revision, reload] = useState(0);
  const current = org?.org;
  useEffect(() => {
    let active = true;
    set(undefined);
    warn("");
    wait(true);
    api<{ rows: Item[] }>(
      endpoint,
      admin ? { action: "queue", org: current } : { action: "mine" },
    )
      .then((reply) => {
        if (active) set(reply.rows);
      })
      .catch((e) => {
        if (active) warn(e.message);
      })
      .finally(() => {
        if (active) wait(false);
      });
    return () => {
      active = false;
    };
  }, [current, admin, revision]);
  function reset() {
    view(undefined);
    create(false);
    tell("");
    warn("");
    query("");
    reload((i) => i + 1);
  }
  async function submit(body: object, action = "ask") {
    if (busy) return;
    warn("");
    tell("");
    wait(true);
    try {
      const result = await api<Detail>(endpoint, body);
      if (action === "read" || action === "review") {
        view(result);
      } else {
        changed?.();
        if (action === "resolve") {
          view(result);
          tell("Respuesta disponible para el titular");
        } else {
          reset();
          archive(false);
          tell(
            action === "withdraw" ? "Solicitud retirada" : "Solicitud enviada",
          );
        }
      }
    } catch (e) {
      warn((e as Error).message);
    } finally {
      wait(false);
    }
  }
  const r = detail?.record;
  const pending = rows?.filter((x) => !x.closed) || [];
  const visible = (rows || []).filter(
    (x) =>
      (!admin || !!x.closed === closed) &&
      [x.label, x.name, x.id]
        .join(" ")
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
  );
  const item = rows?.find((x) => x.id === r?.id);
  return (
    <div className="case-box stack">
      {error && (
        <div role="alert" className="note">
          {tr(error)}
        </div>
      )}
      {message && (
        <div role="status" className="note">
          {tr(message)}
        </div>
      )}
      {creating || detail ? (
        <button className="link" type="button" disabled={busy} onClick={reset}>
          <ArrowLeft size={16} />
          {tr("Volver a las solicitudes")}
        </button>
      ) : (
        <>
          {org?.rights.admin && (
            <div className="case-switch">
              {[false, true].map((value) => (
                <button
                  type="button"
                  key={String(value)}
                  aria-pressed={admin === value}
                  disabled={busy}
                  onClick={() => {
                    manage(value);
                    archive(false);
                    reset();
                  }}
                >
                  {tr(value ? "Solicitudes de la cábila" : "Mis solicitudes")}
                </button>
              ))}
            </div>
          )}
          <div className="case-controls">
            <strong>
              {tr(admin ? "Pendientes" : "Mis solicitudes")} ·{" "}
              {admin ? pending.length : (rows?.length ?? 0)}
            </strong>
            <button
              type="button"
              disabled={busy}
              className="link"
              onClick={reset}
            >
              <RefreshCw size={15} />
              {tr("Actualizar")}
            </button>
          </div>
          {admin ? (
            <>
              <label className="check">
                <input
                  type="checkbox"
                  checked={closed}
                  onChange={(e) => archive(e.target.checked)}
                />
                {tr("Mostrar las resueltas")}
              </label>
              <input
                type="search"
                aria-label={tr("Nombre o referencia")}
                placeholder={tr("Nombre o referencia")}
                value={search}
                onChange={(e) => query(e.target.value)}
              />
            </>
          ) : (
            <>
              {org && rows && !pending.some((row) => row.org === current) && (
                <button
                  type="button"
                  className="secondary"
                  disabled={busy}
                  onClick={() => {
                    tell("");
                    create(true);
                  }}
                >
                  <Plus size={16} />
                  {tr("Nueva solicitud de supresión")} · {org.label}
                </button>
              )}
              <small>
                {tr(
                  "Aquí puedes consultar tus solicitudes, incluso si ya no perteneces a la cábila.",
                )}
              </small>
            </>
          )}
          {!rows && busy && <p role="status">{tr("Cargando…")}</p>}
          {rows && !visible.length && (
            <p className="hint">{tr("No hay solicitudes en esta vista.")}</p>
          )}
          {visible.map((x) => (
            <button
              key={x.id}
              type="button"
              disabled={busy}
              className="case-row"
              onClick={() => {
                const action = admin ? "review" : "read";
                void submit({ action, id: x.id, org: x.org }, action);
              }}
            >
              <span>
                <strong>{admin ? x.name : x.label}</strong>
                <small>
                  {stamp(x.created)} · {x.id.slice(0, 8)}
                </small>
                <small>
                  {x.topics
                    .split(",")
                    .map((key) => tr(labels[key as Topic]))
                    .join(" · ")}
                </small>
                <span className="pill">{tr(status(x))}</span>
              </span>
              <ChevronRight size={18} aria-hidden />
            </button>
          ))}
        </>
      )}
      {creating && org && (
        <PersonalRequest org={org} busy={busy} submit={submit} />
      )}
      {detail && r && (
        <section className="case-detail stack">
          <strong>
            {admin ? item?.name : item?.label} · {tr(status(r))}
          </strong>
          <small>
            {stamp(r.created)} · {r.id}
          </small>
          <ul>
            {r.topics.map((k) => (
              <li key={k}>
                {tr(labels[k])}
                {r.closed > 0 && (
                  <b>
                    {" "}
                    ·{" "}
                    {tr(
                      r.applied.includes(k)
                        ? k === "other"
                          ? "Confirmado por la cábila"
                          : "Aplicada"
                        : "Sin aplicar",
                    )}
                  </b>
                )}
              </li>
            ))}
          </ul>
          {r.note && <p className="note">{r.note}</p>}
          {r.reviewed > 0 && (
            <small>
              {tr("Revisada el")} {stamp(r.reviewed)}
            </small>
          )}
          {r.closed > 0 ? (
            <>
              <strong>
                {tr("Respuesta")} · {stamp(r.closed)}
              </strong>
              <p className="note">{r.reply}</p>
              <small>
                {tr("Disponible hasta")} {stamp(r.expires)}
              </small>
            </>
          ) : admin && detail.ticket ? (
            <Resolution
              detail={detail}
              busy={busy}
              submit={(body) => void submit(body, "resolve")}
            />
          ) : (
            !admin && (
              <button
                type="button"
                className="link"
                disabled={busy}
                onClick={() => {
                  if (confirm(tr("¿Retirar esta solicitud pendiente?")))
                    void submit(
                      { action: "withdraw", id: r.id, org: r.org },
                      "withdraw",
                    );
                }}
              >
                {tr("Retirar solicitud")}
              </button>
            )
          )}
          <button
            type="button"
            className="secondary"
            onClick={() =>
              download(
                new Blob([JSON.stringify(r, null, 2)], {
                  type: "application/json",
                }),
                "fila-solicitud-" + r.id + ".json",
              )
            }
          >
            <Download size={15} />
            {tr("Descargar justificante en JSON")}
          </button>
          <small>{tr("El justificante descargado queda sin cifrar.")}</small>
        </section>
      )}
    </div>
  );
}

export function PersonalCases() {
  const tr = useText(true);
  const [open, show] = useState(false);
  return (
    <>
      <button type="button" className="secondary" onClick={() => show(true)}>
        <FileLock2 size={17} />
        {tr("Mis solicitudes de supresión")}
      </button>
      {open && (
        <Modal
          title={tr("Mis solicitudes de supresión")}
          close={() => show(false)}
        >
          <PrivacyCases />
        </Modal>
      )}
    </>
  );
}
