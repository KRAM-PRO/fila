import { forgetStation } from "./sin-red/storage";
import { LanguagePicker, useText } from "./language";
import { useEffect, useRef, useState, FormEvent, ReactNode } from "react";
import { beginIdentity, providerName, type Provider } from "./identity";
import {
  keySupport,
  readKey,
  type KeyClient,
  type KeyStart,
} from "./passkey-client";
import { PersonalCases } from "./privacy-cases";
import { Privacy } from "./privacy";
import { LocalServices } from "./service-status";
import { QRCodeSVG } from "qrcode.react";
import {
  ArrowRight,
  ArrowLeft,
  ShieldCheck,
  Check,
  LockKeyhole,
  Eye,
  EyeOff,
  KeyRound,
  LogOut,
  Download,
  Mail,
  Monitor,
  Trash2,
  UserPlus,
  PenLine,
  Shield,
  ScanLine,
  ShieldAlert,
} from "lucide-react";
import { api, Org, Member, Who, memberLabel, when } from "./model";
import { Modal } from "./common";
import { Apply, Share } from "./families";
import { Scene } from "./scene";
import { ThemeButton } from "./branding";

const labels: Record<string, string> = {
  admin: "Administrador",
  socio: "Socio",
  camarero: "Camarero",
  cajero: "Cajero",
  acceso: "Control de acceso",
  cocina: "Cocina",
  invitado: "Invitado",
};
const permissions: Record<string, string> = {
  catalog: "Productos y stock",
  settings: "Configuración y cobros",
  enrol: "Alta de socios en caja",
};
export const roleName = (r: string) => labels[r] || r;
type Status = {
  providers: Provider[];
  mail: boolean;
  local: boolean;
  first: boolean;
  active: boolean;
  locked: boolean;
  revision: string | null;
  platformSession?: string;
};
type Setup = { ticket: string; secret: string; uri: string };
type LoginResult = { factor?: boolean; codes?: string[] };
function message(e: unknown) {
  return e instanceof Error
    ? e.message
    : "No se ha podido completar la operación.";
}
function ErrorText({ text }: { text: string }) {
  return text ? (
    <div className="error" role="alert">
      <ShieldAlert size={18} />
      {text}
    </div>
  ) : null;
}
function Password({
  title = "Contraseña",
  value,
  set,
  fresh = false,
}: {
  title?: string;
  value: string;
  set: (v: string) => void;
  fresh?: boolean;
}) {
  const tr = useText(true);

  const [show, reveal] = useState(false);
  return (
    <label>
      {title}
      <div className="pw">
        <input
          type={show ? "text" : "password"}
          required
          minLength={fresh ? 12 : 1}
          value={value}
          onChange={(e) => set(e.target.value)}
          placeholder={fresh ? tr("Mínimo 12 caracteres") : tr("Tu contraseña")}
          autoComplete={fresh ? "new-password" : "current-password"}
        />
        <button
          type="button"
          aria-label={show ? tr("Ocultar contraseña") : tr("Ver contraseña")}
          onClick={() => reveal(!show)}
        >
          {show ? <EyeOff size={17} /> : <Eye size={17} />}
        </button>
      </div>
    </label>
  );
}
function Factor({
  setup,
  code,
  set,
}: {
  setup?: Setup;
  code: string;
  set: (v: string) => void;
}) {
  const tr = useText(true);

  return (
    <>
      {setup && (
        <>
          <p className="hint">
            {tr(
              "Escanea este QR con tu aplicación de autenticación y escribe el código de seis cifras.",
            )}
          </p>
          <div className="setup-code">
            <QRCodeSVG size={168} value={setup.uri} />
          </div>
          <details>
            <summary>{tr("Introducir la clave manualmente")}</summary>
            <code>{setup.secret}</code>
          </details>
        </>
      )}
      <label>
        {setup
          ? tr("Código de verificación")
          : tr("Código del autenticador o de recuperación")}
        <input
          autoComplete="one-time-code"
          value={code}
          required
          minLength={6}
          placeholder="000000"
          onChange={(e) => set(e.target.value.trim())}
        />
      </label>
    </>
  );
}
function Codes({ codes, done }: { codes: string[]; done: () => void }) {
  const tr = useText(true);

  const [saved, check] = useState(false);
  return (
    <div className="stack">
      <h2>{tr("Códigos de recuperación")}</h2>
      <p className="hint">
        {tr(
          "Guárdalos fuera de Filà. Cada código sustituye al autenticador una sola vez. No volverán a mostrarse.",
        )}
      </p>
      <div className="recovery">
        {codes.map((c) => (
          <code key={c}>{c}</code>
        ))}
      </div>
      <a
        className="link row"
        href={
          "data:text/plain;charset=utf-8," +
          encodeURIComponent(codes.join("\n"))
        }
        download="fila-recuperacion.txt"
      >
        <Download size={16} /> {tr("Guardar códigos")}
      </a>
      <label className="check">
        <input
          type="checkbox"
          checked={saved}
          onChange={(e) => check(e.target.checked)}
        />
        {tr("Los he guardado en un lugar seguro")}
      </label>
      <button className="primary" disabled={!saved} onClick={done}>
        {tr("Continuar")} <ArrowRight size={17} />
      </button>
    </div>
  );
}
async function keyLogin(email: string) {
  const key = await api<KeyStart>("/api/auth/key", { action: "start", email });
  const c = await readKey(key);
  return {
    action: "finish",
    credential: c,
    ticket: key.ticket,
    factor: key.factor,
  };
}
export function syncTabs() {
  forgetStation();
  if (typeof BroadcastChannel === "undefined") return;
  const channel = new BroadcastChannel("fila-session");
  channel.postMessage("session");
  channel.close();
}
export async function logout() {
  await api("/api/auth/logout", {});
  syncTabs();
  location.reload();
}
export function Gate({ children }: { children: ReactNode }) {
  const tr = useText(true);

  const [s, set] = useState<Status>(),
    [error, err] = useState(""),
    [invite, setInvite] = useState(""),
    [mailSecret, readSecret] = useState(""),
    [application, apply] = useState(""),
    [pending, wait] = useState(false);
  const checked = useRef(false);
  useEffect(() => {
    if (!checked.current) {
      const inv = new URLSearchParams(location.hash.slice(1)).get("invite");
      const token = new URLSearchParams(location.hash.slice(1)).get(
        "solicitud",
      );
      const access = new URLSearchParams(location.hash.slice(1)).get("acceso");
      if (access !== null) {
        history.replaceState(
          history.state,
          "",
          location.pathname + location.search,
        );
        if (/^[A-Za-z0-9_-]{43}\.[A-Za-z0-9_-]{43}$/.test(access))
          readSecret(access);
      } else if (token) apply(token);
      if (inv && access === null) {
        setInvite(inv);
        history.replaceState(
          history.state,
          "",
          location.pathname + location.search,
        );
      }
      checked.current = true;
    }
    async function check() {
      try {
        set(await api<Status>("/api/auth/status"));
      } catch {
        err("No se pudo contactar con el servidor de Filà.");
      }
    }
    check();
    const abort = () => {
      forgetStation();
      set(undefined);
      check();
    };
    window.addEventListener("fila-logout", abort);
    const channel =
      typeof BroadcastChannel === "undefined"
        ? null
        : new BroadcastChannel("fila-session");
    if (channel) channel.onmessage = abort;
    return () => {
      window.removeEventListener("fila-logout", abort);
      channel?.close();
    };
  }, []);
  useEffect(() => {
    if (!s?.active) return;
    let timer: ReturnType<typeof setTimeout>;
    function reset() {
      clearTimeout(timer);
      timer = setTimeout(() => location.reload(), 1800000);
    }
    reset();
    const verify = async () => {
      if (!document.hidden) {
        const r = await api<Status>("/api/auth/status").catch(() => null);
        if (r && !r.active) set(r);
        else if (r && r.revision !== s?.revision) {
          const central =
            r.platformSession &&
            r.platformSession === s?.platformSession &&
            !new URLSearchParams(location.search).has("cabila");
          if (central) set(r);
          else location.reload();
        }
      }
    };
    const tick = setInterval(verify, 45000);
    document.addEventListener("visibilitychange", verify);
    window.addEventListener("pointerdown", reset);
    window.addEventListener("keydown", reset);
    return () => {
      clearTimeout(timer);
      clearInterval(tick);
      document.removeEventListener("visibilitychange", verify);
      window.removeEventListener("pointerdown", reset);
      window.removeEventListener("keydown", reset);
    };
  }, [s?.active, s?.revision, s?.platformSession]);
  if (!s)
    return (
      <main className="loading">
        <img src="/fila.svg" width={52} alt="Filà" />
        <h2>{error || tr("Abriendo Filà…")}</h2>
        {error && (
          <button className="primary" onClick={() => location.reload()}>
            {tr("Reintentar")}
          </button>
        )}
      </main>
    );
  if (s.active && !invite && !application) return children;
  const join = async () => {
    wait(true);
    try {
      await api("/api/invitations", { invitation: invite });
      location.href = "/";
    } catch (e) {
      err(message(e));
      wait(false);
    }
  };
  return (
    <div className="auth-page">
      <div className="welcome">
        <div className="welcome-brand">
          <img src="/fila.svg" width={45} alt="" />
          Filà
        </div>
        <div className="welcome-text">
          <span className="tagline">{tr("CÁBILAS Y COMPARSAS")}</span>
          <h1>
            {tr("Tu gente.")}
            <br />
            {tr("Tu fiesta.")}
          </h1>
          <p>{tr("Socios, cuotas y consumiciones en un solo lugar.")}</p>
        </div>
        <Scene />
      </div>
      <div className="auth-right">
        <div className="auth-top">
          <span>
            <img src="/fila.svg" width={30} alt="" />
            Filà
          </span>
          <LanguagePicker />
          <ThemeButton />
        </div>
        {application ? (
          <Apply token={application} production={s.local} />
        ) : s.active ? (
          <div className="login-card stack">
            <h1>{tr("Invitación a una cábila")}</h1>
            <p className="hint">
              {tr(
                "Acepta la invitación con la cuenta del correo al que va dirigida.",
              )}
            </p>
            <ErrorText text={error} />
            <button className="primary" onClick={join} disabled={pending}>
              {tr("Aceptar invitación")}
            </button>
            <button onClick={() => setInvite("")}>{tr("Volver")}</button>
          </div>
        ) : (
          <Login
            status={s}
            invite={invite}
            secret={mailSecret}
            clearSecret={() => readSecret("")}
          />
        )}
        <small className="auth-footer">
          <LockKeyhole size={13} />
          {s.local
            ? tr("Filà · Producción")
            : tr("Entorno local · Datos de demostración")}
        </small>
      </div>
    </div>
  );
}
function OneTime({ value, set }: { value: string; set: (v: string) => void }) {
  const tr = useText(true);

  return (
    <label>
      {tr("Código del correo")}
      <input
        required
        autoComplete="one-time-code"
        inputMode="numeric"
        className="mail-digits"
        type="text"
        maxLength={9}
        value={value}
        pattern="[0-9]{8}"
        placeholder="00000000"
        onChange={(e) => set(e.target.value.replace(/\s/g, "").slice(0, 8))}
      />
    </label>
  );
}

function MailLogin({
  initialEmail,
  secret,
  invite,
  back,
}: {
  initialEmail: string;
  secret: string;
  invite: string;
  back: () => void;
}) {
  const tr = useText(true);

  const [email, mail] = useState(initialEmail),
    [ticket, select] = useState(secret.split(".")[0] || ""),
    [proof, setProof] = useState(secret.split(".")[1] || ""),
    [code, enter] = useState(""),
    [factor, need] = useState(false),
    [busy, wait] = useState(false),
    [error, err] = useState("");
  const viaLink = !!secret;
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy) return;
    wait(true);
    err("");
    try {
      if (!ticket) {
        const result = await api<{ ticket: string }>("/api/auth/mail", {
          action: "request",
          email,
        });
        select(result.ticket);
        return;
      }
      const result = await api<LoginResult>("/api/auth/mail", {
        action: "confirm",
        ticket,
        proof,
        email,
        code,
      });
      if (result.factor) {
        need(true);
        return;
      }
      syncTabs();
      if (invite) location.hash = "invite=" + encodeURIComponent(invite);
      location.reload();
    } catch (e) {
      err(message(e));
      enter("");
    } finally {
      wait(false);
    }
  }
  return (
    <form className="login-card" onSubmit={submit}>
      <div className="access-symbol">{factor ? <ShieldCheck /> : <Mail />}</div>
      <div>
        <p className="kicker">{tr("ACCESO A FILÀ")}</p>
        <h1>
          {factor
            ? tr("Verifica tu identidad")
            : viaLink
              ? tr("Confirma tu correo")
              : ticket
                ? tr("Revisa tu correo")
                : tr("Entrar por correo")}
        </h1>
        <p className="hint">
          {factor
            ? tr("Introduce el segundo factor de tu cuenta para terminar.")
            : viaLink
              ? tr(
                  "Continúa solo si pediste este acceso. Escribe la dirección en la que recibiste el enlace.",
                )
              : ticket
                ? tr(
                    "Si tienes el acceso por correo activado, recibirás un enlace y un código de ocho cifras. Utiliza uno de los dos en diez minutos.",
                  )
                : tr(
                    "Usa la dirección de tu cuenta. Para recibir un enlace, activa antes esta opción en Mi cuenta.",
                  )}
        </p>
      </div>
      {factor ? (
        <Factor code={code} set={enter} />
      ) : ticket && !viaLink ? (
        <>
          <strong className="mail-recipient">{email}</strong>
          <OneTime value={proof} set={setProof} />
          <small>
            {tr(
              "Escribe el código en esta pestaña. Si no encuentras el mensaje, revisa el correo no deseado.",
            )}
          </small>
        </>
      ) : (
        <label>
          {tr("Correo electrónico")}
          <input
            autoComplete="email"
            type="email"
            maxLength={240}
            placeholder="nombre@ejemplo.es"
            required
            value={email}
            onChange={(e) => mail(e.target.value)}
          />
        </label>
      )}
      <ErrorText text={error} />
      <button className="primary" disabled={busy}>
        {busy
          ? tr("Un momento…")
          : !ticket
            ? tr("Pedir enlace y código")
            : factor
              ? tr("Entrar")
              : viaLink
                ? tr("Confirmar acceso")
                : tr("Verificar código")}{" "}
        <ArrowRight size={17} />
      </button>
      {ticket && !factor && !viaLink && (
        <button
          type="button"
          className="link"
          disabled={busy}
          onClick={() => {
            select("");
            setProof("");
            err("");
          }}
        >
          {tr("Cambiar correo o pedir otro código")}
        </button>
      )}
      <button type="button" className="link" disabled={busy} onClick={back}>
        <ArrowLeft size={16} />
        {tr("Volver al inicio de sesión")}
      </button>
    </form>
  );
}

function Login({
  status,
  invite,
  secret,
  clearSecret,
}: {
  status: Status;
  invite: string;
  secret: string;
  clearSecret: () => void;
}) {
  const tr = useText(true);

  const [viaMail, chooseMail] = useState(Boolean(secret));
  const [mode, change] = useState(
    status.first
      ? "setup"
      : status.locked
        ? "pin"
        : invite
          ? "register"
          : "login",
  );
  const [email, mail] = useState(""),
    [name, setName] = useState(""),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [factor, need] = useState(false),
    [setup, pair] = useState<Setup>(),
    [codes, saveCodes] = useState<string[]>(),
    [key, setKey] = useState<Awaited<ReturnType<typeof keyLogin>>>();
  const first = mode === "setup",
    register = mode === "register",
    pin = mode === "pin",
    fresh = first || register;
  function back() {
    setCode("");
    setError("");
    pair(undefined);
    setKey(undefined);
    need(false);
  }
  async function submit(e: FormEvent, viaKey = false) {
    e.preventDefault();
    setError("");
    setBusy(true);
    try {
      if (first && !setup) {
        pair(await api<Setup>("/api/auth/start", { email }));
        return;
      }
      let body: LoginResult;
      if (viaKey || key) {
        const result = key || (await keyLogin(email));
        if (result.factor && !code) {
          setKey(result);
          need(true);
          return;
        }
        body = await api("/api/auth/key", { ...result, code });
      } else if (pin) body = await api("/api/auth/pin", { email, pin: code });
      else if (fresh)
        body = await api("/api/auth/register", {
          email,
          name,
          password,
          code,
          ticket: setup?.ticket || "",
          invitation: invite,
        });
      else body = await api("/api/auth/login", { email, password, code });
      if (body.factor) {
        need(true);
        return;
      }
      syncTabs();
      if (body.codes?.length) {
        saveCodes(body.codes);
        return;
      }
      if (invite && !fresh)
        location.hash = "invite=" + encodeURIComponent(invite);
      location.reload();
    } catch (e) {
      setError(message(e));
      if (key) {
        setKey(undefined);
        need(false);
        setCode("");
      }
    } finally {
      setBusy(false);
    }
  }
  if (viaMail && mode === "login" && status.mail)
    return (
      <MailLogin
        initialEmail={email}
        secret={secret}
        invite={invite}
        back={() => {
          chooseMail(false);
          clearSecret();
          back();
        }}
      />
    );
  if (codes)
    return (
      <div className="login-card">
        <Codes codes={codes} done={() => location.assign("/")} />
      </div>
    );
  return (
    <form className="login-card" onSubmit={submit}>
      <div className="access-symbol">
        {pin ? <LockKeyhole /> : <ShieldCheck />}
      </div>
      <div>
        <p className="kicker">
          {first
            ? setup
              ? tr("PASO 2 DE 2")
              : tr("PASO 1 DE 2")
            : tr("ACCESO A FILÀ")}
        </p>
        <h1>
          {setup
            ? tr("Activa el segundo factor")
            : first
              ? tr("Crea tu cuenta de administración")
              : factor
                ? tr("Verifica tu identidad")
                : register
                  ? tr("Acepta tu invitación")
                  : pin
                    ? tr("Terminal bloqueado")
                    : tr("Iniciar sesión")}
        </h1>
        {!setup && !factor && (
          <p className="hint">
            {first
              ? tr(
                  "Esta primera cuenta gestionará la plataforma. Necesitarás una aplicación de autenticación en el móvil.",
                )
              : register
                ? tr("Usa el correo asociado a tu invitación.")
                : pin
                  ? tr("Identifícate con tu PIN de caja o barra.")
                  : tr("Accede con la cuenta que utilizas en tu cábila.")}
          </p>
        )}
      </div>
      {factor || setup ? (
        <Factor setup={setup} code={code} set={setCode} />
      ) : (
        <>
          {fresh && (
            <label>
              {tr("Nombre y apellidos")}
              <input
                autoComplete="name"
                minLength={2}
                maxLength={90}
                required
                placeholder={tr("Tu nombre")}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
          )}
          <label>
            {tr("Correo electrónico")}
            <input
              autoComplete="username"
              required
              type="email"
              placeholder="nombre@ejemplo.es"
              value={email}
              onChange={(e) => mail(e.target.value)}
            />
          </label>
          {pin ? (
            <label>
              {tr("PIN de turno")}
              <input
                type="password"
                autoComplete="off"
                inputMode="numeric"
                pattern="[0-9]{6}"
                required
                value={code}
                onChange={(e) => setCode(e.target.value)}
              />
            </label>
          ) : (
            <Password value={password} set={setPassword} fresh={fresh} />
          )}
        </>
      )}
      <ErrorText text={error} />
      <button className="primary" disabled={busy}>
        {busy
          ? tr("Comprobando…")
          : setup
            ? tr("Crear cuenta")
            : first
              ? tr("Configurar segundo factor")
              : register
                ? tr("Crear cuenta y entrar")
                : pin
                  ? tr("Entrar al turno")
                  : tr("Entrar")}
        <ArrowRight size={17} />
      </button>
      {mode === "login" && !factor && !!status.providers?.length && (
        <div className="provider-options">
          {status.providers.map((provider) => (
            <button
              type="button"
              className="secondary"
              key={provider}
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                setError("");
                setPassword("");
                try {
                  await beginIdentity(provider, false, "", invite);
                } catch (e) {
                  setError(message(e));
                  setBusy(false);
                }
              }}
            >
              {tr("Continuar con")} {providerName(provider)}
            </button>
          ))}
        </div>
      )}
      {mode === "login" && !factor && status.mail && (
        <button
          type="button"
          className="secondary"
          disabled={busy}
          onClick={() => {
            back();
            setPassword("");
            chooseMail(true);
          }}
        >
          <Mail size={17} />
          {tr("Entrar por correo")}
        </button>
      )}
      {mode === "login" && !factor && keySupport() && (
        <button
          className="secondary"
          type="button"
          disabled={busy || !email}
          onClick={(e) => submit(e, true)}
        >
          <KeyRound size={17} />
          {tr("Entrar con una llave de acceso")}
        </button>
      )}
      {(setup || factor) && (
        <button type="button" className="link" onClick={back}>
          <ArrowLeft size={16} />
          {tr("Volver")}
        </button>
      )}
      {invite && !factor && !first && (
        <button
          type="button"
          className="link"
          onClick={() => {
            back();
            change(register ? "login" : "register");
          }}
        >
          {register
            ? tr("Ya tengo una cuenta")
            : tr("Crear cuenta con la invitación")}
        </button>
      )}
      {pin && (
        <button type="button" className="link" onClick={logout}>
          {tr("Cerrar sesión del terminal")}
        </button>
      )}
    </form>
  );
}

export function Profile({ who, org }: { who: Who; org?: Org }) {
  const tr = useText(true);

  type Model = {
    pin: boolean;
    mfa: boolean;
    mail_ready: boolean;
    providers: Provider[];
    linked: [Provider, number][];
    mail_active: boolean;
    sessions: {
      provider: Provider | "";
      mail: boolean;
      current: boolean;
      sid: string;
      device: string;
      created: number;
      seen: number;
    }[];
    events: [string, number, string][];
    passkeys: [string, number][];
  };
  const [data, set] = useState<Model>(),
    [error, err] = useState(""),
    [mode, choose] = useState(""),
    [busy, wait] = useState(false);
  const [mailTicket, setMailTicket] = useState(""),
    [mailDigits, setMailDigits] = useState("");
  const [password, current] = useState(""),
    [value, entry] = useState(""),
    [success, done] = useState(""),
    [setup, pair] = useState<Setup>(),
    [codes, backup] = useState<string[]>();
  async function refresh() {
    try {
      set(await api<Model>("/api/auth/account"));
    } catch (e) {
      err(message(e));
    }
  }
  useEffect(() => {
    refresh();
  }, []);
  async function run(body: Record<string, string>) {
    wait(true);
    err("");
    done("");
    try {
      if (body.action.startsWith("link_")) {
        await beginIdentity(body.action.slice(5) as Provider, true, password);
        return;
      } else if (body.action.startsWith("unlink_")) {
        await api("/api/auth/identity", {
          action: "remove",
          provider: body.action.slice(7),
          current: password,
          code: value,
        });
      } else if (body.action === "mail_on" || body.action === "mail_off") {
        if (body.action === "mail_on" && !mailTicket) {
          const challenge = await api<{ ticket: string }>("/api/auth/mail", {
            action: "enrol",
            current: password,
          });
          current("");
          setMailTicket(challenge.ticket);
          return;
        }
        const res = await api<LoginResult>(
          "/api/auth/mail",
          body.action === "mail_on"
            ? {
                action: "activate",
                ticket: mailTicket,
                proof: mailDigits,
                code: value,
              }
            : { action: "disable", current: password, code: value },
        );
        if (res.factor) {
          await refresh();
          err("Introduce el código del autenticador.");
          return;
        }
      } else if (body.action === "add-key") {
        const start = await api<KeyStart>("/api/auth/key", {
          action: "enrol",
          password,
        });
        const credential = await navigator.credentials.create({
          publicKey: (PublicKeyCredential as KeyClient)
            .parseCreationOptionsFromJSON!(start.options.publicKey),
        });
        if (!credential) throw Error("Registro cancelado.");
        await api("/api/auth/key", {
          action: "save",
          ticket: start.ticket,
          credential,
        });
      } else if (body.action === "enable" && !setup) {
        pair(await api<Setup>("/api/auth/start", { email: who.email }));
        return;
      } else {
        const r = await api<LoginResult>("/api/auth/account", body);
        if (r.codes?.length) backup(r.codes);
      }
      reset("");
      done("Cambio guardado.");
      await refresh();
    } catch (e) {
      err(message(e));
      if (body.action === "enable") pair(undefined);
    } finally {
      wait(false);
    }
  }
  function reset(m: string) {
    choose(m);
    setMailTicket("");
    setMailDigits("");
    current("");
    entry("");
    pair(undefined);
    err("");
    done("");
  }
  const options: Record<string, string> = {
    password: tr("Cambiar contraseña"),
    mail_on: tr("Activar acceso por correo"),
    mail_off: tr("Desactivar acceso por correo"),
    enable: tr("Activar segundo factor"),
    recovery: tr("Renovar códigos de recuperación"),
    pin: tr("Configurar PIN de turno"),
    "add-key": tr("Registrar llave de acceso"),
    ...Object.fromEntries(
      (data?.providers || [])
        .filter((p) => !data?.linked.some(([val]) => val === p))
        .map((p) => ["link_" + p, tr("Vincular") + " " + providerName(p)]),
    ),
    ...Object.fromEntries(
      (data?.linked || []).map(([p]) => [
        "unlink_" + p,
        tr("Desvincular") + " " + providerName(p),
      ]),
    ),
  };
  if (codes)
    return (
      <section className="card padding">
        <Codes codes={codes} done={() => backup(undefined)} />
      </section>
    );
  return (
    <div className="account-grid">
      <section className="card padding stack">
        <h2>{who.name}</h2>
        <div className="hint">{who.email}</div>
        {!org && !who.terminal && <PersonalCases />}
        {org && !who.terminal && (
          <>
            <label>
              {tr("Idioma")}
              <select
                disabled={busy}
                defaultValue={org.languages.choice}
                onChange={async (e) => {
                  const locale = e.target.value;
                  wait(true);
                  try {
                    await api("/api/menu/" + org.org, { locale });
                    window.location.reload();
                  } catch (error) {
                    e.target.value = org.languages.choice;
                    err(message(error));
                    wait(false);
                  }
                }}
              >
                <option value="">{tr("Usar el idioma de la cábila")}</option>
                {Object.entries(org.languages.options).map(([code, item]) => (
                  <option key={code} value={code}>
                    {item.name}
                  </option>
                ))}
              </select>
            </label>
            <Privacy key={org.org} org={org} />
          </>
        )}
        {data && (
          <div className="note row">
            <Shield size={18} />
            {data.mfa
              ? tr("Segundo factor activo")
              : tr("Acceso con contraseña")}
          </div>
        )}
        <ErrorText text={error} />
        {success && <div className="note">{success}</div>}
        {mode ? (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const body: Record<string, string> = {
                action: mode,
                current: password,
              };
              if (mode === "password") body.password = value;
              if (mode === "recovery") body.code = value;
              if (mode === "pin") body.pin = value;
              if (mode === "enable" && setup) {
                body.code = value;
                body.ticket = setup.ticket;
              }
              run(body);
            }}
          >
            <h2>{options[mode]}</h2>
            {mode.startsWith("link_") && (
              <p className="hint">
                {tr(
                  "Confirma tu contraseña de Filà y elige una cuenta personal en la página del proveedor. Conservas tus cábilas y permisos.",
                )}
              </p>
            )}
            {mode.startsWith("unlink_") && (
              <>
                <p className="hint">
                  {tr(
                    "Se cerrarán las otras sesiones iniciadas con este proveedor. Puedes seguir entrando con tu contraseña.",
                  )}
                </p>
                {data?.mfa && <Factor code={value} set={entry} />}
              </>
            )}
            {mode === "mail_on" && (
              <p className="hint">
                {mailTicket
                  ? "Introduce el código enviado a " +
                    who.email +
                    ". Caduca en diez minutos."
                  : "Confirma tu contraseña para recibir un código en " +
                    who.email +
                    ". Solo tú debes tener acceso a ese buzón."}
              </p>
            )}
            {mode === "mail_off" && (
              <p className="hint">
                {tr(
                  "Se invalidarán los enlaces y códigos pendientes y se cerrarán las otras sesiones iniciadas por correo.",
                )}
              </p>
            )}
            {mode === "mail_on" && mailTicket ? (
              <OneTime value={mailDigits} set={setMailDigits} />
            ) : (
              <Password
                title={tr("Contraseña actual")}
                value={password}
                set={current}
              />
            )}
            {((mode === "mail_on" && !!mailTicket) || mode === "mail_off") &&
              data?.mfa && <Factor code={value} set={entry} />}
            {mode === "password" && (
              <Password
                fresh
                title={tr("Nueva contraseña")}
                value={value}
                set={entry}
              />
            )}
            {mode === "pin" && (
              <label>
                {tr("PIN de seis cifras")}
                <input
                  type="password"
                  required
                  inputMode="numeric"
                  pattern="[0-9]{6}"
                  value={value}
                  onChange={(e) => entry(e.target.value)}
                />
              </label>
            )}
            {mode === "recovery" && (
              <>
                <p className="hint">
                  {tr(
                    "Se invalidarán los códigos de recuperación anteriores. Si acabas de entrar, espera al siguiente código del autenticador.",
                  )}
                </p>
                <Factor code={value} set={entry} />
              </>
            )}
            {mode === "enable" && setup && (
              <Factor setup={setup} code={value} set={entry} />
            )}
            <button className="primary" disabled={busy}>
              {mode === "mail_on" && !mailTicket
                ? tr("Enviar código")
                : mode === "enable" && !setup
                  ? tr("Mostrar QR")
                  : tr("Continuar")}
            </button>
            <button type="button" onClick={() => reset("")}>
              {tr("Cancelar")}
            </button>
          </form>
        ) : (
          <>
            {Object.entries(options)
              .filter(
                ([id]) =>
                  !(
                    id === "mail_on" &&
                    (!data?.mail_ready || data.mail_active)
                  ) &&
                  !(id === "mail_off" && !data?.mail_active) &&
                  !(id === "recovery" && !data?.mfa) &&
                  !(id === "enable" && data?.mfa) &&
                  !(
                    id === "pin" &&
                    (who.root ||
                      !org?.rights.roles.some((x) =>
                        ["cajero", "camarero"].includes(x),
                      ))
                  ) &&
                  !(id === "add-key" && !keySupport()),
              )
              .map(([id, title]) => (
                <button
                  key={id}
                  disabled={busy}
                  className="secondary"
                  onClick={() => reset(id)}
                >
                  {title}
                </button>
              ))}
            {data?.linked.map(([p, t]) => (
              <small key={p}>
                {providerName(p)} {tr("· Vinculado el")} {when(t)}
                {!data.providers.includes(p) ? tr(" · Proveedor inactivo") : ""}
              </small>
            ))}
            {!keySupport() && (
              <p className="hint">
                {tr(
                  "Las llaves de acceso requieren un navegador compatible y el dominio HTTPS configurado o localhost.",
                )}
              </p>
            )}
            {data?.passkeys.map(([id, t]) => (
              <div className="line" key={id}>
                <span>
                  {tr("Llave ·")} {when(t)}
                </span>
                <button
                  className="link"
                  onClick={() => run({ action: "remove_key", id })}
                >
                  {tr("Eliminar")}
                </button>
              </div>
            ))}
          </>
        )}
        <button className="link" onClick={logout}>
          <LogOut size={15} />
          {tr("Cerrar sesión")}
        </button>
      </section>
      <div className="stack">
        <section className="card padding stack">
          <h2>{tr("Sesiones activas")}</h2>
          {data?.sessions.map((s) => (
            <div className="device-row" key={s.sid}>
              <Monitor size={20} />
              <div>
                <strong>
                  {s.current ? tr("Este dispositivo") : tr("Otra sesión")}
                </strong>
                <small>{s.device}</small>
                <small>
                  {s.provider
                    ? providerName(s.provider) + " · "
                    : s.mail
                      ? tr("Acceso por correo · ")
                      : ""}
                  {when(s.seen)}
                </small>
              </div>
              {!s.current && (
                <button
                  className="link"
                  onClick={() => run({ action: "revoke", sid: s.sid })}
                >
                  {tr("Cerrar")}
                </button>
              )}
            </div>
          ))}
        </section>
        <section className="card padding stack">
          <h2>{tr("Actividad reciente")}</h2>
          {data?.events.map(([event, t, o], i) => (
            <div className="line" key={i}>
              <span>
                {event} {o ? " · " + o : ""}
              </span>
              <small>{when(t)}</small>
            </div>
          ))}
        </section>
      </div>
    </div>
  );
}
type Person = {
  uid: string;
  email: string;
  name: string;
  member: number;
  roles: string[];
  grants: string[];
  root: boolean;
};
export type SupportRequest = {
  ticket: string;
  reason: string;
  approved: number;
  operations: number;
  until_at: number;
};
type TeamData = {
  support: SupportRequest | null;
  users: Person[];
  invites: [string, string, string, number, string][];
  events: [string, string, number][];
};
export function Team({
  org,
  who,
  members,
  supervision,
  changed,
}: {
  org: Org;
  who: Who;
  members: Member[];
  supervision?: import("./supervision").Supervision | null;
  changed: () => void;
}) {
  const tr = useText();

  const path = "/api/team/" + org.org;
  const [shared, shareStatus] = useState("");
  const system = useText(true);
  const [data, set] = useState<TeamData>(),
    [error, err] = useState(""),
    [busy, wait] = useState(false),
    [link, share] = useState(""),
    [recipient, setRecipient] = useState("");
  const [target, select] = useState<Person>(),
    [roles, assign] = useState<string[]>([]),
    [grants, grant] = useState<string[]>([]),
    [member, bind] = useState(0),
    [form, open] = useState("");
  async function refresh() {
    try {
      set(await api<TeamData>(path));
    } catch (e) {
      err(message(e));
    }
  }
  useEffect(() => {
    refresh();
  }, [path]);
  const allowMinor = !!supervision?.minimum && supervision.minimum < 18;
  const isMinor =
    roles.includes("socio") && !!members.find((m) => m.id === member)?.minor;
  const incompatible =
    isMinor && (!allowMinor || roles.length !== 1 || grants.length > 0);
  const manage = (mode: string, user?: Person) => {
    select(user);
    assign(user?.roles || []);
    grant(user?.grants || []);
    bind(user?.member || 0);
    open(mode);
    err("");
    share("");
    setRecipient("");
  };
  async function assistance(action: string) {
    wait(true);
    err("");
    try {
      await api("/api/platform/support/" + org.org, {
        action,
        ticket: data?.support?.ticket,
        ...(action === "approve"
          ? { operations: !!shared && shared === data?.support?.ticket }
          : {}),
      });
      shareStatus("");
      await refresh();
    } catch (e) {
      err(message(e));
    } finally {
      wait(false);
    }
  }
  async function update(body: object) {
    wait(true);
    err("");
    try {
      const r = await api<{ invitation?: string }>(path, body);
      if (r.invitation) {
        setRecipient((body as { email: string }).email);
        share(location.origin + "/#invite=" + r.invitation);
        open("link");
      } else open("");
      await refresh();
      changed();
    } catch (e) {
      err(message(e));
    } finally {
      wait(false);
    }
  }
  return (
    <div className="stack">
      <section className="card padding stack">
        <div className="line">
          <h2>
            {tr("Equipo de")} {org.label}
          </h2>
          <button className="primary" onClick={() => manage("invite")}>
            <UserPlus size={16} />
            {tr("Invitar")}
          </button>
        </div>
        {!form && <ErrorText text={error} />}
        {data && <LocalServices key={org.org} org={org.org} />}
        {data?.support && !who.root && (
          <div className="broadcast stack">
            <h2>
              {data.support.approved
                ? tr("Soporte autorizado")
                : tr("Solicitud de soporte de Filà")}
            </h2>
            <strong>{data.support.reason}</strong>
            <p>
              {tr(
                "Permite consultar durante 30 minutos las fechas y métodos de cobro, y los totales de invitaciones, cuentas y productos agotados. Cada consulta queda registrada.",
              )}
            </p>
            {!data.support.approved ? (
              <label className="check">
                <input
                  type="checkbox"
                  disabled={busy}
                  checked={shared === data.support.ticket}
                  onChange={(e) =>
                    shareStatus(e.target.checked ? data.support!.ticket : "")
                  }
                />
                {system(
                  "Compartir también el estado de servicios durante 30 minutos",
                )}
              </label>
            ) : (
              <strong>
                {system(
                  data.support.operations
                    ? "Estado de servicios compartido"
                    : "Solo diagnóstico básico",
                )}
              </strong>
            )}
            {(!data.support.approved || !!data.support.operations) && (
              <p>
                {system(
                  "Incluye el proveedor, los permisos de cobro y los recuentos de banco, ventas, avisos, Wallet, impresión y sincronización. No incluye nombres, importes, claves ni mensajes.",
                )}
              </p>
            )}
            <small>
              {tr("Vence el")} {when(data.support.until_at)}
            </small>
            <div className="row">
              {!data.support.approved && (
                <button
                  disabled={busy}
                  className="primary"
                  onClick={() => assistance("approve")}
                >
                  {tr("Autorizar")}
                </button>
              )}
              <button
                className="secondary"
                disabled={busy}
                onClick={() => assistance("close")}
              >
                {data.support.approved ? tr("Retirar acceso") : tr("Rechazar")}
              </button>
            </div>
          </div>
        )}
        {data?.users.map((u) => (
          <div key={u.uid} className="team-row">
            <span className="avatar">{u.name.slice(0, 2).toUpperCase()}</span>
            <div className="profile-label">
              <strong>
                {u.name}
                {u.uid === who.uid ? tr(" · Tú") : ""}
              </strong>
              <small>{u.email}</small>
            </div>
            <div className="badges">
              {supervision?.linked?.includes(u.member) && (
                <span className="pill">
                  {system(
                    supervision.minimum === null
                      ? "Pendiente de configurar"
                      : supervision.waiting?.includes(u.member)
                        ? "Sin acceso"
                        : "Cuenta propia supervisada",
                  )}
                </span>
              )}
              {u.root ? (
                <span className="pill">{tr("Superadministrador")}</span>
              ) : (
                [...u.roles, ...u.grants].map((r) => (
                  <span className="pill" key={r}>
                    {tr(permissions[r] || roleName(r))}
                  </span>
                ))
              )}
            </div>
            {!u.root && u.uid !== who.uid && (
              <div className="row">
                <button
                  title={tr("Editar permisos")}
                  className="icon"
                  onClick={() => manage("update", u)}
                >
                  <PenLine size={17} />
                </button>
                <button
                  title={tr("Retirar acceso")}
                  className="icon"
                  onClick={() => manage("remove", u)}
                >
                  <Trash2 size={17} />
                </button>
              </div>
            )}
          </div>
        ))}
        {!!data?.invites.length && <h2>{tr("Invitaciones pendientes")}</h2>}
        {data?.invites.map(([id, email, roles, until, extra]) => (
          <div className="team-row" key={id}>
            <Mail size={18} />
            <div className="profile-label">
              <strong>{email}</strong>
              <small>
                {[
                  ...roles.split(",").map(roleName).map(tr),
                  ...extra
                    .split(",")
                    .filter(Boolean)
                    .map((k) => permissions[k]),
                ].join(", ")}{" "}
                {tr("· Hasta")} {when(until)}
              </small>
            </div>
            <button
              className="link"
              disabled={busy}
              onClick={() => update({ action: "cancel", id })}
            >
              {tr("Anular")}
            </button>
          </div>
        ))}
      </section>
      {!!data?.events.length && (
        <section className="card padding stack">
          <h2>{tr("Registro de actividad")}</h2>
          {data.events.map(([name, action, t], i) => (
            <div className="line event-row" key={i}>
              <div>
                <strong>{name}</strong>
                <small>{action}</small>
              </div>
              <small>{when(t)}</small>
            </div>
          ))}
        </section>
      )}
      {form && (
        <Modal
          close={() => manage("")}
          title={
            form === "invite"
              ? tr("Invitar a la cábila")
              : form === "update"
                ? tr("Editar permisos")
                : form === "remove"
                  ? tr("Retirar acceso")
                  : tr("Invitación creada")
          }
        >
          <ErrorText text={error} />
          {form === "link" ? (
            <div className="stack">
              <p className="hint">
                {tr(
                  "Este enlace es personal. Caduca en 48 horas y solo se puede usar una vez en este servidor. Copia el enlace antes de cerrar.",
                )}
              </p>
              <Share
                link={link}
                address={recipient}
                sender={org.send_invite ? org.org : undefined}
              />
            </div>
          ) : form === "remove" ? (
            <div className="stack">
              <p>
                {tr("Se retirarán los permisos de")} {target?.name} {tr("en")}{" "}
                {org.label}
                {tr(". La cuenta conservará sus otras cábilas.")}
              </p>
              <button
                className="primary"
                disabled={busy}
                onClick={() => update({ action: "remove", uid: target?.uid })}
              >
                {tr("Retirar acceso")}
              </button>
            </div>
          ) : (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const f = new FormData(e.currentTarget);
                update({
                  action: form,
                  email: f.get("email"),
                  uid: target?.uid,
                  assignment: {
                    roles,
                    grants: roles.includes("admin")
                      ? []
                      : grants.filter(
                          (k) => k !== "enrol" || roles.includes("cajero"),
                        ),
                    member: roles.includes("socio") ? member : 0,
                  },
                });
              }}
            >
              {target ? (
                <strong>{target.name}</strong>
              ) : (
                <label>
                  {tr("Correo de la invitación")}
                  <input
                    type="email"
                    autoComplete="off"
                    name="email"
                    required
                  />
                </label>
              )}
              <div className="role-picker">
                {Object.entries(labels).map(([v, name]) => (
                  <label key={v} className="check">
                    <input
                      type="checkbox"
                      checked={roles.includes(v)}
                      onChange={(e) =>
                        assign(
                          e.target.checked
                            ? [...roles, v]
                            : roles.filter((r) => r !== v),
                        )
                      }
                    />
                    {tr(name)}
                  </label>
                ))}
              </div>
              {!roles.includes("admin") && (
                <details>
                  <summary>
                    {tr("Permisos adicionales")}{" "}
                    {grants.length ? "(" + grants.length + ")" : ""}
                  </summary>
                  <div className="stack">
                    {Object.entries(permissions)
                      .filter(
                        ([k]) => k !== "enrol" || roles.includes("cajero"),
                      )
                      .map(([k, label]) => (
                        <label key={k} className="check">
                          <input
                            type="checkbox"
                            checked={grants.includes(k)}
                            onChange={(e) =>
                              grant(
                                e.target.checked
                                  ? [...grants, k]
                                  : grants.filter((g) => g !== k),
                              )
                            }
                          />
                          {label}
                        </label>
                      ))}
                    <p className="hint">
                      {tr(
                        "Estos permisos se aplican solo a la cábila seleccionada y se desactivan al entrar con PIN.",
                      )}
                    </p>
                  </div>
                </details>
              )}
              {roles.includes("socio") && (
                <label>
                  {tr("Ficha del socio")}
                  <select
                    value={member || ""}
                    required
                    onChange={(e) => bind(+e.target.value)}
                  >
                    <option value="">{tr("Seleccionar ficha")}</option>
                    {members.map((m) => (
                      <option
                        key={m.id}
                        value={m.id}
                        disabled={!!m.minor && !allowMinor}
                      >
                        {memberLabel(m)}
                        {m.minor ? system(" · Menor") : ""}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              {roles.includes("admin") && (
                <p className="hint">
                  {tr(
                    "Administración permite gestionar los datos, los cobros y los accesos de esta cábila.",
                  )}{" "}
                  {who.root &&
                    "Cuando se asigne la administración local, tu cuenta central dejará de tener acceso directo. Se anularán tus demás invitaciones pendientes a esta cábila."}
                </p>
              )}
              {isMinor && (
                <p className={incompatible ? "error" : "hint"}>
                  {system(
                    incompatible
                      ? "Activa la supervisión y selecciona solo el rol de socio sin permisos adicionales."
                      : "El menor podrá entrar cuando el titular autorice la cuenta en Mi cuenta → Acceso familiar.",
                  )}
                </p>
              )}
              <button
                className="primary"
                disabled={!roles.length || busy || incompatible}
              >
                {form === "invite"
                  ? tr("Crear enlace")
                  : tr("Guardar permisos")}
              </button>
            </form>
          )}
        </Modal>
      )}
    </div>
  );
}
export function Entrance({ org }: { org: Org }) {
  const tr = useText();

  const [result, set] = useState<{
      name: string;
      minor: boolean;
      paid: boolean;
    }>(),
    [error, err] = useState("");
  return (
    <section className="card padding stack">
      <h2>{tr("Validar carnet")}</h2>
      <p className="hint">
        {tr(
          "Consulta la identidad y el estado de la cuota sin mostrar el saldo.",
        )}
      </p>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          const f = e.currentTarget,
            pass = String(new FormData(f).get("pass")).trim();
          set(undefined);
          err("");
          f.reset();
          try {
            set(await api("/api/check/" + org.org, { pass }));
          } catch (e) {
            err(message(e));
          }
        }}
      >
        <label>
          {tr("Código del lector QR")}
          <input name="pass" required autoComplete="off" />
        </label>
        <button className="primary">
          <ScanLine size={18} />
          {tr("Comprobar")}
        </button>
      </form>
      <ErrorText text={error} />
      {result && (
        <div className="note">
          <strong>{result.name}</strong> ·{" "}
          {result.minor ? tr("Menor") : tr("Adulto")} ·{" "}
          {result.paid ? tr("Cuota al día") : tr("Cuota pendiente")}
        </div>
      )}
    </section>
  );
}
