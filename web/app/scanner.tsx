import { useEffect, useRef, useState } from "react";
import { useText } from "./language";
export function Scanner({
  onRead,
  decoder,
}: {
  onRead: (token: string) => void;
  decoder?: typeof import("jsqr").default;
}) {
  const tr = useText();

  const video = useRef<HTMLVideoElement>(null);
  const [error, setError] = useState(false);
  const callback = useRef(onRead);
  callback.current = onRead;
  useEffect(() => {
    let stopped = false,
      stream: MediaStream | undefined,
      timer: ReturnType<typeof setTimeout>;
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
    async function start() {
      try {
        const decode = decoder ?? (await import("jsqr")).default;
        if (stopped) return;
        stream = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: { ideal: "environment" } },
          audio: false,
        });
        if (stopped) {
          stream.getTracks().forEach((t) => t.stop());
          return;
        }
        const v = video.current!;
        v.srcObject = stream;
        await v.play();
        const frame = () => {
          if (stopped) return;
          if (v.videoWidth) {
            canvas.width = 480;
            canvas.height = (480 * v.videoHeight) / v.videoWidth;
            ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
            const qr = decode(
              ctx.getImageData(0, 0, canvas.width, canvas.height).data,
              canvas.width,
              canvas.height,
            );
            if (qr) {
              callback.current(qr.data);
              return;
            }
          }
          timer = setTimeout(frame, 180);
        };
        frame();
      } catch {
        if (!stopped) setError(true);
      }
    }
    start();
    return () => {
      stopped = true;
      clearTimeout(timer);
      stream?.getTracks().forEach((t) => t.stop());
    };
  }, [decoder]);
  return error ? (
    <p className="hint">
      {tr("Cámara no disponible. Pega el código de un carnet.")}
    </p>
  ) : (
    <video ref={video} muted playsInline />
  );
}
