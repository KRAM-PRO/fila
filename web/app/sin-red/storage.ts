import type { Hold, Rule, State } from "../offline-model";

export const storageKey = "fila.bar.encrypted.v1";
export const changeEvent = "fila-station-changed";
export type Snapshot = {
  version: 1;
  org: string;
  yr: number;
  label: string;
  me: string;
  site: string;
  meeting: string;
  device: string;
  bar: string;
  title: string;
  issued: number;
  expires: number;
  rule: Rule;
  used: number;
  holds: Hold[];
  eligibility: State["eligibility"];
  items: {
    id: string;
    label: string;
    category: string;
    stock: number;
    allergens: string;
    cost: number;
  }[];
};
export type Envelope = {
  serial: string;
  expires: number;
  salt: string;
  iv: string;
  data: string;
};
export function prefixFor(view: Snapshot) {
  return ["fila-q", view.org, view.yr, view.me, ""].join(":");
}
export function forgetStation() {
  try {
    localStorage.removeItem(storageKey);
  } catch {
    /* No access to this profile. */
  }
  window.dispatchEvent(new Event(changeEvent));
}
export function readStation(): Envelope | null {
  try {
    const raw = localStorage.getItem(storageKey);
    if (!raw) return null;
    const box = JSON.parse(raw) as Envelope;
    if (
      !box.serial ||
      !box.data ||
      !box.iv ||
      !box.salt ||
      !Number.isSafeInteger(box.expires)
    )
      return null;
    if (box.expires * 1000 <= Date.now()) {
      localStorage.removeItem(storageKey);
      return null;
    }
    return box;
  } catch {
    return null;
  }
}
export function live(view: Snapshot, now: number, device: string) {
  return (
    view.version === 1 &&
    view.device === device &&
    Number.isSafeInteger(view.issued) &&
    Number.isSafeInteger(view.expires) &&
    view.issued <= now + 5 &&
    now < view.expires &&
    view.expires > view.issued &&
    view.expires - view.issued <= 14400 &&
    (view.rule.mode === "risk" || view.rule.mode === "reserve")
  );
}
export function requireLive(view: Snapshot) {
  if (
    !live(
      view,
      Math.floor(Date.now() / 1000),
      localStorage.getItem("fila-device") || "",
    )
  )
    throw Error("La carta ha caducado o no pertenece a este dispositivo.");
}
const utf = new TextEncoder();
function base64(bytes: Uint8Array) {
  let raw = "";
  for (let n = 0; n < bytes.length; n += 16384)
    raw += String.fromCharCode(...bytes.subarray(n, n + 16384));
  return btoa(raw);
}
function decode(s: string) {
  return Uint8Array.from(atob(s), (x) => x.charCodeAt(0));
}
async function derive(phrase: string, salt: string) {
  const key = await crypto.subtle.importKey(
    "raw",
    utf.encode(phrase.normalize("NFC")),
    "PBKDF2",
    false,
    ["deriveKey"],
  );
  return crypto.subtle.deriveKey(
    { name: "PBKDF2", hash: "SHA-256", iterations: 600000, salt: decode(salt) },
    key,
    { name: "AES-GCM", length: 256 },
    false,
    ["encrypt", "decrypt"],
  );
}
function params(e: Envelope, device: string) {
  return {
    name: "AES-GCM",
    iv: decode(e.iv),
    additionalData: utf.encode(
      JSON.stringify([
        storageKey,
        location.origin,
        device,
        e.serial,
        e.expires,
      ]),
    ),
  };
}
export async function seal(view: Snapshot, phrase: string) {
  if (phrase.trim().length < 12 || phrase.length > 128)
    throw Error("La clave debe tener entre 12 y 128 caracteres.");
  const now = Math.floor(Date.now() / 1000);
  if (Math.abs(view.issued - now) > 60 || view.issued > now + 5)
    throw Error("Ajusta el reloj del terminal antes de continuar.");
  const box: Envelope = {
    serial: crypto.randomUUID(),
    expires: view.expires,
    salt: base64(crypto.getRandomValues(new Uint8Array(16))),
    iv: base64(crypto.getRandomValues(new Uint8Array(12))),
    data: "",
  };
  const key = await derive(phrase, box.salt);
  box.data = base64(
    new Uint8Array(
      await crypto.subtle.encrypt(
        params(box, view.device),
        key,
        utf.encode(JSON.stringify(view)),
      ),
    ),
  );
  return box;
}
export async function unlock(box: Envelope, phrase: string) {
  let view: Snapshot;
  try {
    const key = await derive(phrase, box.salt);
    const clear = await crypto.subtle.decrypt(
      params(box, localStorage.getItem("fila-device") || ""),
      key,
      decode(box.data),
    );
    view = JSON.parse(new TextDecoder().decode(clear));
  } catch {
    throw Error("No se pudo abrir la carta. Comprueba la clave local.");
  }
  if (view.expires !== box.expires || readStation()?.serial !== box.serial)
    throw Error("La carta ha cambiado. Vuelve a abrirla.");
  requireLive(view);
  return view;
}
