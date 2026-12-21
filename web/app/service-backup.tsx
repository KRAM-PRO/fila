import { useState } from "react";
import {
  CircleCheck,
  Clock3,
  CloudUpload,
  Copy,
  HardDrive,
  Maximize2,
  TriangleAlert,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { number } from "./model";
import { navigate } from "./motion";

const states = {
  missing: "Sin informe de copia",
  invalid: "Informe no disponible",
  running: "Copia iniciada",
  failed: "Falló el último intento",
  complete: "Copia completada",
};

type Summary = {
  at: number;
  engine: string;
  version: string;
  bytes: number;
  fingerprint: string;
};

export type ServiceReport = {
  state: keyof typeof states;
  attempt?: number;
  latest?: Summary;
  engineMatches?: boolean;
  external?: {
    state: "invalid" | "running" | "failed" | "complete";
    at?: number;
  } | null;
};

function ExternalStatus({
  report,
  date,
}: {
  report: ServiceReport["external"];
  date: (ts: number) => string;
}) {
  const tr = useText(true);
  const title = {
    missing: "Sin registro de envío para esta copia",
    invalid: "Informe no disponible",
    running: "Transferencia iniciada",
    failed: "Envío pendiente de revisión",
    complete: "Transferencia confirmada",
  };
  const state = report?.state || "missing";
  const bad = state === "failed" || state === "invalid";
  const Icon = bad
    ? TriangleAlert
    : state === "complete"
      ? CircleCheck
      : state === "running"
        ? Clock3
        : CloudUpload;
  return (
    <div className="p-backup">
      <div>
        <small>{tr("Archivo externo en S3")}</small>
        <strong className="row">
          <Icon size={17} aria-hidden />
          {tr(title[state])}
        </strong>
        {report?.at && <small>{date(report.at)}</small>}
        {state === "missing" && (
          <small>
            {tr(
              "El archivo externo es opcional y se configura en el servidor.",
            )}
          </small>
        )}
        {state === "complete" && (
          <small>
            {tr(
              "Filà comprobó el tamaño y la suma SHA-256 de los bloques al completar el envío. Guarda la huella para localizar esta copia.",
            )}
          </small>
        )}
        {bad && (
          <small>
            {tr(
              "Consulta el registro de fila-s3 en el servidor. La copia local se conserva.",
            )}
          </small>
        )}
      </div>
    </div>
  );
}

export function ServiceBackup({
  report,
  engine,
  instance,
  date,
}: {
  report: ServiceReport;
  engine: string;
  instance: string;
  date: (ts: number) => string;
}) {
  const tr = useText(true);
  const [detail, open] = useState<Summary>();
  const [feedback, notify] = useState("");
  const { latest, state, attempt } = report;
  const warning = state === "failed" || state === "invalid";
  const Icon = warning
    ? TriangleAlert
    : state === "complete"
      ? CircleCheck
      : Clock3;
  async function copy(fingerprint: string) {
    try {
      await navigator.clipboard.writeText(fingerprint);
      notify("Copiado");
    } catch {
      notify("Selecciona la huella y cópiala manualmente.");
    }
  }
  return (
    <section className="card padding stack p-full">
      <h2 className="row">
        <HardDrive size={19} />
        {tr("Copia completa de Linux")}
      </h2>
      <p className="hint">
        {tr(
          "La copia completa incluye la base, los documentos, la configuración y la clave. Se programa en el servidor y requiere una parada del servicio.",
        )}
      </p>
      <div className="p-mode">
        <Icon size={21} aria-hidden />
        <div>
          <strong>{tr(states[state])}</strong>
          {attempt && <small>{date(attempt)}</small>}
          {warning && (
            <small>
              {tr("Revisa el registro del servicio de copias en el servidor.")}
            </small>
          )}
        </div>
      </div>
      {latest && (
        <>
          <div className="p-backup">
            <div>
              <small>{tr("Última copia completada")}</small>
              <strong>{date(latest.at)}</strong>
              <small>
                {latest.engine} · Filà {latest.version} ·{" "}
                {number(Math.ceil(latest.bytes / 1024))} KiB
              </small>
            </div>
            <button
              type="button"
              className="secondary"
              onClick={(e) => {
                const source = e.currentTarget.querySelector("code");
                navigate(
                  () => {
                    notify("");
                    open(latest);
                  },
                  source,
                  "backup",
                );
              }}
            >
              <Maximize2 size={16} aria-hidden />
              <code dir="ltr">
                {latest.fingerprint.slice(0, 8)}…{latest.fingerprint.slice(-8)}
              </code>
              {tr("Ampliar huella")}
            </button>
          </div>
          <ExternalStatus report={report.external} date={date} />
          {report.engineMatches === false && (
            <p className="row">
              <TriangleAlert size={18} />
              {tr("El motor actual es diferente al de la última copia.")}
            </p>
          )}
          <small>
            {tr(
              "El informe registra la creación de la copia. Comprueba por separado que sigue disponible.",
            )}
          </small>
        </>
      )}
      <div className="p-backup">
        <span>
          {tr("Instalación actual")} · {engine}
        </span>
        <code dir="ltr">{instance}</code>
      </div>
      {detail && (
        <Modal title={tr("Huella SHA-256")} close={() => open(undefined)}>
          <div className="stack">
            <strong>
              {date(detail.at)} · {detail.engine} · Filà {detail.version}
            </strong>
            <code className="p-fingerprint" dir="ltr" tabIndex={0}>
              {detail.fingerprint}
            </code>
            <p className="hint">
              {tr(
                "Guarda esta huella fuera del servidor junto con la fecha y el identificador de la instalación de origen. Se usará para comparar el archivo SHA256SUMS al recuperar la copia.",
              )}
            </p>
            <button
              type="button"
              className="primary"
              onClick={() => copy(detail.fingerprint)}
            >
              <Copy size={17} />
              {tr("Copiar huella")}
            </button>
            <span role="status">{feedback && tr(feedback)}</span>
          </div>
        </Modal>
      )}
    </section>
  );
}
