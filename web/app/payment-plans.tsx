import { useState } from "react";
import { CalendarDays, Plus, X } from "lucide-react";
import { Modal } from "./common";
import { money } from "./model";
import type { Quote, Rate } from "./billing-model";

const values = Array.from({ length: 25 }, (_, i) => i);
export function planName(plan: number) {
  if (plan === 0) return "Aportaciones libres";
  if (plan === 1) return "Pago único";
  return plan + " plazos";
}

export function OfferedPlans({ rate }: { rate: Rate }) {
  const others = rate.plans?.filter((v) => v !== rate.plan);
  if (!others?.length) return null;
  return (
    <small>
      El titular también puede elegir · {others.map(planName).join(" · ")}
    </small>
  );
}

export function PlanEditor() {
  const [base, setBase] = useState(0);
  const [options, setOptions] = useState<number[]>([]);
  const [add, choose] = useState("");
  const available = values.filter((p) => p !== base && !options.includes(p));
  return (
    <div className="stack fee-bands">
      <label>
        Plan inicial
        <select
          name="plan"
          value={base}
          onChange={(e) => {
            const next = Number(e.target.value);
            setBase(next);
            setOptions((old) => old.filter((p) => p !== next));
            choose("");
          }}
        >
          {values.map((p) => (
            <option key={p} value={p}>
              {planName(p)}
            </option>
          ))}
        </select>
      </label>
      {!!available.length && (
        <div className="plan-picker">
          <label>
            Alternativas para el titular
            <select value={add} onChange={(e) => choose(e.target.value)}>
              <option value="">Elige otro plan</option>
              {available.map((p) => (
                <option value={p} key={p}>
                  {planName(p)}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            className="secondary"
            disabled={!add}
            onClick={() => {
              setOptions((old) => [...old, Number(add)].sort((a, b) => a - b));
              choose("");
            }}
          >
            <Plus size={16} /> Añadir
          </button>
        </div>
      )}
      {options.length > 0 && (
        <div className="row bill-wrap">
          {options.map((p) => (
            <div key={p}>
              <input type="hidden" name="plans" value={p} />
              <button
                type="button"
                className="secondary"
                aria-label={"Quitar " + planName(p)}
                onClick={() => setOptions((old) => old.filter((n) => n !== p))}
              >
                {planName(p)}
                <X size={14} />
              </button>
            </div>
          ))}
        </div>
      )}
      <small>
        {options.length
          ? "El titular podrá cambiar de plan desde Mi carnet antes del primer recibo."
          : "Sin alternativas, se conserva el plan inicial para toda la familia."}
      </small>
    </div>
  );
}

const display = (day: string) =>
  new Date(day + "T00:00:00Z").toLocaleDateString("es-ES", {
    dateStyle: "medium",
    timeZone: "UTC",
  });

export function PlanChoice({
  q,
  busy,
  name,
  submit,
}: {
  q: Quote;
  busy: boolean;
  name: string;
  submit: (body: object) => Promise<unknown>;
}) {
  const [open, show] = useState(false);
  const [selected, choose] = useState(q.plan);
  const [error, warn] = useState("");
  const [saved, tell] = useState("");
  if (!q.choices?.length) return null;
  const choice = q.choices.find((v) => v.plan === selected);
  async function save() {
    if (!choice || choice.plan === q.plan || busy) return;
    try {
      await submit({
        action: "choose_plan",
        household: q.household,
        plan: choice.plan,
      });
      show(false);
      tell("Plan guardado · " + planName(choice.plan));
    } catch (e) {
      warn((e as Error).message);
    }
  }
  return (
    <>
      <button
        className="secondary"
        type="button"
        disabled={busy}
        onClick={() => {
          choose(q.plan);
          warn("");
          tell("");
          show(true);
        }}
      >
        <CalendarDays size={16} /> Elegir plan de pago
      </button>
      {saved && <small role="status">{saved}</small>}
      {open && (
        <Modal
          title="Plan de pago"
          close={() => {
            if (!busy) show(false);
          }}
        >
          <div className="bill-form stack">
            <div>
              <strong>
                {name} · {money(q.left)}
              </strong>
              <p>Plan actual · {planName(q.plan)}</p>
              <small>
                {q.title} · hasta el {display(q.due_date)}
              </small>
            </div>
            <label>
              Calendario de la cuota
              <select
                disabled={busy}
                value={selected}
                onChange={(e) => {
                  choose(Number(e.target.value));
                  warn("");
                }}
              >
                {q.choices.map(({ plan }) => (
                  <option value={plan} key={plan}>
                    {planName(plan)}
                  </option>
                ))}
              </select>
            </label>
            <div className="fee-lines stack" aria-live="polite">
              {choice?.schedule.length ? (
                choice.schedule.map(([day, cents], i) => (
                  <div className="line" key={i}>
                    <span>
                      {i + 1} · {display(day)}
                    </span>
                    <strong>{money(cents)}</strong>
                  </div>
                ))
              ) : (
                <p>
                  Elige cuánto aportar en cada pago hasta completar{" "}
                  {money(q.left)}.
                </p>
              )}
            </div>
            <p className="hint">
              Guardar el plan mantiene el total y los puntos. No realiza ningún
              cargo. Podrás cambiarlo hasta que se registre el primer recibo o
              termine el plazo.
            </p>
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            <button
              className="primary"
              type="button"
              disabled={busy || !choice || selected === q.plan}
              onClick={save}
            >
              {busy ? "Guardando…" : "Guardar plan"}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
