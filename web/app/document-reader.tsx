import { useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Eye,
  EyeOff,
  FileText,
  ScanText,
  ClipboardList,
} from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { api } from "./model";
import { DocumentImage } from "./document-zoom";
import { documentFields, type DocumentFields } from "./document-fields";
import type { Inventory, Purchase, PurchaseProgress } from "./inventory-model";

const methods = {
  pdf: "Texto del PDF",
  scan: "Página escaneada",
  image: "Texto de la imagen",
  plain: "Lectura automática",
};
const labels = {
  note: "Albarán",
  code: "Lote",
  until: "Caducidad",
  invoice: "Factura",
  due_date: "Vencimiento",
};
type Reading = {
  method: keyof typeof methods;
  page: number;
  pages: number;
  text: string;
  truncated: boolean;
};
export function DocumentReader({
  index,
  endpoint,
  image,
  driver,
  order,
  progress,
  supplier,
  prepare,
}: {
  index: number;
  endpoint: string;
  image: boolean;
  driver: Inventory["reader"];
  order: Purchase;
  progress: PurchaseProgress;
  supplier: string;
  prepare?: (mode: "receive" | "settle", fields: DocumentFields) => void;
}) {
  const tr = useText(true);
  const [button, open] = useState<HTMLButtonElement>();
  const [reading, display] = useState<Reading>();
  const [page, select] = useState(1);
  const [pages, count] = useState<number>();
  const [original, compare] = useState(false);
  const [loading, pending] = useState(false);
  const [error, fail] = useState("");
  const serial = useRef(0);
  const paged = driver === "pages" && !image;
  const title = tr("Documento") + " " + index;
  useEffect(() => {
    if (!button) return;
    const hide = () => {
      if (document.hidden) close();
    };
    document.addEventListener("visibilitychange", hide);
    return () => {
      serial.current++;
      document.removeEventListener("visibilitychange", hide);
    };
  }, [button, endpoint]);
  function close() {
    serial.current++;
    open(undefined);
    display(undefined);
    count(undefined);
    pending(false);
    fail("");
    compare(false);
  }
  async function read(n: number, scan = false) {
    const id = ++serial.current;
    select(n);
    display(undefined);
    fail("");
    pending(true);
    try {
      const next = await api<Reading>(endpoint, {
        ocr: true,
        page: n,
        mode: scan ? "scan" : "auto",
      });
      if (id === serial.current) {
        display(next);
        count(next.pages);
      }
    } catch (e) {
      if (id === serial.current) fail((e as Error).message);
    } finally {
      if (id === serial.current) pending(false);
    }
  }
  const fields =
    reading && !reading.truncated ? documentFields(reading.text) : {};
  const values = Object.entries(fields) as [keyof DocumentFields, string][];
  const canReceive =
    progress.remaining > 0 && !!(fields.note || fields.code || fields.until);
  const canSettle =
    progress.received > 0 &&
    !!(
      (!order.invoice && fields.invoice) ||
      (!progress.due_date && fields.due_date)
    );
  if (driver === "none")
    return <small>{tr("Lectura local desactivada")}</small>;
  return (
    <>
      <button
        type="button"
        className="link"
        aria-label={tr("Leer texto") + " · " + title}
        onClick={(e) => {
          open(e.currentTarget);
          void read(1);
        }}
      >
        <ScanText size={15} />
        {tr("Leer texto")}
      </button>
      {button && (
        <Modal
          title={tr("Lectura del documento") + " · " + index}
          zoomFrom={button}
          close={close}
        >
          <div className="reader stack">
            <div className="line bill-wrap">
              <strong>{supplier}</strong>
              {(image || paged) && (
                <button
                  type="button"
                  className="link"
                  aria-pressed={original}
                  onClick={() => compare(!original)}
                >
                  {original ? <EyeOff size={16} /> : <Eye size={16} />}
                  {tr(original ? "Ocultar original" : "Ver original")}
                </button>
              )}
            </div>
            {paged && (
              <div className="reader-pages">
                <button
                  type="button"
                  className="secondary"
                  disabled={loading || page <= 1}
                  onClick={() => void read(page - 1)}
                  aria-label={tr("Anterior")}
                >
                  <ArrowLeft size={17} />
                </button>
                <form
                  className="reader-page"
                  key={page}
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!loading)
                      void read(
                        Number(new FormData(e.currentTarget).get("page")),
                      );
                  }}
                >
                  <label>
                    {tr("Página")}{" "}
                    <input
                      type="number"
                      min={1}
                      max={pages || 4294967295}
                      defaultValue={page}
                      name="page"
                      required
                      disabled={loading}
                    />
                  </label>
                  {pages !== undefined && (
                    <span>
                      {tr("de")} {pages}
                    </span>
                  )}
                  <button
                    type="submit"
                    className="link"
                    aria-label={tr("Ir a la página")}
                    title={tr("Ir a la página")}
                    disabled={loading}
                  >
                    <FileText size={18} />
                  </button>
                </form>
                <button
                  type="button"
                  className="secondary"
                  aria-label={tr("Siguiente")}
                  disabled={loading || !pages || page >= pages}
                  onClick={() => void read(page + 1)}
                >
                  <ArrowRight size={17} />
                </button>
              </div>
            )}
            <div className={original ? "reader-pair" : "reader-single"}>
              {original && (
                <DocumentImage
                  key={page}
                  endpoint={endpoint}
                  page={paged ? page : undefined}
                  label={
                    title + (paged ? " · " + tr("Página") + " " + page : "")
                  }
                />
              )}
              <div className="stack reader-body" aria-busy={loading}>
                {loading && (
                  <p className="note" role="status">
                    {tr("Leyendo la página…")}
                  </p>
                )}
                {error && (
                  <div className="stack">
                    <p role="alert" className="error">
                      {tr(error)}
                    </p>
                    <div className="club-actions">
                      <button
                        type="button"
                        className="secondary"
                        onClick={() => void read(page)}
                      >
                        {tr("Reintentar")}
                      </button>
                      {paged && (
                        <button
                          type="button"
                          className="link"
                          onClick={() => void read(page, true)}
                        >
                          {tr("Leer como imagen")}
                        </button>
                      )}
                    </div>
                  </div>
                )}
                {reading && (
                  <div
                    key={page + "-" + reading.method}
                    className="stack reader-result"
                  >
                    <div className="line bill-wrap">
                      <strong className="reader-method" role="status">
                        <ScanText size={16} />
                        {tr(methods[reading.method] || methods.plain)}
                        {paged ? " · " + page : ""}
                      </strong>
                      {paged && (
                        <button
                          type="button"
                          className="link"
                          onClick={() =>
                            void read(page, reading.method !== "scan")
                          }
                        >
                          {tr(
                            reading.method === "scan"
                              ? "Lectura automática"
                              : "Leer como imagen",
                          )}
                        </button>
                      )}
                    </div>
                    {reading.text ? (
                      <pre className="ops-text" tabIndex={0} dir="auto">
                        {reading.text}
                      </pre>
                    ) : (
                      <p className="note">
                        {tr("No se ha encontrado texto en esta página.")}
                      </p>
                    )}
                    {reading.truncated && (
                      <small>
                        {tr("Se muestran los primeros 10 000 caracteres.")}
                      </small>
                    )}
                    {values.length > 0 && (
                      <div className="stack wallet-detail">
                        <strong>{tr("Datos sugeridos")}</strong>
                        {values.map(([key, v]) => (
                          <div className="point-split" key={key}>
                            <span>{tr(labels[key])}</span>
                            <b>
                              {key === "until" || key === "due_date"
                                ? v.split("-").reverse().join("/")
                                : v}
                            </b>
                          </div>
                        ))}
                        {prepare && (canReceive || canSettle) && (
                          <>
                            <small>
                              {tr(
                                "Comprueba los datos con el original. Solo se rellenan campos vacíos y el pago queda a cero.",
                              )}
                            </small>
                            <div className="club-actions">
                              {canReceive && (
                                <button
                                  className="secondary"
                                  type="button"
                                  onClick={() => {
                                    close();
                                    prepare("receive", fields);
                                  }}
                                >
                                  <ClipboardList size={16} />
                                  {tr("Preparar albarán")}
                                </button>
                              )}
                              {canSettle && (
                                <button
                                  className="secondary"
                                  type="button"
                                  onClick={() => {
                                    close();
                                    prepare("settle", fields);
                                  }}
                                >
                                  <FileText size={16} />
                                  {tr("Preparar factura")}
                                </button>
                              )}
                            </div>
                          </>
                        )}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>
          </div>
        </Modal>
      )}
    </>
  );
}
