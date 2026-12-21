import { useEffect, useRef, useState, type FormEvent } from "react";
import { LockKeyhole, WifiOff } from "lucide-react";
import { useText } from "../language";
import { when } from "../model";
import { exclusive } from "../offline-queue";
import { installShell, route } from "./shell";
import {
  changeEvent,
  forgetStation,
  prefixFor,
  readStation,
  requireLive,
  seal,
  storageKey,
  type Snapshot,
} from "./storage";

type Options = {
  prefix: string;
  device: string;
  operator: string;
  site: string;
  meeting: string;
  enabled: boolean;
  busy: boolean;
  request: (change: object) => Promise<unknown>;
  onBusy: (v: boolean) => void;
};
export function Prepare({
  prefix,
  device,
  operator,
  site,
  meeting,
  enabled,
  busy,
  request,
  onBusy,
}: Options) {
  const tr = useText(true);
  const [expires, update] = useState(0),
    [saving, working] = useState(false),
    [error, err] = useState(""),
    [done, finish] = useState(false);
  const epoch = useRef(0);
  useEffect(() => {
    function refresh() {
      update(readStation()?.expires || 0);
    }
    function reset() {
      epoch.current++;
      finish(false);
      refresh();
    }
    function changed(e: StorageEvent) {
      if (e.key === null || e.key === storageKey || e.key === "fila-device")
        reset();
    }
    refresh();
    const timer = setInterval(refresh, 15000);
    window.addEventListener(changeEvent, reset);
    window.addEventListener("storage", changed);
    return () => {
      epoch.current++;
      clearInterval(timer);
      window.removeEventListener(changeEvent, reset);
      window.removeEventListener("storage", changed);
    };
  }, [prefix, device]);
  async function create(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (saving || busy || !enabled) return;
    const form = e.currentTarget;
    const [primary, repeat] = Array.from(form.querySelectorAll("input"));
    const phrase = primary.value;
    if (phrase !== repeat.value) {
      err(tr("Las claves locales no coinciden."));
      return;
    }
    if (phrase.trim().length < 12) {
      err(tr("La clave debe tener entre 12 y 128 caracteres."));
      return;
    }
    const start = epoch.current;
    form.reset();
    err("");
    finish(false);
    working(true);
    onBusy(true);
    try {
      if (!navigator.locks)
        throw Error(
          "Usa HTTPS y un navegador compatible con reapertura sin red.",
        );
      await exclusive(storageKey, async () => {
        if (readStation())
          throw Error("Retira la carta anterior antes de preparar otra.");
        await installShell();
        await exclusive(prefix, async () => {
          if (start !== epoch.current)
            throw Error("La carta ha cambiado. Vuelve a abrirla.");
          const { snapshot } = (await request({
            action: "prepare",
            operator,
            device,
            site,
            meeting,
          })) as { snapshot: Snapshot };
          if (
            !snapshot ||
            prefixFor(snapshot) !== prefix ||
            snapshot.site !== site ||
            snapshot.meeting !== meeting ||
            snapshot.device !== device
          )
            throw Error("La carta no coincide con este terminal.");
          const envelope = await seal(snapshot, phrase);
          if (start !== epoch.current || readStation())
            throw Error("La carta ha cambiado. Vuelve a abrirla.");
          requireLive(snapshot);
          localStorage.setItem(storageKey, JSON.stringify(envelope));
          update(envelope.expires);
          finish(true);
        });
      });
    } catch (e) {
      err(
        tr(
          e instanceof DOMException && e.name === "QuotaExceededError"
            ? "El terminal no tiene espacio para guardar la carta."
            : e instanceof DOMException || e instanceof TypeError
              ? "No se pudo guardar la pantalla de barra."
              : (e as Error).message,
        ),
      );
    } finally {
      working(false);
      onBusy(false);
    }
  }
  return (
    <div className="offline-prepare">
      <div className="line bill-wrap">
        <strong className="row">
          <WifiOff size={17} />
          {tr("Reapertura sin red")}
        </strong>
        {!!expires && (
          <a href={route} target="_blank" rel="noopener noreferrer">
            {tr("Abrir barra sin red")} ↗
          </a>
        )}
      </div>
      {expires ? (
        <>
          <p role="status">
            {done && tr("Carta preparada.") + " "}
            {tr("Disponible en este navegador hasta")} {when(expires)}.
          </p>
          <p>
            {tr(
              "Guarda el enlace en favoritos. Al cerrar sesión o sincronizar ventas se retira la carta. Los canjes pendientes se conservan.",
            )}
          </p>
          <button
            className="link"
            disabled={busy || saving}
            onClick={() => {
              if (
                window.confirm(
                  tr(
                    "¿Retirar la carta sin red de este navegador? Los canjes pendientes se conservan.",
                  ),
                )
              )
                forgetStation();
            }}
          >
            {tr("Retirar carta")}
          </button>
        </>
      ) : (
        <details key={site + "/" + meeting}>
          <summary>
            {tr("Preparar la barra para poder reabrirla durante un corte")}
          </summary>
          <p>
            {tr(
              "Se guarda una carta cifrada para este dispositivo, operador, evento y barra. Caduca en un máximo de cuatro horas o al finalizar el turno o evento.",
            )}
          </p>
          <p>
            {tr(
              "Elige una frase larga y exclusiva para esta barra. Guárdala fuera del terminal. No uses tu contraseña de Filà.",
            )}
          </p>
          <form
            method="post"
            onSubmit={create}
            className="club-actions"
            autoComplete="off"
          >
            <label>
              {tr("Clave local de 12 a 128 caracteres")}
              <input
                type="password"
                autoComplete="new-password"
                minLength={12}
                maxLength={128}
                required
                disabled={!enabled || saving || busy}
              />
            </label>
            <label>
              {tr("Repite la clave local")}
              <input
                autoComplete="new-password"
                type="password"
                minLength={12}
                maxLength={128}
                required
                disabled={!enabled || saving || busy}
              />
            </label>
            <button className="secondary" disabled={!enabled || saving || busy}>
              <LockKeyhole size={16} />
              {tr(saving ? "Preparando carta…" : "Preparar carta")}
            </button>
          </form>
          {!enabled && (
            <p>
              {tr(
                "Conecta el terminal y elige una barra con canjes habilitados.",
              )}
            </p>
          )}
        </details>
      )}
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
    </div>
  );
}
