import { useState, type FormEvent } from "react";
import { FolderSync, RefreshCw, Settings2 } from "lucide-react";
import { Modal } from "./common";
import { useText, translateLabels } from "./language";
import { when } from "./model";
import type { BankInboxData, BillingData, InboxMode } from "./billing-model";

type Props = {
  data: BankInboxData;
  accounts: BillingData["accounts"];
  debit: boolean;
  busy: boolean;
  archived: boolean;
  submit: (v: object) => Promise<unknown>;
};
const modes = {
  off: "Desactivada",
  read: "Solo importar",
  credits: "Importar y conciliar abonos exactos",
};
export function BankInbox({
  data,
  accounts,
  debit,
  busy,
  archived,
  submit,
}: Props) {
  const tr = useText(true);
  const labels = translateLabels(tr, modes);
  const [selected, select] = useState(accounts[0]?.[0] || "");
  const [desired, set] = useState<InboxMode>("read"),
    [editing, edit] = useState(false),
    [error, fail] = useState(""),
    [info, tell] = useState("");
  const account = accounts.find((a) => a[0] === selected) || accounts[0];
  if (!account) return null;
  const [id, label, ending] = account;
  const current = data.channels.find((c) => c.account === id);
  const mode = current?.mode || "off";
  const files = data.files.filter((f) => f.account === id);
  const active = mode !== "off";
  const enabled = data.available && !archived;
  const canEdit = !archived && (enabled || active);
  async function send(change: object, message: string) {
    if (busy) return;
    fail("");
    tell("");
    try {
      await submit(change);
      tell(tr(message));
      edit(false);
    } catch (e) {
      fail(tr((e as Error).message));
    }
  }
  function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    return send(
      {
        action: "inbox",
        account: id,
        mode: desired,
        reason: String(form.get("reason") || "").trim(),
      },
      desired === "off"
        ? "Recepción desactivada."
        : "Modalidad guardada. Facilita el nuevo identificador de carpeta al operador del servidor.",
    );
  }
  const alert = error && (
    <p className="error" role="alert">
      {error}
    </p>
  );
  return (
    <details className="bank-inbox">
      <summary>
        <FolderSync size={18} />
        {tr("Recepción automática de Norma 43")}
        <span>
          {data.channels.filter((c) => c.mode !== "off").length} /{" "}
          {accounts.length}
        </span>
      </summary>
      <div className="stack">
        <p className="hint">
          {tr(
            "Cada cuenta recibe extractos en una carpeta privada de esta temporada. El operador del servidor configura la entrega con el banco o su proveedor.",
          )}
        </p>
        <div className="club-actions">
          <label>
            {tr("Cuenta de cobro")}
            <select
              value={id}
              disabled={busy}
              onChange={(e) => {
                select(e.target.value);
                tell("");
                fail("");
              }}
            >
              {accounts.map(([k, name, end]) => (
                <option key={k} value={k}>
                  {name} · •••• {end}
                </option>
              ))}
            </select>
          </label>
          {canEdit && (
            <button
              type="button"
              className="secondary"
              disabled={busy}
              onClick={() => {
                set(active ? "off" : "read");
                fail("");
                tell("");
                edit(true);
              }}
            >
              <Settings2 size={16} />
              {tr("Configurar recepción")}
            </button>
          )}
          {enabled && active && (
            <button
              type="button"
              className="secondary"
              disabled={busy || (!debit && mode === "credits")}
              onClick={() =>
                send(
                  { action: "check_inbox", account: id },
                  "Consulta terminada. Revisa el estado de la carpeta y el historial.",
                )
              }
            >
              <RefreshCw size={16} />
              {tr("Recibir ahora")}
            </button>
          )}
        </div>
        {!editing && alert}
        {info && (
          <p role="status" className="note">
            {info}
          </p>
        )}
        <div>
          <strong>{labels[mode]}</strong>
          {!data.available && !archived && (
            <p className="hint">
              {tr(
                "La recepción de Norma 43 no está habilitada en el servidor.",
              )}
            </p>
          )}
          {active && current && !archived && (
            <>
              <small>{tr("Identificador de carpeta")}</small>
              <code>{current.channel}</code>
              <small>
                {current.checked
                  ? tr("Última consulta") + " · " + when(current.checked)
                  : tr("Pendiente de la primera consulta")}
              </small>
              {current.issue && <p className="error">{tr(current.issue)}</p>}
              {mode === "credits" && (
                <p className="hint">
                  {tr(
                    "Solo se concilian abonos individuales de remesas presentadas con cuenta, referencia, día e importe coincidentes. Los cargos y las dudas quedan para revisión.",
                  )}
                </p>
              )}
              {mode === "credits" && !debit && (
                <p className="error">{tr("Domiciliación desactivada.")}</p>
              )}
            </>
          )}
        </div>
        <div>
          <h3>{tr("Historial de recepción")}</h3>
          <p className="hint">
            {tr(
              "Se muestran los ficheros de esta cuenta entre los 100 más recientes de la temporada.",
            )}
          </p>
          {!files.length && (
            <p className="empty">
              {tr("No hay entregas recientes para esta cuenta.")}
            </p>
          )}
          {files.map((f, index) => (
            <div className="bill-record" key={f.checksum + index}>
              <div>
                <strong>
                  {when(f.received)} · {labels[f.mode]}
                </strong>
                <small>
                  SHA-256 · <code>{f.checksum}</code>
                </small>
                {f.issue ? (
                  <p className="error">
                    {tr("Fichero rechazado")} · {tr(f.issue)}
                  </p>
                ) : (
                  <small>
                    {tr("Apuntes nuevos")} {f.added} · {tr("Duplicados")}{" "}
                    {f.duplicates} · {tr("Conciliados")} {f.matched} ·{" "}
                    {tr("Para revisar")} {f.added - f.matched}
                  </small>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>
      {editing && (
        <Modal
          title={tr("Configurar recepción")}
          close={() => {
            if (!busy) {
              edit(false);
              fail("");
            }
          }}
        >
          <form className="bill-form stack" onSubmit={save}>
            <strong>
              {label} · •••• {ending}
            </strong>
            <label>
              {tr("Modalidad de recepción")}
              <select
                value={desired}
                onChange={(e) => set(e.target.value as InboxMode)}
              >
                {(["off", "read", "credits"] as const).map((m) => (
                  <option
                    key={m}
                    value={m}
                    disabled={
                      m === mode ||
                      (m !== "off" && !enabled) ||
                      (m === "credits" && !debit)
                    }
                  >
                    {labels[m]}
                  </option>
                ))}
              </select>
            </label>
            <p className="hint">
              {tr(
                desired === "off"
                  ? "Se detiene la recepción. Los apuntes y el historial se conservan."
                  : "Cada cambio genera un identificador nuevo. La carpeta anterior deja de utilizarse.",
              )}
            </p>
            {desired === "read" && (
              <p className="hint">
                {tr(
                  "Todos los movimientos quedarán pendientes de conciliación.",
                )}
              </p>
            )}
            {desired === "credits" && (
              <>
                <p>
                  {tr(
                    "Solo se concilian abonos individuales de remesas presentadas con cuenta, referencia, día e importe coincidentes. Los cargos y las dudas quedan para revisión.",
                  )}
                </p>
                <label className="check">
                  <input type="checkbox" required />
                  {tr(
                    "Autorizo que los abonos coincidentes confirmen recibos y puedan liberar puntos según las reglas vigentes.",
                  )}
                </label>
              </>
            )}
            <label>
              {tr("Motivo del cambio")}
              <input name="reason" minLength={4} maxLength={180} required />
            </label>
            {alert}
            <button className="primary" disabled={busy || desired === mode}>
              {tr("Guardar")}
            </button>
          </form>
        </Modal>
      )}
    </details>
  );
}
