import { createContext, useContext, useEffect, type ReactNode } from "react";
import entries from "../lib/catalog.json";
import type { LanguageOption, Org } from "./model";

export type Base = LanguageOption["base"];
export const catalog: Record<string, string[]> = entries;
export const sources = Object.keys(catalog);
export function original(text: string, base: Base) {
  if (base === "es" || !Object.hasOwn(catalog, text)) return text;
  return catalog[text][base === "va" ? 0 : 1] || text;
}
export function translator(org?: Org, standard = false) {
  const language = org?.languages;
  const code = org?.rights.locale || "es";
  const base = language?.options[code]?.base || "es";
  const terms = language?.terms;
  return (key: string) =>
    (!standard && terms && Object.hasOwn(terms, key) && terms[key]) ||
    original(key, base);
}
const Language = createContext<Org | undefined>(undefined);
export function useText(standard = false) {
  return translator(useContext(Language), standard);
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
