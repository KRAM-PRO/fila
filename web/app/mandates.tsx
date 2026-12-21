import { useState, type FormEvent } from "react";
import {
  ChevronRight,
  Download,
  FileSignature,
  Fingerprint,
  Plus,
  ShieldCheck,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { code, when, type Data } from "./model";
import { navigate } from "./motion";
import { keySupport, readKey, type KeyStart } from "./passkey-client";
import { download } from "./privacy-approval";

const labels = {
  requested: "Pendiente de firma",
  submitted: "Pendiente de revisión",
  active: "Activo",
  revoked: "Revocado",
};
type Entry = {
  reference: string;
  status: keyof typeof labels;
  household: number;
  yr: number;
  account: string;
  mine: number;
  signed: string;
  ending: string;
  created: number;
  delivered: number;
  reviewed: number;
};
export type Documents = { eligible: number[]; entries: Entry[] };
type Props = {
  data: Data;
  busy: boolean;
  admin?: boolean;
  submit: (v: object) => Promise<unknown>;
};
type FileResult = { pdf: string; fingerprint: string; holder: string };

async function readFile(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error);
    reader.onload = () => resolve(String(reader.result).split(",")[1]);
    reader.readAsDataURL(file);
  });
}

export function Mandates({ data, busy, admin = false, submit }: Props) {
  const tr = useText(true);
  const [dialog, open] = useState<Entry | "new">();
  const [error, fail] = useState("");
  const [message, tell] = useState("");
  const [waiting, wait] = useState(false);
  const [original, see] = useState(false);
  const [signed, inspect] =
    useState<Pick<FileResult, "fingerprint" | "holder">>();
  const [closing, close] = useState(false);
  const docs = data.billing.documents;
  if (!docs) return null;
  const { eligible } = docs;
  const entries = docs.entries.filter((e) => admin || e.mine);
  if (!admin && !entries.length && !message) return null;
  const pending = entries.filter(
    (e) => e.status === "requested" || e.status === "submitted",
  );
  const history = entries.filter(
    (e) => e.status === "active" || e.status === "revoked",
  );
  const accounts = data.billing.accounts || [];
  const enabled = data.rights.debit;
  const canCreate = enabled && !!accounts.length && !!eligible.length;
  const family = (n: number) =>
    "#" +
    code(n) +
    " · " +
    (data.members.find((m) => m.id === n)?.fullname || "");
  const item = dialog === "new" ? undefined : dialog;
  const locked = waiting || busy;
  const delivering = item?.status === "requested" && !admin && enabled;
  const reviewing = item?.status === "submitted" && admin && enabled;
  const active = item?.status === "active" || item?.status === "revoked";
  const recipient = accounts.find((a) => a[0] === item?.account);
  function show(value: Entry | "new") {
    fail("");
    tell("");
    see(false);
    inspect(undefined);
    close(false);
    open(value);
  }
  async function file(signed: boolean) {
    if (!item || locked) return;
    wait(true);
    fail("");
    try {
      const answer = (await submit({
        action: "download",
        reference: item.reference,
        signed,
      })) as FileResult;
      const bytes = Uint8Array.from(atob(answer.pdf), (c) => c.charCodeAt(0));
      download(
        new Blob([bytes], { type: "application/pdf" }),
        "fila-" + item.reference + (signed ? "-firmado" : "-modelo") + ".pdf",
      );
      if (signed)
        inspect({ holder: answer.holder, fingerprint: answer.fingerprint });
      else see(true);
    } catch (e) {
      fail((e as Error).message);
    } finally {
      wait(false);
    }
  }
  async function perform(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (locked) return;
    const fd = new FormData(e.currentTarget);
    const field = (k: string) => String(fd.get(k) || "").trim();
    const reference = item?.reference || field("reference");
    wait(true);
    fail("");
    try {
      if (closing) {
        await submit({ action: "close", reference });
        tell(tr("Solicitud cerrada"));
      } else if (reviewing && signed) {
        await submit({
          action: "activate",
          reference,
          iban: field("iban"),
          fingerprint: signed.fingerprint,
          reviewed: fd.has("reviewed"),
        });
        tell(tr("Mandato activado"));
      } else if (dialog === "new" || delivering) {
        const f = fd.get("file");
        if (!(f instanceof File) || !f.size || f.size > 524288)
          throw Error(tr("Adjunta un PDF de hasta 512 KiB."));
        const pdf = await readFile(f);
        if (dialog === "new") {
          await submit({
            action: "request",
            reference,
            household: Number(field("household")),
            account: field("account"),
            pdf,
          });
          tell(tr("El titular ya puede descargar el modelo en Mi cuenta."));
        } else {
          const payload = {
            action: "deliver",
            reference,
            holder: field("holder"),
            iban: field("iban"),
            signed: field("signed"),
            pdf,
            accepted: fd.has("accepted"),
          };
          const key = (await submit(payload)) as KeyStart;
          const credential = await readKey(key);
          await submit({
            ...payload,
            proof: { ticket: key.ticket, credential },
          });
          tell(tr("Entrega recibida. Administración revisará el PDF firmado."));
        }
      }
      open(undefined);
    } catch (e) {
      fail(
        e instanceof DOMException
          ? tr("No se pudo completar la entrega. Vuelve a intentarlo.")
          : (e as Error).message,
      );
    } finally {
      wait(false);
    }
  }
  function row(entry: Entry) {
    return (
      <button
        type="button"
        className="mandate-row"
        key={entry.reference}
        disabled={locked}
        onClick={(e) =>
          navigate(
            () => show(entry),
            e.currentTarget.querySelector<HTMLElement>("strong"),
            "mandate",
          )
        }
      >
        <span>
          <strong>{entry.reference}</strong>
          <small>{admin ? family(entry.household) : when(entry.created)}</small>
        </span>
        <span className={"mandate-status " + entry.status}>
          {tr(labels[entry.status])}
        </span>
        <ChevronRight size={17} aria-hidden />
      </button>
    );
  }
  const upload = (label: string) => (
    <label>
      {label} · PDF ≤ 512 KiB
      <input name="file" type="file" accept=".pdf,application/pdf" required />
    </label>
  );
  const iban = (
    <label>
      {reviewing
        ? tr("Copia el IBAN del PDF firmado")
        : tr("IBAN de la cuenta de cargo")}
      <input name="iban" autoComplete="off" maxLength={45} required />
    </label>
  );
  return (
    <section className={"mandate-panel stack " + (admin ? "" : "card padding")}>
      <div className="line bill-wrap">
        <div className="row">
          <span className="family-icon">
            <FileSignature size={20} />
          </span>
          <div>
            <h2>{tr(admin ? "Firma de mandatos" : "Mis domiciliaciones")}</h2>
            <small>SEPA Core · {tr("Adeudos recurrentes")}</small>
          </div>
        </div>
        {admin && enabled && (
          <button
            type="button"
            className="secondary"
            disabled={locked || !canCreate}
            onClick={() => show("new")}
          >
            <Plus size={17} />
            {tr("Solicitar firma")}
          </button>
        )}
      </div>
      {admin && enabled && !canCreate && (
        <p className="hint">
          {tr(
            !accounts.length
              ? "Añade primero una cuenta de cobro."
              : "Se necesita un titular adulto vinculado sin solicitudes pendientes.",
          )}
        </p>
      )}
      {!!pending.length && <div>{pending.map(row)}</div>}
      {!!history.length && (
        <details>
          <summary>
            {tr("Documentos archivados")} · {history.length}
          </summary>
          {history.map(row)}
        </details>
      )}
      {message && (
        <p role="status" className="note">
          {message}
        </p>
      )}
      {dialog && (
        <Modal
          title={tr(
            dialog === "new" ? "Solicitar firma" : "Mandato de domiciliación",
          )}
          close={() => {
            if (!locked) open(undefined);
          }}
        >
          <div className="stack mandate-detail">
            {item && (
              <>
                <div className="mandate-header">
                  <strong className="mandate-ref">{item.reference}</strong>
                  <span className={"mandate-status " + item.status}>
                    {tr(labels[item.status])}
                  </span>
                </div>
                <small>
                  {admin && family(item.household) + " · "}
                  {when(item.created)}
                </small>
                {recipient && (
                  <span>
                    {tr("Cuenta de cobro")} · {recipient[1]} · ••••{" "}
                    {recipient[2]}
                  </span>
                )}
                {!!item.delivered && (
                  <div className="stack note">
                    <strong className="row">
                      <ShieldCheck size={18} />
                      {tr("Entrega con llave de acceso")}
                    </strong>
                    <span>
                      {when(item.delivered)} · IBAN •••• {item.ending}
                    </span>
                    <span>
                      {tr("Fecha de firma")} ·{" "}
                      {item.signed.split("-").reverse().join("/")}
                    </span>
                    {!!item.reviewed && (
                      <span>
                        {tr("Revisión")} · {when(item.reviewed)}
                      </span>
                    )}
                  </div>
                )}
                {!closing && (
                  <>
                    <div className="club-actions">
                      <button
                        type="button"
                        className="secondary"
                        disabled={locked}
                        onClick={() => file(false)}
                      >
                        <Download size={16} />
                        {tr("Descargar modelo")}
                      </button>
                      {!!item.delivered && (
                        <button
                          type="button"
                          className="secondary"
                          disabled={locked}
                          onClick={() => file(true)}
                        >
                          <Download size={16} />
                          {tr("Descargar PDF firmado")}
                        </button>
                      )}
                    </div>
                    <small>
                      {tr(
                        "Los PDF pueden contener datos bancarios. Guarda las descargas en un lugar seguro.",
                      )}
                    </small>
                    {signed && (
                      <div className="mandate-proof">
                        <strong>{signed.holder}</strong>
                        <small>SHA-256</small>
                        <code>{signed.fingerprint}</code>
                      </div>
                    )}
                  </>
                )}
              </>
            )}
            <form
              onSubmit={perform}
              className="stack"
              autoComplete="off"
              aria-busy={locked}
            >
              <fieldset disabled={locked} className="stack">
                {closing ? (
                  <div className="stack">
                    <p className="note">
                      {tr(
                        "Se eliminarán los PDF de esta solicitud y se conservará la referencia. Los mandatos activos seguirán vigentes.",
                      )}
                    </p>
                    <div className="club-actions">
                      <button
                        type="button"
                        className="secondary"
                        disabled={locked}
                        onClick={() => close(false)}
                      >
                        {tr("Volver")}
                      </button>
                      <button
                        type="submit"
                        className="danger"
                        disabled={locked}
                      >
                        {tr("Confirmar cierre")}
                      </button>
                    </div>
                  </div>
                ) : (
                  <>
                    {dialog === "new" && (
                      <>
                        <p className="hint">
                          {tr(
                            "Adjunta el modelo de tu entidad con el acreedor y la referencia. El titular lo recibirá en Mi cuenta.",
                          )}
                        </p>
                        <label>
                          {tr("Titular")}
                          <select name="household" required defaultValue="">
                            <option disabled value="">
                              {tr("Selecciona el titular")}
                            </option>
                            {eligible.map((h) => (
                              <option key={h} value={h}>
                                {family(h)}
                              </option>
                            ))}
                          </select>
                        </label>
                        <label>
                          {tr("Cuenta de cobro")}
                          <select name="account" required>
                            {accounts.map(([id, label, end]) => (
                              <option key={id} value={id}>
                                {label} · •••• {end}
                              </option>
                            ))}
                          </select>
                        </label>
                        <label>
                          {tr("Referencia de mandato recurrente")}
                          <input
                            name="reference"
                            maxLength={35}
                            required
                            autoCapitalize="characters"
                          />
                        </label>
                        {upload(tr("Modelo para firmar"))}
                        <button
                          className="primary"
                          type="submit"
                          disabled={locked || !canCreate}
                        >
                          {tr("Solicitar firma")}
                        </button>
                      </>
                    )}
                    {delivering && (
                      <>
                        <p className="hint">
                          {tr(
                            "Descarga el modelo, revisa los datos y fírmalo fuera de Filà. La llave confirma la entrega del PDF.",
                          )}
                        </p>
                        {!keySupport() ? (
                          <p className="note">
                            {tr(
                              "Para entregar el PDF necesitas HTTPS y un navegador compatible con llaves de acceso.",
                            )}
                          </p>
                        ) : (
                          original && (
                            <>
                              <label>
                                {tr("Titular de la cuenta de cargo")}
                                <input
                                  name="holder"
                                  required
                                  minLength={2}
                                  maxLength={70}
                                />
                              </label>
                              {iban}
                              <label>
                                {tr("Fecha de firma")}
                                <input type="date" name="signed" required />
                              </label>
                              {upload(tr("Mandato firmado"))}
                              <label className="line check">
                                <input
                                  type="checkbox"
                                  name="accepted"
                                  required
                                />
                                {tr(
                                  "He firmado este mandato recurrente y confirmo que los datos coinciden con el PDF.",
                                )}
                              </label>
                              <button
                                className="primary"
                                disabled={locked}
                                type="submit"
                              >
                                <Fingerprint size={17} />
                                {tr("Entregar con mi llave")}
                              </button>
                            </>
                          )
                        )}
                      </>
                    )}
                    {reviewing && (
                      <>
                        <p className="hint">
                          {tr(
                            "Compara los dos PDF. Verifica la firma, el titular, la fecha, la referencia y el acreedor con el procedimiento de tu entidad.",
                          )}
                        </p>
                        {signed && original && (
                          <>
                            {iban}
                            <label className="line check">
                              <input type="checkbox" name="reviewed" required />
                              {tr(
                                "He verificado el mandato firmado y autorizo que sustituya al anterior.",
                              )}
                            </label>
                            <button
                              className="primary"
                              type="submit"
                              disabled={locked}
                            >
                              {tr("Activar mandato")}
                            </button>
                          </>
                        )}
                      </>
                    )}
                    {item && !active && (
                      <button
                        type="button"
                        disabled={locked}
                        className="link"
                        onClick={() => {
                          fail("");
                          close(true);
                        }}
                      >
                        {tr("Cerrar solicitud sin activar")}
                      </button>
                    )}
                  </>
                )}
              </fieldset>
              {error && (
                <p role="alert" className="error">
                  {error}
                </p>
              )}
            </form>
          </div>
        </Modal>
      )}
    </section>
  );
}
