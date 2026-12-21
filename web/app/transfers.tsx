import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  ArrowRightLeft,
  ArrowRight,
  Check,
  Clock3,
  History,
  Search,
  ScanLine,
  UserRound,
} from "lucide-react";
import { Modal } from "./common";
import { navigate } from "./motion";
import { Scanner } from "./scanner";
import { useText } from "./language";
import { type Data, type Member, code, number, when } from "./model";
import type { Purse, TransferPart } from "./purse";
import type { Ops } from "./points";

type Request = Purse["requests"][number];
type Preview = {
  sender: number;
  recipient: number;
  points: number;
  other: string;
  hours: number;
  lot_deadline: number;
  expected: string;
  parts: TransferPart[];
  pin: boolean;
};
type Dialog = "offer" | "answer" | "cancel" | "alias" | "history";
const labels: Record<Dialog, string> = {
  offer: "Enviar o solicitar",
  answer: "Revisar transferencia",
  cancel: "Cancelar",
  alias: "Alias para transferencias",
  history: "Historial de transferencias",
};
const statuses: Record<string, string> = {
  accepted: "Aceptada",
  declined: "Rechazada",
  cancelled: "Retirada",
  expired: "Caducada",
};
const source: Record<string, string> = {
  fee: "Cuota",
  purchase: "Compra",
  bonus: "Promoción",
};
const deadline = (t: number) =>
  new Date(t * 1000).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });

function Parts({ parts, data }: { parts: TransferPart[]; data: Data }) {
  const tr = useText(true);
  if (!parts.length) return null;
  return (
    <div className="wallet-detail">
      <strong>{tr("Desglose de puntos")}</strong>
      {parts.map((p, i) => {
        const event = data.club.events?.find((e) => e.id === p.meeting);
        return (
          <div key={i} className="point-split">
            <span>
              {tr(source[p.origin] || p.origin)}
              {event ? " · " + event.title : ""}
              <small>
                {p.expires ? deadline(p.expires) : tr("Sin caducidad")}
              </small>
            </span>
            <b>{number(p.points)} pt</b>
          </div>
        );
      })}
    </div>
  );
}

function Route({
  row,
  member,
  other,
}: {
  row: Request | Preview;
  member: Member;
  other: string;
}) {
  const tr = useText(true);
  const sending = row.sender === member.id;
  return (
    <div className="transfer-route">
      <span>
        <small>{tr(sending ? "Envías" : "Recibes")}</small>
        <b className="transfer-amount">{number(row.points)} pt</b>
      </span>
      <div>
        <span>#{code(row.sender)}</span>
        <ArrowRight size={17} />
        <span>#{code(row.recipient)}</span>
      </div>
      {other && (
        <strong>
          <UserRound size={15} /> {other} · #
          {code(sending ? row.recipient : row.sender)}
        </strong>
      )}
    </div>
  );
}

export function Transfers({
  data,
  member,
  archived,
  busy,
  submit,
}: {
  data: Data;
  member: Member;
  archived: boolean;
  busy: boolean;
  submit: Ops;
}) {
  const tr = useText(true);
  const {
    purse: { rules, requests, balances, alias },
    rights,
  } = data;
  const me = member.id;
  const mine = rights.member === me;
  const manage = !archived && (mine || rights.admin) && !!member.enabled;
  const enabled = rules.transfer !== "off" && (rules.minors || !member.minor);
  const club = rules.transfer === "club" && !member.minor;
  const totals = balances[me]?.transfer;
  const active = manage && enabled;
  const family = data.members.filter(
    (m) =>
      m.id !== me &&
      m.household === member.household &&
      m.enabled &&
      (!m.minor || rules.minors),
  );
  const rows = requests.filter((r) => r.sender === me || r.recipient === me);
  const pending = rows.filter((r) => r.status === "open");
  const previous = rows.filter((r) => r.status !== "open");
  const [dialog, open] = useState<Dialog>(),
    [row, choose] = useState<Request>();
  const [preview, review] = useState<Preview>(),
    [error, fail] = useState(""),
    [message, tell] = useState("");
  const [target, to] = useState(""),
    [points, value] = useState("1"),
    [request, ask] = useState(false),
    [scan, camera] = useState(false),
    [qr, read] = useState(false);
  const [search, query] = useState(""),
    [matches, found] = useState<[number, string][]>(),
    [selected, select] = useState("");
  const [draft, set] = useState(alias || "");
  const [count, more] = useState(25);
  const button = useRef<HTMLButtonElement | null>(null);
  function show(el: HTMLButtonElement, mode: Dialog, r?: Request) {
    if (!r) {
      begin(el, mode);
      return;
    }
    const amount = el
      .closest(".transfer-pending")
      ?.querySelector<HTMLElement>(".transfer-amount");
    navigate(() => begin(el, mode, r), amount, "transfer");
  }
  function begin(el: HTMLButtonElement, mode: Dialog, r?: Request) {
    changed.current++;
    button.current = el;
    fail("");
    tell("");
    review(undefined);
    choose(r);
    query("");
    found(undefined);
    set(alias || "");
    select("");
    camera(false);
    read(false);
    to("");
    value("1");
    ask(false);
    more(25);
    open(mode);
    if (mode === "answer" && r) void inspect(r);
  }
  function close() {
    changed.current++;
    camera(false);
    to("");
    read(false);
    open(undefined);
    review(undefined);
    found(undefined);
    fail("");
    choose(undefined);
  }
  useEffect(() => {
    if (!dialog) return;
    function hide() {
      if (document.hidden) close();
    }
    document.addEventListener("visibilitychange", hide);
    return () => document.removeEventListener("visibilitychange", hide);
  }, [dialog]);
  const changed = useRef(0);

  async function lookup() {
    const serial = changed.current;
    fail("");
    try {
      const r = (await submit("wallet", {
        action: "find_transfer",
        member: me,
        query: search.trim(),
      })) as { matches: [number, string][] };
      if (serial === changed.current) found(r.matches);
    } catch (e) {
      if (serial === changed.current) fail((e as Error).message);
    }
  }
  const offer = {
    member: me,
    target: target.trim(),
    points: Number(points),
    request,
  };
  async function inspect(r?: Request) {
    const serial = changed.current;
    fail("");
    camera(false);
    try {
      const next = (await submit("wallet", {
        action: "preview_transfer",
        ...(r ? { id: r.id, member: me } : offer),
      })) as Preview;
      if (serial === changed.current) review(next);
    } catch (e) {
      if (serial === changed.current) fail((e as Error).message);
    }
  }
  async function save(change: object, label: string) {
    fail("");
    try {
      await submit("wallet", change);
      close();
      tell(label);
    } catch (e) {
      fail((e as Error).message);
    }
  }
  function confirm(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!preview || busy) return;
    const pin = String(new FormData(e.currentTarget).get("pin") || "");
    e.currentTarget.reset();
    const token = { expected: preview.expected, pin };
    if (row)
      void save(
        { action: "answer", id: row.id, member: me, accept: true, ...token },
        "Transferencia completada",
      );
    else
      void save(
        { action: "offer", ...offer, ...token },
        request ? "Solicitud de puntos enviada" : "Propuesta enviada",
      );
  }
  function pick(id: number, label: string) {
    select(label);
    read(false);
    to(String(id));
    found(undefined);
    query("");
    camera(false);
  }
  const limit = Math.min(
    rules.limit,
    rules.per_transfer || Infinity,
    rules.incoming || Infinity,
  );
  const party = (r: Request) =>
    family.find((m) => m.id === (me === r.sender ? r.recipient : r.sender))
      ?.fullname || "";
  if (!active && !pending.length && !previous.length && !(mine && alias))
    return null;
  return (
    <div className="transfer-section stack">
      {message && (
        <span className="hint" role="status">
          {tr(message)}
        </span>
      )}
      {active && totals && (
        <div className="wallet-detail">
          <div className="point-split">
            <div>
              <small>{tr("Disponible para enviar")}</small>
              <strong>{number(totals.available)} pt</strong>
            </div>
            <button
              className="secondary"
              type="button"
              disabled={busy}
              onClick={(e) => show(e.currentTarget, "offer")}
            >
              <ArrowRightLeft size={17} />
              {tr("Transferir")}
            </button>
          </div>
          <div className="point-split">
            <span>{tr("Enviado hoy")}</span>
            <b>
              {number(totals.sent)} / {number(rules.limit)} pt
            </b>
          </div>
          <div className="point-split">
            <span>{tr("Recibido hoy")}</span>
            <b>
              {number(totals.received)}
              {rules.incoming ? " / " + number(rules.incoming) : ""} pt
            </b>
          </div>
        </div>
      )}
      {manage && mine && (club || alias) && (
        <button
          type="button"
          className="link"
          disabled={busy}
          onClick={(e) => show(e.currentTarget, "alias")}
        >
          <UserRound size={16} />
          {tr("Alias para transferencias")}
          {alias ? " · " + alias : ""}
        </button>
      )}
      {pending.map((a) => (
        <div key={a.id} className="wallet-detail transfer-pending">
          <div className="point-split">
            <strong>
              {tr(
                a.initiator === a.sender
                  ? "Propuesta de envío"
                  : "Solicitud de puntos",
              )}
            </strong>
            <b className="transfer-amount">{number(a.points)} pt</b>
          </div>
          <span>
            #{code(a.sender)} → #{code(a.recipient)}
            {party(a) ? " · " + party(a) : ""}
          </span>
          <small>
            {when(a.created)} ·{" "}
            {tr(
              a.initiator === me
                ? "En espera"
                : "Revisa y confirma la transferencia",
            )}
          </small>
          {a.expires > 0 && (
            <small className="row">
              <Clock3 size={14} />
              {tr("Plazo de respuesta")} · {deadline(a.expires)}
            </small>
          )}
          {manage && (
            <div className="club-actions">
              {a.initiator !== me &&
                enabled &&
                (a.can_answer ? (
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={(e) => show(e.currentTarget, "answer", a)}
                  >
                    {tr("Revisar")}
                  </button>
                ) : (
                  <small>{tr("Se necesita otra cuenta para aceptar.")}</small>
                ))}
              <button
                type="button"
                className="link"
                disabled={busy}
                onClick={(e) => show(e.currentTarget, "cancel", a)}
              >
                {tr(me === a.initiator ? "Retirar solicitud" : "Rechazar")}
              </button>
            </div>
          )}
        </div>
      ))}
      {previous.length > 0 && (
        <button
          type="button"
          className="link"
          onClick={(e) => show(e.currentTarget, "history")}
        >
          <History size={16} />
          {tr("Historial de transferencias")} · {previous.length}
        </button>
      )}
      {dialog && (
        <Modal
          title={tr(
            dialog === "cancel"
              ? row?.initiator === me
                ? "Retirar solicitud"
                : "Rechazar"
              : labels[dialog],
          )}
          zoomFrom={row ? undefined : button.current || undefined}
          close={() => {
            if (!busy) close();
          }}
        >
          <div className="stack transfer-detail" aria-busy={busy}>
            {error && (
              <p role="alert" className="error">
                {tr(error)}
              </p>
            )}
            {dialog === "alias" && (
              <form
                className="bill-form stack"
                onSubmit={(e) => {
                  e.preventDefault();
                  void save(
                    {
                      action: "transfer_alias",
                      member: me,
                      label: draft.trim(),
                    },
                    "Alias guardado",
                  );
                }}
              >
                <small>
                  {tr(
                    "Si guardas un alias, otros socios adultos de la cábila podrán buscarlo y ver tu número esta temporada. Puedes retirarlo cuando quieras.",
                  )}
                </small>
                {club && (
                  <>
                    <label>
                      {tr("Alias para transferencias")}
                      <input
                        autoComplete="off"
                        disabled={busy}
                        value={draft}
                        minLength={3}
                        maxLength={32}
                        required
                        onChange={(e) => set(e.target.value)}
                      />
                    </label>
                    <button
                      className="primary"
                      disabled={busy || draft.trim().length < 3}
                    >
                      {tr("Guardar")}
                    </button>
                  </>
                )}
                {alias && (
                  <button
                    type="button"
                    className="link"
                    disabled={busy}
                    onClick={() =>
                      save(
                        { action: "transfer_alias", member: me, label: "" },
                        "Alias retirado",
                      )
                    }
                  >
                    {tr("Quitar alias")}
                  </button>
                )}
              </form>
            )}
            {dialog === "history" && (
              <>
                {previous.slice(0, count).map((a) => (
                  <details key={a.id} className="wallet-detail">
                    <summary>
                      {tr(statuses[a.status] || a.status)} ·{" "}
                      {a.status === "accepted"
                        ? me === a.sender
                          ? "−"
                          : "+"
                        : ""}
                      {number(a.points)} pt · {when(a.created)}
                    </summary>
                    <div className="stack">
                      <span>
                        #{code(a.sender)} → #{code(a.recipient)} ·{" "}
                        {tr(
                          a.initiator === a.sender
                            ? "Propuesta de envío"
                            : "Solicitud de puntos",
                        )}
                      </span>
                      <small>{deadline(a.created)}</small>
                      {a.decided > 0 && (
                        <small>
                          {tr("Resolución")} · {deadline(a.decided)}
                        </small>
                      )}
                      {a.status === "expired" && (
                        <small>
                          {tr("Caducada")} · {deadline(a.expires)}
                        </small>
                      )}
                      <Parts data={data} parts={a.parts} />
                    </div>
                  </details>
                ))}
                {previous.length > count && (
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => more(count + 25)}
                  >
                    {tr("Mostrar más")}
                  </button>
                )}
              </>
            )}

            {dialog === "cancel" && row && (
              <>
                <Route row={row} member={member} other={party(row)} />
                <button
                  type="button"
                  className="primary"
                  disabled={busy}
                  onClick={() =>
                    save(
                      {
                        action: "answer",
                        id: row.id,
                        member: me,
                        accept: false,
                      },
                      row.initiator === me
                        ? "Solicitud retirada"
                        : "Solicitud rechazada",
                    )
                  }
                >
                  {tr(row.initiator === me ? "Retirar solicitud" : "Rechazar")}
                </button>
              </>
            )}
            {dialog === "answer" && row && !preview && (
              <>
                <Route row={row} member={member} other={party(row)} />
                {busy ? (
                  <p role="status">{tr("Cargando…")}</p>
                ) : (
                  <button
                    className="secondary"
                    type="button"
                    onClick={() => inspect(row)}
                  >
                    {tr("Reintentar")}
                  </button>
                )}
              </>
            )}
            {dialog === "offer" && !preview && (
              <>
                <div className="product-filters">
                  {[false, true].map((v) => (
                    <button
                      type="button"
                      key={String(v)}
                      aria-pressed={request === v}
                      disabled={busy}
                      onClick={() => ask(v)}
                    >
                      {tr(v ? "Solicitar" : "Enviar")}
                    </button>
                  ))}
                </div>
                {selected || qr ? (
                  <div className="transfer-selected">
                    <span>
                      <Check size={17} />
                      {qr
                        ? tr("QR leído")
                        : selected + " · #" + code(Number(target))}
                    </span>
                    <button
                      className="link"
                      type="button"
                      disabled={busy}
                      onClick={() => {
                        to("");
                        select("");
                        read(false);
                      }}
                    >
                      {tr("Cambiar destinatario")}
                    </button>
                  </div>
                ) : (
                  <>
                    {club && (
                      <form
                        className="bill-form stack"
                        onSubmit={(e) => {
                          e.preventDefault();
                          void lookup();
                        }}
                      >
                        <label>
                          {tr("Buscar por alias")}
                          <div className="transfer-find">
                            <input
                              autoComplete="off"
                              disabled={busy}
                              placeholder={tr("Al menos tres letras o números")}
                              value={search}
                              minLength={3}
                              maxLength={32}
                              onChange={(e) => {
                                query(e.target.value);
                                found(undefined);
                              }}
                            />
                            <button
                              className="secondary"
                              disabled={busy || search.trim().length < 3}
                            >
                              <Search size={16} />
                              {tr("Buscar")}
                            </button>
                          </div>
                        </label>
                        {matches?.map(([id, n]) => (
                          <button
                            key={id}
                            type="button"
                            className="secondary transfer-option"
                            onClick={() => pick(id, n)}
                            disabled={busy}
                          >
                            <span>{n}</span> #{code(id)}
                          </button>
                        ))}
                        {matches && !matches.length && (
                          <small role="status">
                            {tr(
                              "No hay alias coincidentes. También puedes usar el número o el QR.",
                            )}
                          </small>
                        )}
                      </form>
                    )}
                    {!!family.length && (
                      <label>
                        {tr("Seleccionar familiar")}
                        <select
                          disabled={busy}
                          value=""
                          onChange={(e) => {
                            const m = family.find(
                              (f) => f.id === Number(e.target.value),
                            );
                            if (m) pick(m.id, m.fullname);
                          }}
                        >
                          <option value="">—</option>
                          {family.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.fullname} · #{code(m.id)}
                            </option>
                          ))}
                        </select>
                      </label>
                    )}
                    <label>
                      {tr("Número o QR del socio")}
                      <input
                        value={target}
                        disabled={busy}
                        autoComplete="off"
                        maxLength={256}
                        onChange={(e) => to(e.target.value)}
                      />
                    </label>
                    <button
                      className="link"
                      type="button"
                      disabled={busy}
                      onClick={() => camera(!scan)}
                    >
                      <ScanLine size={17} />
                      {tr(scan ? "Cerrar cámara" : "Leer carnet")}
                    </button>
                    {scan && (
                      <Scanner
                        onRead={(t) => {
                          to(t);
                          read(true);
                          camera(false);
                        }}
                      />
                    )}
                  </>
                )}
                <form
                  className="bill-form stack"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void inspect();
                  }}
                >
                  <label>
                    {tr("Puntos")}
                    <input
                      type="number"
                      step={1}
                      required
                      min={1}
                      max={limit}
                      value={points}
                      disabled={busy}
                      onChange={(e) => value(e.target.value)}
                    />
                  </label>
                  <small>
                    {tr("Máximo por transferencia (pt)")} · {number(limit)}
                    {!request && totals
                      ? " · " +
                        tr("Disponible para enviar") +
                        " " +
                        number(totals.available)
                      : ""}
                  </small>
                  <button
                    type="submit"
                    className="primary"
                    disabled={!target.trim() || busy || scan}
                  >
                    {tr("Revisar transferencia")}
                    <ArrowRight size={17} />
                  </button>
                </form>
              </>
            )}
            {preview && (
              <form
                className="transfer-review bill-form stack"
                onSubmit={confirm}
              >
                <Route row={preview} member={member} other={preview.other} />
                <small>
                  {tr("Revisa el número de socio antes de confirmar.")}
                </small>
                <Parts parts={preview.parts} data={data} />
                <p className="note">
                  {tr(
                    row
                      ? "Los puntos se moverán al confirmar. Conservan su origen y su fecha de caducidad."
                      : request
                        ? "La otra persona decidirá si acepta. No se consulta su saldo al solicitar puntos."
                        : "La propuesta no reserva puntos. La otra persona debe aceptarla. Si cambian los lotes habrá que preparar otro envío.",
                  )}
                </p>
                {!row && (
                  <small>
                    {preview.lot_deadline
                      ? tr("Plazo de respuesta") +
                        " · " +
                        deadline(preview.lot_deadline)
                      : preview.hours
                        ? tr("Plazo de respuesta") +
                          " · " +
                          preview.hours +
                          " h"
                        : tr("Sin plazo de respuesta")}
                  </small>
                )}
                {row && row.expires > 0 && (
                  <small>
                    {tr("Plazo de respuesta")} · {deadline(row.expires)}
                  </small>
                )}
                {preview.pin && (
                  <label>
                    {tr("PIN del carnet que envía")}
                    <input
                      type="password"
                      name="pin"
                      inputMode="numeric"
                      autoComplete="off"
                      required
                      maxLength={6}
                      pattern="[0-9]{6}"
                    />
                  </label>
                )}
                <label className="check">
                  <input type="checkbox" required />
                  {tr("He revisado el destinatario y los puntos.")}
                </label>
                <div className="club-actions">
                  {!row && (
                    <button
                      type="button"
                      className="secondary"
                      disabled={busy}
                      onClick={() => {
                        review(undefined);
                        fail("");
                      }}
                    >
                      {tr("Editar")}
                    </button>
                  )}
                  <button className="primary" type="submit" disabled={busy}>
                    {tr(
                      row
                        ? "Aceptar transferencia"
                        : request
                          ? "Pedir puntos"
                          : "Proponer envío",
                    )}
                  </button>
                </div>
              </form>
            )}
          </div>
        </Modal>
      )}
    </div>
  );
}
