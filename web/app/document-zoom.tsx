import { useState, useRef, useEffect } from "react";
import { ZoomIn, ZoomOut } from "lucide-react";
import { Modal } from "./common";
import { api } from "./model";
import { useText } from "./language";

export function DocumentZoom({
  index,
  endpoint,
}: {
  index: number;
  endpoint: string;
}) {
  const tr = useText(true);
  const [button, open] = useState<HTMLButtonElement>();
  useEffect(() => {
    if (!button) return;
    const hide = () => {
      if (document.hidden) open(undefined);
    };
    document.addEventListener("visibilitychange", hide);
    return () => document.removeEventListener("visibilitychange", hide);
  }, [button]);
  const label = tr("Documento") + " " + index;
  return (
    <>
      <button
        className="link"
        type="button"
        onClick={(e) => open(e.currentTarget)}
        aria-label={tr("Ampliar imagen") + " · " + label}
      >
        <ZoomIn size={15} />
        {tr("Ampliar imagen")}
      </button>
      {button && (
        <Modal title={label} zoomFrom={button} close={() => open(undefined)}>
          <DocumentImage key={endpoint} endpoint={endpoint} label={label} />
        </Modal>
      )}
    </>
  );
}

export function DocumentImage({
  endpoint,
  label,
  page,
}: {
  endpoint: string;
  label: string;
  page?: number;
}) {
  const tr = useText(true);
  const [url, setImage] = useState(""),
    [error, fail] = useState(""),
    [zoom, setZoom] = useState(false);
  const viewport = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let active = true;
    api<{ mime: string; data: string }>(
      endpoint,
      page ? { ocr: true, page, mode: "preview" } : { ocr: false },
    )
      .then(({ mime, data }) => {
        if (!active) return;
        if (!["image/jpeg", "image/png"].includes(mime)) throw Error();
        setImage("data:" + mime + ";base64," + data);
      })
      .catch(() => {
        if (active) fail("No se pudo abrir la imagen.");
      });
    return () => {
      active = false;

      setImage("");
      fail("");
      setZoom(false);
    };
  }, [page, endpoint]);
  const action = tr(zoom ? "Ajustar imagen" : "Ampliar imagen");
  function toggle(x = 0.5, y = 0.5) {
    setZoom(!zoom);
    requestAnimationFrame(() => {
      const box = viewport.current;
      if (!box) return;
      box.scrollLeft = zoom ? 0 : box.scrollWidth * x - box.clientWidth / 2;
      box.scrollTop = zoom ? 0 : box.scrollHeight * y - box.clientHeight / 2;
    });
  }
  return (
    <>
      {error ? (
        <p role="alert" className="error">
          {tr(error)}
        </p>
      ) : url ? (
        <div className="stack">
          <button className="link" type="button" onClick={() => toggle()}>
            {zoom ? <ZoomOut size={18} /> : <ZoomIn size={18} />}
            {action}
          </button>
          <div
            ref={viewport}
            className="supply-view"
            tabIndex={0}
            role="region"
            aria-label={label}
          >
            <button
              type="button"
              aria-label={action}
              aria-pressed={zoom}
              onClick={(e) => {
                if (e.detail === 0) return toggle();
                const rect = e.currentTarget.getBoundingClientRect();
                toggle(
                  (e.clientX - rect.left) / rect.width,
                  (e.clientY - rect.top) / rect.height,
                );
              }}
            >
              <img
                alt={label}
                src={url}
                onError={() => fail("No se pudo abrir la imagen.")}
              />
            </button>
          </div>
        </div>
      ) : (
        <p className="supply-loading" role="status">
          {tr("Cargando…")}
        </p>
      )}
    </>
  );
}
