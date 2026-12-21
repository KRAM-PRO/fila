import { useText } from "./language";
import type { BrandKit } from "./model";
import { Mail, ReceiptText, FileText } from "lucide-react";

export type Sample = "ticket" | "signature" | "report";
const samples = [
  ["ticket", "Ticket", ReceiptText],
  ["signature", "Correo", Mail],
  ["report", "Informe", FileText],
] as const;
const fonts = [
  ["", "Manrope"],
  ["system", "Sistema"],
  ["serif", "Clásica"],
];
const backdrops = [
  ["", "Neutro"],
  ["mist", "Bruma"],
  ["sand", "Arena"],
  ["dots", "Puntos"],
];
const motifs = [
  ["", "Castillo"],
  ["bands", "Franjas"],
  ["solid", "Liso"],
];

export function KitFields({
  kit,
  accent,
  disabled,
  update,
  inspect,
}: {
  kit: BrandKit;
  accent: string;
  disabled: boolean;
  update: (kit: BrandKit) => void;
  inspect: (view: Sample) => void;
}) {
  const tr = useText();

  function choice(
    key: "font" | "backdrop" | "motif",
    label: string,
    values: string[][],
  ) {
    return (
      <div role="group" aria-label={label} className="kit-choice">
        <span>{label}</span>
        <div>
          {values.map(([value, name]) => (
            <button
              type="button"
              className="kit-pill"
              data-font={key === "font" ? value : undefined}
              key={value}
              onClick={() => update({ ...kit, [key]: value })}
              aria-pressed={kit[key] === value}
            >
              {key === "backdrop" && (
                <i aria-hidden className="kit-surface" data-bg={value} />
              )}
              {name}
            </button>
          ))}
        </div>
      </div>
    );
  }
  function field(
    key: "welcome" | "card_title" | Sample,
    label: string,
    hint: string,
    max: number,
  ) {
    const invalid =
      /[<>\u0000-\u001f\u007f-\u009f\u2028-\u202e\u2066-\u2069]/.test(kit[key]);
    return (
      <label className="kit-input">
        <span>
          {label}
          <small>
            {kit[key].length}/{max}
          </small>
        </span>
        <input
          type="text"
          maxLength={max}
          autoComplete="off"
          placeholder={hint}
          value={kit[key]}
          aria-invalid={invalid}
          onChange={(e) => update({ ...kit, [key]: e.target.value })}
          onFocus={() => {
            if (key !== "welcome" && key !== "card_title") inspect(key);
          }}
        />
        {invalid && (
          <small role="alert">
            {tr(
              "Escribe en una línea, sin etiquetas ni caracteres de control.",
            )}
          </small>
        )}
      </label>
    );
  }
  return (
    <fieldset disabled={disabled}>
      <h2>{tr("Aplicación")}</h2>
      {choice("font", "Tipografía", fonts)}
      {choice("backdrop", "Fondo de pantalla", backdrops)}
      {field("welcome", "Bienvenida", "Os esperamos en la cábila", 140)}
      <div className="divider" />
      <h2>{tr("Carnet de socio")}</h2>
      {choice("motif", "Diseño del carnet web", motifs)}
      <div className="kit-ink">
        <label>
          <input
            type="color"
            value={kit.card_color || accent}
            aria-label={tr("Color del carnet")}
            onChange={(e) => update({ ...kit, card_color: e.target.value })}
          />
          {kit.card_color || accent}
        </label>
        <button
          className="link"
          type="button"
          disabled={!kit.card_color}
          onClick={() => update({ ...kit, card_color: "" })}
        >
          {kit.card_color
            ? tr("Vincular al principal")
            : tr("Usa el color principal")}
        </button>
      </div>
      {field("card_title", "Título del carnet", "Carnet de socio", 32)}
      <div className="divider" />
      <h2>{tr("Documentos y comunicaciones")}</h2>
      {field("ticket", "Pie de ticket", "Gracias por tu visita", 72)}
      {field("signature", "Firma de correo", "La junta directiva", 120)}
      {field("report", "Encabezado de asamblea", "Informe económico", 80)}
      <p className="hint">
        {tr(
          "Deja en blanco los textos que no quieras añadir. La bienvenida y el pie de ticket también se muestran a invitados.",
        )}
      </p>
    </fieldset>
  );
}

export function SamplePaper({
  kit,
  name,
  sample,
  inspect,
  year,
}: {
  kit: BrandKit;
  name: string;
  sample: Sample;
  inspect: (view: Sample) => void;
  year: number;
}) {
  const tr = useText();

  return (
    <div className="kit-samples">
      <div role="group" aria-label={tr("Vista previa del documento")}>
        {samples.map(([value, label, Icon]) => (
          <button
            key={value}
            type="button"
            className="kit-pill"
            aria-pressed={sample === value}
            onClick={() => inspect(value)}
          >
            <Icon size={15} />
            {label}
          </button>
        ))}
      </div>
      <div className={"kit-sheet kit-" + sample}>
        {sample === "ticket" ? (
          <>
            <strong>
              {name} {tr("· Ticket #24")}
            </strong>
            <div className="line">
              <span>{tr("2 × Agua")}</span>
              <b>4 pt</b>
            </div>
            <small>{tr("Ticket interno · Sin valor fiscal")}</small>
            {!!kit.ticket && <span>{kit.ticket}</span>}
          </>
        ) : sample === "signature" ? (
          <>
            <strong>{tr("Convocatoria de asamblea")}</strong>
            <span>
              {tr("Nos vemos el viernes a las 19 h en la sede de")} {name}.
            </span>
            {!!kit.signature && <p>{kit.signature}</p>}
          </>
        ) : (
          <>
            {kit.report && <b>{kit.report}</b>}
            <strong>
              {name} · {year - 1} / {year}
            </strong>
            <div className="line">
              <span>{tr("Ingresos")}</span>
              <b>3.240 €</b>
            </div>
            <div className="line">
              <span>{tr("Gastos")}</span>
              <b>1.920 €</b>
            </div>
            <div className="line">
              <strong>{tr("Resultado")}</strong>
              <strong>1.320 €</strong>
            </div>
          </>
        )}
      </div>
      <small>{tr("Vista de ejemplo con datos ficticios")}</small>
    </div>
  );
}
