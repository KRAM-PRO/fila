"use client";
import { useState, useEffect, useRef } from "react";
import {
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
} from "lucide-react";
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
import { Enrol, Payment, Product, Wallet, Bar, Items, Save } from "./forms";

import {
  Config,
  AppIdentity,
  ThemeButton,
  identity,
  logoUrl,
} from "./branding";
const screens = [
  ["Resumen", LayoutDashboard],
  ["Socios y cuotas", Users],
  ["Movimientos", ArrowLeftRight],
  ["Productos", Package],
  ["Configuración", Settings],
  ["Mi carnet", WalletCards],
  ["Terminal de barra", ScanLine],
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
  const [idx, setIdx] = useState<Index>(),
    [data, setData] = useState<Data>(),
    [org, setOrg] = useState(""),
    [year, setYear] = useState(0);
  const [screen, setScreen] = useState(0),
    [form, setForm] = useState<Form>(null),
    [menu, setMenu] = useState(false);
  const [person, setPerson] = useState(1),
    [product, setProduct] = useState(blankItem);
  const [alert, setAlert] = useState(""),
    [busy, setBusy] = useState(false),
    [toast, setToast] = useState("");
  const [filter, setFilter] = useState(""),
    [search, setSearch] = useState(""),
    [max, setMax] = useState(25);
  const [refresh, setRefresh] = useState(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const url = (o: string, y: number) => "/api/demo/" + o + "/" + y;
  useEffect(() => {
    let stale = false;
    async function load() {
      try {
        const index = await api<Index>("/api/demo");
        if (!org) {
          const requested = new URLSearchParams(location.search).get("cabila");
          if (!stale)
            setOrg(
              index.orgs.find((x) => x.org === requested)?.org ||
                index.orgs[0].org,
            );
          return;
        }
        const yr =
          year ||
          (index.years.includes(index.current)
            ? index.current
            : index.years[0]);
        const d = await api<Data>(url(org, yr));
        if (!stale) {
          setIdx(index);
          setData(d);
          setAlert("");
        }
      } catch {
        if (!stale)
          setAlert(
            "No se pudo conectar con la API local. Comprueba el terminal Rust de Orca.",
          );
      }
    }
    load();
    return () => {
      stale = true;
    };
  }, [year, org, refresh]);
  function message(s: string) {
    setToast(s);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setToast(""), 4000);
  }
  function go(n: number, f = "") {
    setScreen(n);
    setForm(null);
    setMenu(false);
    setFilter(f);
    setSearch("");
    setMax(25);
    setAlert("");
    window.scrollTo(0, 0);
  }
  function changeContext(o: string, y: number) {
    go(0);
    setData(undefined);
    setPerson(1);
    setOrg(o);
    setYear(y);
    setRefresh((r) => r + 1);
  }
  if (!idx || !data)
    return (
      <main className="loading">
        <img src="/fila.svg" width={52} alt="Filà" />
        <h2>{alert || "Abriendo Filà…"}</h2>
        {alert && (
          <button className="primary" onClick={() => changeContext(org, year)}>
            Reintentar
          </button>
        )}
      </main>
    );
  const current = idx.orgs.find((x) => x.org === org)!;
  const { members, fees, entries, season, items } = data,
    yr = season.yr;
  const archived = yr !== idx.current;
  const member = members.find((m) => m.id === person) || members[0],
    fee = fees.find((f) => f.household === member.household)!;
  const family = (m: Member) =>
    members.filter((x) => x.household === m.household);
  const pay = (m?: Member) => {
    setPerson(m?.id || fees.find((x) => state(x) !== 0)?.household || 1);
    setAlert("");
    setForm("payment");
  };
  const card = (m: Member) => {
    setPerson(m.id);
    go(5);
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
      await api(url(org, yr), body);
      setForm(null);
      try {
        const [d, i] = await Promise.all([
          api<Data>(url(org, yr)),
          api<Index>("/api/demo"),
        ]);
        setData(d);
        setIdx(i);
        message(msg);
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
  const sumPaid = sum(fees, "paid"),
    due = sum(fees, "due"),
    pc = Math.round((100 * sumPaid) / due);
  const counts = states.map(
    (_, i) => fees.filter((f) => state(f) === i).length,
  );
  const a = (counts[0] / fees.length) * 100,
    b = a + (counts[1] / fees.length) * 100;
  const list = members.filter(
    (m) =>
      matches(m, search) &&
      (!filter ||
        state(fees.find((f) => f.household === m.household)!) ===
          Number(filter)),
  );
  const notice = alert && (
    <div role="alert" className="error">
      <CircleAlert size={18} />
      {alert}
      <button aria-label="Cerrar aviso" onClick={() => setAlert("")}>
        <X size={16} />
      </button>
    </div>
  );
  const controls = { save, busy, archived };
  const group = (n: number) => {
    const [label, Icon] = screens[n];
    return (
      <button
        key={n}
        className={screen === n ? "active" : ""}
        aria-current={screen === n ? "page" : undefined}
        onClick={() => go(n)}
      >
        <Icon size={19} />
        {label}
        {n === 6 && <ArrowUpRight className="end" size={16} />}
      </button>
    );
  };
  return (
    <div className="app" style={identity(current.accent)}>
      <AppIdentity org={current} />
      {menu && (
        <button
          aria-label="Cerrar menú"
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
            aria-label="Cerrar menú"
            onClick={() => setMenu(false)}
          >
            <X />
          </button>
        </div>
        <div className="org">
          <Emblem type={current.emblem} src={logoUrl(current, 64)} />
          <div>
            <small>Cábila</small>
            <strong>{current.label}</strong>
          </div>
          <ChevronDown size={16} />
          <select
            aria-label="Cambiar cábila"
            disabled={busy}
            value={org}
            onChange={(e) => changeContext(e.target.value, yr)}
          >
            {idx.orgs.map((o) => (
              <option key={o.org} value={o.org}>
                {o.label}
              </option>
            ))}
          </select>
        </div>
        <nav>
          <small>Gestión</small>
          {[0, 1, 2, 3].map(group)}
          <small>Vistas de prueba</small>
          {[5, 6].map(group)}
        </nav>
        <nav className="bottom">
          {group(4)}
          <div className="user">
            <span className="avatar">AM</span>
            <div>
              Àlex Miró<small>Administrador · Demo</small>
            </div>
          </div>
        </nav>
      </aside>
      <main>
        <header>
          <button
            className="icon mobile"
            aria-label="Abrir menú"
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
            {screens[screen][0]}
          </div>
          <div className="spacer" />
          <ThemeButton />
          <span className="demo">
            <FlaskConical size={15} />
            Demo<span> local</span>
          </span>
          <div className="year">
            <CalendarDays size={17} />
            <Select
              label="Temporada"
              value={yr}
              onChange={(y) => {
                if (!busy) changeContext(org, +y);
              }}
            >
              {idx.years.map((y) => (
                <option key={y} value={y}>
                  {labelYear(y)}
                </option>
              ))}
            </Select>
          </div>
          <button
            title="Actualizar datos"
            aria-label="Actualizar datos"
            className="icon desktop"
            disabled={busy}
            onClick={() => setRefresh((r) => r + 1)}
          >
            <RefreshCw size={17} />
          </button>
        </header>
        <div className="content" key={org + yr}>
          <div className="title line">
            <h1>{screen === 0 ? "Resumen general" : screens[screen][0]}</h1>
            {!archived && screen === 0 && (
              <button className="primary" onClick={() => pay()}>
                <Plus size={19} />
                Registrar cobro
              </button>
            )}
            {!archived && screen === 1 && (
              <button className="primary" onClick={() => setForm("enrol")}>
                <UserRoundPlus size={18} />
                Alta de socio
              </button>
            )}
            {!archived && screen === 3 && (
              <button className="primary" onClick={() => edit(blankItem)}>
                <Plus size={18} />
                Producto
              </button>
            )}
          </div>
          {archived && (
            <p className="archived">
              Temporada cerrada · Consulta del histórico
            </p>
          )}
          {!form && notice}
          {screen === 0 && (
            <>
              <div className="panels">
                <section className="hero">
                  <Scene />
                  <div className="hero-copy">
                    <div className="eyeline">
                      <Coins size={18} /> Recaudado en cuotas
                    </div>
                    <div className="total">{money(sumPaid)}</div>
                    <p>de {money(due)} previstos</p>
                    <div className="track">
                      <div style={{ width: pc + "%" }} />
                    </div>
                    <div className="progressLabel">
                      <b>{pc} % cobrado</b>
                      <span>{money(due - sumPaid)} pendientes</span>
                    </div>
                  </div>
                </section>
                <section className="card distribution">
                  <h2>Estado de las cuotas</h2>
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
                        <span>cuotas</span>
                      </div>
                    </div>
                    <div className="legend">
                      {counts.map((n, i) => (
                        <button key={i} onClick={() => go(1, String(i))}>
                          <i className={"dot d" + i} />
                          {states[i]}
                          <strong>{n}</strong>
                        </button>
                      ))}
                    </div>
                  </div>
                  <button className="footlink" onClick={() => go(1)}>
                    <ContactRound size={17} />
                    {members.length} socios <ArrowRight size={16} />
                  </button>
                </section>
              </div>
              <section className="card activity">
                <div className="line padding">
                  <h2>Últimos movimientos</h2>
                  <button className="link" onClick={() => go(2)}>
                    Ver todos <ArrowRight size={16} />
                  </button>
                </div>
                <History
                  entries={entries}
                  members={members}
                  limit={5}
                  open={card}
                />
              </section>
            </>
          )}
          {screen === 1 && (
            <section className="card">
              <div className="filters">
                <SearchBox value={search} set={setSearch} />
                <Select
                  label="Filtrar por estado"
                  value={filter}
                  onChange={setFilter}
                >
                  <option value="">Todos los estados</option>
                  {states.map((s, i) => (
                    <option value={i} key={s}>
                      {s}
                    </option>
                  ))}
                </Select>
                <span className="muted">
                  {list.length} socios ·{" "}
                  {new Set(list.map((m) => m.household)).size} cuotas
                </span>
              </div>
              <div className="table-scroll">
                <table className="people">
                  <thead>
                    <tr>
                      <th>Socio</th>
                      <th>Cuota</th>
                      <th>Pagado</th>
                      <th>Estado</th>
                      <th>Puntos</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {list.slice(0, max).map((m) => {
                      const f = fees.find((f) => f.household === m.household)!,
                        n = family(m).length;
                      return (
                        <tr key={m.id}>
                          <td>
                            <button className="person" onClick={() => card(m)}>
                              <Avatar m={m} />
                              <span>
                                {m.fullname}
                                <small>
                                  #{code(m.id)} {m.minor ? " · Menor" : ""}
                                  <span className="mobile">
                                    {" "}
                                    · {money(f.paid)} de {money(f.due)}
                                  </span>
                                </small>
                              </span>
                            </button>
                          </td>
                          <td>{n === 1 ? "Individual" : "Familiar · " + n}</td>
                          <td>
                            {money(f.paid)} / {money(f.due)}
                          </td>
                          <td>
                            <span className="status">
                              <i className={"dot d" + state(f)} />
                              {["Al día", "Parcial", "Sin pagar"][state(f)]}
                            </span>
                          </td>
                          <td>{f.balance}</td>
                          <td className="right">
                            {state(f) && !archived ? (
                              <button className="link" onClick={() => pay(m)}>
                                Cobrar
                              </button>
                            ) : (
                              <button className="link" onClick={() => card(m)}>
                                Carnet
                              </button>
                            )}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              {!list.length && (
                <p className="empty">No se han encontrado socios.</p>
              )}
              {list.length > max && (
                <button className="more" onClick={() => setMax(max + 40)}>
                  Mostrar más
                </button>
              )}
            </section>
          )}
          {screen === 2 && (
            <section className="card">
              <div className="filters">
                <SearchBox value={search} set={setSearch} />
                <Select
                  label="Filtrar movimientos"
                  value={filter}
                  onChange={setFilter}
                >
                  <option value="">Todos los métodos</option>
                  {["TPV", "Domiciliación", "Efectivo", "Puntos"].map((s) => (
                    <option key={s}>{s}</option>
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
                open={card}
              />
            </section>
          )}
          {screen === 3 && (
            <Items items={items} edit={archived ? undefined : edit} />
          )}
          {screen === 4 && (
            <Config
              key={
                current.org + current.revision + current.accent + current.emblem
              }
              org={current}
              season={season}
              {...controls}
            />
          )}
          {screen === 5 && (
            <Wallet
              org={current}
              {...{ member, fee, members, entries, setPerson, pay, archived }}
            />
          )}
          {screen === 6 && (
            <Bar {...controls} items={items} members={members} fees={fees} />
          )}
        </div>
      </main>
      {form && (
        <Modal
          title={
            form === "payment"
              ? "Registrar cobro"
              : form === "enrol"
                ? "Nueva cuota"
                : product.id
                  ? "Editar producto"
                  : "Nuevo producto"
          }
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
              {...controls}
              {...{ members, member, fees, setPerson, season }}
            />
          ) : form === "enrol" ? (
            <Enrol {...controls} />
          ) : (
            <Product item={product} {...controls} />
          )}
        </Modal>
      )}
      {toast && (
        <div role="status" className="toast">
          <Check size={18} />
          {toast}
        </div>
      )}
    </div>
  );
}
