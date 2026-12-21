import { useText } from "./language";
import { useState, FormEvent } from "react";
import { FileCheck2 } from "lucide-react";
import { Modal } from "./common";
import { money } from "./model";
import type { BillingData, BankRow, BillResult } from "./billing-model";

const operationCount = (n: number) =>
  n === 1 ? "1 operación" : n + " operaciones";
const counts = (result: BillResult) =>
  "Ya registradas · " + result.duplicates + " · Omitidas · " + result.skipped;
const effect: Record<BankRow["effect"], string> = {
  confirm: "Confirmar cobro",
  return: "Devolver cobro",
  cancel: "Anular recibo",
  link: "Vincular al extracto",
  noted: "Registrar aviso sin repetir la devolución",
  wait: "Iniciar la espera",
};

type Review = {
  account: string;
  text: string;
  result: BillResult;
  label: string;
};
type Props = {
  accounts: BillingData["accounts"];
  family: (id: number) => string;
  busy: boolean;
  submit: (body: object) => Promise<BillResult>;
  tell: (text: string) => void;
};
export function BankXml({ accounts, family, busy, submit, tell }: Props) {
  const tr = useText();

  const [open, show] = useState(false),
    [review, setReview] = useState<Review>(),
    [error, fail] = useState(""),
    [reading, read] = useState(false);
  const locked = busy || reading;
  function reset() {
    setReview(undefined);
    fail("");
  }
  function close() {
    reset();
    show(false);
  }
  async function process(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (locked) return;
    fail("");
    const form = new FormData(e.currentTarget);
    read(true);
    try {
      if (review) {
        const { account, text, result } = review;
        if (!result.approval) return;
        const reason = String(form.get("reason") || "").trim();
        if (reason.length < 4)
          throw Error("Escribe un motivo de al menos cuatro caracteres.");
        const accepted = await submit({
          action: "bank_xml",
          account,
          text,
          approval: result.approval,
          reason,
        });
        close();
        tell(
          "Informe aplicado · " +
            operationCount(accepted.rows?.length ?? 0) +
            " · " +
            counts(accepted),
        );
        return;
      }
      const account = String(form.get("account") || "");
      const item = accounts.find((a) => a[0] === account);
      const file = form.get("file");
      if (!item || !(file instanceof File) || !file.size || file.size > 1048576)
        throw Error("Selecciona la cuenta y un XML de hasta 1 MiB.");
      let text: string;
      try {
        text = new TextDecoder("utf-8", { fatal: true }).decode(
          await file.arrayBuffer(),
        );
      } catch {
        throw Error("No se pudo leer el archivo. Usa un XML en UTF-8.");
      }
      const result = await submit({ action: "bank_xml", account, text });
      setReview({
        account,
        text,
        result,
        label: item[1] + " · •••• " + item[2],
      });
    } catch (e) {
      fail((e as Error).message);
    } finally {
      read(false);
    }
  }
  const rows = review?.result.rows ?? [];
  return (
    <>
      <button
        className="secondary"
        disabled={locked || !accounts.length}
        onClick={() => {
          tell("");
          show(true);
        }}
      >
        <FileCheck2 size={17} /> {tr("Revisar XML")}
      </button>
      {open && (
        <Modal
          title={review ? tr("Revisar operaciones") : tr("Informe del banco")}
          close={() => {
            if (!locked) close();
          }}
        >
          <form className="bill-form" onSubmit={process}>
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            {!review ? (
              <>
                <p>
                  {tr(
                    "Comprueba abonos y devoluciones con un extracto camt.053, un aviso camt.054 o una respuesta pain.002.",
                  )}
                </p>
                <label>
                  {tr("Cuenta de cobro")}
                  <select
                    name="account"
                    required
                    defaultValue={accounts.length === 1 ? accounts[0][0] : ""}
                  >
                    <option value="" disabled>
                      {tr("Elige la cuenta del informe")}
                    </option>
                    {accounts.map(([id, label, end]) => (
                      <option key={id} value={id}>
                        {label} · •••• {end}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {tr("Informe XML · UTF-8 · máximo 1 MiB")}
                  <input
                    name="file"
                    type="file"
                    required
                    accept=".xml,text/xml,application/xml"
                  />
                </label>
                <p className="hint">
                  {tr(
                    "Comprueba la procedencia del fichero. La vista previa no modifica cuotas ni puntos. Filà no verifica quién emitió el informe.",
                  )}
                </p>
                <button className="primary" disabled={locked}>
                  {locked ? tr("Revisando…") : tr("Ver operaciones")}
                </button>
              </>
            ) : (
              <>
                <div className="note" role="status">
                  <strong>{review.label}</strong>
                  <p>
                    {review.result.format} · {operationCount(rows.length)}
                  </p>
                  <small>{counts(review.result)}</small>
                </div>
                {rows.length > 0 ? (
                  <p>
                    {tr(
                      "Revisa cada operación antes de aplicar cambios a las cuotas y los puntos. La autorización caduca a los 10 minutos o si cambian los datos.",
                    )}
                  </p>
                ) : (
                  <p>
                    {tr(
                      "Sin cambios aplicables. Los avisos de aceptación y los movimientos ajenos o pendientes no confirman cobros.",
                    )}
                  </p>
                )}
                <div className="stack">
                  {rows.map((r) => (
                    <div className="bill-record" key={r.reference}>
                      <div>
                        <strong>{effect[r.effect]}</strong>
                        <small>{family(r.household)}</small>
                        <small>
                          {r.reference}
                          {r.code && " · " + r.code}
                          {r.date &&
                            " · " + r.date.split("-").reverse().join("/")}
                        </small>
                      </div>
                      <b>{money(r.amount)}</b>
                    </div>
                  ))}
                </div>
                {review.result.approval && (
                  <>
                    <label>
                      {tr("Motivo para el registro de actividad")}
                      <input
                        name="reason"
                        required
                        minLength={4}
                        maxLength={180}
                      />
                    </label>
                    <button className="primary" disabled={locked}>
                      {locked ? tr("Aplicando…") : tr("Confirmar cambios")}
                    </button>
                  </>
                )}
                <button
                  key="reset"
                  type="button"
                  className="link"
                  disabled={locked}
                  onClick={reset}
                >
                  {tr("Revisar otro archivo")}
                </button>
              </>
            )}
          </form>
        </Modal>
      )}
    </>
  );
}
