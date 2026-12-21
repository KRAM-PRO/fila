import { useText, translateLabels } from "./language";
import { useState, FormEvent } from "react";
import { PrivacyCases } from "./privacy-cases";
import { FileLock2 } from "lucide-react";
import { api, Org, when } from "./model";
import { Modal } from "./common";
import { keySupport, readKey } from "./passkey-client";
import {
  ReviewDeclaration,
  ConfirmationReceipt,
  download,
  type Receipt,
  type Challenge,
} from "./privacy-approval";
import { fields, pick, input, tabs } from "./operations";

type Field = {
  id: string;
  label: string;
  kind: string;
  audience: string;
  days: number;
  enabled: number;
  require_key: number;
  declaration: string;
};
type State = {
  name: string;
  fields: Field[];
  records: {
    id: string;
    field_id: string;
    subject: number;
    owner: string;
    mine: number;
    created: number;
    expires: number;
  }[];
  requests: [string, string, number, number][];
  dependants: [number, string][];
  answers: number;
  pending_cases: number;
  has_key: boolean;
  details?: Receipt;
};
const baseKinds: Record<string, string> = {
  text: "Texto",
  document: "Documento PDF",
  consent: "Consentimiento",
  guardian: "Autorización de menor",
};
const baseVisibility: Record<string, string> = {
  self: "Solo la persona titular",
  admin: "Titular y administración",
};
export function Privacy({ org }: { org: Org }) {
  const tr = useText(true);
  const visibility = translateLabels(tr, baseVisibility);
  const kinds = translateLabels(tr, baseKinds);

  const [state, set] = useState<State>(),
    [busy, wait] = useState(false),
    [error, err] = useState(""),
    [index, show] = useState(0),
    [message, tell] = useState("");
  const [kind, chooseKind] = useState("text");
  const [receipt, view] = useState<Receipt>();
  const [review, prepare] = useState<Challenge>();
  const admin = org.rights.admin;
  const casesIndex = admin ? 3 : 2;
  const [queue, manage] = useState(false);
  function openCases(administration: boolean) {
    manage(administration);
    show(casesIndex);
    tell("");
    err("");
  }
  const supportsKey = keySupport();
  async function sign(request: Challenge) {
    if (busy) return;
    wait(true);
    err("");
    const s = request.statement;
    try {
      const credential = await readKey(request);
      prepare(undefined);
      await run("save", {
        field: s.field_id,
        subject: s.subject,
        value: s.name,
        accepted: true,
        approval: { ticket: request.ticket, credential },
      });
    } catch {
      prepare(undefined);
      err(
        tr(
          "La llave no ha confirmado la solicitud. Puedes volver a intentarlo.",
        ),
      );
    } finally {
      wait(false);
    }
  }
  async function run(action: string, params: object = {}, pdf = false) {
    wait(true);
    err("");
    tell("");
    try {
      const response = await api<State>("/api/privacy/" + org.org, {
        action,
        ...params,
      });
      const { details, ...list } = response;
      set(list);
      if ((action === "save" || action === "read") && details?.statement) {
        view(details);
        show(1);
      } else if (action === "export")
        download(
          new Blob([JSON.stringify(details, null, 2)], {
            type: "application/json",
          }),
          "fila-" + org.org + ".json",
        );
      else if (action === "read" && details) {
        if (pdf)
          download(
            new Blob(
              [Uint8Array.from(atob(details.value), (c) => c.charCodeAt(0))],
              { type: "application/pdf" },
            ),
            "documento-fila.pdf",
          );
        else tell(details.field + " · " + details.value);
      } else if (action !== "list") tell(tr("Cambio guardado"));
      return true;
    } catch (e) {
      err(tr((e as Error).message));
      return false;
    } finally {
      wait(false);
    }
  }
  async function store(e: FormEvent<HTMLFormElement>, field: Field) {
    const form = e.currentTarget;
    const { v, n, f } = fields(e);
    let value = v("value");
    if (field.require_key) {
      wait(true);
      tell("");
      err("");
      try {
        const challenge = await api<Challenge>("/api/privacy/" + org.org, {
          action: "save",
          prepare: true,
          field: field.id,
          subject: n("subject"),
          value,
          accepted: f.has("accepted"),
        });
        prepare(challenge);
      } catch (e) {
        err(tr((e as Error).message));
      } finally {
        wait(false);
      }
      return;
    }
    const file = f.get("pdf");
    if (file instanceof File) {
      if (file.size > 524288) {
        err("El PDF debe ocupar como máximo 512 KiB.");
        return;
      }
      const reader = new FileReader();
      reader.onerror = () => err("No se pudo leer el PDF.");
      reader.onload = async () => {
        value = String(reader.result).split(",")[1];
        if (
          await run("save", {
            field: field.id,
            subject: 0,
            value,
            accepted: false,
          })
        )
          form.reset();
      };
      reader.readAsDataURL(file);
      return;
    }
    if (
      await run("save", {
        field: field.id,
        subject: n("subject"),
        value,
        accepted: f.has("accepted"),
      })
    )
      form.reset();
  }
  const pending = state?.requests.some((v) => v[3]);
  const active = state?.fields.filter((f) => f.enabled);
  return (
    <>
      <button
        className="secondary"
        disabled={busy}
        onClick={() => {
          show(0);
          run("list");
        }}
      >
        <FileLock2 size={17} /> {tr("Privacidad y documentos")}
      </button>
      {!state && error && (
        <div role="alert" className="note">
          {error}
        </div>
      )}
      {state && (
        <Modal
          title={tr("Privacidad y documentos")}
          close={() => {
            if (!busy && !receipt && !review) {
              chooseKind("text");
              set(undefined);
              err("");
            }
          }}
        >
          <div className="stack">
            <p className="hint">
              {org.label}{" "}
              {tr(
                "· Los campos y documentos se cifran y se eliminan al vencer su plazo.",
              )}
            </p>
            {tabs(
              admin
                ? ["Mi ficha", "Registros", "Administrar", "Supresión"]
                : ["Mi ficha", "Registros", "Supresión"],
              index,
              (i) => {
                if (busy) return;
                chooseKind("text");
                manage(false);
                show(i);
                tell("");
                err("");
              },
            )}
            {index === 0 &&
              (state.answers > 0 || (admin && state.pending_cases > 0)) && (
                <div className="case-controls">
                  {state.answers > 0 && (
                    <button
                      type="button"
                      className="link"
                      disabled={busy}
                      onClick={() => openCases(false)}
                    >
                      {tr("Respuestas disponibles")} · {state.answers}
                    </button>
                  )}
                  {admin && state.pending_cases > 0 && (
                    <button
                      type="button"
                      className="link"
                      disabled={busy}
                      onClick={() => openCases(true)}
                    >
                      {tr("Solicitudes pendientes de la cábila")} ·{" "}
                      {state.pending_cases}
                    </button>
                  )}
                </div>
              )}
            {review && (
              <ReviewDeclaration
                request={review}
                busy={busy}
                replace={state.records.some(
                  (r) =>
                    r.mine &&
                    r.field_id === review.statement.field_id &&
                    r.subject === review.statement.subject,
                )}
                confirm={() => void sign(review)}
                close={() => prepare(undefined)}
              />
            )}
            {receipt && (
              <ConfirmationReceipt
                receipt={receipt}
                close={() => view(undefined)}
              />
            )}
            {error && (
              <div role="alert" className="note">
                {error}
              </div>
            )}
            {message && (
              <div
                role="status"
                className="note"
                style={{ overflowWrap: "anywhere" }}
              >
                {message}
              </div>
            )}
            {index === 0 && (
              <>
                {pending ? (
                  <div className="note">
                    {tr("Solicitud pendiente de revisión.")}
                  </div>
                ) : !active?.length ? (
                  <p className="hint">
                    {tr("La cábila aún no solicita información adicional.")}
                  </p>
                ) : (
                  active.map((field) => (
                    <form
                      key={field.id}
                      className="bill-record stack"
                      onSubmit={(e) => store(e, field)}
                    >
                      <strong style={{ overflowWrap: "anywhere" }}>
                        {field.label}
                      </strong>
                      <small>
                        {visibility[field.audience]} · {field.days} {tr("días")}
                      </small>
                      {field.declaration && (
                        <p
                          style={{
                            whiteSpace: "pre-wrap",
                            overflowWrap: "anywhere",
                          }}
                        >
                          {field.declaration}
                        </p>
                      )}
                      {!!field.require_key && (
                        <div className="note">
                          <strong>{tr("Requiere llave de acceso")}</strong>
                          {!state.has_key ? (
                            <p>
                              {tr(
                                "Antes de firmar, abre Mi cuenta y elige Registrar llave de acceso.",
                              )}
                            </p>
                          ) : (
                            !supportsKey && (
                              <p>
                                {tr(
                                  "Las llaves de acceso requieren un navegador compatible y el dominio HTTPS configurado o localhost.",
                                )}
                              </p>
                            )
                          )}
                        </div>
                      )}
                      {field.kind === "guardian" &&
                        (state.dependants.length ? (
                          pick(
                            tr("Menor a cargo"),
                            "subject",
                            Object.fromEntries(state.dependants),
                          )
                        ) : (
                          <p className="hint">
                            {tr(
                              "Solo para responsables con menores en la temporada activa.",
                            )}
                          </p>
                        ))}
                      {field.kind === "document" ? (
                        <label>
                          {tr("PDF de hasta 512 KiB")}
                          <input
                            type="file"
                            name="pdf"
                            accept="application/pdf"
                            required
                          />
                        </label>
                      ) : field.kind === "text" ? (
                        input(tr("Respuesta"), "value")
                      ) : (
                        <>
                          <label className="check">
                            <input name="accepted" type="checkbox" required />
                            {tr("Acepto la declaración indicada.")}
                          </label>
                          {input(
                            tr("Firma con el nombre de tu cuenta") +
                              " (" +
                              state.name +
                              ")",
                            "value",
                          )}
                        </>
                      )}
                      <button
                        className="primary"
                        disabled={
                          busy ||
                          (!!field.require_key &&
                            (!state.has_key || !supportsKey)) ||
                          (field.kind === "guardian" &&
                            !state.dependants.length)
                        }
                      >
                        {tr(
                          field.require_key
                            ? "Revisar y firmar"
                            : "Guardar o sustituir",
                        )}
                      </button>
                    </form>
                  ))
                )}
                <button
                  disabled={busy}
                  className="secondary"
                  onClick={() => run("export")}
                >
                  {tr("Descargar mis datos en JSON")}
                </button>
                <small>
                  {tr(
                    "Incluye tu ficha, cuotas, movimientos, compras, reservas, accesos, turnos, avisos y documentos de esta cábila. El archivo descargado queda sin cifrar.",
                  )}
                </small>
                <button
                  type="button"
                  className="link"
                  disabled={busy}
                  onClick={() => openCases(false)}
                >
                  {tr("Mis solicitudes de supresión")}
                </button>
              </>
            )}
            {index === 1 && (
              <>
                {!state.records.length && (
                  <p>{tr("No hay registros vigentes que puedas consultar.")}</p>
                )}
                {state.records.map((r) => {
                  const f = state.fields.find((v) => v.id === r.field_id);
                  return (
                    <article key={r.id} className="bill-record stack">
                      <strong style={{ overflowWrap: "anywhere" }}>
                        {f?.label}
                      </strong>
                      <span>
                        {r.mine ? tr("Mi registro") : r.owner}
                        {r.subject ? " · Menor nº " + r.subject : ""}
                      </span>
                      <small>
                        {tr("Guardado el")} {when(r.created)} {tr("· Vence el")}{" "}
                        {new Date(r.expires * 1000).toLocaleDateString("es-ES")}
                      </small>
                      <button
                        className="secondary"
                        disabled={busy}
                        onClick={() =>
                          run("read", { id: r.id }, f?.kind === "document")
                        }
                      >
                        {f?.kind === "document"
                          ? tr("Descargar PDF")
                          : tr("Consultar")}
                      </button>
                      {!!r.mine && (
                        <button
                          className="link"
                          disabled={busy}
                          onClick={() => {
                            if (
                              confirm(
                                "¿Retirar este registro y borrar su contenido?",
                              )
                            )
                              run("withdraw", { id: r.id });
                          }}
                        >
                          {tr("Retirar y borrar")}
                        </button>
                      )}
                    </article>
                  );
                })}
              </>
            )}
            {index === casesIndex && (
              <PrivacyCases
                queue={queue}
                key={org.org}
                org={org}
                changed={() => void run("list")}
              />
            )}
            {admin && index === 2 && (
              <>
                <button
                  className="secondary"
                  type="button"
                  disabled={busy}
                  onClick={() => openCases(true)}
                >
                  {tr("Solicitudes de supresión")}
                </button>
                <form
                  className="stack"
                  onSubmit={async (e) => {
                    const form = e.currentTarget;
                    const { v, n, f } = fields(e);
                    if (
                      await run("define", {
                        declaration: v("declaration"),
                        require_key: f.has("require_key"),
                        label: v("label"),
                        kind: v("kind"),
                        audience: v("audience"),
                        days: n("days"),
                      })
                    ) {
                      form.reset();
                      chooseKind("text");
                    }
                  }}
                >
                  <label>
                    {tr("Campo o texto de autorización")}
                    <input
                      name="label"
                      required
                      minLength={3}
                      maxLength={240}
                    />
                  </label>
                  <label>
                    {tr("Tipo")}
                    <select
                      name="kind"
                      value={kind}
                      onChange={(e) => chooseKind(e.target.value)}
                    >
                      {Object.entries(kinds).map(([v, t]) => (
                        <option key={v} value={v}>
                          {t}
                        </option>
                      ))}
                    </select>
                  </label>
                  {(kind === "consent" || kind === "guardian") && (
                    <>
                      <label>
                        {tr("Texto completo de la declaración")}
                        <textarea
                          name="declaration"
                          rows={6}
                          maxLength={6000}
                        />
                        <small>
                          {tr(
                            "Opcional, hasta 6000 caracteres. Lo verá toda la cábila. Evita incluir datos personales.",
                          )}
                        </small>
                      </label>
                      <label className="check">
                        <input type="checkbox" name="require_key" />
                        {tr("Exigir confirmación con llave de acceso")}
                      </label>
                      <small>
                        {tr(
                          "Solo podrán firmar las personas que tengan una llave registrada. El texto y este requisito quedan fijos al crear el campo.",
                        )}
                      </small>
                    </>
                  )}
                  {pick(
                    tr("Quién puede consultar la respuesta"),
                    "audience",
                    visibility,
                  )}
                  {input(
                    tr("Días de conservación (1 a 3650)"),
                    "days",
                    90,
                    "number",
                    false,
                    1,
                  )}
                  <button className="primary" disabled={busy}>
                    {tr("Crear campo")}
                  </button>
                </form>
                {active?.map((f) => (
                  <div key={f.id} className="bill-record stack">
                    <strong style={{ overflowWrap: "anywhere" }}>
                      {f.label}
                    </strong>
                    <small>
                      {kinds[f.kind]} · {visibility[f.audience]} · {f.days}{" "}
                      {tr("días")}
                      {!!f.require_key &&
                        " · " + tr("Requiere llave de acceso")}
                    </small>
                    <button
                      className="link"
                      disabled={busy}
                      onClick={() => {
                        if (
                          confirm(
                            "¿Cerrar el campo a nuevas respuestas? Las anteriores mantendrán su plazo.",
                          )
                        )
                          run("retire", { id: f.id });
                      }}
                    >
                      {tr("Cerrar campo")}
                    </button>
                  </div>
                ))}
              </>
            )}
          </div>
        </Modal>
      )}
    </>
  );
}
