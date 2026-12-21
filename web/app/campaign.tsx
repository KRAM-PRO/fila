import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from "react";
import { ArrowLeft, ChevronRight, Download, Users } from "lucide-react";
import { Modal } from "./common";
import { fields, check, type PanelProps } from "./operations";
import { useText } from "./language";
import { navigate } from "./motion";
import { when, number, type Meeting } from "./model";
import type { Reach, Campaign, State, CampaignCounts } from "./messages-model";
import { csv } from "./finance-csv";
type Labels = Record<string, string>;
type Draft = {
  title: string;
  body: string;
  due: number;
  segment: string;
  meeting: string;
  automatic: boolean;
  channels: string[];
  google_class: string;
  apple_type: string;
  sender: string;
  sms_route: string;
  whatsapp_route: string;
};
type Preview = { expected: string; reach: Reach; at: number; draft: Draft };

export function AudiencePicker({
  groups,
  events,
}: {
  groups: Labels;
  events: Meeting[];
}) {
  const tr = useText(true);
  const [segment, choose] = useState("");
  const eventChoices = ["participants", "booking", "ticket", "staff"];
  const active = events.filter((m) => !m.cancelled);
  const dynamic = ["shift", "unpaid", "expiry"].includes(segment);
  return (
    <>
      <label>
        {tr("Destinatarios")}
        <select
          name="segment"
          required
          value={segment}
          onChange={(e) => choose(e.target.value)}
        >
          <option value="" disabled>
            {tr("Elige el grupo")}
          </option>
          {Object.entries(groups)
            .filter(
              ([id]) =>
                !id.startsWith("reminder_") && !eventChoices.includes(id),
            )
            .map(([id, t]) => (
              <option key={id} value={id}>
                {t}
              </option>
            ))}
          {active.length > 0 && (
            <optgroup label={tr("Por evento")}>
              {eventChoices.map((id) => (
                <option value={id} key={id}>
                  {groups[id]}
                </option>
              ))}
            </optgroup>
          )}
        </select>
      </label>
      {eventChoices.includes(segment) && (
        <>
          <label>
            {tr("Evento")}
            <select required name="meeting" defaultValue="">
              <option value="" disabled>
                {tr("Selecciona un evento")}
              </option>
              {active.map((m) => (
                <option value={m.id} key={m.id}>
                  {m.title} · {m.begins.replace("T", " ")}
                </option>
              ))}
            </select>
          </label>
          <small>
            {tr(
              "Solo se incluyen cuentas vinculadas. Las entradas sin titular quedan fuera.",
            )}
          </small>
        </>
      )}
      {dynamic && (
        <>
          {check(tr("Automatizar al cumplir la condición"), "automatic")}
          <small>
            {tr("Se avisa una sola vez por persona y canal en esta campaña.")}
          </small>
        </>
      )}
    </>
  );
}

function Breakdown({ reach, labels }: { reach: Reach; labels: Labels }) {
  const tr = useText(true);
  const missed = reach.selected - reach.people;
  return (
    <div className="reach-breakdown">
      <div className="reach-overview">
        <div>
          <b>{number(reach.selected)}</b>
          <small>{tr("En el grupo")}</small>
        </div>
        <div>
          <b>{number(reach.people)}</b>
          <small>{tr("Con algún canal")}</small>
        </div>
        <div>
          <b>{number(reach.deliveries)}</b>
          <small>{tr("Avisos previstos")}</small>
        </div>
      </div>
      {Object.entries(reach.channels).map(([id, n]) => (
        <div key={id} className="reach-bar">
          <div className="point-split">
            <span>{labels[id] || id}</span>
            <b>{number(n)}</b>
          </div>
          <meter
            aria-label={labels[id] || id}
            min={0}
            max={Math.max(1, reach.selected)}
            value={n}
          />
          {id === "web" && (
            <small>
              {tr("Dispositivos Web Push vinculados")} · {number(reach.devices)}
            </small>
          )}
        </div>
      ))}
      {missed > 0 && (
        <p className="hint">
          {tr("Cuentas sin canal disponible")} · {number(missed)}
        </p>
      )}
      {reach.declined + reach.restricted + reach.unavailable > 0 && (
        <details>
          <summary>{tr("Avisos excluidos por canal")}</summary>
          {[
            [tr("Canal desactivado"), reach.declined],
            [tr("Restricción por edad"), reach.restricted],
            [tr("Pase no disponible"), reach.unavailable],
          ].map(([label, n]) => (
            <div key={label} className="point-split">
              <span>{label}</span>
              <b>{n}</b>
            </div>
          ))}
          <small>
            {tr("Una cuenta puede quedar excluida en varios canales.")}
          </small>
        </details>
      )}
    </div>
  );
}
export function CampaignComposer({
  props,
  close,
  success,
  groups,
  labels,
  children,
}: {
  props: PanelProps;
  close: () => void;
  success: () => void;
  groups: Labels;
  labels: Labels;
  children: ReactNode;
}) {
  const tr = useText(true);
  const {
    data: { messages: s, club },
    busy,
    submit,
  } = props;
  const [preview, set] = useState<Preview>(),
    [error, fail] = useState("");
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (preview) ref.current?.focus();
  }, [preview]);
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, f, all } = fields(e);
    if (busy) return;
    fail("");
    try {
      if (preview) {
        if (!f.has("approve")) return;
        await submit("messages", {
          action: "publish",
          ...preview.draft,
          expected: preview.expected,
          confirm_phone: f.has("confirm_phone"),
        });
        success();
        return;
      }
      const channels = all("channels");
      const delivery = v("mail");
      if (delivery === "direct" || delivery === "relay") channels.push("email");
      const route = (channel: string) => {
        const method = v(channel);
        if (!method || method === "none") return "";
        channels.push(channel);
        return method === "relay" ? "" : method;
      };
      const sms_route = route("sms"),
        whatsapp_route = route("whatsapp");
      const draft: Draft = {
        title: v("title"),
        body: v("body"),
        channels,
        segment: v("segment"),
        meeting: v("meeting"),
        automatic: f.has("automatic"),
        due: v("due") ? Math.floor(Date.parse(v("due")) / 1000) : 0,
        google_class: channels.includes("google_wallet")
          ? s.google_wallet?.class_id || ""
          : "",
        apple_type: channels.includes("apple_wallet")
          ? s.apple_wallet?.type || ""
          : "",
        sender: delivery === "direct" ? s.sender || "" : "",
        sms_route,
        whatsapp_route,
      };
      const result = (await submit("messages", {
        action: "preview_campaign",
        draft,
      })) as Omit<Preview, "draft">;
      set({ ...result, draft });
    } catch (e) {
      fail((e as Error).message);
      set(undefined);
    }
  }
  const draft = preview?.draft;
  const later = !!draft && draft.due > Date.now() / 1000;
  return (
    <Modal title={tr("Nuevo comunicado")} close={() => !busy && close()}>
      <form className="bill-form stack" onSubmit={save}>
        <fieldset
          className="stack campaign-draft"
          disabled={!!preview || busy}
          style={preview ? { display: "none" } : undefined}
        >
          {children}
        </fieldset>
        {preview && draft ? (
          <div className="stack reach-preview">
            <h3 ref={ref} tabIndex={-1}>
              {tr("Revisar antes de publicar")}
            </h3>
            <div className="wallet-detail">
              <strong>{draft.title}</strong>
              <p style={{ whiteSpace: "pre-wrap" }}>{draft.body}</p>
              <small>
                {groups[draft.segment]}{" "}
                {draft.meeting &&
                  " · " +
                    club.events?.find((m) => m.id === draft.meeting)?.title}
              </small>
              <small>
                {later
                  ? new Date(draft.due * 1000).toLocaleString()
                  : tr("Ahora")}{" "}
                {draft.automatic && " · " + tr("Automático")}
              </small>
              {draft.channels.includes("email") && (
                <small>
                  {tr("Correo electrónico")} ·{" "}
                  {draft.sender || tr("Relé HTTPS")}
                </small>
              )}
              {draft.channels.includes("sms") && (
                <small>
                  SMS · {draft.sms_route ? "Twilio" : tr("Relé HTTPS")}
                </small>
              )}
              {draft.channels.includes("whatsapp") && (
                <small>
                  WhatsApp ·{" "}
                  {draft.whatsapp_route ? "Twilio" : tr("Relé HTTPS")}
                </small>
              )}
            </div>
            <Breakdown reach={preview.reach} labels={labels} />
            <small>
              {tr(
                "La estimación usa los permisos actuales. El proveedor puede rechazar un envío y aplicar sus tarifas.",
              )}
            </small>
            {(later || draft.automatic) && (
              <p className="note">
                {tr(
                  "Al distribuir se recalcula la audiencia. Pueden incorporarse otras cuentas.",
                )}
              </p>
            )}
            {(draft.sms_route || draft.whatsapp_route) && (
              <label className="check">
                <input type="checkbox" required name="confirm_phone" />
                {tr(
                  "Autorizo este envío por Twilio con las tarifas de la cuenta configurada.",
                )}
              </label>
            )}
            <label className="check">
              <input type="checkbox" required name="approve" />
              {tr("He revisado el grupo y los canales.")}
            </label>
            <div className="line bill-wrap">
              <button
                type="button"
                className="link"
                disabled={busy}
                onClick={() => set(undefined)}
              >
                <ArrowLeft size={16} />
                {tr("Editar")}
              </button>
              <button
                className="primary"
                type="submit"
                disabled={
                  busy || (!later && !draft.automatic && !preview.reach.people)
                }
              >
                {tr(busy ? "Guardando…" : later ? "Programar" : "Publicar")}
              </button>
            </div>
          </div>
        ) : (
          <button className="primary" disabled={busy}>
            <Users size={16} />
            {tr("Calcular destinatarios")}
          </button>
        )}
        {error && (
          <span role="alert" className="error">
            {error}
          </span>
        )}
      </form>
    </Modal>
  );
}

export function CampaignReach({
  campaign,
  metrics,
  labels,
  states,
  stats,
}: {
  campaign: Campaign;
  metrics?: CampaignCounts;
  labels: Labels;
  states: Labels;
  stats: State["stats"];
}) {
  const tr = useText(true);
  const [open, show] = useState(false);
  if (!metrics) return null;
  const rows = stats.filter(([id]) => id === campaign.id);
  const messages = rows.reduce((n, [, , , count]) => n + count, 0);
  return (
    <>
      <button
        className="reach-link"
        type="button"
        onClick={(e) =>
          navigate(
            () => show(true),
            e.currentTarget.querySelector<HTMLElement>("b"),
            "receipt",
          )
        }
      >
        <Users size={17} />
        <span>
          <b>{number(metrics.people)}</b> {tr("cuentas únicas")}
        </span>
        <span>
          {tr("Con lectura")} · {number(metrics.read)}
        </span>
        <ChevronRight size={17} />
      </button>
      {open && (
        <Modal title={tr("Alcance del comunicado")} close={() => show(false)}>
          <div className="stack reach-preview">
            <strong>{campaign.title}</strong>
            <div className="receipt-detail">
              <b className="receipt-amount">{number(metrics.people)}</b>
              <small>{tr("Cuentas únicas con registro de envío")}</small>
            </div>
            <div className="wallet-detail">
              {[
                [tr("Avisos por canal"), messages],
                [tr("Con lectura"), metrics.read],
                [tr("Con lectura en Filà"), metrics.app_read],
              ].map(([label, n]) => (
                <div className="point-split" key={label}>
                  <span>{label}</span>
                  <b>{n}</b>
                </div>
              ))}
              {metrics.latest > 0 && (
                <small>
                  {tr("Último registro")} · {when(metrics.latest)}
                </small>
              )}
            </div>
            <small>
              {tr(
                "Cada cuenta se incluye una sola vez aunque reciba avisos por varios canales. Se incluyen avisos retirados. La lectura requiere una marca en Filà o confirmación del proveedor.",
              )}
            </small>
            {campaign.channels.split(",").map((ch) => (
              <div key={ch} className="wallet-detail">
                <strong>{labels[ch]}</strong>
                {rows
                  .filter(([, k]) => k === ch)
                  .map(([, k, state, n]) => (
                    <div key={k + state} className="point-split">
                      <span>{states[state] || state}</span>
                      <b>{n}</b>
                    </div>
                  ))}
                {!rows.some(([, k]) => k === ch) && (
                  <small>{tr("Sin registros")}</small>
                )}
              </div>
            ))}
            {metrics.first && (
              <details>
                <summary>
                  {tr("Grupo al iniciar la distribución")} ·{" "}
                  {when(metrics.measured!)}
                </summary>
                <Breakdown reach={metrics.first} labels={labels} />
              </details>
            )}
          </div>
        </Modal>
      )}
    </>
  );
}

export function CampaignExport({
  campaigns,
  state,
  groups,
  labels,
  events,
  states,
  year,
}: {
  campaigns: Campaign[];
  state: State;
  groups: Labels;
  labels: Labels;
  events: Meeting[];
  states: Labels;
  year: number;
}) {
  const tr = useText(true);
  if (!campaigns.length) return null;
  const exportAll = () => {
    const table: (string | number)[][] = [
      [
        "ID",
        "Comunicado",
        "Inicio (UTC)",
        "Grupo",
        "Evento",
        "Estado",
        "Cuentas únicas",
        "Con lectura",
        "Con lectura en Filà",
        "Canal",
        "Estado del canal",
        "Avisos",
      ],
    ];
    const byCampaign = new Map<string, State["stats"]>();
    for (const row of state.stats) {
      const rows = byCampaign.get(row[0]) || [];
      rows.push(row);
      byCampaign.set(row[0], rows);
    }
    for (const c of campaigns) {
      const m = state.reach[c.id];
      const fields = [
        c.id,
        c.title,
        new Date(c.due * 1000).toISOString(),
        groups[c.segment] || c.segment,
        events.find((e) => e.id === c.meeting)?.title || "",
        tr(
          c.cancelled
            ? "Retirado"
            : c.automatic === "done"
              ? "Procesado"
              : c.automatic === "watch"
                ? "Automático"
                : "Programado",
        ),
      ];
      table.push([
        ...fields,
        m?.people || 0,
        m?.read || 0,
        m?.app_read || 0,
        "",
        "",
        "",
      ]);
      for (const [, channel, status, n] of byCampaign.get(c.id) || []) {
        table.push([
          ...fields,
          "",
          "",
          "",
          labels[channel] || channel,
          states[status] || status,
          n,
        ]);
      }
    }
    csv(table, "comunicados-" + year);
  };
  return (
    <button type="button" className="secondary" onClick={exportAll}>
      <Download size={15} />
      CSV · {campaigns.length}
    </button>
  );
}
