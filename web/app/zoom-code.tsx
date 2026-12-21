import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { QRCodeSVG } from "qrcode.react";
import { ZoomIn } from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";

type Props = {
  value: string;
  size: number;
  title: string;
  label?: string;
  detail?: string;
  marginSize?: number;
  pass?: boolean;
  placeholder?: string;
};

// The expanded code always renders from the live value. Never keep a second
// credential in state, snapshot it or put the link in the accessible name.
export function ZoomCode({
  value,
  size,
  title,
  label,
  detail,
  marginSize = 0,
  pass,
  placeholder,
}: Props) {
  const tr = useText();
  const [origin, expand] = useState<HTMLButtonElement | null>(null);
  useEffect(() => {
    if (!origin) return;
    const close = () => expand(null);
    const hide = () => {
      if (document.hidden) close();
    };
    if (!value || document.hidden) close();
    document.addEventListener("visibilitychange", hide);
    window.addEventListener("pagehide", close);
    window.addEventListener("beforeprint", close);
    return () => {
      document.removeEventListener("visibilitychange", hide);
      window.removeEventListener("pagehide", close);
      window.removeEventListener("beforeprint", close);
    };
  }, [origin, value]);
  return (
    <>
      <button
        type="button"
        className={pass ? "qr" : "qr-tap"}
        disabled={!value}
        onClick={(event) => expand(event.currentTarget)}
        aria-label={value ? tr("Ampliar QR") + " · " + title : placeholder}
        title={tr("Ampliar QR")}
        aria-haspopup="dialog"
      >
        {value ? (
          <>
            <QRCodeSVG
              value={value}
              size={size}
              marginSize={marginSize}
              level="M"
            />
            <span className="qr-expand" aria-hidden>
              <ZoomIn />
            </span>
          </>
        ) : (
          <small>{placeholder}</small>
        )}
      </button>
      {origin &&
        value &&
        createPortal(
          <Modal title={title} close={() => expand(null)} zoomFrom={origin}>
            <div className="qr-enlarged">
              <button
                type="button"
                className="qr-full"
                aria-label={tr("Reducir QR")}
                onClick={() => expand(null)}
              >
                <QRCodeSVG value={value} size={410} marginSize={4} level="M" />
              </button>
              {label && <strong>{label}</strong>}
              {detail && <small>{detail}</small>}
            </div>
          </Modal>,
          document.body,
        )}
    </>
  );
}
