import { useText } from "./language";
import { OfferedPlans } from "./payment-plans";
import { FormEvent, useState } from "react";
import { Calculator, Check, Plus, Trash2 } from "lucide-react";
import { code, Data, money, number } from "./model";
import type { Band, BillResult, Calculation, Rate } from "./billing-model";

export function readBands(form: FormData): Band[] {
  return form.getAll("band").map((id) => ({
    from: Number(form.get("from-" + id)),
    to: Number(form.get("to-" + id)),
    cents: Math.round(Number(form.get("cents-" + id)) * 100),
    bonus: Number(form.get("bonus-" + id)),
  }));
}

export function AgeEditor() {
  const tr = useText();

  const [rows, setRows] = useState<number[]>([]);
  return (
    <div className="stack fee-bands">
      <div className="line bill-wrap">
        <strong>{tr("Tramos de edad")}</strong>
        <button
          className="secondary"
          type="button"
          disabled={rows.length >= 24}
          onClick={() => setRows((prev) => [...prev, Math.max(0, ...prev) + 1])}
        >
          <Plus size={16} /> {tr("Añadir tramo")}
        </button>
      </div>
      <p className="hint">
        {tr(
          "Cada tramo sustituye el suplemento por adulto o menor y añade puntos por persona. Las edades de inicio y fin están incluidas. Fuera de los tramos se aplica la tarifa general.",
        )}
      </p>
      {rows.map((id, i) => (
        <div className="fee-band stack" key={id}>
          <input type="hidden" name="band" value={id} />
          <div className="line">
            <b>
              {tr("Tramo")} {i + 1}
            </b>
            <button
              type="button"
              className="link"
              aria-label={"Quitar tramo " + (i + 1)}
              onClick={() => setRows((prev) => prev.filter((k) => k !== id))}
            >
              <Trash2 size={15} />
              {tr("Quitar")}
            </button>
          </div>
          <div className="fields">
            <label>
              {tr("Desde (años)")}
              <input
                type="number"
                min={0}
                max={130}
                step={1}
                required
                name={"from-" + id}
              />
            </label>
            <label>
              {tr("Hasta (años)")}
              <input
                type="number"
                min={0}
                max={130}
                step={1}
                required
                name={"to-" + id}
              />
            </label>
            <label>
              {tr("Por persona (€)")}
              <input
                type="number"
                min={0}
                max={1000000}
                step="0.01"
                required
                name={"cents-" + id}
              />
            </label>
            <label>
              {tr("Puntos extra")}
              <input
                type="number"
                min={0}
                max={1000000}
                step={1}
                required
                defaultValue="0"
                name={"bonus-" + id}
              />
            </label>
          </div>
        </div>
      ))}
    </div>
  );
}

export function Breakdown({ value: c }: { value: Calculation }) {
  const tr = useText();

  return (
    <div className="fee-lines stack">
      <div className="line">
        <span>
          {tr("Base ·")} {number(c.base_award)} pt
        </span>
        <strong>{money(c.base)}</strong>
      </div>
      {c.lines.map((line) => (
        <div className="line" key={line.label}>
          <div>
            <span>{line.label}</span>
            <small>
              {line.count} × {money(line.cents)}
              {line.bonus > 0 &&
                " · +" + number(line.count * line.bonus) + " pt"}
            </small>
          </div>
          <strong>{money(line.count * line.cents)}</strong>
        </div>
      ))}
      {c.discount > 0 && (
        <div className="line">
          <span>{tr("Descuento fijo")}</span>
          <strong>−{money(c.discount)}</strong>
        </div>
      )}
      {c.discount_bp > 0 && (
        <div className="line">
          <span>
            {tr("Descuento ·")} {number(c.discount_bp / 100)} %
          </span>
          <strong>−{money(c.reduction)}</strong>
        </div>
      )}
      <div className="line fee-result">
        <b>
          {tr("Cuota inicial ·")} {number(c.award)} pt
        </b>
        <strong>{money(c.due)}</strong>
      </div>
    </div>
  );
}

export function AssignFee({
  data,
  target,
  submit,
  done,
  busy,
}: {
  data: Data;
  target: string;
  submit: (body: object) => Promise<BillResult>;
  done: () => void;
  busy: boolean;
}) {
  const tr = useText();

  const [household, select] = useState(0);
  const [alert, tell] = useState("");
  const [preview, setPreview] = useState<{
    calculation: Calculation;
    approval: string;
  }>();
  const rate: Rate | undefined = data.billing.rates.find(
    (v) => v.code === target,
  )?.rate;
  if (!rate) return <p>{tr("Este tipo de cuota ya no está disponible.")}</p>;
  const booked = new Set(data.billing.receipts.map((r) => r.household));
  const options = data.members.filter(
    (m) =>
      m.id === m.household &&
      m.enabled &&
      !booked.has(m.id) &&
      data.fees.some((f) => f.household === m.id && !f.paid),
  );
  const people = data.members.filter(
    (m) => m.household === household && m.enabled,
  );
  const required = people.filter((m) =>
    rate.bands?.some((b) => (m.minor ? b.from < 18 : b.to >= 18)),
  );
  const original = data.fees.find((f) => f.household === household);
  const countOk = people.length >= rate.min && people.length <= rate.max;
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    tell("");
    if (busy || !household || !countOk) return;
    const form = new FormData(e.currentTarget);
    const ages = required.map((m) => [m.id, Number(form.get("age-" + m.id))]);
    const v = { household, code: target, ages };
    try {
      if (preview) {
        await submit({ ...v, action: "assign", approval: preview.approval });
        done();
      } else {
        const { calculation, approval } = await submit({
          ...v,
          action: "estimate",
        });
        if (!calculation || !approval)
          throw Error("No se pudo calcular la cuota.");
        setPreview({ calculation, approval });
      }
    } catch (error) {
      setPreview(undefined);
      tell((error as Error).message);
    }
  }
  return (
    <form
      className="bill-form stack"
      onSubmit={save}
      onChange={() => {
        setPreview(undefined);
        tell("");
      }}
    >
      <div>
        <h3>{rate.title}</h3>
        <small>
          {tr("De")} {rate.min} {tr("a")} {rate.max} {tr("integrantes ·")}{" "}
          {rate.plan === 0
            ? tr("Aportaciones libres")
            : rate.plan === 1
              ? tr("Pago único")
              : rate.plan + " plazos"}
        </small>
        <OfferedPlans rate={rate} />
      </div>
      {!options.length ? (
        <p className="hint">{tr("No quedan familias activas sin recibos.")}</p>
      ) : (
        <>
          <label>
            {tr("Responsable")}
            <select
              name="household"
              required
              disabled={busy}
              value={household || ""}
              onChange={(e) => select(Number(e.target.value))}
            >
              <option value="" disabled>
                {tr("Elige una cuota sin cobros")}
              </option>
              {options.map((m) => (
                <option key={m.id} value={m.id}>
                  #{code(m.id)} · {m.fullname}
                </option>
              ))}
            </select>
          </label>
          {original && (
            <p className="hint">
              {tr("Cuota actual ·")} {money(original.due)} ·{" "}
              {number(original.award)} pt · {people.length}{" "}
              {tr("integrantes activos")}
            </p>
          )}
          {!!household && !countOk && (
            <p className="note">
              {tr(
                "La cantidad de integrantes queda fuera de los límites de esta tarifa.",
              )}
            </p>
          )}
          {countOk && required.length > 0 && (
            <>
              <p className="hint">
                {tr(
                  "Indica los años cumplidos hoy. Solo se piden edades cuando pueden cambiar la tarifa. El desglose conserva importes por tramo sin guardar las edades exactas.",
                )}
              </p>
              <div className="fields">
                {required.map((m) => (
                  <label key={m.id}>
                    {m.fullname} · {m.minor ? tr("menor") : tr("adulto")}
                    <input
                      type="number"
                      inputMode="numeric"
                      name={"age-" + m.id}
                      required
                      disabled={busy}
                      step={1}
                      min={m.minor ? 0 : 18}
                      max={m.minor ? 17 : 130}
                      placeholder={tr("Edad en años")}
                      autoComplete="off"
                    />
                  </label>
                ))}
              </div>
            </>
          )}
          {alert && (
            <p className="error" role="alert">
              {alert}
            </p>
          )}
          {preview && (
            <div aria-live="polite">
              <Breakdown value={preview.calculation} />
              <p className="hint">
                {tr(
                  "Al confirmar se sustituyen el importe, los puntos y el calendario. Los puntos de cuota se habilitan cuando se completa el pago.",
                )}
              </p>
            </div>
          )}
          <button className="primary" type="submit" disabled={busy || !countOk}>
            {preview ? <Check size={17} /> : <Calculator size={17} />}
            {busy
              ? tr("Procesando…")
              : preview
                ? "Confirmar cuota de " + money(preview.calculation.due)
                : tr("Calcular cuota")}
          </button>
        </>
      )}
    </form>
  );
}
