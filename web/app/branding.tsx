import { LanguageButton } from "./language-editor";
import { useText } from "./language";
import { useState, useRef, useEffect, CSSProperties } from "react";
import {
  Check,
  UploadCloud,
  ImagePlus,
  Trash2,
  CircleAlert,
  Sun,
  Moon,
  Castle,
  Flag,
  Undo2,
  QrCode,
  Palette,
  Type,
  Banknote,
  LoaderCircle,
} from "lucide-react";
import { Org, Season } from "./model";
import type { Save } from "./forms";
import { Emblem } from "./common";
import { Scene } from "./scene";
import { KitFields, SamplePaper, type Sample } from "./kit";

const colours = [
  "#126653",
  "#20549a",
  "#644498",
  "#983e37",
  "#ae511d",
  "#25304c",
];
const presets = [
  ["luna", "Luna", Moon],
  ["sol", "Sol", Sun],
  ["torre", "Torre", Castle],
  ["bandera", "Bandera", Flag],
] as const;

export function logoUrl(org: Org, side = 192) {
  return org.revision
    ? "/api/demo/" + org.org + "/icon/" + org.revision + "/" + side
    : "";
}
export function contrast(hex: string) {
  const linear = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) =>
      v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4),
    );
  return linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722 > 0.179
    ? "#101614"
    : "#fff";
}
export function identity(accent: string): CSSProperties {
  const bright = contrast(accent) !== "#fff";
  return {
    "--accent": accent,
    "--ink": contrast(accent),
    "--legible": bright
      ? "color-mix(in srgb, var(--accent) 45%, #0c2023)"
      : accent,
  } as CSSProperties;
}
export function AppIdentity({ org }: { org: Org }) {
  useEffect(() => {
    function link(rel: string, href: string, type: string, sizes?: string) {
      let el = document.querySelector<HTMLLinkElement>(
        'head link[rel="' + rel + '"]',
      );
      if (!el) {
        el = document.createElement("link");
        el.rel = rel;
        document.head.appendChild(el);
      }
      el.href = href;
      el.type = type;
      if (sizes) el.sizes.value = sizes;
    }
    const revision =
      org.revision || "preset-" + org.emblem + "-" + org.accent.slice(1);
    const base = "/api/demo/" + org.org + "/icon/" + revision + "/";
    link("icon", base + "64", "image/png", "64x64");
    link("apple-touch-icon", base + "180", "image/png", "180x180");
    link(
      "manifest",
      "/api/demo/" +
        org.org +
        "/manifest.webmanifest?v=" +
        revision +
        "-" +
        org.accent.slice(1),
      "application/manifest+json",
    );
    let theme = document.querySelector<HTMLMetaElement>(
      'meta[name="theme-color"]',
    );
    if (!theme) {
      theme = document.createElement("meta");
      theme.name = "theme-color";
      document.head.appendChild(theme);
    }
    theme.content = org.accent;
    document.title = org.label + " · Filà";
    const url = new URL(location.href);
    url.searchParams.set("cabila", org.org);
    if (url.href !== location.href)
      history.replaceState(history.state, "", url);
  }, [org]);
  return null;
}

export function ThemeButton() {
  const [dark, setDark] = useState(false);
  useEffect(() => {
    const theme = localStorage.getItem("fila-theme");
    const useDark = theme
      ? theme === "dark"
      : window.matchMedia("(prefers-color-scheme: dark)").matches;
    setDark(useDark);
    document.documentElement.dataset.mode = useDark ? "dark" : "light";
  }, []);
  const label = dark ? "Usar modo claro" : "Usar modo oscuro";
  return (
    <button
      type="button"
      className="icon mode"
      aria-label={label}
      title={label}
      onClick={() => {
        const mode = dark ? "light" : "dark";
        document.documentElement.dataset.mode = mode;
        localStorage.setItem("fila-theme", mode);
        setDark(!dark);
      }}
    >
      {dark ? <Sun size={18} /> : <Moon size={18} />}
    </button>
  );
}

export function Config({
  save,
  org,
  season,
  busy,
  archived,
}: {
  save: Save;
  org: Org;
  season: Season;
  busy: boolean;
  archived: boolean;
}) {
  const tr = useText();

  const [accent, setAccent] = useState(org.accent),
    [hex, setHex] = useState(org.accent);
  const [emblem, setEmblem] = useState(org.emblem);
  const [logo, setLogo] = useState<string | undefined>(undefined);
  const [fileName, setFilename] = useState("");
  const [loading, setLoading] = useState(false),
    [error, setError] = useState(""),
    [over, setOver] = useState(false);
  const [starts, setStarts] = useState(season.starts),
    [ends, setEnds] = useState(season.ends);
  const [methods, setMethods] = useState(season.methods.split(","));
  const [page, setPage] = useState(0);
  const [kit, setKit] = useState(org.kit);
  const [sample, inspect] = useState<Sample>("ticket");
  const kitChanged = JSON.stringify(kit) !== JSON.stringify(org.kit);
  const input = useRef<HTMLInputElement>(null);
  const image =
    logo === undefined
      ? logoUrl(org, 512)
      : logo
        ? "data:image/png;base64," + logo
        : "";
  const modified =
    kitChanged ||
    accent !== org.accent ||
    emblem !== org.emblem ||
    logo !== undefined ||
    hex !== accent ||
    starts !== season.starts ||
    ends !== season.ends ||
    methods.join(",") !== season.methods;
  const disabled = busy || archived || loading;
  const useColour = (v: string) => {
    setHex(v);
    if (/^#[a-f0-9]{6}$/i.test(v)) setAccent(v);
  };
  function revert() {
    useColour(org.accent);
    setKit(org.kit);
    setEmblem(org.emblem);
    setLogo(undefined);
    setFilename("");
    setError("");
    setStarts(season.starts);
    setEnds(season.ends);
    setMethods(season.methods.split(","));
  }
  function choosePreset(value: string) {
    setEmblem(value);
    setLogo(org.revision ? "" : undefined);
    setFilename("");
    setError("");
  }
  async function upload(file?: File) {
    if (!file || disabled) return;
    setError("");
    if (file.size === 0 || file.size > 2 * 1024 * 1024) {
      setError("Elige un archivo de hasta 2 MB que tenga contenido.");
      return;
    }
    setLoading(true);
    try {
      const res = await fetch("/api/demo/icon/preview", {
        method: "POST",
        headers: {
          "Content-Type": "application/octet-stream",
          "x-fila-client": "web",
          "x-fila-org": org.org,
        },
        body: file,
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.png)
        throw Error(data.error || "No se pudo procesar la imagen.");
      setLogo(data.png);
      setFilename(file.name);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setLoading(false);
    }
  }
  return (
    <form
      className="customize"
      onSubmit={async (e) => {
        e.preventDefault();
        if (disabled || !modified) return;
        if (hex !== accent) {
          setPage(0);
          setError("Introduce un color con seis dígitos, por ejemplo #126653.");
          return;
        }
        if (
          [
            kit.card_title,
            kit.welcome,
            kit.report,
            kit.signature,
            kit.ticket,
          ].some((s) =>
            /[<>\u0000-\u001f\u007f-\u009f\u2028-\u202e\u2066-\u2069]/.test(s),
          )
        ) {
          setPage(2);
          setError("Revisa los textos del diseño.");
          return;
        }
        if (!starts || !ends || starts > ends || !methods.length) {
          setPage(1);
          setError(
            "Revisa el periodo y selecciona al menos un método de pago.",
          );
          return;
        }
        setError("");
        const done = await save(
          {
            action: "settings",
            starts,
            ends,
            methods,
            accent,
            emblem,
            logo,
            kit,
          },
          "Configuración guardada",
        );
        if (done) {
          setLogo(undefined);
          setFilename("");
        }
      }}
    >
      <div className="settings-tabs">
        <button
          type="button"
          aria-pressed={page === 0}
          onClick={() => {
            setPage(0);
            setError("");
          }}
        >
          <Palette size={17} />
          {tr("Icono y color")}
        </button>
        <button
          type="button"
          aria-pressed={page === 2}
          onClick={() => {
            setPage(2);
            setError("");
          }}
        >
          <Type size={17} /> {tr("Diseño y textos")}
        </button>
        <button
          type="button"
          aria-pressed={page === 1}
          onClick={() => {
            setPage(1);
            setError("");
          }}
        >
          <Banknote size={18} />
          {tr("Cobros")}
        </button>
        {org.rights.admin && (
          <LanguageButton
            org={org.org}
            label={org.label}
            disabled={disabled || modified}
          />
        )}
      </div>
      <div className={"design-grid" + (page === 1 ? " billing-only" : "")}>
        <section className="card padding editor">
          {page === 2 ? (
            <KitFields
              kit={kit}
              accent={accent}
              disabled={disabled}
              update={setKit}
              inspect={inspect}
            />
          ) : page === 0 ? (
            <fieldset disabled={disabled}>
              <h2>{tr("Icono de la cábila")}</h2>
              <input
                ref={input}
                hidden
                type="file"
                aria-label={tr("Subir imagen o SVG")}
                accept=".png,.jpg,.jpeg,.svg,.webp,image/png,image/jpeg,image/svg+xml,image/webp"
                onChange={(e) => {
                  upload(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              <div
                className={"drop" + (over ? " dragging" : "")}
                onDragOver={(e) => {
                  e.preventDefault();
                  if (!disabled) setOver(true);
                }}
                onDragLeave={() => setOver(false)}
                onDrop={(e) => {
                  e.preventDefault();
                  setOver(false);
                  upload(e.dataTransfer.files[0]);
                }}
              >
                <button
                  type="button"
                  className="drop-main"
                  onClick={() => input.current?.click()}
                >
                  <span className="upload-sample">
                    {loading ? (
                      <LoaderCircle className="spinner" />
                    ) : image ? (
                      <img alt={tr("Icono seleccionado")} src={image} />
                    ) : (
                      <UploadCloud size={26} />
                    )}
                  </span>
                  <span className="drop-copy">
                    <b>
                      {loading
                        ? tr("Preparando icono…")
                        : image
                          ? fileName || "Icono personalizado"
                          : tr("Sube una imagen o arrástrala aquí")}
                    </b>
                    <small>{tr("PNG, JPG, WebP o SVG · Máximo 2 MB")}</small>
                    {image && (
                      <span className="inline-link">
                        <ImagePlus size={14} />
                        {tr("Cambiar imagen")}
                      </span>
                    )}
                  </span>
                </button>
                {image && (
                  <button
                    type="button"
                    className="icon"
                    aria-label={tr("Quitar imagen")}
                    title={tr("Quitar imagen")}
                    onClick={() => choosePreset(emblem)}
                  >
                    <Trash2 size={17} />
                  </button>
                )}
              </div>
              <div>
                <p className="control-label">{tr("O elige un icono")}</p>
                <div className="presets">
                  {presets.map(([value, name, Icon]) => (
                    <button
                      type="button"
                      key={value}
                      aria-label={name}
                      title={name}
                      aria-pressed={!image && value === emblem}
                      onClick={() => choosePreset(value)}
                    >
                      <Icon size={20} />
                      <span>{name}</span>
                    </button>
                  ))}
                </div>
              </div>
              <div className="divider" />
              <h2>{tr("Color principal")}</h2>
              <div className="colour-line">
                <div className="swatches">
                  {colours.map((v) => (
                    <button
                      type="button"
                      aria-label={"Color " + v}
                      key={v}
                      style={{ background: v, color: contrast(v) }}
                      aria-pressed={v === accent.toLowerCase()}
                      onClick={() => useColour(v)}
                    >
                      {accent.toLowerCase() === v && <Check size={17} />}
                    </button>
                  ))}
                </div>
                <div className="hex">
                  <input
                    type="color"
                    aria-label={tr("Elegir color")}
                    value={accent}
                    onChange={(e) => useColour(e.target.value)}
                  />
                  <input
                    aria-label={tr("Código de color")}
                    value={hex}
                    maxLength={7}
                    spellCheck={false}
                    onChange={(e) => useColour(e.target.value)}
                  />
                </div>
              </div>
            </fieldset>
          ) : (
            <fieldset disabled={disabled}>
              <h2>{tr("Periodo de pago")}</h2>
              <div className="fields">
                <label>
                  {tr("Inicio")}
                  <input
                    name="starts"
                    type="date"
                    required
                    value={starts}
                    onChange={(e) => setStarts(e.target.value)}
                  />
                </label>
                <label>
                  {tr("Fin")}
                  <input
                    name="ends"
                    type="date"
                    required
                    value={ends}
                    onChange={(e) => setEnds(e.target.value)}
                  />
                </label>
              </div>
              <div className="divider" />
              <h2>{tr("Métodos de pago de cuotas")}</h2>
              <div className="checks">
                {["Efectivo", "TPV", "Domiciliación"]
                  .filter(
                    (m) =>
                      m === "Efectivo" ||
                      (m === "TPV" ? org.rights.fee_tpv : org.rights.debit),
                  )
                  .map((s) => (
                    <label key={s} className="check">
                      <input
                        type="checkbox"
                        checked={methods.includes(s)}
                        onChange={(e) =>
                          setMethods(
                            e.target.checked
                              ? [...methods, s]
                              : methods.filter((m) => m !== s),
                          )
                        }
                      />
                      {s}
                    </label>
                  ))}
              </div>
            </fieldset>
          )}
          {error && (
            <div className="error" role="alert">
              <CircleAlert size={18} />
              {error}
            </div>
          )}
          {!archived && (
            <div className="action-strip">
              <button
                className="undo"
                type="button"
                disabled={!modified || disabled}
                onClick={revert}
              >
                <Undo2 size={15} /> {tr("Deshacer")}
              </button>
              <button className="primary" disabled={!modified || disabled}>
                {busy ? tr("Guardando…") : tr("Guardar cambios")}
              </button>
            </div>
          )}
        </section>
        {page !== 1 && (
          <section
            className="card padding live"
            style={identity(accent)}
            data-font={kit.font}
          >
            <div className="line">
              <h2>{tr("Vista previa")}</h2>
              <span className="live-tag">
                <i />
                {tr("En directo")}
              </span>
            </div>
            <div className="kit-surface kit-example" data-bg={kit.backdrop}>
              {!!kit.welcome && <p className="kit-greeting">{kit.welcome}</p>}
              <div
                className="sample-pass"
                style={identity(kit.card_color || accent)}
                data-motif={kit.motif}
              >
                {!kit.motif && <Scene />}
                <div className="row">
                  <Emblem type={emblem} src={image} />
                  <span>{org.label}</span>
                </div>
                <div className="sample-person">
                  <small>{kit.card_title || "Carnet de socio"}</small>
                  <strong>Marina Ferrer</strong>
                  <span>{tr("Socio #001")}</span>
                </div>
                <span className="mini-qr" aria-hidden="true">
                  <QrCode size={42} />
                </span>
              </div>
            </div>
            {page === 2 ? (
              <SamplePaper
                kit={kit}
                name={org.label}
                year={season.yr}
                sample={sample}
                inspect={inspect}
              />
            ) : (
              <div className="examples">
                <div>
                  <span className="phone-icon">
                    <Emblem type={emblem} src={image} />
                  </span>
                  <small>{tr("Aplicación")}</small>
                </div>
                <div>
                  <div className="tiny-tab">
                    <Emblem type={emblem} src={image} />
                    <span>{org.label}</span>
                  </div>
                  <small>{tr("Pestaña del navegador")}</small>
                </div>
              </div>
            )}
            <p className="hint">
              {tr("Los cambios se aplican a")} {org.label}{" "}
              {tr("en todas las temporadas al guardar.")}
            </p>
          </section>
        )}
      </div>
    </form>
  );
}
