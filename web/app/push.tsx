import { useText } from "./language";
import { useEffect, useState } from "react";
import { Bell, Rss, Smartphone } from "lucide-react";
import { when } from "./model";
import type { PushSettings } from "./messages-model";
import type { Ops } from "./points";

function supported() {
  return (
    window.isSecureContext &&
    "Notification" in window &&
    "serviceWorker" in navigator &&
    "PushManager" in window
  );
}
function encode(value: ArrayBuffer) {
  return btoa(String.fromCharCode(...new Uint8Array(value)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replace(/=+$/, "");
}
async function fingerprint(sub: PushSubscription) {
  return encode(
    await crypto.subtle.digest(
      "SHA-256",
      new TextEncoder().encode(sub.endpoint),
    ),
  );
}
function decode(key: string) {
  return Uint8Array.from(
    atob(
      key.replaceAll("-", "+").replaceAll("_", "/") +
        "=".repeat((4 - (key.length % 4)) % 4),
    ),
    (c) => c.charCodeAt(0),
  );
}
async function local() {
  if (!supported()) return null;
  const reg = await navigator.serviceWorker.getRegistration("/");
  return (await reg?.pushManager.getSubscription()) || null;
}
export async function hasPush(s?: PushSettings) {
  if (!s?.key || !s.eligible || !s.devices.length) return false;
  const sub = await local().catch(() => null);
  if (!sub) return false;
  const hash = await fingerprint(sub);
  return s.devices.some((d) => d.current && d.fingerprint === hash);
}

export function PushDevices({
  settings: s,
  enabled,
  submit,
  disabled,
}: {
  settings: PushSettings;
  enabled: boolean;
  submit: Ops;
  disabled: boolean;
}) {
  const tr = useText();

  const [here, mark] = useState(""),
    [label, name] = useState("Mi móvil"),
    [preview, show] = useState(false);
  const [notice, tell] = useState(""),
    [error, warn] = useState(""),
    [busy, wait] = useState(false);
  const [ready, setReady] = useState(false),
    [changed, rotate] = useState(false);
  const current = s.devices.find((d) => d.fingerprint === here);
  const locked = disabled || busy;
  useEffect(() => {
    let active = true;
    async function load() {
      const sub = await local().catch(() => null);
      const hash = sub ? await fingerprint(sub) : "";
      if (!active) return;
      const existing = s.devices.find((d) => d.fingerprint === hash);
      mark(hash);
      name(existing?.label || "Mi móvil");
      show(existing?.preview || false);
      setReady(supported());
      const key = sub?.options.applicationServerKey;
      rotate(!!(key && s.key && encode(key) !== s.key));
    }
    void load();
    return () => {
      active = false;
    };
  }, [s]);

  async function register() {
    if (locked || !s.key || !enabled) return;
    wait(true);
    warn("");
    tell("");
    try {
      if ((await Notification.requestPermission()) !== "granted") {
        warn(
          "Autoriza los avisos en los ajustes de este navegador para continuar.",
        );
        return;
      }
      await navigator.serviceWorker.register("/fila-push.js", {
        scope: "/",
        updateViaCache: "none",
      });
      const reg = await navigator.serviceWorker.ready;
      let sub = await reg.pushManager.getSubscription();
      const key = sub?.options.applicationServerKey;
      if (sub && key && encode(key) !== s.key) {
        if (!changed) {
          rotate(true);
          return;
        }
        if (!(await sub.unsubscribe()))
          throw Error("No se pudo renovar la suscripción del navegador.");
        sub = null;
      }
      sub ??= await reg.pushManager.subscribe({
        applicationServerKey: decode(s.key),
        userVisibleOnly: true,
      });
      const { keys } = sub.toJSON();
      if (!keys?.p256dh || !keys.auth)
        throw Error(
          "El navegador no ha proporcionado la suscripción completa.",
        );
      const hash = await fingerprint(sub);
      const previous = here;
      await submit("messages", {
        action: "subscribe",
        registration: {
          app_key: s.key,
          label: label.trim(),
          preview,
          subscription: {
            endpoint: sub.endpoint,
            keys: { auth: keys.auth, p256dh: keys.p256dh },
          },
        },
      });
      mark(hash);
      rotate(false);
      tell(
        previous === hash && current
          ? "Preferencias del dispositivo actualizadas."
          : "Este navegador recibirá los nuevos avisos de esta cábila.",
      );
    } catch (e) {
      warn(
        e instanceof Error && !(e instanceof DOMException)
          ? e.message
          : "No se pudo activar Web Push. Revisa los permisos del navegador y la conexión.",
      );
    } finally {
      wait(false);
    }
  }
  async function remove(id: string) {
    if (locked) return;
    wait(true);
    warn("");
    tell("");
    try {
      await submit("messages", { action: "unsubscribe", id });
      tell(
        "Vinculación retirada para esta cábila. Los avisos ya enviados pueden llegar todavía.",
      );
    } catch (e) {
      warn((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="card padding stack">
      <h3 className="row">
        <Smartphone size={18} />
        {tr("Avisos con Filà cerrada")}
      </h3>
      <p className="hint">
        {tr(
          "Actívalos en tus dispositivos personales. Los avisos siguen habilitados al cerrar sesión. Desvincula el dispositivo antes de prestarlo.",
        )}
      </p>
      {!enabled ? (
        <p className="note">
          {tr(
            "En Editar, selecciona Aviso del navegador y guarda tus preferencias.",
          )}
        </p>
      ) : !s.key ? (
        <p className="note">{tr("La cábila tiene Web Push desactivado.")}</p>
      ) : !s.eligible ? (
        <p className="note">
          {tr("Los avisos externos no están disponibles para esta ficha.")}
        </p>
      ) : !ready ? (
        <p className="note">
          {tr(
            "Usa un navegador compatible y HTTPS. En iPhone o iPad, añade Filà a la pantalla de inicio y ábrela desde su icono.",
          )}
        </p>
      ) : (
        <>
          <label>
            {tr("Nombre del dispositivo")}
            <input
              maxLength={48}
              value={label}
              onChange={(e) => name(e.target.value)}
              placeholder={tr("Mi móvil")}
            />
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={preview}
              onChange={(e) => show(e.target.checked)}
            />
            {tr(
              "Permitir que se vea el título y el comienzo del mensaje en la pantalla bloqueada",
            )}
          </label>
          <small>
            {preview
              ? tr("Se incluirán hasta 180 caracteres del comunicado.")
              : tr(
                  "Recibirás un aviso genérico. El contenido se consulta en tu buzón.",
                )}
          </small>
          {changed && (
            <p className="note">
              {tr(
                "La clave del servidor ha cambiado. Al renovar, tendrás que volver a vincular el navegador en tus otras cábilas.",
              )}
            </p>
          )}
          <button
            type="button"
            className="primary"
            disabled={locked || !label.trim()}
            onClick={register}
          >
            <Bell size={16} />
            {busy
              ? tr("Guardando…")
              : changed
                ? tr("Renovar suscripción")
                : current
                  ? tr("Guardar cambios")
                  : tr("Activar en este dispositivo")}
          </button>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p className="note" role="status">
          {notice}
        </p>
      )}
      {!!s.devices.length && (
        <strong>
          {tr("Dispositivos vinculados ·")} {s.devices.length}
        </strong>
      )}
      {s.devices.map((d) => (
        <div className="bill-record" key={d.id}>
          <div>
            <strong>
              {d.label}
              {here === d.fingerprint ? tr(" · Este navegador") : ""}
            </strong>
            <small>
              {d.current
                ? d.preview
                  ? tr("Con vista previa")
                  : tr("Solo aviso")
                : tr("Requiere renovación")}{" "}
              · {when(d.changed)}
            </small>
          </div>
          <button
            className="link"
            type="button"
            disabled={locked}
            onClick={() => remove(d.id)}
          >
            {tr("Desvincular")}
          </button>
        </div>
      ))}
    </div>
  );
}

const labels: Record<string, string> = {
  accepted: "Aceptados por el servicio",
  queued: "En cola",
  expired: "Caducados",
  withdrawn: "Retirados",
  sending: "En proceso",
  failed: "Fallidos",
};
const issues: Record<string, string> = {
  invalid: "Suscripción o mensaje incompatible",
  network: "Conexión interrumpida",
  limited: "Límite del servicio",
  service: "Servicio no disponible",
  gone: "Suscripción caducada",
  configuration: "Revisa la clave y el contacto VAPID",
};
export function PushStats({
  stats,
}: {
  stats: [string, string, string, number][];
}) {
  const tr = useText();

  if (!stats.length) return null;
  return (
    <div className="stack note">
      <strong className="row">
        <Rss size={15} />
        {tr("Web Push por dispositivo")}
      </strong>
      {stats.map(([, status, code, n]) => (
        <small key={status + code}>
          {labels[status] || status} · {n}{" "}
          {code && " · " + (issues[code] || code)}
        </small>
      ))}
      <small>
        {tr("La aceptación del servicio del navegador no confirma la lectura.")}
      </small>
    </div>
  );
}
