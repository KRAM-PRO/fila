import { useState, type FormEvent } from "react";
import { ShieldCheck, Users, LockKeyhole } from "lucide-react";
import { Modal } from "./common";
import { useText } from "./language";
import { type ClubProps, code, when } from "./model";
import { navigate } from "./motion";

export type Supervision = {
  minimum: number | null;
  linked?: number[];
  waiting?: number[];
  family?: { member: number; hint: string; approved: number }[];
};

export function MinorPolicy({ data, busy, submit }: ClubProps) {
  const tr = useText(true);
  const policy = data.club.supervision;
  const [dialog, open] = useState(false);
  const [mode, choose] = useState("holder");
  const [age, setAge] = useState("");
  const [error, fail] = useState("");
  if (!data.rights.admin || !policy) return null;
  const { minimum, linked = [], waiting = [] } = policy;
  const current =
    minimum === null
      ? tr("Pendiente de configurar")
      : minimum === 18
        ? tr("Solo el titular")
        : tr("Edad mínima") + " · " + minimum;
  const next = mode === "holder" ? 18 : Number(age);
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    fail("");
    try {
      await submit(
        { action: "minor_policy", minimum: next },
        tr("Acceso familiar actualizado"),
      );
      open(false);
    } catch (e) {
      fail((e as Error).message);
    }
  }
  return (
    <section className="card padding stack family-access">
      <div className="family-row">
        <div className="row">
          <span className="family-icon">
            <Users size={20} />
          </span>
          <div>
            <h2>{tr("Acceso de menores")}</h2>
            <small>{current}</small>
          </div>
        </div>
        <button
          type="button"
          className="secondary"
          disabled={busy}
          onClick={() => {
            choose(minimum && minimum < 18 ? "child" : "holder");
            setAge(minimum && minimum < 18 ? String(minimum) : "");
            fail("");
            open(true);
          }}
        >
          {tr("Configurar acceso")}
        </button>
      </div>
      <p className="hint">
        {tr(
          minimum === null
            ? "Las cuentas existentes conservan su acceso hasta que elijas una política. Hay que configurarla antes de vincular a otro menor."
            : minimum === 18
              ? "El titular adulto gestiona los carnets. Los menores no entran con su propia cuenta."
              : "Invita al menor como socio. Tras aceptar, el titular autoriza su acceso en Mi cuenta → Acceso familiar.",
        )}
      </p>
      <div className="family-counts">
        <span>
          {tr("Cuentas vinculadas")} <b>{linked.length}</b>
        </span>
        {minimum !== null && (
          <span>
            {tr("Sin acceso")} <b>{waiting.length}</b>
          </span>
        )}
      </div>
      {dialog && (
        <Modal
          title={tr("Acceso de menores")}
          close={() => !busy && open(false)}
        >
          <form className="stack bill-form" onSubmit={save}>
            <label>
              {tr("Gestión de las fichas de menores")}
              <select value={mode} onChange={(e) => choose(e.target.value)}>
                <option value="holder">{tr("Solo el titular")}</option>
                <option value="child">{tr("Cuenta propia supervisada")}</option>
              </select>
            </label>
            {mode === "child" && (
              <label>
                {tr("Edad mínima en años cumplidos")}
                <input
                  type="number"
                  min="1"
                  max="17"
                  step="1"
                  required
                  value={age}
                  onChange={(e) => setAge(e.target.value)}
                />
              </label>
            )}
            <p>
              {tr(
                "La política continúa entre temporadas. La autorización del titular se renueva cada temporada.",
              )}
            </p>
            <div className="note">
              <strong>
                {tr("Cuentas vinculadas")} · {linked.length}
              </strong>
              <p>
                {tr(
                  "Al cambiar la política se cancelan las invitaciones de menores, se retiran sus autorizaciones y se renuevan los QR de las cuentas que pierdan acceso.",
                )}
              </p>
            </div>
            <label className="check">
              <input type="checkbox" required key={next} />
              {tr("Confirmo el cambio para toda la cábila.")}
            </label>
            {error && (
              <p className="error" role="alert">
                {error}
              </p>
            )}
            <button className="primary" disabled={busy || next === minimum}>
              {tr("Guardar")}
            </button>
          </form>
        </Modal>
      )}
    </section>
  );
}

export function FamilyAccess({ data, busy, submit }: ClubProps) {
  const tr = useText(true);
  const [id, select] = useState(0);
  const [error, fail] = useState("");
  const { family = [], minimum } = data.club.supervision || {};
  if (data.rights.supervised)
    return (
      <p className="note">
        {tr(
          "Cuenta supervisada por el titular de tu familia durante esta temporada.",
        )}
      </p>
    );
  if (!family.length || !minimum) return null;
  const selected = family.find((c) => c.member === id);
  const name = (key: number) =>
    data.members.find((m) => m.id === key)?.fullname || "#" + code(key);
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!selected || busy) return;
    const f = new FormData(e.currentTarget);
    fail("");
    try {
      if (selected.approved) {
        await submit(
          { action: "withdraw_minor", member: id },
          tr("Acceso retirado y QR renovado"),
        );
      } else {
        await submit(
          {
            action: "approve_minor",
            consent: {
              member: id,
              minimum,
              email: String(f.get("address") || "").trim(),
              years: Number(f.get("years")),
              confirm: f.has("confirm"),
            },
          },
          tr("Cuenta autorizada para esta temporada"),
        );
      }
      select(0);
    } catch (e) {
      fail((e as Error).message);
    }
  }
  return (
    <section className="card padding stack family-access">
      <div className="row">
        <span className="family-icon">
          <ShieldCheck size={20} />
        </span>
        <div>
          <h2>{tr("Acceso familiar")}</h2>
          <small>
            {tr("Temporada")} {data.season.yr}
          </small>
        </div>
      </div>
      {minimum === 18 ? (
        <p>
          {tr(
            "El titular adulto gestiona los carnets. Los menores no entran con su propia cuenta.",
          )}
        </p>
      ) : (
        <>
          <p className="hint">
            {tr("Edad mínima")} · {minimum}.{" "}
            {tr(
              "Cada autorización permite usar el carnet durante la temporada actual. Puedes retirarla en cualquier momento.",
            )}
          </p>
          {family.map((c) => (
            <div className="family-row family-person" key={c.member}>
              <div>
                <strong>{name(c.member)}</strong>
                <small>
                  {!c.hint
                    ? tr("Sin cuenta vinculada")
                    : c.hint +
                      " · " +
                      (c.approved
                        ? tr("Autorizada") + " · " + when(c.approved)
                        : tr("Sin acceso"))}
                </small>
              </div>
              {c.hint && (
                <button
                  type="button"
                  aria-haspopup="dialog"
                  className={c.approved ? "secondary" : "primary"}
                  disabled={busy}
                  onClick={(event) =>
                    navigate(
                      () => {
                        fail("");
                        select(c.member);
                      },
                      event.currentTarget.parentElement?.querySelector(
                        "strong",
                      ),
                      "child",
                    )
                  }
                >
                  {tr(c.approved ? "Retirar acceso" : "Autorizar")}
                </button>
              )}
            </div>
          ))}
          <p className="hint">
            {tr(
              "Si falta una cuenta, pide a administración una invitación de socio para esa ficha. Actualiza la pantalla cuando la acepte.",
            )}
          </p>
        </>
      )}
      {selected && minimum < 18 && (
        <Modal
          title={tr(selected.approved ? "Retirar acceso" : "Autorizar cuenta")}
          close={() => !busy && select(0)}
        >
          <form
            onSubmit={save}
            className="stack bill-form"
            key={String(id) + "-" + selected.approved}
          >
            <div className="note">
              <b className="child-name">{name(id)}</b>
              <p>
                {selected.hint} · {tr("Temporada")} {data.season.yr}
              </p>
            </div>
            {selected.approved ? (
              <>
                <p>
                  {tr(
                    "Se cerrará el acceso a esta cábila y se renovará el QR. El saldo se conserva. Sustituye las copias impresas.",
                  )}
                </p>
                <label className="check">
                  <input type="checkbox" required />
                  {tr("Confirmo que quiero retirar esta autorización.")}
                </label>
              </>
            ) : (
              <>
                <label>
                  {tr("Correo de la cuenta del menor")}
                  <input
                    type="email"
                    name="address"
                    required
                    autoComplete="off"
                    maxLength={254}
                  />
                </label>
                <label>
                  {tr("Años cumplidos")} · {minimum}–17
                  <input
                    type="number"
                    name="years"
                    min={minimum}
                    max={17}
                    required
                    step="1"
                  />
                </label>
                <p className="hint">
                  {tr(
                    "Solo se guarda el mínimo autorizado, junto con las cuentas, la temporada y la fecha de aprobación.",
                  )}
                </p>
                <label className="check">
                  <input type="checkbox" name="confirm" required />
                  {tr(
                    "Confirmo la edad indicada y autorizo el acceso bajo mi supervisión.",
                  )}
                </label>
              </>
            )}
            {error && (
              <p className="error" role="alert">
                {error}
              </p>
            )}
            <button type="submit" className="primary" disabled={busy}>
              {selected.approved ? (
                <LockKeyhole size={16} />
              ) : (
                <ShieldCheck size={16} />
              )}
              {tr(selected.approved ? "Retirar acceso" : "Autorizar cuenta")}
            </button>
          </form>
        </Modal>
      )}
    </section>
  );
}
