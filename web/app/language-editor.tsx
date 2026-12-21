import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { Download, Languages, Plus, Trash2, Upload } from "lucide-react";
import { Modal } from "./common";
import { api, normalize, type LanguageOption } from "./model";
import {
  catalog,
  editable,
  original,
  sources,
  useText,
  type Base,
} from "./language";

type Terms = Record<string, string>;
type Pack = LanguageOption & { terms?: Terms };
type Board = { version: number; default: string; packs: Record<string, Pack> };
const builtins = ["es", "va", "en"];
const sections = Array.from(new Set(sources.map((k) => catalog[k][2])));
const pageSize = 6;
const limit = (key: string) =>
  Math.min(600, Math.max(48, Array.from(key).length * 3));
const own = (o: object, k: string) => Object.hasOwn(o, k);

export function LanguageButton({
  org,
  label,
  compact = false,
  disabled = false,
}: {
  org: string;
  label: string;
  compact?: boolean;
  disabled?: boolean;
}) {
  const [open, show] = useState(false);
  const tr = useText(true);
  const title = tr("Idiomas y textos");
  return (
    <>
      <button
        type="button"
        className={compact ? "icon" : "language-button"}
        title={title + " · " + label}
        aria-label={title + " · " + label}
        aria-haspopup="dialog"
        disabled={disabled}
        onClick={() => show(true)}
      >
        <Languages size={18} />
        {!compact && title}
      </button>
      {open &&
        createPortal(
          <Editor
            key={org}
            org={org}
            label={label}
            close={() => show(false)}
          />,
          document.body,
        )}
    </>
  );
}

function Editor({
  org,
  label,
  close,
}: {
  org: string;
  label: string;
  close: () => void;
}) {
  const [board, load] = useState<Board>();
  const [code, select] = useState(""),
    [fresh, create] = useState(false);
  const [pack, patch] = useState<Pack>({ name: "", base: "es" });
  const [preferred, prefer] = useState(false);
  const [focused, editing] = useState("");
  const [q, search] = useState(""),
    [section, filter] = useState(""),
    [kind, scope] = useState(""),
    [page, move] = useState(0);
  const [busy, wait] = useState(false),
    [error, fail] = useState(""),
    [dirty, mark] = useState(false);
  const path = "/api/languages/" + org;
  function choose(b: Board, c: string) {
    create(!c);
    select(c);
    patch(b.packs[c] ?? { base: "es", name: "" });
    prefer(c === b.default);
    mark(false);
    fail("");
    search("");
    filter("");
    scope("");
    move(0);
  }
  useEffect(() => {
    let live = true;
    api<Board>(path)
      .then((b) => {
        if (live) {
          load(b);
          choose(b, b.default);
        }
      })
      .catch((e) => {
        if (live) fail(e.message);
      });
    return () => {
      live = false;
    };
  }, [path]);
  const terms = pack.terms || {};
  function change(p: Partial<Pack>) {
    patch({ ...pack, ...p });
    mark(true);
    fail("");
  }
  function term(key: string, text: string) {
    const t = { ...terms };
    if (text.trim()) t[key] = text;
    else delete t[key];
    change({ terms: t });
  }
  function discard() {
    return (
      !busy &&
      (!dirty || window.confirm("¿Descartar los cambios de este idioma?"))
    );
  }
  function download() {
    const a = document.createElement("a");
    const rows = Object.fromEntries(
      sources.map((k) => [k, terms[k] || original(k, pack.base)]),
    );
    a.href = URL.createObjectURL(
      new Blob([JSON.stringify(rows, null, 2)], { type: "application/json" }),
    );
    a.download = "fila-" + (code || pack.base) + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
  }
  async function upload(file: File) {
    wait(true);
    fail("");
    try {
      if (file.size > 512 * 1024) throw Error("El archivo supera los 512 KiB.");
      const t = JSON.parse(await file.text());
      if (!t || Array.isArray(t) || typeof t !== "object")
        throw Error("Se necesita un objeto JSON con textos.");
      const next = { ...terms };
      for (const [k, v] of Object.entries(t)) {
        if (
          !own(catalog, k) ||
          typeof v !== "string" ||
          Array.from(v).length > limit(k) ||
          /[<>\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/.test(v)
        )
          throw Error("Revisa este texto del archivo · " + k.slice(0, 90));
        if (!editable(k)) continue;
        if (v.trim() && v !== original(k, pack.base)) next[k] = v;
        else delete next[k];
      }
      change({ terms: next });
      move(0);
      scope("custom");
      search("");
      filter("");
    } catch (e) {
      fail(
        e instanceof SyntaxError
          ? "El archivo debe ser JSON válido."
          : (e as Error).message,
      );
    } finally {
      wait(false);
    }
  }
  async function save(remove = false) {
    if (!board || busy) return;
    if (
      remove &&
      !window.confirm(
        "¿Quitar este idioma? Quienes lo hayan elegido pasarán a usar el idioma de la cábila.",
      )
    )
      return;
    if (fresh && own(board.packs, code)) {
      fail("Este código ya existe. Selecciona el idioma en la lista.");
      return;
    }
    wait(true);
    fail("");
    try {
      const payload = remove
        ? { remove: true }
        : { ...pack, terms, make_default: preferred };
      await api(path, { code, version: board.version, ...payload });
      window.location.reload();
    } catch (e) {
      fail((e as Error).message);
      wait(false);
    }
  }
  const matches = sources.filter(
    (k) =>
      k === focused ||
      ((!section || section === catalog[k][2]) &&
        (!kind || (kind === "custom") === !!terms[k]) &&
        normalize(
          k + " " + original(k, pack.base) + " " + (terms[k] || ""),
        ).includes(normalize(q.trim()))),
  );
  const last = Math.max(0, Math.ceil(matches.length / pageSize) - 1);
  const index = Math.min(page, last);
  const fixed = !fresh && builtins.includes(code);
  return (
    <Modal
      title="Idiomas y textos"
      close={() => {
        if (discard()) close();
      }}
    >
      <div className="language-studio stack" lang="es">
        <strong>{label}</strong>
        {!board && !error && <p role="status">Cargando idiomas…</p>}
        {board && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              e.stopPropagation();
              save();
            }}
          >
            <fieldset disabled={busy}>
              <div className="language-chooser">
                <label>
                  Idioma
                  <select
                    value={fresh ? "" : code}
                    onChange={(e) => {
                      if (discard()) choose(board, e.target.value);
                    }}
                  >
                    {fresh && <option value="">Nuevo idioma</option>}
                    {Object.entries(board.packs).map(([k, p]) => (
                      <option key={k} value={k}>
                        {p.name}
                        {board.default === k ? " · Predeterminado" : ""}
                      </option>
                    ))}
                  </select>
                </label>
                <button
                  type="button"
                  className="secondary"
                  disabled={fresh || Object.keys(board.packs).length >= 15}
                  onClick={() => {
                    if (discard()) choose(board, "");
                  }}
                >
                  <Plus size={16} />
                  Añadir
                </button>
              </div>
              {!fixed && (
                <div className="language-fields">
                  {fresh && (
                    <label>
                      Código
                      <input
                        required
                        placeholder="fr o pt-br"
                        pattern="[a-z]{2,3}(-[a-z]{2})?"
                        maxLength={6}
                        value={code}
                        onChange={(e) => {
                          select(e.target.value.toLowerCase());
                          mark(true);
                        }}
                      />
                    </label>
                  )}
                  <label>
                    Nombre
                    <input
                      required
                      maxLength={40}
                      placeholder="Français"
                      value={pack.name}
                      onChange={(e) => change({ name: e.target.value })}
                    />
                  </label>
                  <label>
                    Idioma de referencia
                    <select
                      value={pack.base}
                      onChange={(e) => change({ base: e.target.value as Base })}
                    >
                      {builtins.map((k) => (
                        <option key={k} value={k}>
                          {board.packs[k].name}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              )}
              <label className="check">
                <input
                  type="checkbox"
                  checked={preferred}
                  disabled={board.default === code && !fresh}
                  onChange={(e) => {
                    prefer(e.target.checked);
                    mark(true);
                  }}
                />
                Usar por defecto en esta cábila
              </label>
              <div className="language-meta">
                <span>
                  {Object.keys(terms).length} de {sources.length} textos
                  personalizados
                </span>
                <button type="button" className="link" onClick={download}>
                  <Download size={15} />
                  Exportar JSON
                </button>
                <label className="link language-file">
                  <Upload size={15} />
                  Importar JSON
                  <input
                    type="file"
                    accept=".json,application/json"
                    onChange={(e) => {
                      const f = e.target.files?.[0];
                      e.target.value = "";
                      if (f) upload(f);
                    }}
                  />
                </label>
              </div>
              <div className="language-fields">
                <input
                  aria-label="Buscar texto"
                  type="search"
                  placeholder="Buscar texto"
                  value={q}
                  onChange={(e) => {
                    search(e.target.value);
                    move(0);
                  }}
                />
                <select
                  aria-label="Sección"
                  value={section}
                  onChange={(e) => {
                    filter(e.target.value);
                    move(0);
                  }}
                >
                  <option value="">Todas las secciones</option>
                  {sections.map((k) => (
                    <option key={k}>{k}</option>
                  ))}
                </select>
                <select
                  aria-label="Mostrar textos"
                  value={kind}
                  onChange={(e) => {
                    scope(e.target.value);
                    move(0);
                  }}
                >
                  <option value="">Todos</option>
                  <option value="custom">Personalizados</option>
                  <option value="base">De referencia</option>
                </select>
              </div>
              <p className="hint">
                Deja el campo vacío para heredar el texto de referencia. Los
                avisos de seguridad y las confirmaciones de pago utilizan los
                textos de Filà. Los títulos globales de la plataforma tienen
                prioridad en el menú.
              </p>
              <div className="language-list">
                {!matches.length && <p>No se han encontrado textos.</p>}
                {matches
                  .slice(index * pageSize, (index + 1) * pageSize)
                  .map((key) => (
                    <label key={key}>
                      <span>
                        {key}
                        {pack.base !== "es" && (
                          <small>{original(key, pack.base)}</small>
                        )}
                      </span>
                      <input
                        dir="auto"
                        maxLength={limit(key)}
                        value={terms[key] || ""}
                        onFocus={() => editing(key)}
                        onBlur={() => editing("")}
                        placeholder={original(key, pack.base)}
                        onChange={(e) => term(key, e.target.value)}
                      />
                    </label>
                  ))}
              </div>
              <div className="line">
                <button
                  className="link"
                  type="button"
                  disabled={!index}
                  onClick={() => move(index - 1)}
                >
                  Anterior
                </button>
                <span aria-live="polite">
                  {matches.length} textos · {index + 1} / {last + 1}
                </span>
                <button
                  type="button"
                  className="link"
                  disabled={index >= last}
                  onClick={() => move(index + 1)}
                >
                  Siguiente
                </button>
              </div>
              <div className="language-actions">
                {!fixed && !fresh && board.default !== code && (
                  <button
                    type="button"
                    className="link"
                    onClick={() => save(true)}
                  >
                    <Trash2 size={15} />
                    Quitar idioma
                  </button>
                )}
                <button className="primary" disabled={!dirty}>
                  {busy ? "Guardando…" : "Guardar idioma"}
                </button>
              </div>
            </fieldset>
          </form>
        )}
        {error && (
          <p role="alert" className="error">
            {error}
          </p>
        )}
      </div>
    </Modal>
  );
}
