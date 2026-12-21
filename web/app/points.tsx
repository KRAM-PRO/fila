import { translateLabels, useText } from "./language";
import { useState, useEffect, FormEvent } from "react";
import { createPortal } from "react-dom";
import { QRCodeSVG } from "qrcode.react";
import {
  ZoomIn,
  ArrowRightLeft,
  Clock3,
  Plus,
  LockKeyhole,
  Printer,
  RotateCw,
  ShieldCheck,
  SlidersHorizontal,
  WalletCards,
  ScanLine,
  ImagePlus,
  Smartphone,
  CircleAlert,
} from "lucide-react";
import {
  api,
  Data,
  Member,
  Org,
  code,
  memberLabel,
  when,
  money,
} from "./model";
import {
  TopupPanel,
  topupPath,
  topupMethods,
  privateKey,
  type Recovery,
} from "./topups";
import type { TopupResult } from "./billing-model";
import type { Pack, PointRules } from "./purse";
import { Modal } from "./common";
import { Scanner } from "./forms";

const labels: Record<string, string> = {
  rules: "Reglas de puntos",
  family: "Saldo de la cuota",
  share: "Asignación y límites",
  reload: "Recargar puntos",
  offer: "Enviar o solicitar",
  card: "Gestionar carnet",
  photo: "Fotografía del carnet",
  pin: "PIN del carnet",
  block: "Bloquear carnet",
  renew: "Reemitir carnet",
  passes: "Guardar el carnet",
};
const modes: Record<string, string> = {
  shared: "Común",
  individual: "Individual",
  mixed: "Mixto",
};
const origins: Record<string, string> = {
  purchase: "Compra",
  bonus: "Promoción",
  fee: "Cuota",
};
const date = (v: number) =>
  new Date(v * 1000).toLocaleDateString("es-ES", { timeZone: "UTC" });
function field(label: string, name: string, value = 0, min = 0, step = 1) {
  return (
    <label>
      {label}
      <input
        type="number"
        required
        min={min}
        step={step}
        name={name}
        defaultValue={value}
      />
    </label>
  );
}
function options(
  label: string,
  name: string,
  v: string,
  choices: Record<string, string>,
) {
  return (
    <label>
      {label}
      <select name={name} defaultValue={v}>
        {Object.entries(choices).map(([k, t]) => (
          <option key={k} value={k}>
            {t}
          </option>
        ))}
      </select>
    </label>
  );
}
function toggle(name: string, label: string, checked: boolean, value = "1") {
  return (
    <label key={value} className="check">
      <input
        type="checkbox"
        name={name}
        value={value}
        defaultChecked={checked}
      />
      {label}
    </label>
  );
}
function RulesForm({
  rules: p,
  data,
  packs,
  set,
}: {
  rules: PointRules;
  data: Data;
  packs: Pack[];
  set: (v: Pack[]) => void;
}) {
  const tr = useText();

  return (
    <>
      {options(tr("Recargas"), "reload", p.reload, {
        off: "Desactivadas",
        fixed: "Euros enteros",
        packs: "Paquetes",
      })}
      <div className="fields">
        {field(tr("Puntos por euro"), "rate", p.rate, 1)}
        {field(tr("Tarifa de invitado (pt/€)"), "guest_rate", p.guest_rate, 1)}
      </div>
      {field(
        tr("Máximo por socio y temporada (€) · 0 sin límite"),
        "cap",
        p.cap / 100,
        0,
        0.01,
      )}
      {options(tr("Con la cuota pendiente"), "pending", p.pending, {
        block: "Bloquear recargas y consumo",
        allow: "Usar saldo adquirido",
        guest: "Usar tarifa de invitado",
      })}
      <div className="line">
        <h3>{tr("Paquetes")}</h3>
        <button
          type="button"
          className="link"
          onClick={() =>
            set([
              ...packs,
              {
                title: "Bono " + (packs.length + 1),
                cents: 1000,
                points: 10,
                bonus: 2,
                cap: 0,
                meeting: "",
                until: "",
              },
            ])
          }
        >
          <Plus size={16} />
          {tr("Añadir")}
        </button>
      </div>
      {packs.map((a, i) => (
        <div className="note stack" key={i}>
          <label>
            {tr("Nombre")}
            <input name={"title" + i} required defaultValue={a.title} />
          </label>
          <div className="fields">
            {field(tr("Precio (€)"), "price" + i, a.cents / 100, 0.01, 0.01)}
            {field(tr("Puntos"), "points" + i, a.points, 1)}
            {field(tr("Bonificación"), "bonus" + i, a.bonus)}
            {field(
              tr("Límite del evento (€)"),
              "max" + i,
              a.cap / 100,
              0,
              0.01,
            )}
          </div>
          {options(tr("Evento"), "meeting" + i, a.meeting, {
            "": "General",
            ...Object.fromEntries(
              (data.club.events || [])
                .filter((e) => !e.cancelled)
                .map((e) => [e.id, e.title]),
            ),
          })}
          <label>
            {tr("Fin de la promoción y sus puntos")}
            <input type="date" name={"until" + i} defaultValue={a.until} />
          </label>
          {i === packs.length - 1 && (
            <button
              type="button"
              className="link"
              onClick={() => set(packs.slice(0, -1))}
            >
              {tr("Retirar paquete")}
            </button>
          )}
        </div>
      ))}
      <h3>{tr("Caducidad en días")}</h3>
      <p className="hint">
        {tr(
          "Cero mantiene el saldo sin caducidad dentro de la temporada. Si el paquete termina antes, se aplica esa fecha.",
        )}
      </p>
      <div className="fields">
        {field(tr("Compras"), "days", p.days)}
        {field(tr("Promociones"), "promo_days", p.promo_days)}
      </div>
      {field(tr("Aviso previo en el carnet"), "warning", p.warning)}
      {toggle(
        "first_expiry",
        "Gastar primero los que caducan antes",
        p.first_expiry,
      )}
      {options(tr("Transferencias"), "transfer", p.transfer, {
        off: "Desactivadas",
        family: "Dentro de la familia",
        club: "Socios de la cábila",
      })}
      {field(tr("Límite diario por socio (pt)"), "limit", p.limit, 1)}
      {toggle("minors", "Permitir transferencias con menores", p.minors)}
      <p>{tr("Orígenes transferibles")}</p>
      <div className="club-actions">
        {Object.entries(origins).map(([k, t]) =>
          toggle("origins", t, p.origins.includes(k), k),
        )}
      </div>
    </>
  );
}
export type Ops = (module: string, change: object) => Promise<unknown>;
type Props = {
  data: Data;
  member: Member;
  busy: boolean;
  submit: Ops;
  archived: boolean;
};
export function PassCode({
  member: m,
  data,
  org,
}: {
  member: Member;
  data: Data;
  org: Org;
}) {
  const tr = useText();

  const [enlarged, zoom] = useState(false);
  const [dynamic, set] = useState(false),
    [value, put] = useState(""),
    [error, err] = useState("");
  const b = data.purse.balances[m.id];
  useEffect(() => {
    if (!dynamic || b.blocked) return;
    let alive = true;
    const refresh = async () => {
      try {
        const t = await api<{ pass: string }>(
          "/api/wallet/" + org.org + "/" + data.season.yr + "/" + m.id,
          {},
        );
        if (alive) {
          put(t.pass);
          err("");
        }
      } catch {
        if (alive) {
          put("");
          err("QR no disponible");
        }
      }
    };
    refresh();
    const timer = setInterval(refresh, 45000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [dynamic, b.blocked, org.org, data.season.yr, m.id, m.pass]);
  const token = dynamic ? value : m.pass;
  useEffect(() => {
    if (!token || b.blocked) zoom(false);
    if (!enlarged) return;
    const hide = () => {
      if (document.hidden) zoom(false);
    };
    document.addEventListener("visibilitychange", hide);
    return () => document.removeEventListener("visibilitychange", hide);
  }, [token, b.blocked, enlarged]);
  if (b.blocked)
    return (
      <span className="qr-off">
        <LockKeyhole />
        {tr("Bloqueado")}
      </span>
    );
  return (
    <div className="qr-wrap">
      <button
        type="button"
        className="qr"
        disabled={!token}
        onClick={() => zoom(true)}
        aria-label={tr("Ampliar QR")}
        title={tr("Ampliar QR")}
        aria-haspopup="dialog"
      >
        {token ? (
          <>
            <QRCodeSVG value={token} size={118} level="M" />
            <span className="qr-expand" aria-hidden>
              <ZoomIn />
            </span>
          </>
        ) : (
          <small>{tr(error || "Preparando…")}</small>
        )}
      </button>
      {enlarged &&
        token &&
        createPortal(
          <Modal
            title={dynamic ? tr("QR temporal") : tr("QR fijo")}
            close={() => zoom(false)}
          >
            <div className="qr-enlarged">
              <button
                type="button"
                className="qr-full"
                aria-label={tr("Reducir QR")}
                onClick={() => zoom(false)}
              >
                <QRCodeSVG value={token} size={410} marginSize={4} level="M" />
              </button>
              <strong>{m.fullname}</strong>
              <small>
                {org.label} · #{code(m.id)}
              </small>
            </div>
          </Modal>,
          document.body,
        )}

      <button
        type="button"
        className="qr-mode"
        onClick={() => {
          set(!dynamic);
          put("");
          err("");
        }}
      >
        <RotateCw size={13} />
        {dynamic ? tr("QR temporal") : tr("QR fijo")}
      </button>
    </div>
  );
}
async function requestPass(kind: string, data: Data, m: Member, org: string) {
  const response = await fetch("/passes", {
    method: "POST",
    headers: { "content-type": "application/json", "x-fila-client": "web" },
    body: JSON.stringify({ kind, member: m.id, org, yr: data.season.yr }),
  });
  if (!response.ok)
    throw Error((await response.json()).error || "No se pudo emitir el pase.");
  if (kind === "google" || kind === "google_live") {
    location.assign((await response.json()).url);
    return;
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(await response.blob());
  a.download = "Fila.pkpass";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}
export function PointTools({
  data,
  member: m,
  busy,
  submit,
  archived,
  org,
  brand,
  counter = false,
}: { org: string; brand?: Org; counter?: boolean } & Props) {
  const tr = useText();

  const {
      rights: r,
      purse: { balances, rules: p, requests, history },
    } = data,
    b = balances[m.id],
    pr = b?.profile;
  const [issuing, setIssuing] = useState("");
  const [mode, show] = useState(""),
    [error, err] = useState(""),
    [info, tell] = useState(""),
    [purchase, selectPurchase] = useState<Recovery>(),
    [requestKey, renewKey] = useState(privateKey),
    [submitting, submittingNow] = useState(false),
    [which, pick] = useState(0),
    [packs, set] = useState(p.packs),
    [camera, scan] = useState(false),
    [target, to] = useState(""),
    [who, select] = useState(m.id);
  const person = counter ? who : m.id;
  const pack = p.packs[which],
    fee = data.fees.find(
      (f) =>
        f.household === data.members.find((v) => v.id === person)?.household,
    );
  const guest = fee && fee.paid < fee.due && p.pending === "guest",
    bundle = p.reload === "packs" && !guest;
  const canTransfer = r.member === m.id || r.admin,
    manage = r.admin || m.household === r.member;
  const available = data.season.methods.split(",");
  const online =
    data.local &&
    data.billing.topups?.members &&
    available.includes("TPV") &&
    r.fee_tpv;
  const methods: Record<string, string> = {
    ...(r.cash && available.includes("Efectivo")
      ? { Efectivo: "Efectivo" }
      : {}),
    ...(!data.local && r.tpv && available.includes("TPV")
      ? { TPV: "TPV" }
      : {}),
    ...(online ? topupMethods(data.billing.terminal) : {}),
  };
  const existing = data.billing.topups?.orders.find(
    (item) => item.member === person && item.status === "open",
  );
  const methodNames = Object.keys(methods);
  const canReload =
    !!methodNames.length &&
    p.reload !== "off" &&
    (r.cash || m.minor === 0 || m.id !== r.member);
  const pending = requests.filter(
    (a) => a.status === "open" && [a.sender, a.recipient].includes(m.id),
  );
  const movements = history.filter((h) => h.member === m.id);
  const toggleMode = (key: string) => {
    show(key);
    err("");
    tell("");
    set(p.packs);
    scan(false);
    to("");
    pick(0);
  };
  async function savePass(kind: string) {
    if (issuing) return;
    try {
      err("");
      setIssuing(kind);
      await requestPass(kind, data, m, org);
    } catch (e) {
      err((e as Error).message);
    } finally {
      setIssuing("");
    }
  }
  const button = (key: string, text: string, icon?: React.ReactNode) => (
    <button
      type="button"
      className="secondary"
      disabled={busy}
      onClick={() => toggleMode(key)}
    >
      {icon}
      {tr(text)}
    </button>
  );
  const send = async (change: object) => {
    try {
      await submit("wallet", change);
      toggleMode("");
      tell("Cambio guardado");
    } catch (e) {
      err((e as Error).message);
    }
  };
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const v = (k: string) => String(f.get(k) || "").trim(),
      n = (k: string) => Number(v(k)),
      c = (k: string) => Math.round(n(k) * 100);
    const action = mode,
      member = m.id;
    try {
      switch (mode) {
        case "rules":
          return send({
            action,
            rules: {
              reload: v("reload"),
              rate: n("rate"),
              guest_rate: n("guest_rate"),
              cap: c("cap"),
              pending: v("pending"),
              transfer: v("transfer"),
              limit: n("limit"),
              origins: f.getAll("origins"),
              minors: f.has("minors"),
              first_expiry: f.has("first_expiry"),
              days: n("days"),
              promo_days: n("promo_days"),
              warning: n("warning"),
              packs: packs.map((_, i) => ({
                title: v("title" + i),
                cents: c("price" + i),
                points: n("points" + i),
                bonus: n("bonus" + i),
                meeting: v("meeting" + i),
                until: v("until" + i),
                cap: c("max" + i),
              })),
            },
          });
        case "family":
          return send({ action, member, mode: v("mode"), until: v("until") });
        case "share":
          return send({
            action,
            member: n("person"),
            reserved: n("reserved"),
            daily: n("daily"),
            denied: f.getAll("denied").join(","),
            denied_item: f.getAll("item").join(","),
          });
        case "offer":
          return send({
            action,
            member,
            target,
            points: n("points"),
            request: v("type") === "request",
          });
        case "reload":
          if (bundle && !pack) throw Error("Elige un paquete disponible.");
          if (online && v("method") !== "Efectivo") {
            if (submitting) return;
            submittingNow(true);
            try {
              const result = await api<TopupResult>(topupPath(org), {
                action: "member",
                member: person,
                cents: bundle ? pack.cents : c("amount"),
                package: which,
                channel: v("method"),
                key: requestKey,
                yr: data.season.yr,
              });
              renewKey(privateKey());
              toggleMode("");
              selectPurchase({
                order: result.receipt.order_code,
                initial: result,
              });
              window.dispatchEvent(new Event("fila-topup"));
            } finally {
              submittingNow(false);
            }
            return;
          }
          return send({
            action,
            member: person,
            method: v("method"),
            package: which,
            cents: bundle ? pack.cents : c("amount"),
          });
        case "photo": {
          const file = f.get("image") as File;
          if (file.size > 1400000)
            throw Error("La foto debe ocupar menos de 1,4 MB.");
          if (!file.size && !f.has("remove"))
            throw Error("Selecciona una fotografía.");
          const value = f.has("remove")
            ? ""
            : await new Promise<string>((resolve, reject) => {
                const reader = new FileReader();
                reader.onerror = () =>
                  reject(Error("No se pudo leer la imagen"));
                reader.onload = () =>
                  resolve(String(reader.result).split(",")[1]);
                reader.readAsDataURL(file);
              });
          return send({ action: "card", member, operation: mode, value });
        }
        default:
          return send({
            action: "card",
            member,
            operation: mode,
            value: v("pin"),
          });
      }
    } catch (e) {
      err((e as Error).message);
    }
  }
  const at = Date.now() / 1000;
  const config = balances[who]?.profile;
  const alerts = (b?.lots || []).filter(
    (l) => l.expires && l.expires > at && l.expires <= at + p.warning * 86400,
  );
  const errorText = error && (
    <p className="error" role="alert">
      {error}
    </p>
  );
  return (
    <>
      {!mode && errorText}
      {purchase && (
        <TopupPanel
          org={org}
          key={purchase.order}
          access={purchase}
          close={() => selectPurchase(undefined)}
          done={() => window.dispatchEvent(new Event("fila-topup"))}
        />
      )}
      {existing && !purchase && !archived && (
        <button
          className="link"
          type="button"
          onClick={() => selectPurchase({ order: existing.order_code })}
        >
          {tr("Consultar recarga de")} {money(existing.cents)} ·{" "}
          {existing.order_code}
        </button>
      )}
      {info && (
        <p className="hint" role="status">
          {info}
        </p>
      )}
      {!counter && (
        <div className="wallet-detail">
          <div className="point-split">
            <span>
              {tr("Cuota ·")} {tr(modes[b.mode])}
            </span>
            <b>{b.fee} pt</b>
          </div>
          <div className="point-split">
            <span>{tr("Recargas y envíos recibidos")}</span>
            <b>{b.extra} pt</b>
          </div>
          {b.expires > 0 && (
            <small>
              {tr("Fin del saldo de cuota ·")} {date(b.expires - 1)}
            </small>
          )}
          {b.locked && (
            <p className="hint">
              {tr("Consumo bloqueado hasta regularizar la cuota.")}
            </p>
          )}
          {!!pr?.daily && (
            <p className="hint">
              {tr("Límite diario de")} {pr.daily} {tr("puntos")}
            </p>
          )}
          {alerts.map((l) => (
            <div className="row hint" key={l.id}>
              <Clock3 size={15} />
              {l.remaining} {tr("pt caducan el")} {date(l.expires - 1)}
            </div>
          ))}
        </div>
      )}
      {!archived && (
        <div className="club-actions purse-buttons">
          {canReload &&
            !purchase &&
            (!existing || r.cash) &&
            button("reload", "Recargar", <Plus size={16} />)}
          {!counter && (
            <>
              {p.transfer !== "off" &&
                canTransfer &&
                button("offer", "Transferir", <ArrowRightLeft size={16} />)}
              {button("card", "Carnet", <ShieldCheck size={16} />)}
              {manage &&
                button("share", "Límites", <SlidersHorizontal size={16} />)}
              {r.admin && button("rules", "Reglas de puntos")}
              {r.admin && button("family", "Tipo de saldo")}
            </>
          )}
        </div>
      )}
      {!counter && (
        <>
          {pending.map((a) => (
            <div className="note stack" key={a.id}>
              <strong>
                {a.points} pt · #{code(a.sender)} → #{code(a.recipient)}
              </strong>
              <p>
                {when(a.created)} ·{" "}
                {a.initiator === m.id
                  ? tr("En espera")
                  : tr("Revisa y confirma la transferencia")}
              </p>
              {canTransfer && !archived && (
                <div className="club-actions">
                  {[false, true].map((accept) =>
                    accept && a.initiator === m.id ? null : (
                      <button
                        key={String(accept)}
                        disabled={busy}
                        className={accept ? "primary" : "link"}
                        onClick={() =>
                          send({
                            action: "answer",
                            member: m.id,
                            id: a.id,
                            accept,
                          })
                        }
                      >
                        {accept ? tr("Confirmar") : tr("Cancelar")}
                      </button>
                    ),
                  )}
                </div>
              )}
            </div>
          ))}
          {!!b.lots?.length && (
            <details>
              <summary>{tr("Origen y caducidad")}</summary>
              {b.lots.map((l) => (
                <div className="point-split" key={l.id}>
                  <span>
                    {origins[l.origin]} ·{" "}
                    {l.expires
                      ? (at >= l.expires ? "Caducó " : "Hasta ") +
                        date(l.expires - 1)
                      : tr("Sin caducidad")}
                  </span>
                  <b>{l.remaining} pt</b>
                </div>
              ))}
            </details>
          )}
          {!!movements.length && (
            <details>
              <summary>
                {tr("Movimientos de puntos ·")} {movements.length}
              </summary>
              {movements.map((h, i) => (
                <div className="point-split" key={i}>
                  <span>
                    {h.kind} · {h.other ? "#" + code(h.other) : h.method}{" "}
                    {h.cents ? money(h.cents) : ""}
                    <small>{when(h.instant)}</small>
                  </span>
                  <b>
                    {h.delta > 0 ? "+" : ""}
                    {h.delta} pt
                  </b>
                </div>
              ))}
            </details>
          )}
        </>
      )}
      {mode && (
        <Modal title={tr(labels[mode])} close={() => !busy && toggleMode("")}>
          {errorText}
          {mode === "card" ? (
            <div className="stack">
              {!b.blocked && (
                <>
                  {button(
                    "passes",
                    "Guardar en el móvil o imprimir",
                    <WalletCards size={18} />,
                  )}
                  {button("block", "Bloquear", <LockKeyhole size={18} />)}
                </>
              )}
              {(manage || !m.minor) &&
                button("renew", "Emitir un nuevo QR", <RotateCw size={18} />)}
              {(manage || !m.minor) &&
                button(
                  "pin",
                  b.pin ? "Cambiar o quitar PIN" : "Activar PIN de compra",
                )}
              {button("photo", "Fotografía", <ImagePlus size={18} />)}
            </div>
          ) : mode === "passes" ? (
            <div className="stack">
              <p className="hint">
                {tr(
                  "El pase y el papel utilizan el QR fijo. La emisión para Apple y Google necesita credenciales del emisor. No comuniques el QR a terceros.",
                )}
              </p>
              {r.member === m.id &&
                (data.messages?.apple_wallet?.eligible ||
                  data.messages?.google_pass?.eligible) && (
                  <div className="note stack">
                    <strong>{tr("Carnet con saldo")}</strong>
                    <small>
                      {tr(
                        "El saldo y el estado del carnet se actualizarán en los dispositivos que guarden este pase. Puede tardar varios minutos. Los avisos de la cábila se autorizan en Comunicaciones.",
                      )}
                    </small>
                    {data.messages.apple_wallet?.eligible && (
                      <button
                        type="button"
                        disabled={!!issuing}
                        className="primary"
                        onClick={() => savePass("apple_live")}
                      >
                        <Smartphone size={17} />
                        {issuing === "apple_live"
                          ? tr("Preparando el pase…")
                          : tr("Apple Wallet · Guardar con actualizaciones")}
                      </button>
                    )}
                    {data.messages.google_pass?.eligible && (
                      <>
                        <small>
                          {tr(
                            "Al pulsar se creará o actualizará en Google el pase personal con tu nombre, número de socio, QR, cábila y saldo. Mantén privado el enlace.",
                          )}
                        </small>
                        <button
                          type="button"
                          disabled={!!issuing}
                          className="primary"
                          onClick={() => savePass("google_live")}
                        >
                          <Smartphone size={17} />
                          {issuing === "google_live"
                            ? tr("Preparando el pase…")
                            : tr("Google Wallet · Guardar con actualizaciones")}
                        </button>
                      </>
                    )}
                  </div>
                )}
              {["apple", "google"].map((k) => (
                <button
                  type="button"
                  disabled={!!issuing}
                  className="secondary"
                  key={k}
                  onClick={() => savePass(k)}
                >
                  <Smartphone size={17} />
                  {k === "apple" ? "Apple Wallet" : "Google Wallet"}{" "}
                  {tr("· Solo carnet")}
                </button>
              ))}
              <button
                type="button"
                className="primary"
                onClick={() => window.print()}
              >
                <Printer size={17} />
                {tr("Imprimir carnet")}
              </button>
              <div
                className="pass-print"
                style={{
                  borderTop:
                    "5px solid " +
                    (brand?.kit.card_color || brand?.accent || "#126653"),
                }}
              >
                {brand?.kit.card_title && (
                  <strong>{brand.kit.card_title}</strong>
                )}
                <h2>{m.fullname}</h2>
                <p>
                  {tr("Socio #")}
                  {code(m.id)} · {brand?.label || org}
                </p>
                <QRCodeSVG value={m.pass} size={160} level="M" />
              </div>
            </div>
          ) : (
            <form className="bill-form stack" onSubmit={save}>
              {mode === "rules" && (
                <RulesForm data={data} rules={p} packs={packs} set={set} />
              )}
              {mode === "family" && (
                <>
                  {options(
                    tr("Modalidad familiar"),
                    "mode",
                    b.mode,
                    translateLabels(tr, modes),
                  )}
                  <p className="hint">
                    {tr(
                      "En modo individual el titular conserva lo que queda por repartir. En mixto se gasta primero la reserva personal y después el fondo común. Al volver al modo común se liberan las reservas.",
                    )}
                  </p>
                  <label>
                    {tr("Último día para gastar los puntos de cuota")}
                    <input
                      type="date"
                      name="until"
                      defaultValue={
                        b.expires
                          ? new Date((b.expires - 1) * 1000)
                              .toISOString()
                              .slice(0, 10)
                          : ""
                      }
                    />
                  </label>
                </>
              )}
              {mode === "share" && (
                <>
                  <label>
                    {tr("Integrante")}
                    <select
                      name="person"
                      value={who}
                      onChange={(e) => select(+e.target.value)}
                    >
                      {data.members
                        .filter((v) => v.household === m.household && v.enabled)
                        .map((v) => (
                          <option key={v.id} value={v.id}>
                            {memberLabel(v)}
                          </option>
                        ))}
                    </select>
                  </label>
                  <div className="stack" key={who}>
                    {b.mode !== "shared" &&
                      field(
                        tr("Puntos de cuota reservados"),
                        "reserved",
                        config?.reserved,
                      )}
                    {field(
                      tr("Máximo diario · 0 sin límite"),
                      "daily",
                      config?.daily,
                    )}
                    <strong>{tr("Bloquear categorías")}</strong>
                    {["Comida", "Bebida", "Alcohol"].map((t) =>
                      toggle(
                        "denied",
                        t,
                        !!config?.denied.split(",").includes(t),
                        t,
                      ),
                    )}
                    <p className="hint">
                      {tr("El alcohol siempre está bloqueado para menores.")}
                    </p>
                    <details>
                      <summary>{tr("Bloquear productos")}</summary>
                      {data.items.map((i) =>
                        toggle(
                          "item",
                          i.label,
                          !!config?.denied_item.split(",").includes(i.id),
                          i.id,
                        ),
                      )}
                    </details>
                  </div>
                </>
              )}
              {mode === "photo" && (
                <>
                  <label>
                    {tr("Imagen de prueba")}
                    <input
                      type="file"
                      name="image"
                      accept="image/png,image/jpeg,image/webp"
                    />
                  </label>
                  {b.photo && toggle("remove", "Retirar fotografía", false)}
                </>
              )}
              {mode === "pin" && (
                <label>
                  {tr("PIN de seis cifras")}{" "}
                  {b.pin ? tr("· vacío para quitarlo") : ""}
                  <input
                    name="pin"
                    inputMode="numeric"
                    autoComplete="new-password"
                    type="password"
                    maxLength={6}
                    pattern="[0-9]{6}"
                    required={!b.pin}
                  />
                </label>
              )}
              {["block", "renew"].includes(mode) && (
                <div className="hint row">
                  <CircleAlert size={20} />
                  {tr(
                    "El QR actual dejará de funcionar en todos los soportes. Se conserva el saldo.",
                  )}
                </div>
              )}
              {mode === "offer" && (
                <>
                  {options(tr("Operación"), "type", "send", {
                    send: "Enviar",
                    request: "Solicitar",
                  })}
                  <label>
                    {tr("Otro socio · número o QR")}
                    <input
                      required
                      list="point-people"
                      value={target}
                      onChange={(e) => to(e.target.value)}
                    />
                  </label>
                  <datalist id="point-people">
                    {data.members
                      .filter((v) => v.enabled && v.id !== m.id)
                      .map((v) => (
                        <option key={v.id} value={v.id}>
                          {v.fullname}
                        </option>
                      ))}
                  </datalist>
                  <button
                    type="button"
                    className="link"
                    onClick={() => scan(!camera)}
                  >
                    <ScanLine size={17} />
                    {tr("Leer carnet")}
                  </button>
                  {camera && (
                    <Scanner
                      onRead={(t) => {
                        to(t);
                        scan(false);
                      }}
                    />
                  )}
                  {field(tr("Puntos"), "points", 1, 1)}
                  <p className="hint">
                    {tr("Máximo diario de")} {p.limit}{" "}
                    {tr(
                      "puntos. Se requiere la aceptación de la otra persona. Los puntos conservan su caducidad.",
                    )}
                  </p>
                </>
              )}
              {mode === "reload" && (
                <>
                  {counter ? (
                    <label>
                      {tr("Socio")}
                      <select
                        value={who}
                        onChange={(e) => select(+e.target.value)}
                      >
                        {data.members
                          .filter((v) => v.enabled)
                          .map((v) => (
                            <option value={v.id} key={v.id}>
                              {memberLabel(v)}
                            </option>
                          ))}
                      </select>
                    </label>
                  ) : (
                    <strong>{memberLabel(m)}</strong>
                  )}
                  {bundle ? (
                    <label>
                      {tr("Paquete")}
                      <select
                        value={which}
                        onChange={(e) => pick(+e.target.value)}
                      >
                        {p.packs.map((v, i) => (
                          <option key={i} value={i}>
                            {v.title} · {v.points} + {v.bonus} pt ·{" "}
                            {money(v.cents)}
                          </option>
                        ))}
                      </select>
                    </label>
                  ) : (
                    field(
                      "Importe (€) · " +
                        (guest ? p.guest_rate : p.rate) +
                        " pt por euro",
                      "amount",
                      10,
                      1,
                    )
                  )}
                  {options(
                    tr("Método"),
                    "method",
                    methodNames[0],
                    translateLabels(tr, methods),
                  )}
                  <p className="hint">
                    {data.local
                      ? tr(
                          "Los puntos de recarga son personales. El efectivo se registra al confirmar y el TPV requiere la autorización del proveedor.",
                        )
                      : tr(
                          "Recarga simulada con confirmación inmediata. Los puntos son personales.",
                        )}
                  </p>
                </>
              )}
              <button disabled={busy || submitting} className="primary">
                {mode === "offer"
                  ? tr("Enviar solicitud")
                  : mode === "reload"
                    ? data.local
                      ? tr("Continuar con la recarga")
                      : tr("Simular recarga")
                    : mode === "block" || mode === "renew"
                      ? tr(labels[mode])
                      : tr("Guardar")}
              </button>
            </form>
          )}
        </Modal>
      )}
    </>
  );
}
