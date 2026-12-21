import { useEffect, useRef, useState } from "react";
import { BellRing, ChefHat, CheckCheck } from "lucide-react";
import { useText } from "./language";
import { api } from "./model";
import { statuses } from "./pos-model";

type Item = {
  number: number;
  place?: string;
  progress: string;
  zones?: [string, string][];
};
type Request = { order: string; key: string };
export function Pickup({
  path,
  request,
  revision,
}: {
  path: string;
  request?: Request;
  revision?: number;
}) {
  const tr = useText(true);
  const [items, set] = useState<Item[]>([]);
  const [issue, warn] = useState(false);
  const [reopened, mark] = useState<number[]>([]);
  const last = useRef(new Set<number>());
  const code = request?.order,
    secret = request?.key;
  useEffect(() => {
    let stopped = false,
      fetching = false,
      final = false;
    let timer: number;
    async function load() {
      if (stopped || final || document.hidden || fetching) return;
      fetching = true;
      clearTimeout(timer);
      try {
        let rows: Item[];
        if (code && secret) {
          const r = await api<{
            status: string;
            progress?: string;
            ticket: number;
          }>(path, { action: "watch", order: code, key: secret });
          rows =
            r.status === "authorized" && r.progress
              ? [{ number: r.ticket, progress: r.progress }]
              : [];
          final = !r.progress || ["cancelled", "served"].includes(r.progress);
        } else {
          rows = (await api<{ orders: Item[] }>(path)).orders;
        }
        if (stopped) return;
        const ready = last.current;
        mark((prev) =>
          rows
            .filter(
              (r) =>
                r.progress === "working" &&
                (ready.has(r.number) || prev.includes(r.number)),
            )
            .map((r) => r.number),
        );
        last.current = new Set(
          rows.filter((r) => r.progress === "ready").map((r) => r.number),
        );
        set(rows);
        warn(false);
      } catch {
        if (!stopped) {
          set([]);
          warn(true);
        }
      } finally {
        fetching = false;
        if (!stopped && !final) timer = window.setTimeout(load, 8000);
      }
    }
    function visible() {
      if (document.hidden) {
        clearTimeout(timer);
        if (!final) set([]);
      } else void load();
    }
    document.addEventListener("visibilitychange", visible);
    void load();
    return () => {
      stopped = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [path, code, secret, revision]);
  return (
    <div className="prep-pickup" aria-live="polite">
      {issue && <small>{tr("Sin conexión · Reintentando")}</small>}
      {items.map((t) => (
        <section key={t.number} className={"prep-notice " + t.progress}>
          {t.progress === "ready" ? (
            <BellRing size={22} />
          ) : t.progress === "served" ? (
            <CheckCheck size={22} />
          ) : (
            <ChefHat size={22} />
          )}
          <div>
            <b>
              {tr("Pedido #")}
              {t.number}
              {t.place ? " · " + t.place : ""}
            </b>
            <strong>
              {tr(
                t.progress === "ready"
                  ? "Tu pedido está listo"
                  : reopened.includes(t.number)
                    ? "Volvemos a preparar tu pedido"
                    : statuses[t.progress],
              )}
            </strong>
            {t.zones && (
              <small>
                {t.zones
                  .map(([zone, s]) => zone + " · " + tr(statuses[s]))
                  .join(" / ")}
              </small>
            )}
          </div>
        </section>
      ))}
    </div>
  );
}
