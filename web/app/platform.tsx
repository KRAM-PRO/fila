import { LanguageButton } from "./language-editor";
import { original, useText } from "./language";
import { ServiceBackup, type ServiceReport } from "./service-backup";
import type { LanguageOption } from "./model";
import { navigate } from "./motion";
import { useEffect, useState, FormEvent } from "react";
import {
  Building2,
  ShieldCheck,
  HardDrive,
  Activity,
  LifeBuoy,
  Megaphone,
  Menu,
  X,
  LogOut,
  UserRoundCog,
  RefreshCw,
  Plus,
  ChevronRight,
  ArrowUpRight,
  Settings2,
  Users,
  BookOpenCheck,
  Archive,
  Check,
  LockKeyhole,
  PauseCircle,
  PlayCircle,
  Languages,
  SlidersHorizontal,
  ClipboardList,
  CheckCircle2,
  Database,
  TriangleAlert,
} from "lucide-react";
import { api, Who, Rights, normalize, number, when } from "./model";
import { Modal, SearchBox } from "./common";
import { ThemeButton, identity } from "./branding";
import { Profile, logout, SupportRequest } from "./access";
import { Scene } from "./scene";
import { WalletStatus } from "./wallet-status";
import {
  ServerTasks,
  ServiceStatus,
  type Tasks,
  type Overview,
} from "./service-status";

const keys = [
  "summary",
  "members",
  "history",
  "products",
  "settings",
  "wallet",
  "bar",
  "team",
  "profile",
  "platform",
  "access",
  "calendar",
  "billing",
  "inventory",
  "counter",
  "kitchen",
  "orders",
  "visitors",
  "shifts",
  "finance",
  "messages",
  "offline",
];
const titles = [
  "Resumen",
  "Socios y cuotas",
  "Movimientos",
  "Productos",
  "Configuración",
  "Mi carnet",
  "Terminal de barra",
  "Equipo y roles",
  "Mi cuenta",
  "Plataforma",
  "Control de acceso",
  "Temporadas y eventos",
  "Cobros y banco",
  "Almacén y compras",
  "Caja y tickets",
  "Cocina",
  "Pedir desde el móvil",
  "Invitados y entradas",
  "Turnos y fichajes",
  "Tesorería",
  "Comunicaciones",
  "Terminales y red",
];
export function screenTitle(
  tr: (k: string) => string,
  r: Rights,
  i: number,
  fallback: string,
) {
  if (r.labels[keys[i]]) return r.labels[keys[i]];
  const key = titles[i];
  return key === "Resumen" && fallback !== key && tr(key) === key
    ? tr(fallback)
    : tr(fallback === "Eventos" ? fallback : key || fallback);
}
const features: Record<string, string> = {
  cash: "Caja",
  bar: "Barra",
  wallet: "Carnets",
  gate: "Control de acceso",
  kitchen: "Cocina",
  guest: "Invitados",
  tpv: "TPV",
  debit: "Domiciliación",
};
type Draft = {
  name: string;
  basis: string;
  threshold: number;
  cents: number;
  discount: number;
  commission: number;
};
type Tenant = {
  plan: Draft | null;
  org: string;
  label: string;
  accent: string;
  paused: boolean;
  sample: boolean;
  managed: boolean;
  disabled: string[];
  version: number;
  last: number;
  locale: string;
  languages: Record<string, LanguageOption>;
  labels: Record<string, string>;
  support: SupportRequest | null;
};
type Backup = { id: string; instant: number; size: number };
type Board = {
  local: boolean;
  orgs: Tenant[];
  sync: [string, number, number, number][];
  members: number;
  fees: number;
  settled: number;
  items: number;
  sales: number;
  year: number;
  started: number;
  engine: string;
  instance: string;
  tasks: Tasks;
  errors: Record<string, [number, number]>;
  events: [string, string, number][];
  messages: [string, string, string, string, number][];
  backups: Backup[];
  backupEnabled: boolean;
  serviceBackup?: ServiceReport | null;
};
type Dialog =
  | "create"
  | "state"
  | "settings"
  | "support"
  | "inspect"
  | "restore"
  | "publish"
  | "withdraw"
  | "close"
  | "backup";
const pages = [
  ["Cábilas", Building2],
  ["Soporte", LifeBuoy],
  ["Comunicados", Megaphone],
  ["Copias de seguridad", HardDrive],
  ["Estado del sistema", Activity],
  ["Registro de actividad", ClipboardList],
  ["Mi cuenta", UserRoundCog],
] as const;
const panel = "/api/platform";
function date(ts: number) {
  return new Date(ts * 1000).toLocaleString("es-ES", {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
function message(e: unknown) {
  return e instanceof Error ? e.message : "No se pudo completar la operación.";
}
function unit(o: Tenant) {
  return (
    <div className="p-unit">
      <span className="p-initial" style={identity(o.accent)}>
        {o.label
          .split(/\s+/)
          .filter((w) => w.length > 2)
          .slice(0, 2)
          .map((s) => s[0])
          .join("")
          .toUpperCase() || o.label[0]}
      </span>
      <div>
        <strong>{o.label}</strong>
        <small>
          {o.org} {o.sample ? " · Demo" : ""}
        </small>
      </div>
    </div>
  );
}
function State({ o }: { o: Tenant }) {
  return (
    <span className={"p-state" + (o.paused ? " paused" : "")}>
      <i />
      {o.paused ? "Suspendida" : "Activa"}
    </span>
  );
}
function EditSettings({
  local,
  item,
  busy,
  submit,
}: {
  item: Tenant;
  local: boolean;
  busy: boolean;
  submit: (body: object) => void;
}) {
  const [locale, language] = useState(item.locale),
    [disabled, set] = useState(item.disabled),
    [custom, rename] = useState(item.labels),
    [plan, draft] = useState<Draft>(
      item.plan || {
        name: "",
        basis: "season",
        threshold: 0,
        cents: 0,
        discount: 0,
        commission: 0,
      },
    ),
    [tab, show] = useState(false);
  const toggle = (k: string) =>
    set(
      disabled.includes(k) ? disabled.filter((v) => v !== k) : [...disabled, k],
    );
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        submit({
          action: "configure",
          org: item.org,
          version: item.version,
          locale,
          disabled,
          plan: plan.name.trim() ? plan : null,
          labels: Object.fromEntries(
            Object.entries(custom)
              .map(([k, v]) => [k, v.trim()])
              .filter(([, v]) => v),
          ),
        });
      }}
    >
      <div className="settings-tabs">
        <button type="button" aria-pressed={!tab} onClick={() => show(false)}>
          <SlidersHorizontal size={16} />
          Módulos
        </button>
        <button type="button" aria-pressed={tab} onClick={() => show(true)}>
          <Languages size={16} />
          Navegación
        </button>
      </div>
      {tab ? (
        <>
          <label>
            Idioma de la cábila
            <select value={locale} onChange={(e) => language(e.target.value)}>
              {Object.entries(item.languages).map(([k, { name: v }]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </select>
          </label>
          <div className="fields">
            {keys.map((_, i) => (
              <label key={i}>
                {titles[i]}
                <input
                  maxLength={32}
                  placeholder={original(
                    titles[i],
                    item.languages[locale]?.base || "es",
                  )}
                  value={custom[keys[i]] || ""}
                  onChange={(e) =>
                    rename({ ...custom, [keys[i]]: e.target.value })
                  }
                />
              </label>
            ))}
          </div>
          <p className="hint">
            Estas etiquetas se aplican en todos los idiomas. Déjalas vacías para
            usar las traducciones de la cábila.
          </p>
        </>
      ) : (
        <>
          {["Módulos disponibles", "Integraciones de cobro"].map((group, i) => (
            <div className="stack" key={group}>
              <strong>{group}</strong>
              <div className="fields">
                {Object.entries(features)
                  .slice(i ? 6 : 0, i ? 8 : 6)
                  .filter(([k]) => !local || k !== "tpv")
                  .map(([k, v]) => (
                    <label className="check p-toggle" key={k}>
                      <input
                        type="checkbox"
                        disabled={local && k === "tpv"}
                        checked={!disabled.includes(k)}
                        onChange={() => toggle(k)}
                      />
                      {v}
                    </label>
                  ))}
              </div>
            </div>
          ))}
          <p className="hint">
            {local &&
              "El TPV de cuotas se configura en Cobros y banco de cada cábila. "}
            Cada cábila elige qué métodos usar entre los disponibles. Guardar
            cierra los turnos con PIN de esta cábila.
          </p>
          <details>
            <summary>Borrador de plan de Filà</summary>
            <div className="stack">
              <p className="hint">
                La facturación de Filà está desactivada. Estos valores solo se
                guardan para planificar. Deja el nombre vacío para quitar el
                borrador.
              </p>
              <label>
                Nombre del plan
                <input
                  maxLength={60}
                  value={plan.name}
                  onChange={(e) => draft({ ...plan, name: e.target.value })}
                />
              </label>
              <label>
                Unidad de licencia
                <select
                  value={plan.basis}
                  onChange={(e) => draft({ ...plan, basis: e.target.value })}
                >
                  <option value="season">Temporada</option>
                  <option value="member">Socio</option>
                  <option value="event">Evento</option>
                </select>
              </label>
              <div className="fields">
                {(
                  ["threshold", "cents", "discount", "commission"] as const
                ).map((field, i) => {
                  const factor = i === 0 ? 1 : 100;
                  return (
                    <label key={field}>
                      {
                        [
                          "A partir de cuántos socios",
                          "Importe por unidad (€)",
                          "Descuento (%)",
                          "Comisión (%)",
                        ][i]
                      }
                      <input
                        type="number"
                        step={1 / factor}
                        min={0}
                        max={i < 2 ? 1000000 : 100}
                        defaultValue={plan[field] / factor}
                        onChange={(e) =>
                          draft({
                            ...plan,
                            [field]: Math.round(
                              Number(e.target.value) * factor,
                            ),
                          })
                        }
                      />
                    </label>
                  );
                })}
              </div>
            </div>
          </details>
        </>
      )}
      <button disabled={busy} className="primary">
        <Check size={17} />
        Guardar cambios
      </button>
    </form>
  );
}
export function Platform({ who }: { who: Who }) {
  const [data, set] = useState<Board>(),
    [page, change] = useState(0),
    [drawer, menu] = useState(false),
    [search, filter] = useState(""),
    [status, pick] = useState("all");
  const [busy, wait] = useState(false),
    [err, error] = useState(""),
    [done, success] = useState(""),
    [modal, open] = useState<Dialog>(),
    [target, choose] = useState(""),
    [id, reference] = useState("");
  const [report, output] = useState<{
    starts: string;
    ends: string;
    methods: string;
    empty: number;
    pending: number;
    accounts: number;
    operations?: Overview;
    until_at: number;
  }>();
  useEffect(() => {
    if (!report || modal !== "inspect") return;
    const dismiss = () => {
      output(undefined);
      open(undefined);
    };
    const hide = () => {
      if (document.hidden) dismiss();
    };
    const timer = window.setTimeout(
      dismiss,
      Math.max(0, Math.min(1800000, report.until_at * 1000 - Date.now())),
    );
    document.addEventListener("visibilitychange", hide);
    hide();
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", hide);
    };
  }, [modal, report]);
  async function refresh() {
    try {
      set(await api<Board>(panel));
      error("");
    } catch (e) {
      error(message(e));
    }
  }
  useEffect(() => {
    refresh();
  }, []);
  const orgs = data?.orgs || [],
    o = orgs.find((t) => t.org === target);
  const label = (key: string) =>
    orgs.find((t) => t.org === key)?.label || key || "Toda la plataforma";
  const count = orgs.filter((t) => !t.paused).length;
  const live = orgs.filter((t) => !t.paused && !t.managed);
  const requests = live.filter((t) => t.support).length;
  const results = orgs.filter(
    (t) =>
      normalize(t.label + " " + t.org).includes(normalize(search)) &&
      (status === "all" ||
        (status === "active" && !t.paused) ||
        (status === "paused" && t.paused) ||
        (status === "demo" && t.sample)),
  );
  const rate = data?.fees ? Math.round((100 * data.settled) / data.fees) : 0;
  const tr = useText(true);
  function go(i: number) {
    navigate(() => {
      change(i);
      menu(false);
      error("");
      success("");
      window.scrollTo(0, 0);
    });
  }
  function dialog(action?: Dialog, key = "", item = "") {
    if (busy) return;
    choose(key);
    reference(item);
    open(action);
    error("");
    success("");
    output(undefined);
  }
  async function save(body: object, info: string, path = panel) {
    wait(true);
    error("");
    success("");
    try {
      const res = await api<{ file?: string; org?: string }>(path, body);
      open(undefined);
      success(
        res.file
          ? "Copia recuperada en " +
              res.file +
              ". La base activa sigue intacta."
          : info,
      );
      if (res.org) {
        filter("");
        pick("all");
      }
      await refresh();
    } catch (e) {
      error(message(e));
    } finally {
      wait(false);
    }
  }
  async function inspect(t: Tenant) {
    wait(true);
    error("");
    success("");
    try {
      const response = await api<NonNullable<typeof report>>(
        panel + "/support/" + t.org,
        { action: "inspect", ticket: t.support?.ticket },
      );
      if (document.hidden) return;
      choose(t.org);
      output(response);
      open("inspect");
      await refresh();
    } catch (e) {
      output(undefined);
      open(undefined);
      error(message(e));
    } finally {
      wait(false);
    }
  }
  function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const values = Object.fromEntries(f);
    if (modal === "create")
      save(
        { ...values, sample: f.has("sample") },
        "Cábila creada. Entra en ella para invitar a su administrador.",
        "/api/organizations",
      );
    if (modal === "state" && o)
      save(
        {
          action: "state",
          org: target,
          paused: !o.paused,
          reason: f.get("reason"),
          version: o.version,
        },
        o.paused ? "Cábila reactivada." : "Cábila suspendida.",
      );
    if (modal === "publish")
      save(
        { ...values, action: "publish", days: Number(f.get("days")) },
        "Comunicado publicado.",
      );
    if (modal === "withdraw")
      save({ action: "withdraw", id }, "Comunicado retirado.");
    if (modal === "support")
      save(
        { action: "request", reason: f.get("reason") },
        "Solicitud enviada al equipo de la cábila.",
        panel + "/support/" + target,
      );
    if (modal === "close")
      save(
        { action: "close", ticket: o?.support?.ticket },
        "Solicitud cerrada.",
        panel + "/support/" + target,
      );
    if (modal === "backup")
      save(
        { action: "create" },
        "Copia local cifrada creada.",
        panel + "/backup",
      );
    if (modal === "restore")
      save(
        { action: "restore", id, password: f.get("password") },
        "Copia recuperada.",
        panel + "/backup",
      );
  }
  function navButton(i: number) {
    const [title, Icon] = pages[i];
    return (
      <button
        key={i}
        className={page === i ? "active" : ""}
        aria-current={page === i ? "page" : undefined}
        onClick={() => go(i)}
      >
        {page === i && <span className="nav-indicator" aria-hidden />}
        <Icon size={19} />
        {title}
        {i === 1 && requests > 0 && (
          <span className="pill end">{requests}</span>
        )}
      </button>
    );
  }
  const notices = (
    <>
      {err && (
        <div role="alert" className="error">
          <TriangleAlert size={18} />
          {err}
        </div>
      )}
      {done && (
        <div className="broadcast line" role="status">
          <span>{done}</span>
          <button aria-label="Descartar aviso" onClick={() => success("")}>
            <X size={17} />
          </button>
        </div>
      )}
    </>
  );
  const titles = {
    create: "Nueva cábila",
    state: o?.paused ? "Reactivar cábila" : "Suspender cábila",
    settings: o?.label,
    support: "Solicitar soporte",
    inspect: "Diagnóstico de soporte",
    close: "Cerrar soporte",
    backup: "Crear copia cifrada",
    restore: "Restaurar en otro archivo",
    publish: "Nuevo comunicado",
    withdraw: "Retirar comunicado",
  };
  const actions = {
    create: "Crear cábila",
    state: o?.paused ? "Reactivar" : "Suspender",
    settings: "Guardar",
    support: "Solicitar autorización",
    inspect: "Cerrar",
    close: "Cerrar soporte",
    backup: "Crear copia",
    restore: "Restaurar copia",
    publish: "Publicar",
    withdraw: "Retirar",
  };
  return (
    <div className="app platform" style={identity("#126653")}>
      {drawer && (
        <button
          className="veil"
          aria-label="Cerrar menú"
          onClick={() => menu(false)}
        />
      )}
      <aside className={drawer ? "shown" : ""}>
        <div className="brand">
          <img src="/fila.svg" width={39} height={42} alt="" />
          Filà
          <button
            className="mobile end icon"
            aria-label="Cerrar menú"
            onClick={() => menu(false)}
          >
            <X />
          </button>
        </div>
        <div className="p-mode">
          <ShieldCheck size={22} />
          <div>
            <small>Superadministración</small>
            <strong>Plataforma</strong>
          </div>
        </div>
        <nav>
          <small>Gestión</small>
          {[0, 1, 2].map(navButton)}
          <small>Sistema</small>
          {[3, 4, 5].map(navButton)}
        </nav>
        <nav className="bottom">
          {navButton(6)}
          <div className="user">
            <span className="avatar">{who.name.slice(0, 2).toUpperCase()}</span>
            <div className="identity-name">
              {who.name}
              <small>Superadministrador</small>
            </div>
            <button
              className="end icon"
              onClick={logout}
              aria-label="Cerrar sesión"
            >
              <LogOut size={18} />
            </button>
          </div>
        </nav>
      </aside>
      <main>
        <header>
          <button
            className="mobile icon"
            aria-label="Abrir menú"
            onClick={() => menu(true)}
          >
            <Menu />
          </button>
          <span className="mobile smallbrand">Filà</span>
          <div className="crumb row">
            <span className="desktop">
              Plataforma <ChevronRight size={15} />
            </span>
            {pages[page][0]}
          </div>
          <div className="spacer" />
          <ThemeButton />
          <span className="demo">
            <Database size={14} />{" "}
            {data ? (data.local ? "Producción" : "Demo local") : "Filà"}
          </span>
          <button
            className="icon"
            aria-label="Actualizar panel"
            disabled={busy}
            onClick={() => {
              success("");
              refresh();
            }}
          >
            <RefreshCw size={17} />
          </button>
        </header>
        <div className="content">
          <div className="line title">
            <h1>{page === 0 ? "Gestión de cábilas" : pages[page][0]}</h1>
            {page === 0 && (
              <button className="primary" onClick={() => dialog("create")}>
                <Plus size={18} />
                Nueva cábila
              </button>
            )}
            {page === 2 && (
              <button className="primary" onClick={() => dialog("publish")}>
                <Plus size={18} />
                Nuevo aviso
              </button>
            )}
            {page === 3 && data?.backupEnabled && (
              <button className="primary" onClick={() => dialog("backup")}>
                <Plus size={18} />
                {tr("Crear copia de SQLite")}
              </button>
            )}
          </div>
          {!modal && notices}
          {!data && !err && <div className="hint">Cargando la plataforma…</div>}
          {data && page === 0 && (
            <div className="stack">
              <div className="p-metrics">
                <section className="hero p-hero">
                  <Scene />
                  <div className="hero-copy">
                    <div className="row">
                      <Building2 size={18} />
                      Cábilas activas
                    </div>
                    <strong>
                      {count} <span>de {orgs.length}</span>
                    </strong>
                    <small>
                      {orgs.length - count
                        ? orgs.length -
                          count +
                          (orgs.length - count === 1
                            ? " suspendida"
                            : " suspendidas")
                        : "Todas operativas"}
                    </small>
                  </div>
                </section>
                <div className="card p-metric">
                  <div className="row">
                    <Users size={18} />
                    Socios
                  </div>
                  <strong>{number(data.members)}</strong>
                  <small>{number(data.fees)} cuotas · temporadas activas</small>
                </div>
                <div className="card p-metric">
                  <div className="row">
                    <BookOpenCheck size={18} />
                    Cuotas al día
                  </div>
                  <strong>{rate} %</strong>
                  <progress
                    max={Math.max(1, data.fees)}
                    value={data.settled}
                    aria-label="Cuotas al día"
                  />
                  <small>
                    {number(data.settled)} de {number(data.fees)} cuotas
                  </small>
                </div>
              </div>
              <section className="card p-list">
                <div className="line p-filter">
                  <SearchBox
                    placeholder="Buscar cábila"
                    value={search}
                    set={filter}
                  />
                  <select
                    aria-label="Filtrar cábilas"
                    value={status}
                    onChange={(e) => pick(e.target.value)}
                  >
                    <option value="all">Todas ({orgs.length})</option>
                    <option value="active">Activas</option>
                    <option value="paused">Suspendidas</option>
                    {!data.local && <option value="demo">Demostración</option>}
                  </select>
                </div>
                <div className="p-row p-head">
                  <span>Cábila</span>
                  <span>Estado</span>
                  <span>Módulos</span>
                  <span>Gestión</span>
                </div>
                {results.map((t) => (
                  <div className="p-row" key={t.org}>
                    {unit(t)}
                    <State o={t} />
                    <span className="p-count">
                      {6 -
                        t.disabled.filter((k) => k !== "tpv" && k !== "debit")
                          .length}{" "}
                      de 6
                    </span>
                    <div className="row p-controls">
                      {t.paused ? (
                        <button
                          className="link"
                          onClick={() => dialog("state", t.org)}
                        >
                          <PlayCircle size={16} />
                          Reactivar
                        </button>
                      ) : t.managed ? (
                        <button
                          className="link"
                          onClick={() => (location.href = "/?cabila=" + t.org)}
                        >
                          Entrar
                          <ArrowUpRight size={16} />
                        </button>
                      ) : (
                        <button className="link" onClick={() => go(1)}>
                          Soporte
                          <LifeBuoy size={16} />
                        </button>
                      )}
                      <LanguageButton
                        compact
                        org={t.org}
                        label={t.label}
                        disabled={busy}
                      />
                      <button
                        className="icon"
                        title={"Configurar " + t.label}
                        aria-label={"Configurar " + t.label}
                        onClick={() => dialog("settings", t.org)}
                      >
                        <Settings2 size={18} />
                      </button>
                      {!t.paused && (
                        <button
                          className="icon"
                          title={"Suspender " + t.label}
                          aria-label={"Suspender " + t.label}
                          onClick={() => dialog("state", t.org)}
                        >
                          <PauseCircle size={18} />
                        </button>
                      )}
                    </div>
                  </div>
                ))}
                {!results.length && (
                  <p className="empty">
                    Ninguna cábila coincide con la búsqueda.
                  </p>
                )}
              </section>
              <div className="p-foot">
                <ShieldCheck size={16} />
                Totales de la instalación sin datos personales. Los socios se
                cuentan por cábila.
              </div>
            </div>
          )}
          {data && page === 1 && (
            <div className="stack">
              <p className="hint">
                Solicita acceso al diagnóstico de una cábila con administración
                propia. Su equipo debe autorizar cada solicitud. La consulta
                dura hasta 30 minutos y queda registrada.
              </p>
              {live.length === 0 && (
                <div className="card p-empty">
                  <LifeBuoy size={32} />
                  <h2>Sin cábilas delegadas</h2>
                  <p className="hint">
                    Para ceder la gestión, entra en una cábila e invita a su
                    administrador desde Equipo y roles. Cuando acepte, podrás
                    solicitarle soporte aquí.
                  </p>
                  <button className="link" onClick={() => go(0)}>
                    Ver cábilas <ChevronRight size={15} />
                  </button>
                </div>
              )}
              {live.map((t) => (
                <section key={t.org} className="card padding stack">
                  {unit(t)}
                  {t.support ? (
                    <>
                      <p>{t.support.reason}</p>
                      <small>
                        {t.support.approved
                          ? t.support.operations
                            ? "Autorizado con estado de servicios"
                            : "Autorizado · Solo diagnóstico básico"
                          : "Pendiente de aprobación"}{" "}
                        · Hasta {date(t.support.until_at)}
                      </small>
                      <div className="row">
                        {!!t.support.approved && (
                          <button
                            className="primary"
                            disabled={busy}
                            onClick={() => inspect(t)}
                          >
                            Diagnóstico
                          </button>
                        )}
                        <button
                          className="secondary"
                          onClick={() => dialog("close", t.org)}
                        >
                          Cerrar solicitud
                        </button>
                      </div>
                    </>
                  ) : (
                    <button
                      className="secondary"
                      onClick={() => dialog("support", t.org)}
                    >
                      Solicitar acceso
                    </button>
                  )}
                </section>
              ))}
            </div>
          )}
          {data && page === 2 && (
            <div className="stack">
              <p className="hint">
                Los comunicados se muestran dentro de Filà al abrir o actualizar
                la cábila.
              </p>
              {!data.messages.length && (
                <section className="card p-empty">
                  <Megaphone size={31} />
                  <h2>No hay comunicados activos</h2>
                  <button className="link" onClick={() => dialog("publish")}>
                    Crear el primero <ArrowUpRight size={16} />
                  </button>
                </section>
              )}
              {data.messages.map(([key, org, title, body, expires]) => (
                <section className="card padding stack" key={key}>
                  <div className="line">
                    <h2>{title}</h2>
                    <button
                      className="link"
                      onClick={() => dialog("withdraw", "", key)}
                    >
                      Retirar
                    </button>
                  </div>
                  <p className="p-body">{body}</p>
                  <small>
                    {label(org)} · Hasta {date(expires)}
                  </small>
                </section>
              ))}
            </div>
          )}
          {data && page === 3 && (
            <div className="stack">
              {data.serviceBackup && (
                <ServiceBackup
                  report={data.serviceBackup}
                  engine={data.engine}
                  instance={data.instance}
                  date={date}
                />
              )}
              {(data.backupEnabled || !data.serviceBackup) && (
                <section className="card padding stack">
                  <h2 className="row">
                    <LockKeyhole size={19} />
                    {tr("Copias cifradas de SQLite")}
                  </h2>
                  {data.backupEnabled ? (
                    <>
                      <p className="hint">
                        La copia abarca todas las cábilas, cuentas y
                        movimientos. Conserva la clave de esta instalación por
                        separado. Las restauraciones generan un archivo SQLite
                        nuevo.
                      </p>
                      <code className="p-path">copias/{data.instance}/</code>
                      {!data.backups.length && (
                        <div className="p-empty">
                          <Archive size={34} />
                          <h2>Aún no hay copias en esta instalación</h2>
                        </div>
                      )}
                      {data.backups.map((b) => (
                        <div className="p-backup" key={b.id}>
                          <div>
                            <strong>{date(b.instant)}</strong>
                            <small>
                              {b.id.slice(0, 8)} ·{" "}
                              {number(Math.ceil(b.size / 1024))} KiB
                            </small>
                          </div>
                          <div className="row">
                            <button
                              disabled={busy}
                              className="link"
                              onClick={() =>
                                save(
                                  { action: "verify", id: b.id },
                                  "Copia verificada. Integridad y relaciones correctas.",
                                  panel + "/backup",
                                )
                              }
                            >
                              Verificar
                            </button>
                            <button
                              disabled={busy}
                              className="secondary"
                              onClick={() => dialog("restore", "", b.id)}
                            >
                              Restaurar
                            </button>
                          </div>
                        </div>
                      ))}
                    </>
                  ) : (
                    <p>
                      Esta herramienta requiere la instalación local con SQLite.
                    </p>
                  )}
                </section>
              )}
            </div>
          )}
          {data && page === 4 && (
            <div className="stack">
              <section className="card padding stack">
                <h2>Servidor local</h2>
                <div className="line">
                  <span>API y base de datos</span>
                  <span className="p-state">
                    <i />
                    {data.engine} en línea
                  </span>
                </div>
                <div className="line">
                  <span>En servicio desde</span>
                  <strong>{date(data.started)}</strong>
                </div>
                <div className="line">
                  <span>Sincronización remota</span>
                  <span className="pill">Sin configurar</span>
                </div>
                <div className="line">
                  <span>Proveedores de cobro</span>
                  <span className="pill">
                    {data.local
                      ? "TPV de cuotas por cábila"
                      : "Simulación local"}
                  </span>
                </div>
                <div className="line">
                  <span>Artículos de temporada</span>
                  <strong>{number(data.items)}</strong>
                </div>
                <div className="line">
                  <span>Ventas de temporada</span>
                  <strong>{number(data.sales)}</strong>
                </div>
              </section>
              {data.tasks && <ServerTasks snapshot={data.tasks} />}
              <WalletStatus />
              <section className="card padding stack">
                <h2>Actualización de sesiones locales</h2>
                <p className="hint">
                  Cada sesión confirma la versión recibida de la temporada
                  actual. Si hay cambios posteriores, aparecerá como pendiente
                  hasta que vuelva a cargar los datos.
                </p>
                {!data.sync.length && (
                  <span className="hint">
                    Ninguna sesión activa ha confirmado datos.
                  </span>
                )}
                {data.sync.map(([key, n, pending, last]) => (
                  <div key={key} className="line">
                    <div>
                      <strong>{label(key)}</strong>
                      <small>Última confirmación · {date(last)}</small>
                    </div>
                    <span className={"p-state" + (pending ? " paused" : "")}>
                      {pending
                        ? pending + " de " + n + " pendientes"
                        : n + " al día"}
                    </span>
                  </div>
                ))}
              </section>
              <section className="card padding stack">
                <h2>Respuestas con error</h2>
                <p className="hint">
                  Recuento de la API desde el último inicio. Incluye
                  validaciones y accesos denegados.
                </p>
                {!Object.keys(data.errors).length && (
                  <div className="row">
                    <CheckCircle2 size={19} />
                    Sin errores registrados
                  </div>
                )}
                {Object.entries(data.errors).map(([key, [n, t]]) => (
                  <div className="line" key={key}>
                    <b>HTTP {key}</b>
                    <span>{number(n)} en total</span>
                    <small>Último · {when(t)}</small>
                  </div>
                ))}
              </section>
              <section className="card padding stack">
                <h2>Última actividad por cábila</h2>
                {orgs.map((t) => (
                  <div className="line" key={t.org}>
                    {unit(t)}
                    <small>{t.last ? date(t.last) : "Sin actividad"}</small>
                  </div>
                ))}
              </section>
            </div>
          )}
          {data && page === 5 && (
            <section className="card padding stack">
              <h2>Últimas operaciones de plataforma</h2>
              {!data.events.length && (
                <p className="hint">
                  Las altas, cambios y consultas de soporte aparecerán aquí.
                </p>
              )}
              {data.events.map(([key, event, ts], i) => (
                <div className="line p-log" key={i}>
                  <div>
                    <strong>{label(key)}</strong>
                    <small>{event}</small>
                  </div>
                  <small>{date(ts)}</small>
                </div>
              ))}
            </section>
          )}
          {page === 6 && <Profile who={who} />}
        </div>
      </main>
      {modal && data && (
        <Modal close={() => dialog()} title={titles[modal] || "Configurar"}>
          {notices}
          {modal === "settings" && o ? (
            <EditSettings
              local={data.local}
              item={o}
              busy={busy}
              submit={(body) => save(body, "Configuración guardada.")}
            />
          ) : modal === "inspect" && report ? (
            <div className="stack">
              <strong>{o?.label}</strong>
              <p>
                Periodo de cobro · {report.starts} a {report.ends}
              </p>
              <p>
                Métodos configurados · {report.methods.split(",").join(", ")}
              </p>
              <p>
                {report.accounts} cuentas · {report.pending} invitaciones
                pendientes · {report.empty} productos agotados
              </p>
              <p className="hint">
                Consulta registrada. Temporada activa · Autorización hasta{" "}
                {date(report.until_at)}.
              </p>
              {report.operations ? (
                <>
                  <h2>Estado de servicios</h2>
                  <ServiceStatus snapshot={report.operations} />
                </>
              ) : (
                <p className="hint">
                  La administración ha autorizado solo el diagnóstico básico.
                </p>
              )}
              {o && (
                <button
                  className="secondary"
                  disabled={busy}
                  onClick={() => inspect(o)}
                >
                  <RefreshCw size={16} />
                  Actualizar diagnóstico
                </button>
              )}
            </div>
          ) : (
            <form onSubmit={submit}>
              {modal === "create" && (
                <>
                  <label>
                    Nombre
                    <input
                      name="label"
                      required
                      minLength={2}
                      maxLength={90}
                      placeholder="Cábila La Estrella"
                    />
                  </label>
                  <label>
                    Identificador
                    <input
                      name="org"
                      pattern="[a-z0-9\-]{3,40}"
                      required
                      title="De 3 a 40 letras minúsculas, cifras o guiones"
                      placeholder="la-estrella"
                    />
                  </label>
                  <div className="fields">
                    <label>
                      Inicio de cobros
                      <input
                        type="date"
                        name="starts"
                        required
                        defaultValue={data.year - 1 + "-09-01"}
                      />
                    </label>
                    <label>
                      Fin de cobros
                      <input
                        type="date"
                        name="ends"
                        required
                        defaultValue={data.year + "-08-31"}
                      />
                    </label>
                  </div>
                  {!data.local && (
                    <label className="check">
                      <input type="checkbox" name="sample" />
                      Crear como demostración con 45 socios ficticios
                    </label>
                  )}
                  <p className="hint">
                    Tendrás acceso directo hasta que una cuenta local asuma la
                    administración.
                  </p>
                </>
              )}
              {modal === "publish" && (
                <>
                  <label>
                    Destinatarios
                    <select name="org">
                      <option value="">Todas las cábilas</option>
                      {orgs.map((t) => (
                        <option key={t.org} value={t.org}>
                          {t.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Título
                    <input name="title" minLength={2} maxLength={90} required />
                  </label>
                  <label>
                    Mensaje
                    <textarea
                      name="body"
                      minLength={2}
                      maxLength={600}
                      rows={4}
                      required
                    />
                  </label>
                  <label>
                    Días de publicación
                    <input
                      name="days"
                      type="number"
                      defaultValue={7}
                      min={1}
                      max={90}
                      required
                    />
                  </label>
                </>
              )}
              {modal === "state" && o && (
                <>
                  {unit(o)}
                  <p className="hint">
                    {o.paused
                      ? "El equipo recuperará el acceso con sus permisos anteriores."
                      : "Se bloquearán los accesos y se cancelarán los turnos con PIN, el soporte y las invitaciones pendientes. Se conservarán los socios y movimientos."}
                  </p>
                  <label>
                    Motivo para el registro
                    <input
                      name="reason"
                      minLength={4}
                      maxLength={180}
                      required
                    />
                  </label>
                </>
              )}
              {modal === "support" && o && (
                <>
                  {unit(o)}
                  <label>
                    Motivo
                    <textarea
                      rows={3}
                      name="reason"
                      minLength={6}
                      maxLength={180}
                      required
                    />
                  </label>
                  <p className="hint">
                    La administración de esta cábila tendrá 24 horas para
                    autorizar el diagnóstico desde Equipo y roles. Podrá
                    compartir también los recuentos del estado de servicios.
                  </p>
                </>
              )}
              {modal === "close" && (
                <p>
                  Se cerrará la solicitud de {o?.label}. Para volver a consultar
                  el diagnóstico hará falta una nueva autorización.
                </p>
              )}
              {modal === "withdraw" && (
                <p>
                  El aviso dejará de mostrarse al actualizar la página de la
                  cábila.
                </p>
              )}
              {modal === "backup" && (
                <p>
                  Se guardará una copia cifrada en el directorio de datos de
                  este equipo. Tamaño máximo de la base de datos para esta
                  operación · 128 MiB.
                </p>
              )}
              {modal === "restore" && (
                <>
                  <p>
                    Se verificará la copia {id.slice(0, 8)} y se creará un
                    archivo independiente. Se retirarán las sesiones,
                    invitaciones, códigos de recuperación y autorizaciones de
                    soporte del archivo recuperado.
                  </p>
                  <label>
                    Contraseña de superadministración
                    <input
                      type="password"
                      autoComplete="current-password"
                      name="password"
                      required
                    />
                  </label>
                </>
              )}
              <button
                disabled={busy}
                className={
                  "primary" +
                  ((modal === "state" && !o?.paused) || modal === "withdraw"
                    ? " p-danger"
                    : "")
                }
              >
                {busy ? "Procesando…" : actions[modal]}
              </button>
            </form>
          )}
        </Modal>
      )}
    </div>
  );
}
