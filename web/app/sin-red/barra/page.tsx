"use client";
import { useEffect, useRef, useState, type FormEvent } from "react";
import jsQR from "jsqr";
import {
  LockKeyhole,
  Minus,
  Plus,
  ScanLine,
  WifiOff,
  CheckCircle2,
} from "lucide-react";
import { LanguagePicker, PublicLanguage, useText } from "../../language";
import { when } from "../../model";
import { remaining, type Sale } from "../../offline-model";
import { queue, saveDraft } from "../../offline-queue";
import { Scanner } from "../../scanner";
import {
  prefixFor,
  readStation,
  requireLive,
  storageKey,
  unlock,
  type Snapshot,
} from "../storage";
import "./station.css";

export default function Station() {
  return (
    <PublicLanguage>
      <main data-fila-reopen="1" className="station">
        <Gate />
      </main>
    </PublicLanguage>
  );
}

type Active = { view: Snapshot; serial: string };
function Gate() {
  const tr = useText(true);
  const [active, set] = useState<Active | null>(null),
    [available, ready] = useState<boolean | null>(null),
    [working, busy] = useState(false),
    [error, err] = useState("");
  const generation = useRef(0);
  function close() {
    generation.current++;
    set(null);
    ready(!!readStation());
    err("");
    busy(false);
  }
  useEffect(() => {
    ready(!!readStation());
    function changed(e: StorageEvent) {
      if (e.key === null || e.key === storageKey || e.key === "fila-device")
        close();
    }
    function visible() {
      if (document.hidden) close();
      else ready(!!readStation());
    }
    window.addEventListener("storage", changed);
    window.addEventListener("pagehide", close);
    document.addEventListener("visibilitychange", visible);
    const timer = setInterval(() => {
      const serial = readStation()?.serial;
      ready(!!serial);
      if (active && serial !== active.serial) close();
    }, 5000);
    return () => {
      clearInterval(timer);
      window.removeEventListener("storage", changed);
      window.removeEventListener("pagehide", close);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [active]);
  async function open(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (working) return;
    const rev = ++generation.current;
    const box = readStation();
    if (!box) {
      close();
      return;
    }
    const field = e.currentTarget.querySelector("input")!;
    const phrase = field.value;
    field.value = "";
    err("");
    busy(true);
    try {
      if (!navigator.locks)
        throw Error(
          "Usa HTTPS y un navegador compatible con reapertura sin red.",
        );
      const view = await unlock(box, phrase);
      queue(prefixFor(view));
      if (rev === generation.current && !document.hidden)
        set({ view, serial: box.serial });
    } catch (e) {
      if (rev === generation.current) err(tr((e as Error).message));
    } finally {
      if (rev === generation.current) busy(false);
    }
  }
  return (
    <>
      <div className="station-top">
        <span>
          <b>Filà</b>
          <WifiOff size={17} />
          {tr("Barra sin red")}
        </span>
        <div>
          <LanguagePicker />
          {active && (
            <button className="secondary" onClick={close}>
              <LockKeyhole size={16} />
              {tr("Bloquear")}
            </button>
          )}
        </div>
      </div>
      {active ? (
        <Bar {...active} close={close} generation={generation} />
      ) : (
        <section className="station-gate">
          <div className="station-icon">
            <LockKeyhole size={26} />
          </div>
          <h1>{tr("Abrir barra sin red")}</h1>
          {available === null ? (
            <p>{tr("Abriendo…")}</p>
          ) : available ? (
            <form onSubmit={open} autoComplete="off">
              <label>
                {tr("Clave local")}
                <input
                  type="password"
                  autoComplete="off"
                  maxLength={128}
                  required
                  disabled={working}
                />
              </label>
              {error && (
                <p role="alert" className="error">
                  {error}
                </p>
              )}
              <button className="primary" disabled={working}>
                {tr(working ? "Abriendo…" : "Abrir carta")}
              </button>
            </form>
          ) : (
            <p>
              {tr(
                "No hay una carta vigente. Con conexión, abre Terminales y red y prepara la barra. Los canjes guardados siguen en Pendientes.",
              )}
            </p>
          )}
          <a href="/">{tr("Volver a Filà con conexión")}</a>
        </section>
      )}
    </>
  );
}
function Bar({
  view,
  serial,
  close,
  generation,
}: Active & { close: () => void; generation: { current: number } }) {
  const tr = useText(true);
  const { items, device, me, site, meeting, rule, holds, eligibility } = view;
  const prefix = prefixFor(view);
  const [pending, setPending] = useState<Sale[]>(() => queue(prefix)),
    [cart, basket] = useState<Record<string, number>>({}),
    [working, lock] = useState(false),
    [pass, code] = useState(""),
    [camera, scan] = useState(false),
    [result, ticket] = useState(""),
    [error, err] = useState("");
  const stamp = useRef(Date.now()),
    saving = useRef(false);
  useEffect(() => {
    function touch() {
      stamp.current = Date.now();
    }
    function changed(e: StorageEvent) {
      if (e.key?.startsWith(prefix)) {
        try {
          setPending(queue(prefix));
        } catch {
          close();
        }
      }
    }
    const timer = setInterval(() => {
      if (
        Date.now() - stamp.current > 300000 ||
        Date.now() >= view.expires * 1000 ||
        Date.now() < stamp.current
      )
        close();
    }, 1000);
    window.addEventListener("storage", changed);
    window.addEventListener("pointerdown", touch);
    window.addEventListener("keydown", touch);
    return () => {
      clearInterval(timer);
      window.removeEventListener("storage", changed);
      window.removeEventListener("pointerdown", touch);
      window.removeEventListener("keydown", touch);
    };
  }, [prefix, view]);
  const products = items.filter((i) => cart[i.id]);
  const points = products.reduce((a, i) => a + cart[i.id] * i.cost, 0);
  const left =
    rule.cap -
    view.used -
    pending
      .filter((v) => !v.hold && v.meeting === meeting)
      .reduce((a, v) => a + v.points, 0);
  const free = holds.filter((h) => !pending.some((v) => v.hold === h.id));
  function change(id: string, delta: number) {
    const next = { ...cart };
    next[id] = (cart[id] || 0) + delta;
    if (!next[id]) delete next[id];
    basket(next);
    err("");
    ticket("");
    if (!Object.keys(next).length) {
      scan(false);
      code("");
    }
  }
  async function save(e: FormEvent) {
    e.preventDefault();
    if (!points || !pass || saving.current) return;
    saving.current = true;
    const rev = generation.current;
    lock(true);
    err("");
    ticket("");
    try {
      const stored = await saveDraft({
        prefix,
        device,
        site,
        meeting,
        pass: pass.trim(),
        cart,
        points,
        prices: Object.fromEntries(products.map((i) => [i.id, i.cost])),
        available: Object.fromEntries(items.map((i) => [i.id, i.stock])),
        scope: {
          me,
          holds,
          eligibility,
          rules: { [meeting]: rule },
          used: [[meeting, view.used]],
          allowed: items.map((i) => i.id),
          sites: { [meeting]: [site] },
        },
        prepared: () => {
          requireLive(view);
          if (
            rev !== generation.current ||
            document.hidden ||
            readStation()?.serial !== serial
          )
            throw Error("La carta ha cambiado. Vuelve a abrirla.");
        },
      });
      basket({});
      code("");
      scan(false);
      ticket(stored.id.slice(0, 8));
      setPending(queue(prefix));
    } catch (e) {
      err(tr((e as Error).message));
    } finally {
      saving.current = false;
      lock(false);
    }
  }
  return (
    <>
      <section className="station-intro">
        <div>
          <small>
            {view.label} · {view.title || tr("General")}
          </small>
          <h1>{view.bar}</h1>
        </div>
        <div>
          <strong>
            {rule.mode === "risk"
              ? tr("Riesgo disponible") + " · " + Math.max(left, 0) + " pt"
              : tr("Reservas disponibles") + " · " + free.length}
          </strong>
          <small>
            {tr("Válida hasta")} {when(view.expires)}
          </small>
        </div>
      </section>
      <div className="station-layout">
        <section>
          <p className="station-help">
            {tr(
              "Solo adultos con carnet fijo sin PIN y artículos sin alcohol. Comprueba la identidad antes de servir.",
            )}
          </p>
          <div className="station-menu">
            {items.map((i) => {
              const qty = cart[i.id] || 0;
              const rest = Math.min(
                999,
                remaining(pending, site, i.id, i.stock),
              );
              return (
                <button
                  key={i.id}
                  type="button"
                  className="station-item"
                  data-selected={!!qty}
                  disabled={working || qty >= rest}
                  onClick={() => change(i.id, 1)}
                >
                  <span>
                    {tr(i.category)}
                    {qty > 0 && <b>× {qty}</b>}
                  </span>
                  <strong>{i.label}</strong>
                  {i.allergens && <small>{i.allergens}</small>}
                  <span>
                    {rest === 0 ? tr("Agotado") : i.cost + " pt"}
                    <Plus size={19} />
                  </span>
                </button>
              );
            })}
          </div>
        </section>
        <section className="station-basket">
          <div className="line">
            <h2>{tr("Cesta")}</h2>
            <strong>{points} pt</strong>
          </div>
          {result && (
            <div className="station-result" role="status">
              <CheckCircle2 size={20} />
              {tr("Guardado en el dispositivo")} · {result}
            </div>
          )}
          {products.map((i) => (
            <div key={i.id} className="station-line">
              <span>
                {cart[i.id]} × {i.label}
              </span>
              <button
                aria-label={tr("Quitar una unidad") + " · " + i.label}
                onClick={() => change(i.id, -1)}
                disabled={working}
              >
                <Minus size={17} />
              </button>
            </div>
          ))}
          {!products.length && !result && (
            <p>{tr("Toca un producto para añadirlo.")}</p>
          )}
          {!!points && (
            <form onSubmit={save} autoComplete="off">
              <label>
                {tr("QR fijo")}
                <input
                  type="password"
                  autoComplete="off"
                  value={pass}
                  maxLength={512}
                  required
                  onChange={(e) => code(e.target.value.trim())}
                  disabled={working}
                />
              </label>
              <button
                type="button"
                className="secondary"
                disabled={working}
                onClick={() => scan(!camera)}
              >
                <ScanLine size={17} />
                {tr(camera ? "Cerrar cámara" : "Usar cámara")}
              </button>
              {camera && (
                <Scanner
                  decoder={jsQR}
                  onRead={(v) => {
                    code(v.trim());
                    scan(false);
                  }}
                />
              )}
              {error && (
                <p role="alert" className="error">
                  {error}
                </p>
              )}
              <button className="primary" disabled={working || !pass}>
                {tr("Guardar para sincronizar")}
              </button>
            </form>
          )}
          <div className="station-pending">
            <strong>
              {tr("Pendientes")} · {pending.length}
            </strong>
            <p>
              {tr(
                "Al reconectar, vuelve a Terminales y red con la misma cuenta y sincroniza los canjes pendientes.",
              )}
            </p>
          </div>
          <a
            href={"/?cabila=" + encodeURIComponent(view.org) + "&pendientes=1"}
          >
            {tr("Volver a Filà con conexión")}
          </a>
        </section>
      </div>
    </>
  );
}
