import { useText } from "./language";
import { useState } from "react";
import { CalendarDays, Plus, X } from "lucide-react";
import { Modal } from "./common";
import { money } from "./model";
import type { Quote, Rate } from "./billing-model";

const values = Array.from({ length: 25 }, (_, i) => i);
function planName(plan: number, tr: (key: string) => string) {
  if (plan === 0) return tr("Aportaciones libres");
  if (plan === 1) return tr("Pago único");
  return plan + " " + tr("plazos");
}

export function OfferedPlans({ rate }: { rate: Rate }) {
  const tr = useText();

  const others = rate.plans?.filter((v) => v !== rate.plan);
  if (!others?.length) return null;
  return (
    <small>
      {tr("El titular también puede elegir ·")}{" "}
      {others.map((p) => planName(p, tr)).join(" · ")}
    </small>
  );
}

export function PlanEditor() {
  const tr = useText();

  const [base, setBase] = useState(0);
  const [options, setOptions] = useState<number[]>([]);
  const [add, choose] = useState("");
  const available = values.filter((p) => p !== base && !options.includes(p));
  return (
    <div className="stack fee-bands">
      <label>
        {tr("Plan inicial")}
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
              {planName(p, tr)}
            </option>
          ))}
        </select>
      </label>
      {!!available.length && (
        <div className="plan-picker">
          <label>
            {tr("Alternativas para el titular")}
            <select value={add} onChange={(e) => choose(e.target.value)}>
              <option value="">{tr("Elige otro plan")}</option>
              {available.map((p) => (
                <option value={p} key={p}>
                  {planName(p, tr)}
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
            <Plus size={16} /> {tr("Añadir")}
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
                aria-label={tr("Quitar") + " " + planName(p, tr)}
                onClick={() => setOptions((old) => old.filter((n) => n !== p))}
              >
                {planName(p, tr)}
                <X size={14} />
              </button>
            </div>
          ))}
        </div>
      )}
      <small>
        {options.length
          ? tr(
              "El titular podrá cambiar de plan desde Mi carnet antes del primer recibo.",
            )
          : tr(
              "Sin alternativas, se conserva el plan inicial para toda la familia.",
            )}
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
  const tr = useText();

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
      tell(tr("Plan guardado") + " · " + planName(choice.plan, tr));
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
        <CalendarDays size={16} /> {tr("Elegir plan de pago")}
      </button>
      {saved && <small role="status">{saved}</small>}
      {open && (
        <Modal
          title={tr("Plan de pago")}
          close={() => {
            if (!busy) show(false);
          }}
        >
          <div className="bill-form stack">
            <div>
              <strong>
                {name} · {money(q.left)}
              </strong>
              <p>
                {tr("Plan actual ·")} {planName(q.plan, tr)}
              </p>
              <small>
                {q.title} {tr("· hasta el")} {display(q.due_date)}
              </small>
            </div>
            <label>
              {tr("Calendario de la cuota")}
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
                    {planName(plan, tr)}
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
                  {tr("Elige cuánto aportar en cada pago hasta completar")}{" "}
                  {money(q.left)}.
                </p>
              )}
            </div>
            <p className="hint">
              {tr(
                "Guardar el plan mantiene el total y los puntos. No realiza ningún cargo. Podrás cambiarlo hasta que se registre el primer recibo o termine el plazo.",
              )}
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
              {busy ? tr("Guardando…") : tr("Guardar plan")}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
