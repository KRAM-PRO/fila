import { useText } from "./language";
import { useState, FormEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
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
  ZoomIn,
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
import { identity, logoUrl } from "./branding";
import { Scene } from "./scene";
import { Emblem, History, Modal, Select } from "./common";
import { navigate } from "./motion";
import { CashDestination } from "./cash-destination";
import { PlanChoice } from "./payment-plans";
import { Schedule } from "./billing";
import type { BillingData, Quote } from "./billing-model";
export type Save = (body: object, msg: string) => Promise<boolean>;
type Props = { save: Save; busy: boolean; archived: boolean };
function cents(s: string) {
  return Math.round(Number(s.replace(",", ".")) * 100);
}
function FormButton({ busy, label }: { busy: boolean; label: string }) {
  const tr = useText();

  return (
    <button disabled={busy} className="primary full">
      {busy ? tr("Guardando…") : label}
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
  data,
  sepaMember,
  billing,
  members,
  member,
  fees,
  setPerson,
  season,
  busy,
  save,
}: Props & {
  data: Data;
  sepaMember: number;
  billing: BillingData;
  members: Member[];
  member: Member;
  fees: Fee[];
  setPerson: (n: number) => void;
  season: Season;
}) {
  const tr = useText(true);

  const f = fees.find((x) => x.household === member.household)!;
  const people = members.filter((x) => x.household === member.household);
  const quote = (m: Member) =>
    billing.quotes.find((q) => q.household === m.household)!;
  const q = quote(member);
  const pending = members.filter(
    (m) => quote(m)?.left > 0 && !quote(m).blocked,
  );
  const methods = season.methods.split(",").filter(Boolean);
  if (
    sepaMember === member.id &&
    !member.minor &&
    methods.includes("Domiciliación")
  )
    methods.push("SEPA");
  const [amount, setAmount] = useState(String((q.next || q.left) / 100)),
    [option, setMethod] = useState(methods[0]);
  const selected = methods.includes(option) ? option : methods[0];
  const sepa = selected === "SEPA";
  const method = sepa ? "Domiciliación" : selected;
  const invalidSepa =
    sepa && !(cents(amount) >= 50 && cents(amount) <= 1_000_000);
  const [key, setKey] = useState(id);
  const [channel, setChannel] = useState("redsys_card");
  const stripe = billing.terminal?.adapter.startsWith("stripe-");
  const production = !!billing.production;
  const gateway = sepa
    ? "stripe_live_sepa"
    : production
      ? stripe
        ? "stripe_live_card"
        : channel === "redsys_bizum"
          ? "redsys_live_bizum"
          : "redsys_live_card"
      : stripe
        ? "stripe_card"
        : channel;
  const online = sepa || (method === "TPV" && !!billing.terminal);
  const left = q.left;
  const value = amount;
  const grant = cents(value) === left && !q.pending;
  const deferred =
    method === "Domiciliación" ||
    (method === "TPV" ? billing.rules.tpv : billing.rules.cash) === "manual";
  if (!pending.length)
    return <p>{tr("No hay cuotas que se puedan cobrar ahora.")}</p>;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (!method || invalidSepa) return;
        save(
          {
            action: "payment",
            till: new FormData(e.currentTarget).get("till") || undefined,
            member: member.id,
            cents: cents(value),
            method,
            key,
            ...(online ? { channel: gateway } : {}),
          },
          grant ? "Cuota completada" : "Pago parcial guardado",
        );
      }}
    >
      {choose(
        pending,
        member,
        (n) => {
          setPerson(n);
          if (sepa) setMethod(methods[0]);
          const target = quote(members.find((p) => p.id === n)!);
          setAmount(String((target.next || target.left) / 100));
          setKey(id());
        },
        tr("Socio"),
      )}
      <div className="note">
        <strong>
          {people.length > 1
            ? tr("Cuota familiar") + " · " + people.length + " " + tr("socios")
            : tr("Cuota individual")}
        </strong>
        <p>
          {money(f.paid)} {tr("de")} {money(f.due)} {tr("pagados")}
        </p>
        <p>
          {tr("Por cobrar ·")} {money(left)}
        </p>
        <Schedule q={q} />
      </div>
      <div className="fields">
        <label>
          {tr("Importe (€)")}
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
          {tr("Método")}
          <Select
            label={tr("Método")}
            value={selected}
            onChange={(v) => {
              setMethod(v);
              setKey(id());
            }}
          >
            {methods.map((m) => (
              <option key={m} value={m}>
                {tr(m === "SEPA" ? "Domiciliación SEPA · Stripe" : m)}
              </option>
            ))}
          </Select>
        </label>
      </div>
      {method === "Efectivo" && <CashDestination data={data} />}
      {sepa ? (
        <div className="note" role="status">
          <strong>{tr("Un solo cargo en tu cuenta")}</strong>
          <p>
            {tr(
              "Indica tu IBAN y acepta el mandato en Stripe. Cada plazo se autoriza por separado.",
            )}
          </p>
          <p>
            {tr(
              "El banco puede tardar varios días. Si figura en trámite, evita repetir el pago.",
            )}
          </p>
          {invalidSepa && (
            <p className="error">
              {tr("El importe SEPA debe estar entre 0,50 € y 10.000 €.")}
            </p>
          )}
        </div>
      ) : online ? (
        <>
          {stripe ? (
            <strong>
              {tr("Tarjeta ·")}{" "}
              {production ? "Stripe" : tr("Stripe de pruebas")}
            </strong>
          ) : (
            <label>
              {production ? "Redsys" : tr("Redsys de pruebas")}
              <select
                value={channel}
                onChange={(e) => {
                  setChannel(e.target.value);
                  setKey(id());
                }}
              >
                <option value="redsys_card">{tr("Tarjeta")}</option>
                {billing.terminal?.bizum && (
                  <option value="redsys_bizum">Bizum</option>
                )}
              </select>
            </label>
          )}
          <p className="hint">
            {tr(
              "Al continuar, el importe quedará reservado. El pago se realizará en",
            )}{" "}
            {!production ? tr("el entorno de pruebas de ") : ""}
            {stripe ? "Stripe" : "Redsys"}.{" "}
            {production ? tr("Es un pago real. ") : ""}
            {tr("Los puntos dependen de la autorización y del pago completo.")}
          </p>
        </>
      ) : (
        <p className="hint">
          {deferred
            ? tr("El recibo quedará pendiente de confirmación.")
            : grant
              ? tr("Se liberarán") +
                " " +
                (f.award - q.spent) +
                " " +
                tr("puntos") +
                "."
              : tr(
                  "Los puntos seguirán bloqueados hasta confirmar toda la cuota.",
                )}{" "}
          {production
            ? method === "Efectivo"
              ? tr("Registra el importe recibido en caja.")
              : tr("Prepara el recibo para la gestión bancaria.")
            : tr("Pago simulado. No se moverá dinero real.")}
        </p>
      )}
      <FormButton
        label={
          tr(online ? "Preparar pago de" : "Confirmar") +
          " " +
          money(cents(value))
        }
        busy={busy || !amount || invalidSepa || !method}
      />
    </form>
  );
}
export function Enrol({ save, busy }: Props) {
  const tr = useText();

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
        {tr(
          "Empieza por el adulto responsable. Todos los integrantes compartirán la cuota y el saldo.",
        )}
      </p>
      {people.map(([name, minor], i) => (
        <div className="line" key={i}>
          <input
            aria-label={tr("Nombre") + " " + (i + 1)}
            placeholder={tr("Nombre y apellidos") + " " + (i + 1)}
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
              {tr("Menor")}
            </label>
          )}
          {i > 0 && (
            <button
              type="button"
              aria-label={tr("Quitar integrante")}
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
          {tr("Añadir familiar")}
        </button>
      )}
      <div className="fields">
        <label>
          {tr("Cuota total (€)")}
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
          {tr("Puntos incluidos")}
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
        {tr("Correo del responsable")}
        <input
          name="contact"
          type="email"
          placeholder={tr("Opcional")}
          maxLength={240}
        />
      </label>
      <FormButton label={tr("Crear cuota")} busy={busy} />
    </form>
  );
}
export function Product({ save, item, busy }: Props & { item: Item }) {
  const tr = useText();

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
        {tr("Nombre")}
        <input name="label" required maxLength={50} defaultValue={item.label} />
      </label>
      <label>
        {tr("Categoría")}
        <select name="category" defaultValue={item.category}>
          {["Bebida", "Comida", "Alcohol"].map((s) => (
            <option key={s} value={s}>
              {tr(s)}
            </option>
          ))}
        </select>
      </label>
      <div className="fields">
        <label>
          {tr("Precio en puntos")}
          <input
            type="number"
            min={1}
            required
            name="cost"
            defaultValue={item.cost}
          />
        </label>
        <label>
          {tr("Stock (uds.)")}
          <input
            type="number"
            min={0}
            required
            name="stock"
            defaultValue={item.stock}
          />
        </label>
      </div>
      <FormButton label={tr("Guardar producto")} busy={busy} />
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
  const tr = useText();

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
            tr("Carnet de socio"),
          )}
          <div
            className="pass"
            style={identity(org.kit.card_color || org.accent)}
            data-motif={org.kit.motif}
          >
            {!org.kit.motif && <Scene />}
            <div>
              <div className="row pass-brand">
                {balance.photo ? (
                  <img
                    alt={tr("Foto del carnet")}
                    className="purse-photo"
                    src={"data:image/png;base64," + balance.photo}
                  />
                ) : (
                  <Emblem type={org.emblem} src={logoUrl(org)} />
                )}
                {org.label}
              </div>
              <small>
                {org.kit.card_title ? org.kit.card_title + " · " : ""}
                {tr("SOCIO #")}
                {code(member.id)} {member.minor ? tr(" · MENOR") : ""}
              </small>
              <h2>
                <span className="holder-name">{member.fullname}</span>
              </h2>
              <b>{balance.total} pt</b>
              <p>
                {balance.blocked
                  ? tr("Carnet bloqueado")
                  : tr("Saldo disponible")}
              </p>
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
                  window.prompt("Código del carnet", member.pass);
                }
              }}
            >
              {copied ? <Check size={16} /> : <Copy size={16} />}
              {copied
                ? tr("Código copiado")
                : tr("Copiar código para la barra")}
            </button>
          )}
          <PointTools
            brand={org}
            org={org.org}
            data={data}
            busy={busy}
            member={member}
            submit={submit}
            archived={archived}
          />
        </section>
        <section className="card padding stack">
          <h2>
            {family.length > 1 ? tr("Cuota familiar") : tr("Cuota individual")}
          </h2>
          <div className="row">
            <strong>{money(fee.paid)}</strong> {tr("de")} {money(fee.due)}
          </div>
          <progress value={fee.paid} max={fee.due} />
          <p className="hint">{family.map((m) => m.fullname).join(" · ")}</p>
          <div className="hint row">
            {done ? <Check size={16} /> : <LockKeyhole size={16} />}
            {fee.award} {tr("puntos")}{" "}
            {done ? tr("asignados") : tr("bloqueados hasta completar la cuota")}
          </div>
          {(!done || q.calculation) && <Schedule q={q} />}
          {!archived &&
            !done &&
            !!q.choices?.length &&
            member.id === fee.household && (
              <PlanChoice
                q={q}
                name={member.fullname}
                busy={busy}
                submit={(v) => submit("billing", v)}
              />
            )}
          {canPay && !archived && !done && !q.blocked && q.left > 0 && (
            <button className="primary" onClick={() => pay(member)}>
              {data.local
                ? data.rights.cash
                  ? tr("Registrar cobro")
                  : tr("Pagar cuota")
                : tr("Simular pago")}{" "}
              · {money(q.next || q.left)}
            </button>
          )}
        </section>
      </div>
      <section className="card activity">
        <h2 className="padding">{tr("Movimientos de la cuota")}</h2>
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
function ProductPhoto({
  label,
  src,
  children,
}: {
  label: string;
  src: string;
  children: ReactNode;
}) {
  const tr = useText();
  const [preview, show] = useState(false);
  return (
    <>
      <button
        type="button"
        className="product-zoom"
        aria-label={tr("Ampliar foto") + " · " + label}
        aria-haspopup="dialog"
        onClick={(e) =>
          navigate(
            () => show(true),
            e.currentTarget.querySelector("img"),
            "product",
          )
        }
      >
        <img className="item-image" src={src} alt="" />
        <span className="qr-expand" aria-hidden>
          <ZoomIn size={15} />
        </span>
      </button>
      {preview &&
        createPortal(
          <Modal title={label} close={() => show(false)}>
            <div className="product-detail">
              <button
                type="button"
                className="product-full"
                aria-label={tr("Reducir foto")}
                onClick={() => show(false)}
              >
                <img src={src} alt={label} />
              </button>
              {children}
            </div>
          </Modal>,
          document.body,
        )}
    </>
  );
}

export function Items({
  data,
  guest = false,
  visitor = false,
  items,
  edit,
  cart,
}: {
  data?: Data;
  items: Item[];
  guest?: boolean;
  visitor?: boolean;
  edit?: (i: Item) => void;
  cart?: Record<string, number>;
}) {
  const tr = useText();

  return (
    <div className="items">
      {items.map((i) => {
        const price =
          (visitor ? data?.pos?.config.guest[i.id]?.[1] : undefined) ??
          data?.inventory?.products[i.id]?.price;
        const Icon =
          {
            agua: GlassWater,
            bocata: Sandwich,
            cerveza: Beer,
            cafe: Coffee,
            vino: Wine,
            cola: IceCreamBowl,
          }[i.id] || (i.category === "Comida" ? Utensils : Package);
        const photo = data?.pos?.photos[i.id];
        const src = photo ? "data:image/png;base64," + photo : undefined;
        const disabled = !edit || (!!cart && (cart[i.id] || 0) >= i.stock);
        const marker = cart ? (
          <span className="add">{cart[i.id] || <Plus size={16} />}</span>
        ) : edit ? (
          <PenLine size={16} />
        ) : null;
        const info = (
          <>
            <small>
              {i.category} ·{" "}
              {guest
                ? i.stock
                  ? tr("Disponible")
                  : tr("Agotado")
                : i.stock + " uds."}
            </small>
            {data?.inventory?.products[i.id]?.allergens && (
              <small>
                {tr("Alérgenos ·")} {data.inventory.products[i.id].allergens}
              </small>
            )}
            <b>
              {i.cost} pt {price ? " · " + money(price) : ""}
            </b>
          </>
        );
        // Retain a single tap target at the staffed till. Catalogue and mobile
        // customers can inspect a photo independently of the order action.
        if (src && (!cart || guest))
          return (
            <article className="card item product-preview" key={i.id}>
              <div className="line">
                <ProductPhoto label={i.label} src={src}>
                  {info}
                </ProductPhoto>
                {marker}
              </div>
              <button
                type="button"
                className="product-action"
                disabled={disabled}
                onClick={() => edit?.(i)}
              >
                <strong>{i.label}</strong>
                {info}
              </button>
            </article>
          );
        return (
          <button
            type="button"
            key={i.id}
            disabled={disabled}
            className="card item"
            onClick={() => edit?.(i)}
          >
            <span className="line">
              <span className={"itemIcon " + i.category}>
                {src ? (
                  <img className="item-image" src={src} alt="" />
                ) : (
                  <Icon size={25} />
                )}
              </span>
              {marker}
            </span>
            <strong>{i.label}</strong>
            {info}
          </button>
        );
      })}
    </div>
  );
}
export { Scanner } from "./scanner";
