import { useState, ReactNode, FormEvent } from "react";
import { TermText, useText } from "./language";
import { Modal } from "./common";
import { navigate } from "./motion";
import { Plus } from "lucide-react";
import type { Data, Org } from "./model";
import type { Ops } from "./points";
export type PanelProps = {
  data: Data;
  org: Org;
  busy: boolean;
  submit: Ops;
  archived: boolean;
};
export function fields(e: FormEvent<HTMLFormElement>) {
  e.preventDefault();
  const f = new FormData(e.currentTarget);
  const v = (k: string) => String(f.get(k) || "").trim(),
    n = (k: string) => Number(v(k)),
    c = (k: string) => Math.round(n(k) * 100),
    all = (k: string) => f.getAll(k).map(String);
  return { f, v, n, c, all };
}
export function input(
  label: string,
  name: string,
  value: string | number = "",
  type = "text",
  optional = false,
  min = 0,
) {
  const num = type === "money" || type === "number";
  return (
    <label key={name}>
      {label}
      <input
        name={name}
        type={num ? "number" : type}
        defaultValue={value}
        min={num ? min : undefined}
        step={type === "money" ? 0.01 : undefined}
        required={!optional}
        maxLength={300}
      />
    </label>
  );
}
export function pick(
  label: string,
  name: string,
  opts: Record<string, string>,
  value?: string,
) {
  return (
    <label>
      {label}
      <select name={name} defaultValue={value}>
        {Object.entries(opts).map(([v, t]) => (
          <option key={v} value={v}>
            {t}
          </option>
        ))}
      </select>
    </label>
  );
}
export function check(
  label: string,
  name: string,
  checked = false,
  value = "1",
) {
  return (
    <label key={name + value} className="check">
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
export function tabs(
  names: string[],
  index: number,
  onChange: (v: number) => void,
) {
  return (
    <div className="billing-tabs ops-tabs">
      {names.map((t, i) => (
        <button
          type="button"
          key={i}
          aria-pressed={i === index}
          onClick={() => {
            if (i === index) onChange(i);
            else navigate(() => onChange(i), null, "billing");
          }}
        >
          <TermText text={t} />
          {i === index && <span className="bill-cursor" aria-hidden />}
        </button>
      ))}
    </div>
  );
}
export function usePanel(
  props: PanelProps,
  module: string,
  titles: Record<string, string>,
) {
  const tr = useText();
  const [mode, set] = useState(""),
    [key, select] = useState(""),
    [error, err] = useState(""),
    [msg, tell] = useState(""),
    [tab, show] = useState(0);
  const open = (mode: string, id = "") => {
    err("");
    tell("");
    set(mode);
    select(id);
  };
  const send = async (change: object, label = "Cambio guardado") => {
    try {
      const response = await props.submit(module, change);
      open("");
      tell(label);
      return response;
    } catch (e) {
      err((e as Error).message);
      return null;
    }
  };
  const button = (
    mode: string,
    key = "",
    label = titles[mode],
    kind = "secondary",
    disabled = false,
  ) =>
    props.archived ? null : (
      <button
        type="button"
        className={kind}
        disabled={props.busy || disabled}
        onClick={() => open(mode, key)}
      >
        {kind === "primary" && <Plus size={16} />}
        {tr(label)}
      </button>
    );
  const alert = error && (
    <p role="alert" className="error">
      {error}
    </p>
  );
  const notice = (
    <>
      {!mode && alert}
      {msg && (
        <p role="status" className="note">
          {msg}
        </p>
      )}
    </>
  );
  const modal = (
    save: (e: FormEvent<HTMLFormElement>) => void,
    children: ReactNode,
    label = "Guardar",
  ) =>
    mode && (
      <Modal title={tr(titles[mode])} close={() => !props.busy && open("")}>
        {alert}
        <form className="bill-form stack" onSubmit={save}>
          {children}
          <button className="primary" disabled={props.busy}>
            {tr(props.busy ? "Guardando…" : label)}
          </button>
        </form>
      </Modal>
    );
  return {
    mode,
    key,
    tab,
    show,
    open,
    err,
    tell,
    send,
    alert,
    notice,
    modal,
    button,
  };
}
export async function upload(file: File, max = 1400000) {
  if (!file?.size || file.size > max)
    throw Error(
      "Elige un archivo válido de hasta " + Math.floor(max / 1000) + " KB.",
    );
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(Error("No se pudo leer el archivo."));
    reader.onload = () => resolve(String(reader.result).split(",")[1]);
    reader.readAsDataURL(file);
  });
}
export function download(blob: Blob, name: string) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}
export const names = (entries: [string, string][]) =>
  Object.fromEntries(entries) as Record<string, string>;
