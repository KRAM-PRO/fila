"use client";

import { useEffect, useRef, useState, FormEvent } from "react";
import {
  ShieldCheck,
  ArrowRight,
  ArrowLeft,
  CheckCircle,
  AlertTriangle,
} from "lucide-react";
import { api } from "./model";

export type Provider = "google" | "apple";
export const providerName = (id: Provider) =>
  id === "google" ? "Google" : "Apple";
const route = "/api/auth/identity";
const pending = "fila.identity";
type RequestState = {
  provider: Provider;
  browser: string;
  state: string;
  link: boolean;
  org: string;
  invite: string;
  until: number;
};
type Ready = { ticket: string; factor: boolean; link: boolean };

export async function beginIdentity(
  provider: Provider,
  link: boolean,
  current = "",
  invite = "",
) {
  const start = await api<{ url: string; state: string; browser: string }>(
    route,
    { action: "start", provider, link, current },
  );
  const destination = new URL(start.url);
  const expected =
    provider === "google"
      ? "https://accounts.google.com"
      : "https://appleid.apple.com";
  if (destination.origin !== expected)
    throw Error("El destino de la autorización no coincide.");
  const org = new URLSearchParams(location.search).get("cabila") || "";
  const request: RequestState = {
    provider,
    link,
    org,
    invite,
    browser: start.browser,
    state: start.state,
    until: Date.now() + 600000,
  };
  try {
    sessionStorage.setItem(pending, JSON.stringify(request));
  } catch {
    throw Error(
      "El navegador debe admitir almacenamiento de sesión para continuar.",
    );
  }
  location.assign(destination.href);
}

export function FinishIdentity({ provider }: { provider: Provider }) {
  const first = useRef(false);
  const [ready, set] = useState<Ready>(),
    [error, err] = useState(""),
    [busy, wait] = useState(false),
    [destination, home] = useState("/"),
    [code, enter] = useState(""),
    [linked, done] = useState(false);
  const name = providerName(provider);
  useEffect(() => {
    if (first.current) return;
    first.current = true;
    async function exchange() {
      const args = new URLSearchParams(location.search);
      history.replaceState(history.state, "", location.pathname);
      const raw = sessionStorage.getItem(pending);
      sessionStorage.removeItem(pending);
      const request: RequestState | null = raw ? JSON.parse(raw) : null;
      if (
        !request ||
        request.provider !== provider ||
        request.until < Date.now() ||
        args.getAll("state").length !== 1 ||
        args.get("state") !== request.state
      )
        throw Error(
          "Vuelve a iniciar el acceso desde Filà en esta misma pestaña.",
        );
      const target = new URL("/", location.origin);
      if (request.org) target.searchParams.set("cabila", request.org);
      if (request.invite && /^[A-Za-z0-9_-]{43}$/.test(request.invite))
        target.hash = "invite=" + request.invite;
      home(target.href);
      if (args.has("error"))
        throw Error("No se completó el acceso con " + name + ".");
      if (args.getAll("code").length !== 1)
        throw Error("Falta la autorización del proveedor.");
      const result = await api<Ready>(route, {
        action: "return",
        provider,
        state: request.state,
        browser: request.browser,
        code: args.get("code"),
      });
      if (request.link !== result.link)
        throw Error("La operación no coincide con la que iniciaste.");
      set(result);
    }
    exchange().catch((e) =>
      err(
        e instanceof Error
          ? e.message
          : "No se pudo completar la autorización.",
      ),
    );
  }, [provider]);

  async function complete(event: FormEvent) {
    event.preventDefault();
    if (!ready || busy) return;
    wait(true);
    try {
      await api(route, { action: "complete", ticket: ready.ticket, code });
      if (typeof BroadcastChannel !== "undefined") {
        const channel = new BroadcastChannel("fila-session");
        channel.postMessage("session");
        channel.close();
      }
      if (ready.link) done(true);
      else location.replace(destination);
    } catch (e) {
      err(e instanceof Error ? e.message : "No se pudo confirmar el acceso.");
    } finally {
      wait(false);
      enter("");
      set(undefined);
    }
  }
  return (
    <main className="identity-return">
      <section className="login-card card padding stack">
        <div className="row">
          <img alt="" src="/fila.svg" width={34} height={34} />
          <strong>Filà</strong>
        </div>
        <div className="access-symbol">
          {error ? (
            <AlertTriangle />
          ) : linked ? (
            <CheckCircle />
          ) : (
            <ShieldCheck />
          )}
        </div>
        {error ? (
          <>
            <h1>Autorización interrumpida</h1>
            <p role="alert">{error}</p>
          </>
        ) : linked ? (
          <>
            <h1>Cuenta vinculada</h1>
            <p>
              Ya puedes entrar en Filà con {name}. Puedes retirar la vinculación
              desde Mi cuenta.
            </p>
          </>
        ) : !ready ? (
          <p role="status">Comprobando la autorización de {name}…</p>
        ) : (
          <form className="stack" onSubmit={complete}>
            <h1>
              {ready.link ? "Vincular cuenta de " : "Continuar con "}
              {name}
            </h1>
            <p>
              {ready.link
                ? "Confirma que quieres utilizar la cuenta que acabas de seleccionar para entrar en tu perfil de Filà."
                : "Confirma el acceso a tu cuenta de Filà."}
            </p>
            {ready.factor && (
              <label>
                Código del autenticador o de recuperación
                <input
                  required
                  minLength={6}
                  maxLength={64}
                  value={code}
                  onChange={(e) => enter(e.target.value.trim())}
                  autoComplete="one-time-code"
                />
              </label>
            )}
            <button className="primary" disabled={busy}>
              {busy
                ? "Confirmando…"
                : ready.link
                  ? "Vincular cuenta"
                  : "Entrar"}
              <ArrowRight size={17} />
            </button>
          </form>
        )}
        <button
          className="link"
          disabled={busy}
          onClick={() => location.replace(destination)}
        >
          <ArrowLeft size={16} />
          {ready ? "Cancelar" : "Volver a Filà"}
        </button>
      </section>
    </main>
  );
}
