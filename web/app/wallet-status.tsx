import { useEffect, useState } from "react";
import { RefreshCw, WalletCards } from "lucide-react";
import { api } from "./model";

const statuses = {
  missing: "Sin configurar",
  invalid: "Revisar",
  ready: "Configurado",
  soon: "Caduca pronto",
};
const validity = {
  future: "Aún no válido",
  expired: "Caducado",
  invalid: "Fechas incorrectas",
  soon: "Renovar",
  valid: "En vigor",
};
type Report = {
  state: keyof typeof statuses;
  detail: string;
  dates: {
    label: string;
    start: number;
    end: number;
    state: keyof typeof validity;
  }[];
};
type WalletReports = { apple: Report; google: Report };
const formatDate = new Intl.DateTimeFormat("es-ES", {
  dateStyle: "medium",
  timeStyle: "short",
});
function Issuer({ name, report }: { name: string; report: Report }) {
  return (
    <article className="p-issuer">
      <div className="line">
        <h3>{name} Wallet</h3>
        <span
          className={
            report.state === "missing"
              ? "pill"
              : report.state === "ready"
                ? "p-state"
                : "p-state paused"
          }
        >
          {statuses[report.state]}
        </span>
      </div>
      <p className="hint">{report.detail}</p>
      {report.dates.map(({ label, start, end, state }) => (
        <div className="line" key={label}>
          <div>
            <strong>{label}</strong>
            {state !== "invalid" && (
              <small>
                {state === "future"
                  ? "Desde el " + formatDate.format(start)
                  : (state === "expired" ? "Caducó el " : "Caduca el ") +
                    formatDate.format(end)}
              </small>
            )}
          </div>
          <span className={state === "valid" ? "p-state" : "p-state paused"}>
            {validity[state]}
          </span>
        </div>
      ))}
    </article>
  );
}

export function WalletStatus() {
  const [reports, setReports] = useState<WalletReports>();
  const [error, setError] = useState("");
  const [revision, setRevision] = useState(0);
  const loading = !reports && !error;
  useEffect(() => {
    let active = true;
    api<WalletReports>("/passes/status", {})
      .then((data) => {
        if (active) setReports(data);
      })
      .catch((e) => {
        if (active) setError(e.message || "No se pudo consultar Wallet.");
      });
    return () => {
      active = false;
    };
  }, [revision]);
  return (
    <section
      className="card padding stack p-wallet"
      aria-labelledby="wallet-title"
    >
      <div className="line">
        <h2 className="row" id="wallet-title">
          <WalletCards size={20} />
          Pases de Wallet
        </h2>
        <button
          type="button"
          className="secondary"
          disabled={loading}
          onClick={() => {
            setReports(undefined);
            setError("");
            setRevision((n) => n + 1);
          }}
        >
          <RefreshCw size={15} />
          Actualizar
        </button>
      </div>
      <p className="hint">
        Let’s Encrypt protege la descarga por HTTPS. Apple y Google necesitan
        sus propias credenciales para emitir los carnets.
      </p>
      <div aria-live="polite" aria-busy={loading}>
        {loading && (
          <span className="hint">Leyendo la configuración del servidor…</span>
        )}
        {error && <span role="alert">{error}</span>}
        {reports && (
          <div className="p-issuers">
            <Issuer name="Apple" report={reports.apple} />
            <Issuer name="Google" report={reports.google} />
          </div>
        )}
      </div>
      <small>
        Revisión local de los archivos del servidor. Los permisos de publicación
        se gestionan con cada proveedor. El QR web y el impreso funcionan por
        separado.
      </small>
    </section>
  );
}
