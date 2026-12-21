import { useEffect, useState } from "react";
import { Download, Fingerprint, ShieldCheck } from "lucide-react";
import { useText } from "./language";
import { Modal } from "./common";
import { when } from "./model";
import type { KeyStart } from "./passkey-client";

type Statement = {
  organization: string;
  season: number;
  field_id: string;
  field: string;
  declaration: string;
  name: string;
  subject: number;
  child: string | null;
  audience: "admin" | "self";
  days: number;
  method: "passkey" | "name";
};
export type Challenge = KeyStart & { expires: number; statement: Statement };
export type Receipt = {
  id: string;
  value: string;
  field: string;
  statement?: Statement;
  signed_at: number;
  expires: number;
};
export function download(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 20000);
}

function Declaration({ data }: { data: Statement }) {
  const tr = useText(true);
  return (
    <div className="stack" style={{ overflowWrap: "anywhere" }}>
      <small>
        {data.organization} · {data.season}
      </small>
      <strong>{data.field}</strong>
      {data.declaration && (
        <p style={{ whiteSpace: "pre-wrap" }}>{data.declaration}</p>
      )}
      <div className="note stack">
        <span>
          {tr("Firmante")} · <strong>{data.name}</strong>
        </span>
        {data.child && (
          <span>
            {tr("Menor a cargo")} · <strong>{data.child}</strong> · #
            {data.subject}
          </span>
        )}
        <small>
          {tr(
            data.audience === "admin"
              ? "Titular y administración"
              : "Solo la persona titular",
          )}{" "}
          · {data.days} {tr("días")}
        </small>
      </div>
    </div>
  );
}

export function ReviewDeclaration({
  request,
  busy,
  replace,
  confirm,
  close,
}: {
  request: Challenge;
  busy: boolean;
  replace: boolean;
  confirm: () => void;
  close: () => void;
}) {
  const tr = useText(true);
  const [expired, expire] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(
      () => expire(true),
      Math.max(0, request.expires * 1000 - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [request.expires]);
  return (
    <Modal
      title={tr("Revisa la declaración")}
      close={() => {
        if (!busy) close();
      }}
    >
      <div className="stack">
        <Declaration data={request.statement} />
        {replace && (
          <p className="note">
            {tr(
              "La confirmación sustituirá la respuesta anterior para este campo y esta persona.",
            )}
          </p>
        )}
        <p className="hint">
          {tr(
            "La llave confirma tu identidad de cuenta en Filà. El justificante recoge tu aceptación del texto mostrado.",
          )}
        </p>
        {expired && (
          <p className="error" role="alert">
            {tr(
              "Tiempo para confirmar agotado. Vuelve a revisar la declaración.",
            )}
          </p>
        )}
        <div className="club-actions">
          <button
            type="button"
            className="secondary"
            disabled={busy}
            onClick={close}
          >
            {tr("Volver")}
          </button>
          <button
            type="button"
            className="primary"
            disabled={expired || busy}
            onClick={confirm}
          >
            <Fingerprint size={17} />
            {tr("Confirmar con mi llave")}
          </button>
        </div>
      </div>
    </Modal>
  );
}

export function ConfirmationReceipt({
  receipt,
  close,
}: {
  receipt: Receipt;
  close: () => void;
}) {
  const tr = useText(true);
  const data = receipt.statement;
  if (!data) return null;
  return (
    <Modal title={tr("Justificante de aceptación")} close={close}>
      <div className="stack">
        <Declaration data={data} />
        <strong className="row">
          <ShieldCheck size={18} />
          {tr(
            data.method === "passkey"
              ? "Confirmación con llave de acceso"
              : "Aceptación con nombre",
          )}
        </strong>
        <small style={{ overflowWrap: "anywhere" }}>
          {tr("Guardado el")} {when(receipt.signed_at)} {tr("· Vence el")}{" "}
          {when(receipt.expires)}
          <br />
          {tr("N.º")} {receipt.id}
        </small>
        <button
          type="button"
          className="secondary"
          onClick={() =>
            download(
              new Blob([JSON.stringify(receipt, null, 2)], {
                type: "application/json",
              }),
              "fila-" + receipt.id + ".json",
            )
          }
        >
          <Download size={17} />
          {tr("Descargar justificante en JSON")}
        </button>
        <small>
          {tr(
            "El justificante descargado contiene datos personales y queda sin cifrar.",
          )}
        </small>
        <button type="button" className="primary" onClick={close}>
          {tr("Cerrar")}
        </button>
      </div>
    </Modal>
  );
}
