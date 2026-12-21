import { useState } from "react";
import {
  ShieldCheck,
  WalletCards,
  ScanLine,
  ReceiptText,
  ChefHat,
  Contact,
  Ticket,
  FlaskConical,
  Check,
} from "lucide-react";
import { Modal } from "./common";
import { api, code, money, type Org } from "./model";
import { roleName, syncTabs } from "./access";

const roles = [
  ["admin", ShieldCheck, "Gestión de la cábila"],
  ["socio", WalletCards, "Carnet, cuota y puntos"],
  ["camarero", ScanLine, "Venta y cobro por QR"],
  ["cajero", ReceiptText, "Cuotas y caja"],
  ["cocina", ChefHat, "Preparación de pedidos"],
  ["acceso", Contact, "Validación de entradas"],
  ["invitado", Ticket, "Puntos y carta móvil"],
] as const;
type Options = {
  year: number;
  members: [id: number, name: string, pending: number, people: number][];
};

export function Showcase({ org, busy }: { org: Org; busy: boolean }) {
  const initial = org.showcase;
  const [open, show] = useState(false),
    [saving, save] = useState(false),
    [error, fail] = useState(""),
    [role, choose] = useState(initial?.role || "admin"),
    [member, select] = useState(0),
    [options, load] = useState<Options>();
  if (!initial) return null;
  const endpoint = "/api/showcase/" + encodeURIComponent(org.org);
  async function edit() {
    choose(initial!.role);
    fail("");
    show(true);
    load(undefined);
    try {
      const list = await api<Options>(endpoint);
      load(list);
      select(
        list.members.find(([id]) => id === initial!.member)?.[0] ||
          list.members[0]?.[0] ||
          0,
      );
    } catch (e) {
      fail((e as Error).message);
    }
  }
  async function apply(next: string) {
    save(true);
    fail("");
    try {
      await api(endpoint, {
        role: next,
        member: next === "socio" ? member : 0,
        year: options?.year || org.active,
      });
      syncTabs();
      location.replace("/?cabila=" + encodeURIComponent(org.org));
    } catch (e) {
      fail((e as Error).message);
      save(false);
    }
  }
  return (
    <>
      <div className="demo-toolbar">
        <div>
          <FlaskConical size={17} />
          <strong>
            Demo · {roleName(initial.role)}
            {initial.member ? " #" + code(initial.member) : ""}
          </strong>
        </div>
        <div>
          {initial.role !== "admin" && (
            <button
              className="link"
              disabled={saving || busy}
              onClick={() => apply("admin")}
            >
              Volver a administración
            </button>
          )}
          <button
            className="secondary"
            disabled={saving || busy}
            onClick={edit}
          >
            Cambiar rol
          </button>
        </div>
      </div>
      {!open && error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {open && (
        <Modal title="Probar otro rol" close={() => !saving && show(false)}>
          <div className="stack">
            <p>
              {org.label} · Cambia la vista de esta sesión. Las operaciones se
              guardan en la cábila ficticia con tu cuenta.
            </p>
            <div
              className="demo-choices"
              role="group"
              aria-label="Roles de demostración"
            >
              {roles.map(([id, Icon, detail]) => (
                <button
                  type="button"
                  className="demo-choice"
                  aria-pressed={id === role}
                  key={id}
                  disabled={saving}
                  onClick={() => choose(id)}
                >
                  <Icon size={20} />
                  <span>
                    <strong>{roleName(id)}</strong>
                    <small>{detail}</small>
                  </span>
                  {id === role && <Check size={16} />}
                </button>
              ))}
            </div>
            {role === "socio" &&
              (options?.members.length ? (
                <label className="demo-member">
                  Titular de ejemplo
                  <select
                    value={member}
                    disabled={saving}
                    onChange={(e) => select(Number(e.target.value))}
                  >
                    {options.members.map(([id, name, pending, people]) => (
                      <option key={id} value={id}>
                        #{code(id)} · {name} ·{" "}
                        {pending > 0
                          ? money(pending) + " pendientes"
                          : "Al día"}
                        {people > 1 ? " · Familia de " + people : ""}
                      </option>
                    ))}
                  </select>
                </label>
              ) : (
                <p className="hint">
                  {options
                    ? "No quedan familias de ejemplo sin vincular."
                    : "Cargando titulares…"}
                </p>
              ))}
            <small className="hint">
              Este selector no cambia los permisos del equipo. Para ver tus
              asignaciones habituales, vuelve a Administración.
            </small>
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            <button
              type="button"
              className="primary"
              disabled={
                saving || busy || !options || (role === "socio" && !member)
              }
              onClick={() => apply(role)}
            >
              {saving
                ? "Cambiando vista…"
                : role === "admin"
                  ? "Volver a administración"
                  : "Entrar como " + roleName(role).toLowerCase()}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
