import { useState, FormEvent } from "react";
import { FileLock2 } from "lucide-react";
import { api, Org, when } from "./model";
import { Modal } from "./common";
import { fields, pick, input, tabs } from "./operations";

type Field = {
  id: string;
  label: string;
  kind: string;
  audience: string;
  days: number;
  enabled: number;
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
  details?: { value: string; field: string };
};
const kinds: Record<string, string> = {
  text: "Texto",
  document: "Documento PDF",
  consent: "Consentimiento",
  guardian: "Autorización de menor",
};
const visibility: Record<string, string> = {
  self: "Solo la persona titular",
  admin: "Titular y administración",
};
function download(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 20000);
}
export function Privacy({ org }: { org: Org }) {
  const [state, set] = useState<State>(),
    [busy, wait] = useState(false),
    [error, err] = useState(""),
    [index, show] = useState(0),
    [message, tell] = useState("");
  const admin = org.rights.admin;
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
      if (action === "export")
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
      } else if (action !== "list") tell("Cambio guardado.");
      return true;
    } catch (e) {
      err((e as Error).message);
      return false;
    } finally {
      wait(false);
    }
  }
  async function store(e: FormEvent<HTMLFormElement>, field: Field) {
    const form = e.currentTarget;
    const { v, n, f } = fields(e);
    let value = v("value");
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
        <FileLock2 size={17} /> Privacidad y documentos
      </button>
      {!state && error && (
        <div role="alert" className="note">
          {error}
        </div>
      )}
      {state && (
        <Modal
          title="Privacidad y documentos"
          close={() => {
            if (!busy) {
              set(undefined);
              err("");
            }
          }}
        >
          <div className="stack">
            <p className="hint">
              {org.label} · Los campos y documentos se cifran y se eliminan al
              vencer su plazo.
            </p>
            {tabs(
              admin
                ? ["Mi ficha", "Registros", "Administrar"]
                : ["Mi ficha", "Registros"],
              index,
              (i) => {
                show(i);
                tell("");
                err("");
              },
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
                  <div className="note">Solicitud pendiente de revisión.</div>
                ) : !active?.length ? (
                  <p className="hint">
                    La cábila aún no solicita información adicional.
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
                        {visibility[field.audience]} · {field.days} días
                      </small>
                      {field.kind === "guardian" &&
                        (state.dependants.length ? (
                          pick(
                            "Menor a cargo",
                            "subject",
                            Object.fromEntries(state.dependants),
                          )
                        ) : (
                          <p className="hint">
                            Solo para responsables con menores en la temporada
                            activa.
                          </p>
                        ))}
                      {field.kind === "document" ? (
                        <label>
                          PDF de hasta 512 KiB
                          <input
                            type="file"
                            name="pdf"
                            accept="application/pdf"
                            required
                          />
                        </label>
                      ) : field.kind === "text" ? (
                        input("Respuesta", "value")
                      ) : (
                        <>
                          <label className="check">
                            <input name="accepted" type="checkbox" required />
                            Acepto la declaración indicada.
                          </label>
                          {input(
                            "Firma con el nombre de tu cuenta (" +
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
                          (field.kind === "guardian" &&
                            !state.dependants.length)
                        }
                      >
                        Guardar o sustituir
                      </button>
                    </form>
                  ))
                )}
                <button
                  disabled={busy}
                  className="secondary"
                  onClick={() => run("export")}
                >
                  Descargar mis datos en JSON
                </button>
                <small>
                  Incluye tu ficha, tus movimientos, los dispositivos Web Push y
                  los campos y documentos de esta sección. El archivo descargado
                  queda sin cifrar.
                </small>
                <button
                  disabled={busy}
                  className="link"
                  onClick={() => {
                    if (
                      pending ||
                      confirm(
                        "¿Solicitar a la cábila el borrado de los campos y documentos adicionales?",
                      )
                    )
                      run(pending ? "cancel" : "request");
                  }}
                >
                  {pending
                    ? "Cancelar solicitud"
                    : "Solicitar supresión de campos y documentos"}
                </button>
                <small>
                  Esta solicitud mantiene la cuenta, las cuotas y el historial
                  de operaciones.
                </small>
              </>
            )}
            {index === 1 && (
              <>
                {!state.records.length && (
                  <p>No hay registros vigentes que puedas consultar.</p>
                )}
                {state.records.map((r) => {
                  const f = state.fields.find((v) => v.id === r.field_id);
                  return (
                    <article key={r.id} className="bill-record stack">
                      <strong style={{ overflowWrap: "anywhere" }}>
                        {f?.label}
                      </strong>
                      <span>
                        {r.mine ? "Mi registro" : r.owner}
                        {r.subject ? " · Menor nº " + r.subject : ""}
                      </span>
                      <small>
                        Guardado el {when(r.created)} · Vence el{" "}
                        {new Date(r.expires * 1000).toLocaleDateString("es-ES")}
                      </small>
                      <button
                        className="secondary"
                        disabled={busy}
                        onClick={() =>
                          run("read", { id: r.id }, f?.kind === "document")
                        }
                      >
                        {f?.kind === "document" ? "Descargar PDF" : "Consultar"}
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
                          Retirar y borrar
                        </button>
                      )}
                    </article>
                  );
                })}
              </>
            )}
            {admin && index === 2 && (
              <>
                {state.requests.map(([id, name, date]) => (
                  <div key={id} className="bill-record stack">
                    <strong>
                      {name} · {when(date)}
                    </strong>
                    <button
                      disabled={busy}
                      className="secondary"
                      onClick={() => {
                        if (
                          confirm(
                            "¿Borrar todos los campos y documentos adicionales de esta solicitud? Esta acción es irreversible.",
                          )
                        )
                          run("erase", { id });
                      }}
                    >
                      Atender solicitud de supresión
                    </button>
                  </div>
                ))}
                <form
                  className="stack"
                  onSubmit={async (e) => {
                    const form = e.currentTarget;
                    const { v, n } = fields(e);
                    if (
                      await run("define", {
                        label: v("label"),
                        kind: v("kind"),
                        audience: v("audience"),
                        days: n("days"),
                      })
                    )
                      form.reset();
                  }}
                >
                  <label>
                    Campo o texto de autorización
                    <input
                      name="label"
                      required
                      minLength={3}
                      maxLength={240}
                    />
                  </label>
                  {pick("Tipo", "kind", kinds)}
                  {pick(
                    "Quién puede consultar la respuesta",
                    "audience",
                    visibility,
                  )}
                  {input(
                    "Días de conservación (1 a 3650)",
                    "days",
                    90,
                    "number",
                    false,
                    1,
                  )}
                  <button className="primary" disabled={busy}>
                    Crear campo
                  </button>
                </form>
                {active?.map((f) => (
                  <div key={f.id} className="bill-record stack">
                    <strong style={{ overflowWrap: "anywhere" }}>
                      {f.label}
                    </strong>
                    <small>
                      {kinds[f.kind]} · {visibility[f.audience]} · {f.days} días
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
                      Cerrar campo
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
