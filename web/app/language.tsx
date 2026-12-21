import {
  createContext,
  useContext,
  useState,
  useEffect,
  type ReactNode,
} from "react";
import entries from "../lib/catalog.json";
import type { LanguageOption, Org } from "./model";

export type Base = LanguageOption["base"];
export const catalog: Record<string, string[]> = entries;
export function editable(key: string) {
  return Object.hasOwn(catalog, key) && catalog[key].length === 3;
}
export const sources = Object.keys(catalog).filter(editable);
export function original(text: string, base: Base) {
  if (base === "es" || !Object.hasOwn(catalog, text)) return text;
  return catalog[text][base === "va" ? 0 : 1] || text;
}
export function translator(org?: Org, standard = false, fallback: Base = "es") {
  const language = org?.languages;
  const code = org?.rights.locale || "es";
  const base = language?.options[code]?.base || fallback;
  const terms = language?.terms;
  return (key: string) =>
    (!standard &&
      terms &&
      Object.hasOwn(terms, key) &&
      editable(key) &&
      terms[key]) ||
    original(key, base);
}
const Language = createContext<Org | undefined>(undefined);
export function useText(standard = false) {
  const org = useContext(Language);
  const { base } = useContext(PublicLocale);
  return translator(org, standard, org ? "es" : base);
}
export function LanguageScope({
  org,
  children,
}: {
  org: Org;
  children: ReactNode;
}) {
  const code = org.rights.locale;
  useEffect(() => {
    const doc = document.documentElement;
    const prev = doc.lang;
    doc.lang = code === "va" ? "ca-ES-valencia" : code;
    return () => {
      doc.lang = prev;
    };
  }, [code]);
  return <Language.Provider value={org}>{children}</Language.Provider>;
}

const publicKey = "fila.public.language";
const PublicLocale = createContext<{
  base: Base;
  choose: (next: Base) => void;
}>({ base: "es", choose: () => {} });
export function PublicLanguage({ children }: { children: ReactNode }) {
  const [base, set] = useState<Base>("es");
  useEffect(() => {
    try {
      const previous = localStorage.getItem(publicKey);
      if (previous === "es" || previous === "va" || previous === "en")
        set(previous);
    } catch {
      /* The preference still works in memory. */
    }
  }, []);
  useEffect(() => {
    const doc = document.documentElement;
    const initial = doc.lang;
    doc.lang = base === "va" ? "ca-ES-valencia" : base;
    return () => {
      doc.lang = initial;
    };
  }, [base]);
  function choose(next: Base) {
    set(next);
    try {
      localStorage.setItem(publicKey, next);
    } catch {
      /* Storage is optional. */
    }
  }
  return (
    <PublicLocale.Provider value={{ base, choose }}>
      {children}
    </PublicLocale.Provider>
  );
}
export function LanguagePicker() {
  const { base, choose } = useContext(PublicLocale);
  return (
    <select
      className="language-picker"
      aria-label={original("Idioma", base)}
      value={base}
      onChange={(e) => choose(e.target.value as Base)}
    >
      <option value="es" lang="es">
        Castellano
      </option>
      <option value="va" lang="ca-ES-valencia">
        Valencià
      </option>
      <option value="en" lang="en">
        English
      </option>
    </select>
  );
}

export function TermText({ text }: { text: string }) {
  const tr = useText();
  return <>{tr(text)}</>;
}
// Only translate fixed display labels. Keys stay unchanged for form values and API requests.
export function translateLabels(
  tr: (s: string) => string,
  labels: Record<string, string>,
) {
  return Object.fromEntries(
    Object.entries(labels).map(([id, label]) => [id, tr(label)]),
  );
}
