import { useEffect, useRef, useState, FormEvent } from "react";
import { PassCode, PointTools, Ops } from "./points";
import type { Data } from "./model";
import {
  ScanLine,
  Camera,
  Copy,
  Plus,
  Minus,
  X,
  Beer,
  GlassWater,
  Sandwich,
  Check,
  LockKeyhole,
  Package,
  PenLine,
  Trash2,
  Wine,
  Coffee,
  Utensils,
  IceCreamBowl,
} from "lucide-react";
import {
  Member,
  Item,
  Fee,
  Entry,
  Org,
  Season,
  id,
  memberLabel,
  money,
  code,
} from "./model";
import { logoUrl } from "./branding";
import { Scene } from "./scene";
import { Emblem, History, Select } from "./common";
import { Schedule } from "./billing";
import type { BillingData, Quote } from "./billing-model";
export type Save = (body: object, msg: string) => Promise<boolean>;
type Props = { save: Save; busy: boolean; archived: boolean };
function cents(s: string) {
  return Math.round(Number(s.replace(",", ".")) * 100);
}
function FormButton({ busy, label }: { busy: boolean; label: string }) {
  return (
    <button disabled={busy} className="primary full">
      {busy ? "Guardando…" : label}
    </button>
  );
}
function choose(
  members: Member[],
  member: Member,
  setPerson: (n: number) => void,
  label = "Socio",
) {
  return (
    <label>
      {label}
      <Select value={member.id} label={label} onChange={(v) => setPerson(+v)}>
        {members.map((m) => (
          <option key={m.id} value={m.id}>
            {memberLabel(m)}
          </option>
        ))}
      </Select>
    </label>
  );
}
export function Payment({
  billing,
  members,
  member,
  fees,
  setPerson,
  season,
  busy,
  save,
}: Props & {
  billing: BillingData;
  members: Member[];
  member: Member;
  fees: Fee[];
  setPerson: (n: number) => void;
  season: Season;
}) {
  const f = fees.find((x) => x.household === member.household)!;
  const people = members.filter((x) => x.household === member.household);
  const quote = (m: Member) =>
    billing.quotes.find((q) => q.household === m.household)!;
  const q = quote(member);
  const pending = members.filter(
    (m) => quote(m)?.left > 0 && !quote(m).blocked,
  );
  const [amount, setAmount] = useState(String((q.next || q.left) / 100)),
    [method, setMethod] = useState(season.methods.split(",")[0]);
  const [key, setKey] = useState(id);
  const left = q.left;
  const value = amount;
  const grant = cents(value) === left && !q.pending;
  const deferred =
    method === "Domiciliación" ||
    (method === "TPV" ? billing.rules.tpv : billing.rules.cash) === "manual";
  if (!pending.length) return <p>No hay cuotas que se puedan cobrar ahora.</p>;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        save(
          {
            action: "payment",
            member: member.id,
            cents: cents(value),
            method,
            key,
          },
          grant ? "Cuota completada" : "Pago parcial guardado",
        );
      }}
    >
      {choose(pending, member, (n) => {
        setPerson(n);
        const target = quote(members.find((p) => p.id === n)!);
        setAmount(String((target.next || target.left) / 100));
        setKey(id());
      })}
      <div className="note">
        <strong>
          {people.length > 1
            ? "Cuota familiar · " + people.length + " socios"
            : "Cuota individual"}
        </strong>
        <p>
          {money(f.paid)} de {money(f.due)} pagados
        </p>
        <p>Por cobrar · {money(left)}</p>
        <Schedule q={q} />
      </div>
      <div className="fields">
        <label>
          Importe (€)
          <input
            type="number"
            required
            step=".01"
            min=".01"
            readOnly={q.next > 0}
            max={left / 100}
            placeholder={String(left / 100)}
            value={amount}
            onChange={(e) => {
              setAmount(e.target.value);
              setKey(id());
            }}
          />
        </label>
        <label>
          Método
          <Select
            label="Método"
            value={method}
            onChange={(v) => {
              setMethod(v);
              setKey(id());
            }}
          >
            {season.methods.split(",").map((m) => (
              <option key={m}>{m}</option>
            ))}
          </Select>
        </label>
      </div>
      <p className="hint">
        {deferred
          ? "El recibo quedará pendiente de confirmación."
          : grant
            ? "Se liberarán " + (f.award - q.spent) + " puntos."
            : "Los puntos seguirán bloqueados hasta confirmar toda la cuota."}{" "}
        Pago simulado. No se moverá dinero real.
      </p>
      <FormButton
        label={"Confirmar " + money(cents(value))}
        busy={busy || !amount}
      />
    </form>
  );
}
export function Enrol({ save, busy }: Props) {
  const [people, set] = useState<[string, boolean][]>([["", false]]);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        save(
          {
            action: "enrol",
            contact: f.get("contact"),
            people,
            due: cents(String(f.get("due"))),
            award: Number(f.get("award")),
          },
          "Cuota creada",
        );
      }}
    >
      <p className="hint">
        Empieza por el adulto responsable. Todos los integrantes compartirán la
        cuota y el saldo. Utiliza datos ficticios.
      </p>
      {people.map(([name, minor], i) => (
        <div className="line" key={i}>
          <input
            aria-label={"Nombre " + (i + 1)}
            placeholder={"Nombre y apellidos " + (i + 1)}
            required
            maxLength={70}
            value={name}
            onChange={(e) =>
              set(people.map((p, j) => (i === j ? [e.target.value, minor] : p)))
            }
          />
          {i > 0 && (
            <label className="check">
              <input
                type="checkbox"
                checked={minor}
                onChange={(e) =>
                  set(
                    people.map((p, j) =>
                      i === j ? [name, e.target.checked] : p,
                    ),
                  )
                }
              />
              Menor
            </label>
          )}
          {i > 0 && (
            <button
              type="button"
              aria-label="Quitar integrante"
              onClick={() => set(people.filter((_, j) => i !== j))}
            >
              <X size={16} />
            </button>
          )}
        </div>
      ))}
      {people.length < 12 && (
        <button
          type="button"
          className="link"
          onClick={() => set([...people, ["", false]])}
        >
          <Plus size={16} />
          Añadir familiar
        </button>
      )}
      <div className="fields">
        <label>
          Cuota total (€)
          <input
            name="due"
            required
            type="number"
            step=".01"
            min=".01"
            defaultValue="150"
          />
        </label>
        <label>
          Puntos incluidos
          <input
            name="award"
            required
            type="number"
            min="0"
            defaultValue="75"
          />
        </label>
      </div>
      <label>
        Correo del responsable
        <input
          name="contact"
          type="email"
          placeholder="Opcional"
          maxLength={240}
        />
      </label>
      <FormButton label="Crear cuota" busy={busy} />
    </form>
  );
}
export function Product({ save, item, busy }: Props & { item: Item }) {
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        save(
          {
            action: "product",
            id: item.id,
            label: f.get("label"),
            cost: Number(f.get("cost")),
            stock: Number(f.get("stock")),
            category: f.get("category"),
            original: item.stock,
          },
          "Producto guardado",
        );
      }}
    >
      <label>
        Nombre
        <input name="label" required maxLength={50} defaultValue={item.label} />
      </label>
      <label>
        Categoría
        <select name="category" defaultValue={item.category}>
          {["Bebida", "Comida", "Alcohol"].map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      </label>
      <div className="fields">
        <label>
          Precio en puntos
          <input
            type="number"
            min={1}
            required
            name="cost"
            defaultValue={item.cost}
          />
        </label>
        <label>
          Stock (uds.)
          <input
            type="number"
            min={0}
            required
            name="stock"
            defaultValue={item.stock}
          />
        </label>
      </div>
      <FormButton label="Guardar producto" busy={busy} />
    </form>
  );
}
export function Wallet({
  data,
  busy,
  submit,
  q,
  org,
  canPay,
  member,
  fee,
  members,
  entries,
  setPerson,
  pay,
  archived,
}: {
  org: Org;
  canPay: boolean;
  data: Data;
  busy: boolean;
  submit: Ops;
  q: Quote;
  member: Member;
  fee: Fee;
  members: Member[];
  entries: Entry[];
  setPerson: (id: number) => void;
  pay: (m: Member) => void;
  archived: boolean;
}) {
  const [copied, copy] = useState(false);
  const family = members.filter((m) => m.household === member.household);
  const balance = data.purse.balances[member.id];
  const done = fee.paid === fee.due;
  return (
    <>
      <div className="panels wallet">
        <section className="card padding stack">
          {choose(
            members.filter((m) => !!m.pass),
            member,
            (n) => {
              setPerson(n);
              copy(false);
            },
            "Carnet de socio",
          )}
          <div className="pass">
            <Scene />
            <div>
              <div className="row pass-brand">
                {balance.photo ? (
                  <img
                    alt="Foto del carnet"
                    className="purse-photo"
                    src={"data:image/png;base64," + balance.photo}
                  />
                ) : (
                  <Emblem type={org.emblem} src={logoUrl(org)} />
                )}
                {org.label}
              </div>
              <small>
                SOCIO #{code(member.id)} {member.minor ? " · MENOR" : ""}
              </small>
              <h2>{member.fullname}</h2>
              <b>{balance.total} pt</b>
              <p>{balance.blocked ? "Carnet bloqueado" : "Saldo disponible"}</p>
            </div>
            {!archived && (
              <PassCode
                key={member.pass}
                member={member}
                data={data}
                org={org}
              />
            )}
          </div>
          {!archived && !balance.blocked && (
            <button
              className="link"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(member.pass);
                  copy(true);
                } catch {
                  window.prompt("Código de prueba", member.pass);
                }
              }}
            >
              {copied ? <Check size={16} /> : <Copy size={16} />}
              {copied ? "Código copiado" : "Copiar código para la barra"}
            </button>
          )}
          <PointTools
            org={org.org}
            data={data}
            busy={busy}
            member={member}
            submit={submit}
            archived={archived}
          />
        </section>
        <section className="card padding stack">
          <h2>{family.length > 1 ? "Cuota familiar" : "Cuota individual"}</h2>
          <div className="row">
            <strong>{money(fee.paid)}</strong> de {money(fee.due)}
          </div>
          <progress value={fee.paid} max={fee.due} />
          <p className="hint">{family.map((m) => m.fullname).join(" · ")}</p>
          <div className="hint row">
            {done ? <Check size={16} /> : <LockKeyhole size={16} />}
            {fee.award} puntos{" "}
            {done ? "asignados" : "bloqueados hasta completar la cuota"}
          </div>
          {!done && <Schedule q={q} />}
          {canPay && !archived && !done && !q.blocked && q.left > 0 && (
            <button className="primary" onClick={() => pay(member)}>
              Simular pago · {money(q.next || q.left)}
            </button>
          )}
        </section>
      </div>
      <section className="card activity">
        <h2 className="padding">Movimientos de la cuota</h2>
        <History
          members={members}
          entries={entries.filter((e) =>
            family.some((m) => m.id === e.member_id),
          )}
        />
      </section>
    </>
  );
}
export function Items({
  guest = false,
  items,
  edit,
  cart,
}: {
  items: Item[];
  guest?: boolean;
  edit?: (i: Item) => void;
  cart?: Record<string, number>;
}) {
  return (
    <div className="items">
      {items.map((i) => {
        const Icon =
          {
            agua: GlassWater,
            bocata: Sandwich,
            cerveza: Beer,
            cafe: Coffee,
            vino: Wine,
            cola: IceCreamBowl,
          }[i.id] || (i.category === "Comida" ? Utensils : Package);
        return (
          <button
            key={i.id}
            disabled={!edit || (!!cart && (cart[i.id] || 0) >= i.stock)}
            className="card item"
            onClick={() => edit?.(i)}
          >
            <div className="line">
              <span className={"itemIcon " + i.category}>
                <Icon size={25} />
              </span>
              {cart ? (
                <span className="add">{cart[i.id] || <Plus size={16} />}</span>
              ) : edit ? (
                <PenLine size={16} />
              ) : null}
            </div>
            <strong>{i.label}</strong>
            <small>
              {i.category} ·{" "}
              {guest ? (i.stock ? "Disponible" : "Agotado") : i.stock + " uds."}
            </small>
            <b>{i.cost} pt</b>
          </button>
        );
      })}
    </div>
  );
}
export function Scanner({ onRead }: { onRead: (token: string) => void }) {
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
        const decode = (await import("jsqr")).default;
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
  }, []);
  return error ? (
    <p className="hint">Cámara no disponible. Pega el código de un carnet.</p>
  ) : (
    <video ref={video} muted playsInline />
  );
}
export function Bar({
  data,
  items: base,
  members,
  fees,
  save,
  busy,
  archived,
}: Props & { data: Data; items: Item[]; members: Member[]; fees: Fee[] }) {
  const [site, selectSite] = useState("main");
  const items = base.map((i) => ({
    ...i,
    stock: data.inventory?.locations[site]?.[i.id] ?? i.stock,
  }));
  const [cart, set] = useState<Record<string, number>>({}),
    [pass, identify] = useState(""),
    [pin, setPin] = useState(""),
    [camera, scan] = useState(false),
    [key, setKey] = useState(id);
  function token(s: string) {
    identify(s.trim());
    setPin("");
    scan(false);
    setKey(id());
  }
  function adjust(i: Item, qty: number) {
    const next = { ...cart };
    next[i.id] = (next[i.id] || 0) + qty;
    if (!next[i.id]) delete next[i.id];
    set(next);
    setKey(id());
  }
  const lines = items.filter((i) => cart[i.id]),
    cost = lines.reduce((n, i) => n + i.cost * cart[i.id], 0);
  const m = members.find((x) => x.pass === pass),
    f = fees.find((x) => x.household === m?.household);
  const restriction =
    m?.minor && lines.some((i) => i.category === "Alcohol")
      ? "Venta de alcohol bloqueada para menores."
      : m && data.purse?.balances[m.id]?.blocked
        ? "Carnet bloqueado."
        : m && data.purse?.balances[m.id]?.total < cost
          ? "Puntos insuficientes."
          : "";
  async function charge(e: FormEvent) {
    e.preventDefault();
    if (
      await save(
        { action: "sale", cart, pass, key, pin, site },
        "Venta registrada · " + cost + " puntos",
      )
    ) {
      set({});
      token("");
    }
  }
  return (
    <div className="bar">
      <Items
        items={items}
        cart={cart}
        edit={archived || busy ? undefined : (i) => adjust(i, 1)}
      />
      <form className="card padding basket" onSubmit={charge}>
        {data.inventory?.sites &&
          Object.keys(data.inventory.sites).length > 1 && (
            <label>
              Barra
              <select
                value={site}
                disabled={busy}
                onChange={(e) => {
                  selectSite(e.target.value);
                  set({});
                  token("");
                }}
              >
                {Object.entries(data.inventory.sites).map(([k, t]) => (
                  <option key={k} value={k}>
                    {t}
                  </option>
                ))}
              </select>
            </label>
          )}
        <div className="line">
          <h2>Pedido</h2>
          {cost > 0 && (
            <button
              type="button"
              aria-label="Vaciar cesta"
              onClick={() => {
                set({});
                setKey(id());
              }}
            >
              <Trash2 size={17} />
            </button>
          )}
        </div>
        {lines.map((i) => (
          <div key={i.id} className="line">
            <span>{i.label}</span>
            <div className="qty">
              <button
                type="button"
                aria-label={"Quitar " + i.label}
                onClick={() => adjust(i, -1)}
              >
                <Minus size={14} />
              </button>
              {cart[i.id]}
              <button
                type="button"
                aria-label={"Añadir " + i.label}
                disabled={i.stock <= cart[i.id]}
                onClick={() => adjust(i, 1)}
              >
                <Plus size={14} />
              </button>
            </div>
            <b>{cart[i.id] * i.cost} pt</b>
          </div>
        ))}
        {!cost && (
          <p className="hint">Toca un producto para añadirlo al pedido.</p>
        )}
        <div className="line subtotal">
          Total <strong>{cost} pt</strong>
        </div>
        {!archived && (
          <>
            <button
              type="button"
              className="secondary"
              onClick={() => scan(!camera)}
            >
              <Camera size={18} />
              {camera ? "Cerrar cámara" : "Escanear QR"}
            </button>
            {camera && <Scanner onRead={token} />}
            <input
              placeholder="Pegar código del carnet"
              aria-label="Código del carnet"
              value={pass}
              onChange={(e) => token(e.target.value)}
            />
            {members.length > 0 && (
              <Select
                label="Usar carnet de prueba"
                value={m?.pass || ""}
                onChange={token}
              >
                <option value="">Usar carnet de prueba</option>
                {members.map((p) => (
                  <option value={p.pass} key={p.id}>
                    {memberLabel(p)}
                  </option>
                ))}
              </Select>
            )}
            {m && f && (
              <div className="note">
                {m.fullname} · {data.purse?.balances[m.id]?.total ?? f.balance}{" "}
                pt {m.minor ? "· Menor" : ""}
              </div>
            )}
            {pass && (
              <input
                type="password"
                autoComplete="new-password"
                aria-label="PIN del carnet"
                placeholder="PIN si lo requiere el carnet"
                maxLength={6}
                inputMode="numeric"
                value={pin}
                onChange={(e) => setPin(e.target.value)}
              />
            )}
            {restriction && <div className="error">{restriction}</div>}
            <button
              disabled={!pass || !cost || !!restriction || busy}
              className="primary"
            >
              <ScanLine size={18} />
              Cobrar {cost} pt
            </button>
          </>
        )}
      </form>
    </div>
  );
}
