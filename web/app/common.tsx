import { useEffect, useRef, useState, ReactNode } from "react";
import {
  Moon,
  Sun,
  Flag,
  Castle,
  X,
  Search,
  ChevronDown,
  ArrowUpRight,
  ArrowDownLeft,
} from "lucide-react";
import { Member, Entry, when, money, normalize, code } from "./model";

export function Emblem({ type, src }: { type: string; src?: string }) {
  if (src)
    return (
      <span className="emblem custom">
        <img src={src} alt="" />
      </span>
    );
  const Glyph =
    { sol: Sun, luna: Moon, torre: Castle, bandera: Flag }[type] || Moon;
  return (
    <span className="emblem">
      <Glyph size={20} />
    </span>
  );
}
export function Avatar({ m }: { m: Member }) {
  return (
    <span className={"avatar tone" + (m.id % 5)}>
      {m.fullname
        .split(/\s+/)
        .slice(0, 2)
        .map((s) => s[0]?.toUpperCase())
        .join("")}
    </span>
  );
}
export function SearchBox({
  value,
  set,
  placeholder = "Buscar socio o número",
}: {
  value: string;
  set: (s: string) => void;
  placeholder?: string;
}) {
  return (
    <div className="search">
      <Search size={17} />
      <input
        aria-label={placeholder}
        placeholder={placeholder}
        value={value}
        onChange={(e) => set(e.target.value)}
      />
      {value && (
        <button aria-label="Borrar búsqueda" onClick={() => set("")}>
          <X size={15} />
        </button>
      )}
    </div>
  );
}
export function Select({
  value,
  onChange,
  label,
  children,
}: {
  value: string | number;
  onChange: (v: string) => void;
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="select">
      <select
        aria-label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        {children}
      </select>
      <ChevronDown size={16} />
    </div>
  );
}
export function Modal({
  title,
  close,
  children,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <div className="line">
        <h2>{title}</h2>
        <button aria-label="Cerrar" className="icon" onClick={close}>
          <X size={20} />
        </button>
      </div>
      {children}
    </dialog>
  );
}
export function matches(m: Member, q: string) {
  return normalize(m.fullname + " " + code(m.id)).includes(normalize(q.trim()));
}
export function History({
  entries,
  members,
  limit,
  open,
}: {
  entries: Entry[];
  members: Member[];
  limit?: number;
  open?: (m: Member) => void;
}) {
  const [more, setMore] = useState(25);
  const count = limit || more;
  return (
    <>
      <div className="table-scroll">
        <table className="history">
          <thead>
            <tr>
              <th>Socio</th>
              <th>Concepto</th>
              <th>Método</th>
              <th>Fecha</th>
              <th className="right">Importe</th>
            </tr>
          </thead>
          <tbody>
            {entries.slice(0, count).map((e) => {
              const m = members.find((x) => x.id === e.member_id)!;
              return (
                <tr key={e.request_id}>
                  <td>
                    <button
                      className="person"
                      disabled={!open}
                      onClick={() => open?.(m)}
                    >
                      <Avatar m={m} />
                      <span>
                        {m.fullname}
                        <small className="mobile">
                          {e.detail} · {e.method}
                        </small>
                      </span>
                    </button>
                  </td>
                  <td>{e.detail}</td>
                  <td>
                    <span className="pill">{e.method}</span>
                  </td>
                  <td>{when(e.instant)}</td>
                  <td className="right">
                    <span
                      className={
                        "amount " +
                        (e.cents > 0 ? "green" : e.cents < 0 ? "returned" : "")
                      }
                    >
                      <span className="desktop">
                        {e.cents ? (
                          <ArrowDownLeft size={14} />
                        ) : (
                          <ArrowUpRight size={14} />
                        )}
                      </span>
                      {e.cents
                        ? money(e.cents)
                        : e.points
                          ? e.points + " pt"
                          : e.detail.includes("Pendiente de confirmación")
                            ? "En trámite"
                            : "—"}
                    </span>
                    <small className="mobile">{when(e.instant)}</small>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {!entries.length && <p className="empty">Todavía no hay movimientos.</p>}
      {!limit && entries.length > more && (
        <button className="more" onClick={() => setMore(more + 30)}>
          Ver más movimientos
        </button>
      )}
    </>
  );
}
