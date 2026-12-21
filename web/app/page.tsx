"use client";
import { translator, LanguageScope, PublicLanguage } from "./language";
import { PersonalCases } from "./privacy-cases";
import { navigate } from "./motion";
import { Showcase } from "./showcase";
import { ShiftsPanel } from "./shifts";
import { FinancePanel } from "./finance";
import { MessagesPanel, InboxWatcher } from "./messages";
import { OfflinePanel } from "./offline";
import { VisitorsPanel } from "./visitors";
import { useState, useEffect, useRef } from "react";
import {
  Ticket,
  CalendarClock,
  ChartNoAxesCombined,
  Mail,
  WifiOff,
  LayoutDashboard,
  Users,
  ArrowLeftRight,
  Package,
  Settings,
  ScanLine,
  WalletCards,
  Menu,
  X,
  ChevronDown,
  CalendarDays,
  Plus,
  ArrowRight,
  ArrowUpRight,
  Check,
  FlaskConical,
  RefreshCw,
  CircleAlert,
  ContactRound,
  Coins,
  ChevronRight,
  UserRoundPlus,
  ShieldCheck,
  Building2,
  UserRoundCog,
  LogOut,
  LockKeyhole,
  Contact,
  Landmark,
  Warehouse,
  ChefHat,
  ReceiptText,
  Smartphone,
} from "lucide-react";
import { CheckoutDialog, Orders } from "./checkout";
import type { Checkout } from "./billing-model";
import {
  api,
  Member,
  Data,
  Index,
  Item,
  money,
  state,
  states,
  number,
  sum,
  code,
  labelYear,
} from "./model";
import {
  Emblem,
  History,
  SearchBox,
  Avatar,
  Select,
  Modal,
  matches,
} from "./common";
import { Scene } from "./scene";
import { Enrol, Payment, Product, Wallet, Items, Save } from "./forms";

import {
  Config,
  AppIdentity,
  ThemeButton,
  identity,
  logoUrl,
} from "./branding";
import {
  Gate,
  Profile,
  Team,
  Entrance,
  logout,
  roleName,
  syncTabs,
} from "./access";
import { Families } from "./families";
import { Calendar } from "./calendar";
import { Platform, screenTitle } from "./platform";
import { Billing } from "./billing";
import type { BillResult } from "./billing-model";
import { PointTools } from "./points";
import { InventoryPanel } from "./inventory";
import { Terminal, Counter, Kitchen } from "./pos";
import { Mandates } from "./mandates";
import { MinorPolicy, FamilyAccess } from "./supervision";
const screens = [
  ["Resumen", LayoutDashboard],
  ["Socios y cuotas", Users],
  ["Movimientos", ArrowLeftRight],
  ["Productos", Package],
  ["Configuración", Settings],
  ["Mi carnet", WalletCards],
  ["Terminal de barra", ScanLine],
  ["Equipo y roles", ShieldCheck],
  ["Mi cuenta", UserRoundCog],
  ["Plataforma", Building2],
  ["Control de acceso", Contact],
  ["Temporadas y eventos", CalendarDays],
  ["Cobros y banco", Landmark],
  ["Almacén y compras", Warehouse],
  ["Caja y tickets", ReceiptText],
  ["Cocina", ChefHat],
  ["Pedir desde el móvil", Smartphone],
  ["Invitados y entradas", Ticket],
  ["Turnos y fichajes", CalendarClock],
  ["Tesorería", ChartNoAxesCombined],
  ["Comunicaciones", Mail],
  ["Terminales y red", WifiOff],
] as const;
type Form = "payment" | "enrol" | "product" | null;
const blankItem: Item = {
  id: "",
  label: "",
  category: "Bebida",
  cost: 1,
  stock: 10,
};
export default function App() {
  return (
    <PublicLanguage>
      <Gate>
        <Workspace />
      </Gate>
    </PublicLanguage>
  );
}
function Workspace() {
  const [idx, setIdx] = useState<Index>(),
    [data, setData] = useState<Data>(),
    [org, setOrg] = useState(""),
    [year, setYear] = useState(0);
  const [selected, setScreen] = useState(-1),
    [form, setForm] = useState<Form>(null),
    [menu, setMenu] = useState(false);
  const [checkout, setCheckout] = useState<Checkout>();
  const [person, setPerson] = useState(1),
    [product, setProduct] = useState(blankItem);
  const [alert, setAlert] = useState(""),
    [busy, setBusy] = useState(false),
    [toast, setToast] = useState("");
  const [filter, setFilter] = useState(""),
    [search, setSearch] = useState(""),
    [max, setMax] = useState(25);
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    const update = () => setRefresh((n) => n + 1);
    window.addEventListener("fila-topup", update);
    return () => window.removeEventListener("fila-topup", update);
  }, []);
  const [familyId, selectFamily] = useState(0),
    [mode, filterPeople] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const url = (o: string, y: number) => "/api/demo/" + o + "/" + y;
  useEffect(() => {
    let stale = false;
    async function load() {
      try {
        const index = await api<Index>("/api/demo");
        if (
          !index.orgs.length ||
          (index.user.root &&
            !new URLSearchParams(location.search).has("cabila"))
        ) {
          if (!stale) {
            setIdx(index);
            setData(undefined);
          }
          return;
        }
        const requested =
          org || new URLSearchParams(location.search).get("cabila");
        const chosen =
          index.orgs.find((x) => x.org === requested) || index.orgs[0];
        if (chosen.org !== org) {
          if (!stale) {
            setOrg(chosen.org);
            setScreen(-1);
            setPerson(chosen.rights.member || 1);
          }
          return;
        }
        const yr = chosen.years.includes(year) ? year : chosen.active;
        const d = await api<Data>(url(org, yr));
        if (!stale) {
          setIdx(index);
          setData(d);
          setAlert("");
        }
      } catch {
        if (!stale)
          setAlert(
            "No se pudo cargar la cábila. Comprueba la conexión con el servidor.",
          );
      }
    }
    load();
    return () => {
      stale = true;
    };
  }, [year, org, refresh]);
  useEffect(() => {
    const plan = data?.shifts;
    if (!plan || busy) return;
    const t = Math.min(
      ...plan.duties
        .filter((d) => d.assignee === plan.me && !d.cancelled && !d.stopped)
        .flatMap((d) => [d.begins, d.ends])
        .filter((t) => t > plan.stamp),
    );
    if (!Number.isFinite(t)) return;
    const timer = setTimeout(
      () => setRefresh((x) => x + 1),
      Math.min(2147483000, Math.max(900, t * 1000 - Date.now() + 500)),
    );
    return () => clearTimeout(timer);
  }, [data, busy]);
  useEffect(() => {
    if (
      data &&
      idx &&
      data.season.yr === idx.orgs.find((x) => x.org === org)?.active &&
      org
    ) {
      api("/api/sync/" + org, { revision: data.revision }).catch(() => {});
    }
  }, [data, idx, org]);
  function message(s: string) {
    setToast(s);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setToast(""), 4000);
  }
  function go(n: number, f = "") {
    navigate(() => showSection(n, f));
  }
  function showSection(n: number, f = "") {
    setCheckout(undefined);
    selectFamily(0);
    filterPeople("");
    setScreen(n);
    setForm(null);
    setMenu(false);
    setFilter(f);
    setSearch("");
    setMax(25);
    setAlert("");
    window.scrollTo(0, 0);
  }
  function changeContext(o: string, y: number, screen = -1) {
    showSection(screen);
    setData(undefined);
    setPerson(idx?.orgs.find((x) => x.org === o)?.rights.member || 1);
    setOrg(o);
    setYear(y);
    setRefresh((r) => r + 1);
  }
  const tr = translator(idx?.orgs.find((x) => x.org === org));
  if (
    idx?.user.root &&
    (!idx.orgs.length || !new URLSearchParams(location.search).has("cabila"))
  )
    return <Platform who={idx.user} />;
  if (idx && !idx.orgs.length)
    return (
      <div className="content">
        <section className="card padding stack">
          <h2>
            {idx.family_pending
              ? tr("Acceso familiar")
              : idx.paused
                ? tr("Acceso suspendido")
                : tr("Sin cábilas asignadas")}
          </h2>
          <p>
            {idx.family_pending
              ? tr(
                  "Tu ficha necesita autorización familiar para entrar. Consulta con el titular de tu familia o con la cábila.",
                )
              : idx.paused
                ? tr("Contacta con la administración de tu cábila.")
                : tr("Abre un enlace de invitación para unirte a una cábila.")}
          </p>
          {!!idx.family_pending && (
            <button
              className="secondary"
              onClick={() => setRefresh((n) => n + 1)}
            >
              {tr("Actualizar")}
            </button>
          )}
          {!idx.user.terminal && <PersonalCases />}
          <button className="primary" onClick={logout}>
            {tr("Cerrar sesión")}
          </button>
        </section>
      </div>
    );
  if (!idx || !data)
    return (
      <main className="loading">
        <img src="/fila.svg" width={52} alt="Filà" />
        <h2>{alert || tr("Abriendo Filà…")}</h2>
        {alert && (
          <button className="primary" onClick={() => changeContext(org, year)}>
            {tr("Reintentar")}
          </button>
        )}
      </main>
    );
  const current = idx.orgs.find((x) => x.org === org)!;
  const { members, fees, entries, season, items } = data,
    yr = season.yr;
  const archived = yr !== current.active;
  const draft = yr > current.active;
  const who = idx.user,
    r = data.rights;
  const preview = !!current.showcase && current.showcase.role !== "admin";
  const pages = [
    r.admin,
    r.admin || r.cash,
    r.admin || r.cash,
    r.catalog || r.kitchen || r.guest,
    r.settings,
    r.wallet && members.some((m) => !!m.pass),
    r.bar,
    r.admin,
    !who.terminal && !preview,
    who.root,
    r.gate,
    !!data.club.events,
    r.admin,
    r.catalog,
    r.cash || r.admin || r.bar,
    r.kitchen || r.admin || r.bar,
    (r.wallet &&
      !!r.member &&
      members.some((m) => m.id === r.member && !!m.pass)) ||
      (r.guest && !!data.visitors?.visitors.length),
    !!data.visitors &&
      ((data.visitors.guest_enabled && (r.cash || r.guest || r.admin)) ||
        (r.admin && data.visitors.tickets.some((t) => !!t.held)) ||
        (r.admin &&
          data.visitors.admissions?.orders.some(
            (o) => o.status === "review" || o.status === "open",
          )) ||
        (data.visitors.entry_enabled &&
          (r.wallet || r.guest || r.cash || r.admin))),
    !!data.shifts,
    !!data.finance,
    !!data.messages,
    !!data.offline,
  ];
  const defaultScreen =
    pages[21] && new URLSearchParams(location.search).get("pendientes") === "1"
      ? 21
      : pages[20] && new URLSearchParams(location.search).has("avisos")
        ? 20
        : pages[16] && new URLSearchParams(location.search).has("mesa")
          ? 16
          : r.kitchen && !r.admin
            ? 15
            : r.admin
              ? 0
              : r.bar
                ? 6
                : r.cash
                  ? 1
                  : pages[5]
                    ? 5
                    : r.gate
                      ? 10
                      : r.guest && pages[17]
                        ? 17
                        : pages[3]
                          ? 3
                          : pages[11]
                            ? 11
                            : preview
                              ? 20
                              : 8;
  const screen = pages[selected] ? selected : defaultScreen;
  const member =
    members.find((m) => m.id === person && (screen !== 5 || m.pass)) ||
    members.find((m) => m.id === r.member) ||
    members.find((m) => !!m.pass) ||
    members[0];
  const fee = fees.find((f) => f.household === member?.household);
  const sepaMember =
    r.wallet &&
    !who.terminal &&
    r.debit &&
    data.billing.terminal?.sepa_active &&
    season.methods.split(",").includes("Domiciliación")
      ? r.member
      : 0;
  const selfMethods = [
    ...(season.methods.split(",").includes("TPV") ? ["TPV"] : []),
    ...(sepaMember ? ["SEPA"] : []),
  ];
  const allowPayment =
    r.cash ||
    !!(
      r.wallet &&
      member?.id === r.member &&
      !member?.minor &&
      member.enabled &&
      selfMethods.length > 0
    );
  const title = who.root
    ? tr("Superadministrador")
    : r.roles.map(roleName).map(tr).join(" · ");
  const quote = (f: { household: number }) =>
    data.billing.quotes.find((q) => q.household === f.household)!;
  const payable = (f: { household: number }) =>
    quote(f)?.left > 0 && !quote(f).blocked;
  const pending = fees.find(
    (f) =>
      state(f) !== 0 &&
      payable(f) &&
      members.some((m) => m.id === f.household && m.enabled),
  );
  const hasPending = !!pending;
  async function lock() {
    try {
      await api("/api/auth/account", { action: "lock", org });
      syncTabs();
      location.reload();
    } catch (e) {
      setAlert((e as Error).message);
    }
  }

  const family = (m: Member) =>
    members.filter((x) => x.household === m.household);
  const pay = (m?: Member) => {
    setPerson(m?.id || pending?.household || 1);
    setAlert("");
    setForm("payment");
  };
  const card = (m: Member, source?: HTMLElement | null) => {
    if (!m.pass || !pages[5]) return;
    navigate(() => {
      setPerson(m.id);
      showSection(5);
    }, source);
  };
  const edit = (i: Item) => {
    setProduct(i);
    setAlert("");
    setForm("product");
  };
  const save: Save = async (body, msg) => {
    if (busy || archived) return false;
    setBusy(true);
    setAlert("");
    try {
      const receipt = await api<{
        pending?: boolean;
        grant?: number;
        repeated?: boolean;
        ticket?: number;
        checkout?: Checkout;
      }>(url(org, yr), body);
      setForm(null);
      setCheckout(receipt.checkout);
      try {
        const [d, i] = await Promise.all([
          api<Data>(url(org, yr)),
          api<Index>("/api/demo"),
        ]);
        setData(d);
        setIdx(i);
        if (!receipt.checkout)
          message(
            receipt?.ticket
              ? "Ticket #" + receipt.ticket + " · " + msg
              : receipt?.repeated
                ? "Operación ya registrada"
                : receipt?.pending
                  ? "Recibo pendiente de confirmación"
                  : receipt?.grant
                    ? "Cuota completada · +" + receipt.grant + " puntos"
                    : msg,
          );
      } catch {
        setData(undefined);
        setAlert("Guardado. Vuelve a cargar los datos para ver el cambio.");
      }
      return true;
    } catch (e) {
      setAlert((e as Error).message);
      return false;
    } finally {
      setBusy(false);
    }
  };
  async function operate(module: string, change: object): Promise<BillResult> {
    if (busy) throw Error("Hay una operación en curso.");
    setBusy(true);
    try {
      const result = await api<BillResult>(
        "/api/" + module + "/" + org + "/" + yr,
        {
          revision: data!.revision,
          change,
        },
      );
      if (
        module === "wallet" &&
        "action" in change &&
        (change.action === "preview_transfer" ||
          change.action === "find_transfer")
      )
        return result;
      if (
        module === "mandates" &&
        "action" in change &&
        (change.action === "download" ||
          (change.action === "deliver" && !("proof" in change)))
      )
        return result;
      if (
        module === "messages" &&
        "action" in change &&
        (change.action === "preview_reminders" ||
          change.action === "preview_campaign")
      )
        return result;
      if (
        module === "billing" &&
        "action" in change &&
        (change.action === "estimate" ||
          (change.action === "bank_xml" && !("approval" in change)))
      )
        return result;
      try {
        setData(await api<Data>(url(org, yr)));
        if (
          module === "billing" &&
          "action" in change &&
          change.action === "live_terminal"
        )
          setIdx(await api<Index>("/api/demo"));
      } catch {
        setData(undefined);
        setAlert("Guardado. Actualiza para ver los cambios.");
      }
      return result;
    } finally {
      setBusy(false);
    }
  }
  const clubProps = {
    data,
    org: current,
    busy,
    submit: async (change: object, msg: string, target?: number) => {
      if (busy) throw Error("Espera a que termine el cambio anterior.");
      setBusy(true);
      try {
        await api("/api/club/" + org + "/" + yr, {
          revision: data!.revision,
          change,
        });
        const y = target || yr;
        try {
          const [d, i] = await Promise.all([
            api<Data>(url(org, y)),
            api<Index>("/api/demo"),
          ]);
          if (y !== yr) setYear(y);
          setData(d);
          setIdx(i);
          message(msg);
        } catch {
          setData(undefined);
          setAlert("Guardado. Actualiza para ver los cambios.");
        }
      } finally {
        setBusy(false);
      }
    },
  };
  const sumPaid = sum(fees, "paid"),
    due = sum(fees, "due"),
    pc = due ? Math.round((100 * sumPaid) / due) : 0;
  const counts = states.map(
    (_, i) => fees.filter((f) => state(f) === i).length,
  );
  const a = (counts[0] / Math.max(1, fees.length)) * 100,
    b = a + (counts[1] / Math.max(1, fees.length)) * 100;
  const list = members.filter(
    (m) =>
      matches(m, search) &&
      (!mode ||
        (mode === "family" && family(m).length > 1) ||
        (mode === "child" && !!m.minor) ||
        (mode === "off" && !m.enabled)) &&
      (!filter ||
        state(fees.find((f) => f.household === m.household)!) ===
          Number(filter)),
  );
  const notice = alert && (
    <div role="alert" className="error">
      <CircleAlert size={18} />
      {alert}
      <button aria-label={tr("Cerrar aviso")} onClick={() => setAlert("")}>
        <X size={16} />
      </button>
    </div>
  );
  const controls = { save, busy, archived };
  const group = (n: number) => {
    if (!pages[n]) return null;
    const [original, Icon] = screens[n];
    const label = screenTitle(
      tr,
      r,
      n,
      n === 11 && !r.admin ? "Eventos" : original,
    );
    return (
      <button
        key={n}
        className={screen === n ? "active" : ""}
        aria-current={screen === n ? "page" : undefined}
        onClick={() => {
          if (n === 9) location.href = "/";
          else go(n);
        }}
      >
        {screen === n && <span className="nav-indicator" aria-hidden />}
        <Icon size={19} />
        {label}
        {n === 6 && <ArrowUpRight className="end" size={16} />}
      </button>
    );
  };
  return (
    <LanguageScope org={current}>
      <div
        className="app kit-surface"
        style={identity(current.accent)}
        data-font={current.kit.font}
        data-bg={current.kit.backdrop}
      >
        <AppIdentity org={current} />
        {menu && (
          <button
            aria-label={tr("Cerrar menú")}
            className="veil"
            onClick={() => setMenu(false)}
          />
        )}
        <aside className={menu ? "shown" : ""}>
          <div className="brand">
            <img
              src={logoUrl(current) || "/fila.svg"}
              width={39}
              height={42}
              alt=""
            />
            Filà
            <button
              className="mobile end icon"
              aria-label={tr("Cerrar menú")}
              onClick={() => setMenu(false)}
            >
              <X />
            </button>
          </div>
          <div className="org">
            <Emblem type={current.emblem} src={logoUrl(current, 64)} />
            <div>
              <small>{tr("Cábila")}</small>
              <strong>{current.label}</strong>
            </div>
            <ChevronDown size={16} />
            <select
              aria-label={tr("Cambiar cábila")}
              disabled={busy}
              value={org}
              onChange={(e) => changeContext(e.target.value, 0)}
            >
              {idx.orgs.map((o) => (
                <option key={o.org} value={o.org}>
                  {o.label}
                </option>
              ))}
            </select>
          </div>
          <nav>
            {(pages[0] || pages[1] || pages[3] || pages[7]) && (
              <small>{tr("Gestión")}</small>
            )}
            {[0, 1, 12, 11, 2, 3, 13, 18, 19, 20, 21, 7, 9].map(group)}
            {(pages[5] || pages[6] || pages[10] || pages[14] || pages[15]) && (
              <small>{tr("Operaciones")}</small>
            )}
            {[5, 16, 6, 14, 15, 10, 17].map(group)}
          </nav>
          <nav className="bottom">
            {group(4)}
            {group(8)}
            {!preview && (r.cash || r.bar) && (
              <button onClick={lock}>
                <LockKeyhole size={17} />
                {tr("Cambiar turno")}
              </button>
            )}
            <div className="user">
              <span className="avatar">
                {who.name.slice(0, 2).toUpperCase()}
              </span>
              <div className="identity-name">
                {who.name}
                <small>{title}</small>
              </div>
              <button
                title={tr("Cerrar sesión")}
                className="icon end"
                aria-label={tr("Cerrar sesión")}
                onClick={logout}
              >
                <LogOut size={18} />
              </button>
            </div>
          </nav>
        </aside>
        <main>
          <header>
            <button
              className="icon mobile"
              aria-label={tr("Abrir menú")}
              onClick={() => setMenu(true)}
            >
              <Menu />
            </button>
            <span className="mobile smallbrand" title={current.label}>
              {current.revision ? (
                <img
                  alt={current.label}
                  src={logoUrl(current, 64)}
                  width={32}
                  height={32}
                />
              ) : (
                "Filà"
              )}
            </span>
            <div className="crumb">
              <span className="desktop">
                {current.label}
                <ChevronRight size={15} />
              </span>
              {screenTitle(tr, r, screen, screens[screen][0])}
            </div>
            <div className="spacer" />
            <ThemeButton />
            <span className="demo">
              {idx.local ? (
                <ShieldCheck size={15} />
              ) : (
                <FlaskConical size={15} />
              )}
              {idx.local ? tr("Producción") : tr("Demo local")}
            </span>
            <div className="year">
              <CalendarDays size={17} />
              <Select
                label={tr("Temporada")}
                value={yr}
                onChange={(y) => {
                  if (!busy)
                    changeContext(
                      org,
                      +y,
                      screen === 11 || +y > current.active ? 11 : -1,
                    );
                }}
              >
                {current.years.map((y) => (
                  <option key={y} value={y}>
                    {labelYear(y)}
                    {y > current.active ? tr(" · Borrador") : ""}
                  </option>
                ))}
              </Select>
            </div>
            <button
              title={tr("Actualizar datos")}
              aria-label={tr("Actualizar datos")}
              className="icon desktop"
              disabled={busy}
              onClick={() => setRefresh((r) => r + 1)}
            >
              <RefreshCw size={17} />
            </button>
          </header>
          <div className="content" key={org + yr}>
            {!idx.local && current.showcase && (
              <Showcase org={current} busy={busy} />
            )}
            <div className="title line" key={screen}>
              <h1>
                {screenTitle(
                  tr,
                  r,
                  screen,
                  screen === 0
                    ? "Resumen general"
                    : screen === 11 && !r.admin
                      ? "Eventos"
                      : screens[screen][0],
                )}
              </h1>
              {!archived && screen === 0 && r.cash && hasPending && (
                <button className="primary" onClick={() => pay()}>
                  <Plus size={19} />
                  {tr("Registrar cobro")}
                </button>
              )}
              {!archived && r.enrol && data.club.manual && screen === 1 && (
                <button className="primary" onClick={() => setForm("enrol")}>
                  <UserRoundPlus size={18} />
                  {tr("Alta de socio")}
                </button>
              )}
              {!archived && r.catalog && screen === 3 && (
                <button className="primary" onClick={() => edit(blankItem)}>
                  <Plus size={18} />
                  {tr("Producto")}
                </button>
              )}
            </div>
            {archived && ![7, 8, 9].includes(screen) && (
              <p className="archived">
                {draft
                  ? tr(
                      "Temporada en preparación · Solo se puede editar el calendario",
                    )
                  : tr("Temporada cerrada · Consulta del histórico")}
              </p>
            )}
            {screen === defaultScreen &&
              current.kit.welcome &&
              !who.terminal &&
              !archived && (
                <p className="kit-greeting">{current.kit.welcome}</p>
              )}
            {!form && notice}
            {!archived &&
              [0, 1, 5, 12].includes(screen) &&
              Boolean(data.billing.orders?.length) && (
                <Orders
                  orders={data.billing.orders ?? []}
                  busy={busy}
                  resume={save}
                  refresh={() => setRefresh((r) => r + 1)}
                />
              )}
            {screen === 1 &&
              r.cash &&
              !archived &&
              members.length > 0 &&
              data.purse?.rules.reload !== "off" && (
                <PointTools
                  counter
                  data={data}
                  member={members[0]}
                  org={org}
                  submit={operate}
                  busy={busy}
                  archived={archived}
                />
              )}
            {data.supportPending && r.admin && screen !== 7 && (
              <div className="broadcast line">
                <span>{tr("Hay una solicitud de soporte pendiente.")}</span>
                <button className="link" onClick={() => go(7)}>
                  {tr("Revisar")}
                </button>
              </div>
            )}
            {!!data.messages && !archived && (
              <InboxWatcher
                org={org}
                data={data}
                current={screen === 20}
                open={() => go(20)}
                update={(inbox) =>
                  setData((d) =>
                    d && d.messages
                      ? { ...d, messages: { ...d.messages, inbox } }
                      : d,
                  )
                }
              />
            )}
            {data.notices.map((n) => (
              <div key={n.id} className="broadcast">
                <strong>{n.title}</strong>
                <p>{n.body}</p>
              </div>
            ))}
            {screen === 0 && (
              <>
                <div className="panels">
                  <section className="hero">
                    <Scene />
                    <div className="hero-copy">
                      <div className="eyeline">
                        <Coins size={18} /> {tr("Recaudado en cuotas")}
                      </div>
                      <div className="total">{money(sumPaid)}</div>
                      <p>
                        {tr("de")} {money(due)} {tr("previstos")}
                      </p>
                      <div className="track">
                        <div style={{ width: pc + "%" }} />
                      </div>
                      <div className="progressLabel">
                        <b>
                          {pc} {tr("% cobrado")}
                        </b>
                        <span>
                          {money(due - sumPaid)} {tr("pendientes")}
                        </span>
                      </div>
                    </div>
                  </section>
                  <section className="card distribution">
                    <h2>{tr("Estado de las cuotas")}</h2>
                    <div className="stats">
                      <div
                        className="ring"
                        style={{
                          background:
                            "conic-gradient(var(--accent) " +
                            a +
                            "%, #e8ad51 " +
                            a +
                            "% " +
                            b +
                            "%, #d7dddb " +
                            b +
                            "%)",
                        }}
                      >
                        <div>
                          <b>{number(fees.length)}</b>
                          <span>{tr("cuotas")}</span>
                        </div>
                      </div>
                      <div className="legend">
                        {counts.map((n, i) => (
                          <button key={i} onClick={() => go(1, String(i))}>
                            <i className={"dot d" + i} />
                            {tr(states[i])}
                            <strong>{n}</strong>
                          </button>
                        ))}
                      </div>
                    </div>
                    <button className="footlink" onClick={() => go(1)}>
                      <ContactRound size={17} />
                      {members.filter((m) => m.enabled).length}{" "}
                      {tr("socios activos")} <ArrowRight size={16} />
                    </button>
                  </section>
                </div>
                <section className="card activity">
                  <div className="line padding">
                    <h2>{tr("Últimos movimientos")}</h2>
                    <button className="link" onClick={() => go(2)}>
                      {tr("Ver todos")} <ArrowRight size={16} />
                    </button>
                  </div>
                  <History
                    entries={entries}
                    members={members}
                    limit={5}
                    open={r.admin && r.wallet ? card : undefined}
                  />
                </section>
              </>
            )}
            {screen === 11 && (
              <Calendar
                {...clubProps}
                goYear={(y) => changeContext(org, y, 11)}
              />
            )}
            {screen === 1 && (
              <section className="card">
                <Families
                  {...clubProps}
                  selected={members.find((m) => m.id === familyId)}
                  clear={() => selectFamily(0)}
                  card={card}
                  mode={mode}
                  filter={(s) => {
                    filterPeople(s);
                    setMax(25);
                  }}
                />
                <div className="filters">
                  <SearchBox value={search} set={setSearch} />
                  <Select
                    label={tr("Filtrar por estado")}
                    value={filter}
                    onChange={setFilter}
                  >
                    <option value="">{tr("Todos los estados")}</option>
                    {states.map((s, i) => (
                      <option value={i} key={s}>
                        {tr(s)}
                      </option>
                    ))}
                  </Select>
                  <span className="muted">
                    {list.length} {tr("socios ·")}{" "}
                    {new Set(list.map((m) => m.household)).size} {tr("cuotas")}
                  </span>
                </div>
                <div className="table-scroll">
                  <table className="people">
                    <thead>
                      <tr>
                        <th>{tr("Socio")}</th>
                        <th>{tr("Cuota")}</th>
                        <th>{tr("Pagado")}</th>
                        <th>{tr("Estado")}</th>
                        <th>{tr("Puntos")}</th>
                        <th />
                      </tr>
                    </thead>
                    <tbody>
                      {list.slice(0, max).map((m) => {
                        const f = fees.find(
                            (f) => f.household === m.household,
                          )!,
                          n = family(m).length;
                        return (
                          <tr key={m.id}>
                            <td>
                              <button
                                className="person"
                                disabled={!m.pass && !r.admin}
                                onClick={(e) =>
                                  r.admin
                                    ? selectFamily(m.id)
                                    : card(
                                        m,
                                        e.currentTarget.querySelector<HTMLElement>(
                                          ".member-name",
                                        ),
                                      )
                                }
                              >
                                <Avatar m={m} />
                                <span>
                                  <span className="member-name">
                                    {m.fullname}
                                  </span>
                                  <small>
                                    #{code(m.id)}{" "}
                                    {m.minor ? tr(" · Menor") : ""}
                                    {!m.enabled ? tr(" · Baja") : ""}
                                    <span className="mobile">
                                      {" "}
                                      · {money(f.paid)} {tr("de")}{" "}
                                      {money(f.due)}
                                    </span>
                                  </small>
                                </span>
                              </button>
                            </td>
                            <td>
                              {n === 1
                                ? tr("Individual")
                                : tr("Familiar") + " · " + n}
                            </td>
                            <td>
                              {money(f.paid)} / {money(f.due)}
                              {quote(f)?.pending > 0 && (
                                <small style={{ display: "block" }}>
                                  {money(quote(f).pending)} {tr("en trámite")}
                                </small>
                              )}
                            </td>
                            <td>
                              <span className="status">
                                <i className={"dot d" + state(f)} />
                                {tr(
                                  ["Al día", "Parcial", "Sin pagar"][state(f)],
                                )}
                              </span>
                            </td>
                            <td>
                              {data.purse?.balances[m.id]?.total ?? f.balance}
                            </td>
                            <td className="right">
                              {state(f) &&
                              payable(f) &&
                              m.enabled &&
                              !archived &&
                              r.cash ? (
                                <button className="link" onClick={() => pay(m)}>
                                  {tr("Cobrar")}
                                </button>
                              ) : m.pass ? (
                                <button
                                  className="link"
                                  onClick={(e) =>
                                    card(
                                      m,
                                      e.currentTarget
                                        .closest("tr")
                                        ?.querySelector<HTMLElement>(
                                          ".member-name",
                                        ),
                                    )
                                  }
                                >
                                  {tr("Carnet")}
                                </button>
                              ) : (
                                <span>—</span>
                              )}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
                {!list.length && (
                  <p className="empty">{tr("No se han encontrado socios.")}</p>
                )}
                {list.length > max && (
                  <button className="more" onClick={() => setMax(max + 40)}>
                    {tr("Mostrar más")}
                  </button>
                )}
              </section>
            )}
            {screen === 2 && (
              <section className="card">
                <div className="filters">
                  <SearchBox value={search} set={setSearch} />
                  <Select
                    label={tr("Filtrar movimientos")}
                    value={filter}
                    onChange={setFilter}
                  >
                    <option value="">{tr("Todos los métodos")}</option>
                    {["TPV", "Domiciliación", "Efectivo", "Puntos"].map((s) => (
                      <option key={s} value={s}>
                        {tr(s)}
                      </option>
                    ))}
                  </Select>
                </div>
                <History
                  members={members}
                  entries={entries.filter(
                    (e) =>
                      (!filter || e.method === filter) &&
                      matches(
                        members.find((m) => m.id === e.member_id)!,
                        search,
                      ),
                  )}
                  open={r.admin && r.wallet ? card : undefined}
                />
              </section>
            )}
            {screen === 3 && (
              <Items
                data={data}
                items={items}
                edit={archived || !r.catalog ? undefined : edit}
                guest={r.guest && !r.catalog && !r.kitchen && !r.bar}
              />
            )}
            {screen === 4 && (
              <Config
                key={
                  current.org +
                  current.revision +
                  current.accent +
                  current.emblem +
                  current.kit.edition
                }
                org={current}
                season={season}
                {...controls}
              />
            )}
            {screen === 5 && fee && (
              <Wallet
                key={member.id}
                data={data}
                busy={busy}
                submit={operate}
                q={quote(fee)}
                org={current}
                {...{
                  member,
                  fee,
                  members,
                  entries,
                  setPerson,
                  pay,
                  archived: archived,
                }}
                canPay={allowPayment}
              />
            )}
            {(screen === 6 || screen === 16) && (
              <Terminal
                key={screen}
                data={data}
                org={org}
                refresh={() => setRefresh((v) => v + 1)}
                {...controls}
                mobile={screen === 16}
              />
            )}
            {screen === 14 && (
              <Counter
                refresh={() => setRefresh((v) => v + 1)}
                data={data}
                org={current}
                archived={archived}
                busy={busy}
                submit={operate}
              />
            )}
            {screen === 15 && (
              <Kitchen
                data={data}
                org={current}
                archived={archived}
                busy={busy}
                submit={operate}
                refresh={() => setRefresh((v) => v + 1)}
              />
            )}
            {screen === 7 && (
              <>
                {!archived && <MinorPolicy {...clubProps} />}
                <Team
                  key={current.org + "-" + data.club.supervision?.minimum}
                  org={current}
                  who={who}
                  members={members.filter((m) => m.enabled)}
                  supervision={data.club.supervision}
                  changed={() => setRefresh((n) => n + 1)}
                />
              </>
            )}
            {screen === 8 && (
              <>
                {!!idx.family_pending && (
                  <p className="note">
                    {tr(
                      "Tienes otra cábila pendiente de autorización familiar.",
                    )}
                  </p>
                )}
                {!archived && (
                  <Mandates
                    data={data}
                    busy={busy}
                    submit={(v) => operate("mandates", v)}
                  />
                )}
                {!archived && <FamilyAccess {...clubProps} />}
                <Profile who={who} org={current} />
              </>
            )}
            {screen === 13 && (
              <InventoryPanel
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
            {screen === 12 && (
              <Billing
                data={data}
                busy={busy}
                submit={(change) => operate("billing", change)}
                documents={(change) => operate("mandates", change)}
                archived={archived}
                pay={pay}
              />
            )}
            {screen === 10 && (
              <>
                <Entrance org={current} />
                {data.visitors?.entry_enabled && (
                  <VisitorsPanel
                    gate
                    data={data}
                    busy={busy}
                    submit={operate}
                    archived={archived}
                    org={current}
                  />
                )}
              </>
            )}
            {screen === 18 && (
              <ShiftsPanel
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
            {screen === 19 && (
              <FinancePanel
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
            {screen === 20 && (
              <MessagesPanel
                refresh={() => setRefresh((r) => r + 1)}
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
            {screen === 21 && (
              <OfflinePanel
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
            {screen === 17 && (
              <VisitorsPanel
                refresh={() => setRefresh((n) => n + 1)}
                data={data}
                busy={busy}
                submit={operate}
                archived={archived}
                org={current}
              />
            )}
          </div>
        </main>
        {form &&
          ((form === "payment" && allowPayment && member) ||
            (form === "enrol" && r.enrol) ||
            (form === "product" && r.catalog)) && (
            <Modal
              title={tr(
                form === "payment"
                  ? r.cash
                    ? "Registrar cobro"
                    : "Pagar mi cuota"
                  : form === "enrol"
                    ? "Nueva cuota"
                    : product.id
                      ? "Editar producto"
                      : "Nuevo producto",
              )}
              close={() => {
                if (!busy) {
                  setForm(null);
                  setAlert("");
                }
              }}
            >
              {notice}
              {form === "payment" ? (
                <Payment
                  data={data}
                  billing={data.billing}
                  {...controls}
                  {...{
                    members: r.cash
                      ? members.filter((m) => m.enabled)
                      : [member],
                    member,
                    fees,
                    setPerson,
                    sepaMember,
                    season: r.cash
                      ? season
                      : { ...season, methods: selfMethods.join(",") },
                  }}
                />
              ) : form === "enrol" ? (
                <Enrol {...controls} />
              ) : (
                <Product item={product} {...controls} />
              )}
            </Modal>
          )}
        {checkout && (
          <CheckoutDialog
            checkout={checkout}
            path={
              checkout.sale
                ? "/api/pedido"
                : "/api/billing/" + org + "/" + yr + "/stripe/" + checkout.order
            }
            close={() => {
              setCheckout(undefined);
              setRefresh((r) => r + 1);
            }}
          />
        )}
        {toast && (
          <div role="status" className="toast">
            <Check size={18} />
            {tr(toast)}
          </div>
        )}
      </div>
    </LanguageScope>
  );
}
