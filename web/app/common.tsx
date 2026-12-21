import { useText } from "./language";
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
  const tr = useText();

  return (
    <div className="search">
      <Search size={17} />
      <input
        aria-label={tr(placeholder)}
        placeholder={tr(placeholder)}
        value={value}
        onChange={(e) => set(e.target.value)}
      />
      {value && (
        <button aria-label={tr("Borrar búsqueda")} onClick={() => set("")}>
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
  zoomFrom,
  children,
}: {
  title: string;
  close: () => void;
  zoomFrom?: HTMLButtonElement;
  children: ReactNode;
}) {
  const tr = useText();

  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    let opening: Animation | undefined;
    if (
      zoomFrom &&
      !window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      const from = zoomFrom.getBoundingClientRect();
      const to = d.getBoundingClientRect();
      if (from.width && to.width && typeof d.animate === "function") {
        const x = from.left + from.width / 2 - to.left - to.width / 2;
        const y = from.top + from.height / 2 - to.top - to.height / 2;
        const scale = Math.min(1, from.width / to.width);
        opening = d.animate(
          [
            {
              transform: `translate(${x}px, ${y}px) scale(${scale})`,
              opacity: 0.3,
            },
            { transform: "none", opacity: 1 },
          ],
          { duration: 260, easing: "cubic-bezier(0.2,0.8,0.2,1)" },
        );
      }
    }
    return () => {
      opening?.cancel();
      d.close();
      if (zoomFrom?.isConnected && !zoomFrom.disabled && !document.hidden)
        zoomFrom.focus({ preventScroll: true });
    };
  }, [zoomFrom]);
  return (
    <dialog
      className={zoomFrom ? "qr-popup" : undefined}
      ref={ref}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <div className="line">
        <h2>{title}</h2>
        <button aria-label={tr("Cerrar")} className="icon" onClick={close}>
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
  open?: (m: Member, source?: HTMLElement | null) => void;
}) {
  const tr = useText();

  const [more, setMore] = useState(25);
  const count = limit || more;
  return (
    <>
      <div className="table-scroll">
        <table className="history">
          <thead>
            <tr>
              <th>{tr("Socio")}</th>
              <th>{tr("Concepto")}</th>
              <th>{tr("Método")}</th>
              <th>{tr("Fecha")}</th>
              <th className="right">{tr("Importe")}</th>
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
                      onClick={(e) =>
                        open?.(
                          m,
                          e.currentTarget.querySelector<HTMLElement>(
                            ".member-name",
                          ),
                        )
                      }
                    >
                      <Avatar m={m} />
                      <span>
                        <span className="member-name">{m.fullname}</span>
                        <small className="mobile">
                          {e.detail} · {tr(e.method)}
                        </small>
                      </span>
                    </button>
                  </td>
                  <td>{e.detail}</td>
                  <td>
                    <span className="pill">{tr(e.method)}</span>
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
                            ? tr("En trámite")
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
      {!entries.length && (
        <p className="empty">{tr("Todavía no hay movimientos.")}</p>
      )}
      {!limit && entries.length > more && (
        <button className="more" onClick={() => setMore(more + 30)}>
          {tr("Ver más movimientos")}
        </button>
      )}
    </>
  );
}
