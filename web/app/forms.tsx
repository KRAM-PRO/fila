import { useEffect, useRef, useState, FormEvent } from "react";
import { QRCodeSVG } from "qrcode.react";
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
import { Emblem, History, Select } from "./common";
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
  members,
  member,
  fees,
  setPerson,
  season,
  busy,
  save,
}: Props & {
  members: Member[];
  member: Member;
  fees: Fee[];
  setPerson: (n: number) => void;
  season: Season;
}) {
  const f = fees.find((x) => x.household === member.household)!;
  const people = members.filter((x) => x.household === member.household);
  const pending = members.filter((m) =>
    fees.some((x) => x.household === m.household && x.paid < x.due),
  );
  const [amount, setAmount] = useState(String((f.due - f.paid) / 100)),
    [method, setMethod] = useState(season.methods.split(",")[0]);
  const [key, setKey] = useState(id);
  const left = f.due - f.paid;
  const value = amount;
  const grant = cents(value) === left;
  if (!pending.length) return <p>Todas las cuotas están pagadas.</p>;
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
          grant
            ? "Cuota completada · +" + f.award + " puntos"
            : "Pago parcial guardado",
        );
      }}
    >
      {choose(pending, member, (n) => {
        setPerson(n);
        const target = fees.find(
          (x) => x.household === members.find((p) => p.id === n)!.household,
        )!;
        setAmount(String((target.due - target.paid) / 100));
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
        <p>Pendiente · {money(left)}</p>
      </div>
      <div className="fields">
        <label>
          Importe (€)
          <input
            type="number"
            required
            step=".01"
            min=".01"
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
        {grant
          ? "Se liberarán " + f.award + " puntos."
          : "Los puntos seguirán bloqueados hasta completar la cuota."}{" "}
        Se simula un pago confirmado. No se moverá dinero real.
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
            people,
            due: cents(String(f.get("due"))),
            award: Number(f.get("award")),
          },
          "Cuota creada",
        );
      }}
    >
      <p className="hint">
        Utiliza nombres ficticios. Si añades varios integrantes, compartirán la
        cuota y el saldo.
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
      <FormButton label="Crear cuota" busy={busy} />
    </form>
  );
}
export function Config({
  save,
  org,
  season,
  busy,
  archived,
}: Props & { org: Org; season: Season }) {
  const [accent, set] = useState(org.accent),
    [emblem, select] = useState(org.emblem);
  return (
    <section className="card padding settings">
      <h2>{org.label}</h2>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const f = new FormData(e.currentTarget);
          save(
            {
              action: "settings",
              starts: f.get("starts"),
              ends: f.get("ends"),
              accent,
              emblem,
              methods: f.getAll("method"),
            },
            "Configuración guardada",
          );
        }}
      >
        <fieldset disabled={archived || busy}>
          <legend>Identidad de la cábila</legend>
          <div className="fields">
            <label>
              Color principal
              <input
                aria-label="Color principal"
                type="color"
                value={accent}
                onChange={(e) => set(e.target.value)}
              />
            </label>
            <label>
              Icono
              <Select label="Icono" value={emblem} onChange={select}>
                {["luna", "sol", "torre", "bandera"].map((x) => (
                  <option key={x} value={x}>
                    {x[0].toUpperCase() + x.slice(1)}
                  </option>
                ))}
              </Select>
            </label>
          </div>
          <div className="preview" style={{ color: accent }}>
            <Emblem type={emblem} />
            {org.label}
          </div>
          <legend>Periodo de pago</legend>
          <div className="fields">
            <label>
              Inicio
              <input
                name="starts"
                type="date"
                required
                defaultValue={season.starts}
              />
            </label>
            <label>
              Fin
              <input
                name="ends"
                type="date"
                required
                defaultValue={season.ends}
              />
            </label>
          </div>
          <legend>Métodos de pago simulados</legend>
          <div className="checks">
            {["Efectivo", "TPV", "Domiciliación"].map((s) => (
              <label className="check" key={s}>
                <input
                  name="method"
                  type="checkbox"
                  value={s}
                  defaultChecked={season.methods.split(",").includes(s)}
                />
                {s}
              </label>
            ))}
          </div>
          {!archived && <FormButton busy={busy} label="Guardar cambios" />}
        </fieldset>
      </form>
    </section>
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
  member,
  fee,
  members,
  entries,
  setPerson,
  pay,
  archived,
}: {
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
  const done = fee.paid === fee.due;
  return (
    <>
      <div className="panels wallet">
        <section className="card padding stack">
          {choose(
            members,
            member,
            (n) => {
              setPerson(n);
              copy(false);
            },
            "Simular vista del socio",
          )}
          <div className="pass">
            <div>
              <small>
                SOCIO #{code(member.id)} {member.minor ? " · MENOR" : ""}
              </small>
              <h2>{member.fullname}</h2>
              <b>{fee.balance} pt</b>
              <p>{family.length > 1 ? "Saldo familiar" : "Saldo disponible"}</p>
            </div>
            {!archived && (
              <div className="qr">
                <QRCodeSVG size={118} value={member.pass} level="M" />
              </div>
            )}
          </div>
          {!archived && (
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
          {!archived && !done && (
            <button className="primary" onClick={() => pay(member)}>
              Simular pago · {money(fee.due - fee.paid)}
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
  items,
  edit,
  cart,
}: {
  items: Item[];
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
              {i.category} · {i.stock} uds.
            </small>
            <b>{i.cost} pt</b>
          </button>
        );
      })}
    </div>
  );
}
function Scanner({ onRead }: { onRead: (token: string) => void }) {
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
    <p className="hint">
      Cámara no disponible. Pega el código o usa un carnet de prueba.
    </p>
  ) : (
    <video ref={video} muted playsInline />
  );
}
export function Bar({
  items,
  members,
  fees,
  save,
  busy,
  archived,
}: Props & { items: Item[]; members: Member[]; fees: Fee[] }) {
  const [cart, set] = useState<Record<string, number>>({}),
    [pass, identify] = useState(""),
    [camera, scan] = useState(false),
    [key, setKey] = useState(id);
  function token(s: string) {
    identify(s.trim());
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
      : f && f.balance < cost
        ? "Puntos insuficientes."
        : pass && !m
          ? "QR desconocido."
          : "";
  async function charge(e: FormEvent) {
    e.preventDefault();
    if (
      await save(
        { action: "sale", cart, pass, key },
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
            {m && f && (
              <div className="note">
                {m.fullname} · {f.balance} pt {m.minor ? "· Menor" : ""}
              </div>
            )}
            {restriction && <div className="error">{restriction}</div>}
            <button
              disabled={!m || !cost || !!restriction || busy}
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
