import { useState } from "react";
import { useText } from "./language";
import { type Data, when } from "./model";

type Destination = {
  data: Data;
  refund?: { kind: "fee" | "entry"; source: string };
};

export function CashDestination({ data, refund }: Destination) {
  const tr = useText(true);
  const { pos, inventory } = data;
  const required = refund
    ? pos?.linked?.[refund.kind]?.includes(refund.source)
    : pos?.config.integrated;
  if (!required) return null;
  const available = pos.tills.filter((t) => t.available);
  return (
    <div className="cash-destination">
      <label>
        {tr(refund ? "Caja de la devolución" : "Caja del cobro")}
        <select name="till" required defaultValue="">
          <option value="" disabled>
            {tr(
              available.length ? "Selecciona la caja" : "Sin caja disponible",
            )}
          </option>
          {available.map((t) => (
            <option value={t.id} key={t.id}>
              {inventory?.sites?.[t.site] || t.site} · {when(t.opened)}
            </option>
          ))}
        </select>
      </label>
      {!available.length ? (
        <p role="status" className="hint">
          {tr("Abre una caja en tu turno desde Caja y tickets para continuar.")}
        </p>
      ) : refund ? (
        <label className="check">
          <input type="checkbox" required />
          {tr("Confirmo la devolución del efectivo desde esta caja.")}
        </label>
      ) : null}
    </div>
  );
}

export function CashMethod({
  data,
  methods,
  label,
}: {
  data: Data;
  methods: Record<string, string>;
  label: string;
}) {
  const tr = useText(true);
  const [picked, choose] = useState("");
  const method = Object.hasOwn(methods, picked)
    ? picked
    : Object.keys(methods)[0] || "";
  return (
    <>
      <label>
        {label}
        <select
          name="method"
          value={method}
          onChange={(e) => choose(e.target.value)}
          required
        >
          {Object.entries(methods).map(([v, text]) => (
            <option key={v} value={v}>
              {tr(text)}
            </option>
          ))}
        </select>
      </label>
      {method === "Efectivo" && <CashDestination data={data} />}
    </>
  );
}
