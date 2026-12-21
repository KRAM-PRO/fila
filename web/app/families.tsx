import { useText } from "./language";
import { useState, useEffect, FormEvent } from "react";
import { ZoomCode } from "./zoom-code";
import {
  UserPlus,
  Plus,
  X,
  Copy,
  Mail,
  SlidersHorizontal,
  FileUp,
  Download,
  Inbox,
  Check,
  Contact,
  ArrowRight,
  RefreshCw,
} from "lucide-react";
import { Modal, SearchBox } from "./common";
import {
  ClubProps,
  Application,
  Member,
  api,
  code,
  when,
  money,
  normalize,
  labelYear,
} from "./model";
import { template, readFamilies, Family } from "./import";

export function Share({
  link,
  address,
  sender,
}: {
  link: string;
  address?: string;
  sender?: string;
}) {
  const tr = useText();

  const [sending, wait] = useState(false),
    [sent, done] = useState(false),
    [error, err] = useState("");
  async function send() {
    if (!sender || sending || sent) return;
    wait(true);
    err("");
    try {
      const invitation = new URLSearchParams(new URL(link).hash.slice(1)).get(
        "invite",
      );
      await api("/api/invitations/" + encodeURIComponent(sender) + "/send", {
        invitation,
      });
      done(true);
    } catch (e) {
      err((e as Error).message);
    } finally {
      wait(false);
    }
  }
  const [copied, mark] = useState(false);
  return (
    <div className="stack share-club">
      <ZoomCode
        value={link}
        marginSize={3}
        size={146}
        title={tr("Enlace de alta")}
      />
      <input
        aria-label={tr("Enlace de alta")}
        readOnly
        value={link}
        onFocus={(e) => e.target.select()}
      />
      <div className="club-actions">
        <button
          type="button"
          className="secondary"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(link);
              mark(true);
            } catch {
              window.prompt("Copia este enlace", link);
            }
          }}
        >
          {copied ? <Check size={17} /> : <Copy size={17} />}
          {copied ? tr("Copiado") : tr("Copiar enlace")}
        </button>
        <a
          className="link row"
          href={
            "mailto:" +
            encodeURIComponent(address || "") +
            "?subject=" +
            encodeURIComponent("Filà · Alta en la cábila") +
            "&body=" +
            encodeURIComponent(
              "Abre el enlace de Filà para completar el alta en la cábila.\n\n" +
                link,
            )
          }
        >
          <Mail size={17} />
          {tr("Abrir correo")}
        </a>
      </div>
      {sender && address && (
        <div className="stack">
          <button
            type="button"
            className="primary"
            disabled={sending || sent}
            onClick={send}
          >
            <Mail size={17} />
            {sending
              ? tr("Enviando…")
              : sent
                ? tr("Aceptada por el proveedor")
                : tr("Enviar invitación desde Filà")}
          </button>
          <small className="mail-recipient">
            {tr("Destinatario ·")} {address}
          </small>
          {!!error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </div>
      )}
      <p className="hint">
        {tr(
          "Comparte este enlace o el QR únicamente con la persona que vaya a completar el alta.",
        )}
      </p>
    </div>
  );
}
export function Apply({
  token,
  production,
}: {
  token: string;
  production: boolean;
}) {
  const tr = useText();

  const [people, set] = useState<[string, boolean][]>([["", false]]),
    [sent, done] = useState(false),
    [busy, wait] = useState(false),
    [error, err] = useState("");
  const [target, setTarget] = useState("");
  useEffect(() => {
    let cancelled = false;
    api<{ label: string; yr: number }>("/api/apply/preview", { code: token })
      .then((v) => {
        if (!cancelled) setTarget(v.label + " · " + labelYear(v.yr));
      })
      .catch((e) => {
        if (!cancelled) err(e.message);
      });
    return () => {
      cancelled = true;
    };
  }, [token]);
  async function send(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    wait(true);
    err("");
    try {
      await api("/api/apply", {
        code: token,
        email: new FormData(e.currentTarget).get("contact"),
        people,
      });
      done(true);
      history.replaceState(null, "", "/");
    } catch (e) {
      err((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="login-card stack">
      <h1>{sent ? tr("Solicitud enviada") : tr("Solicitar el alta")}</h1>
      <strong>{target}</strong>
      {!target ? (
        <p className="hint">{error || tr("Comprobando enlace…")}</p>
      ) : sent ? (
        <p>
          {tr(
            "La cábila revisará tu solicitud. El acceso a Filà requiere una invitación personal.",
          )}
        </p>
      ) : (
        <form onSubmit={send}>
          <p className="hint">
            {tr(
              "Añade a tu familia empezando por la persona adulta responsable.",
            )}
            {!production && (
              <> {tr("En esta demo utiliza únicamente datos ficticios.")}</>
            )}
          </p>
          <label>
            {tr("Correo del responsable")}
            <input type="email" name="contact" required maxLength={240} />
          </label>
          {people.map(([n, minor], i) => (
            <div className="row" key={i}>
              <input
                value={n}
                aria-label={tr("Nombre") + " " + (i + 1)}
                placeholder={
                  i ? tr("Nombre del familiar") : tr("Nombre y apellidos")
                }
                required
                maxLength={70}
                onChange={(e) =>
                  set(
                    people.map((p, j) =>
                      i === j ? [e.target.value, minor] : p,
                    ),
                  )
                }
              />
              {i > 0 && (
                <>
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={minor}
                      onChange={(e) =>
                        set(
                          people.map((p, j) =>
                            i === j ? [n, e.target.checked] : p,
                          ),
                        )
                      }
                    />
                    {tr("Menor")}
                  </label>
                  <button
                    type="button"
                    aria-label={tr("Quitar integrante")}
                    onClick={() => set(people.filter((_, j) => i !== j))}
                  >
                    <X size={16} />
                  </button>
                </>
              )}
            </div>
          ))}
          {people.length < 12 && (
            <button
              type="button"
              className="link"
              onClick={() => set([...people, ["", false]])}
            >
              <Plus size={16} />
              {tr("Añadir familiar")}
            </button>
          )}
          {error && (
            <p role="alert" className="error">
              {error}
            </p>
          )}
          <button className="primary" disabled={busy}>
            {tr("Enviar solicitud")}
          </button>
        </form>
      )}
      <a className="link" href="/">
        {tr("Volver a Filà")}
      </a>
    </div>
  );
}

type FormProps = ClubProps & {
  save: (body: object, msg: string) => Promise<void>;
};
function Edit({
  data,
  org,
  busy,
  save,
  selected,
  card,
}: { selected: Member; card: (m: Member) => void } & FormProps) {
  const tr = useText();

  const { household } = selected;
  const family = data.members.filter((m) => m.household === household);
  const [people, set] = useState(
    family.map((m) => ({
      id: m.id,
      fullname: m.fullname,
      minor: !!m.minor,
      enabled: !!m.enabled,
    })),
  );
  const [contact, mail] = useState(
    data.club.contacts?.find(([id]) => id === household)?.[1] || "",
  );
  const [link, share] = useState(""),
    [error, err] = useState(""),
    [waiting, wait] = useState(false);
  const fee = data.fees.find((f) => f.household === household)!;
  const active = org.active === data.season.yr;
  async function invite() {
    wait(true);
    err("");
    try {
      const res = await api<{ invitation: string }>("/api/team/" + org.org, {
        action: "invite",
        email: contact,
        assignment: { roles: ["socio"], member: household },
      });
      share(location.origin + "/#invite=" + res.invitation);
    } catch (e) {
      err((e as Error).message);
    } finally {
      wait(false);
    }
  }
  const stored = data.club.contacts?.find(([id]) => id === household)?.[1];
  if (link)
    return (
      <div className="stack">
        <p>
          {tr("Invitación personal de")} {family[0].fullname}{" "}
          {tr("· válida durante 48 horas.")}
        </p>
        <Share
          link={link}
          address={contact}
          sender={org.send_invite ? org.org : undefined}
        />
      </div>
    );
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        save(
          { action: "family", household, people, contact },
          "Ficha familiar actualizada",
        );
      }}
    >
      <div className="note line">
        <div>
          <strong>
            {tr("Cuota #")}
            {code(household)}
          </strong>
          <p>
            {money(fee.paid)} {tr("de")} {money(fee.due)} · {fee.balance} pt
          </p>
        </div>
        {selected.pass && (
          <button className="link" type="button" onClick={() => card(selected)}>
            <Contact size={17} />
            {tr("Carnet")}
          </button>
        )}
      </div>
      <fieldset disabled={!active || busy || waiting}>
        {people.map((p, i) => {
          const change = (x: Partial<typeof p>) =>
            set(people.map((v, j) => (j === i ? { ...v, ...x } : v)));
          return (
            <div className="family-edit" key={i}>
              <label>
                {i === 0 ? tr("Responsable adulto") : "Familiar " + i}
                {p.id ? " · #" + code(p.id) : ""}
                <input
                  required
                  value={p.fullname}
                  maxLength={70}
                  onChange={(e) => change({ fullname: e.target.value })}
                />
              </label>
              <div className="row">
                {p.id > 0 ? (
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={p.enabled}
                      onChange={(e) => change({ enabled: e.target.checked })}
                    />
                    {tr("Activo")}
                  </label>
                ) : (
                  <button
                    className="link"
                    type="button"
                    onClick={() => set(people.filter((_, j) => i !== j))}
                  >
                    {tr("Quitar")}
                  </button>
                )}
                {i > 0 && (
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={p.minor}
                      onChange={(e) => change({ minor: e.target.checked })}
                    />
                    {tr("Menor")}
                  </label>
                )}
              </div>
            </div>
          );
        })}
        {active && data.club.manual && people.length < 12 && (
          <button
            type="button"
            className="link"
            onClick={() =>
              set([
                ...people,
                { id: 0, fullname: "", minor: false, enabled: true },
              ])
            }
          >
            <UserPlus size={16} />
            {tr("Añadir familiar")}
          </button>
        )}
        <label>
          {tr("Correo del responsable")}
          <input
            type="email"
            value={contact}
            maxLength={240}
            placeholder={tr("Opcional")}
            onChange={(e) => mail(e.target.value)}
          />
        </label>
        {active && (
          <>
            {!!data.club.policy?.invites &&
              !!stored &&
              stored === contact &&
              !!family[0].enabled && (
                <button type="button" className="link" onClick={invite}>
                  <Mail size={16} />
                  {tr("Crear invitación para el responsable")}
                </button>
              )}
            {error && (
              <p className="error" role="alert">
                {error}
              </p>
            )}
            <p className="hint">
              {tr(
                "La cuota se mantiene al modificar integrantes. Una baja bloquea el carnet y libera las reservas pendientes. La cuenta y sus otros roles se gestionan en Equipo.",
              )}
            </p>
            <button className="primary">{tr("Guardar familia")}</button>
          </>
        )}
      </fieldset>
    </form>
  );
}
function Channels({ data, busy, save }: FormProps) {
  const tr = useText();

  const p = data.club.policy!;
  const [rotate, set] = useState(false);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        save(
          {
            action: "channels",
            manual: f.has("manual"),
            imports: f.has("imports"),
            invites: f.has("invites"),
            requests: f.has("requests"),
            rotate,
          },
          "Vías de alta actualizadas",
        );
      }}
    >
      <p className="hint">
        {tr(
          "Elige cómo incorporar socios. Desactivar las invitaciones de socio invalida las pendientes. Las del personal siguen disponibles.",
        )}
      </p>
      {(
        [
          ["manual", "Alta manual y nuevos familiares", p.manual],
          ["imports", "Importación de Excel y CSV", p.imports],
          [
            "invites",
            "Invitaciones de socio por correo, enlace o QR",
            p.invites,
          ],
          ["requests", "Solicitudes con aprobación", p.code],
        ] as const
      ).map(([name, label, on]) => (
        <label key={name} className="check">
          <input type="checkbox" name={name} defaultChecked={!!on} />
          {label}
        </label>
      ))}
      {!!p.code && (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={rotate}
              onChange={(e) => set(e.target.checked)}
            />
            {tr("Generar otro enlace e invalidar el anterior")}
          </label>
          {!rotate && (
            <Share link={location.origin + "/#solicitud=" + p.code} />
          )}
        </>
      )}
      {!p.code && (
        <p className="hint">
          {tr(
            "Activa las solicitudes y vuelve a abrir esta ventana para compartir el enlace y el QR.",
          )}
        </p>
      )}
      <button disabled={busy} className="primary">
        {tr("Guardar vías de alta")}
      </button>
    </form>
  );
}
function Renew({ data, busy, save }: FormProps) {
  const tr = useText();

  const [selected, choose] = useState<number[]>([]),
    [query, filter] = useState("");
  const eligible = data.club.renewable || [];
  return (
    <div className="stack">
      <p className="hint">
        {tr(
          "Recupera fichas activas de la temporada anterior con su mismo número, importe y puntos previstos. Los pagos y el saldo empiezan a cero.",
        )}
      </p>
      <SearchBox
        value={query}
        set={filter}
        placeholder={tr("Buscar responsable o número")}
      />
      <div className="club-scroll">
        {eligible
          .filter(([id, n]) =>
            normalize(n + " " + code(id)).includes(normalize(query.trim())),
          )
          .map(([id, n, due, size]) => (
            <label className="line check" key={id}>
              <input
                type="checkbox"
                checked={selected.includes(id)}
                onChange={(e) =>
                  choose(
                    e.target.checked
                      ? [...selected, id]
                      : selected.filter((v) => v !== id),
                  )
                }
              />
              <span>
                {n}
                <small>
                  #{code(id)} · {size} {size === 1 ? tr("socio") : tr("socios")}
                </small>
              </span>
              <b className="end">{money(due)}</b>
            </label>
          ))}
      </div>
      <button
        className="primary"
        disabled={!selected.length || busy || selected.length > 500}
        onClick={() =>
          save({ action: "renew", households: selected }, "Cuotas renovadas")
        }
      >
        {tr("Renovar selección (")}
        {selected.length})
      </button>
    </div>
  );
}
function ImportForm({ save, busy }: FormProps) {
  const tr = useText();

  const [groups, set] = useState<Family[]>([]),
    [error, err] = useState(""),
    [loading, wait] = useState(false);
  const count = groups.reduce((s, f) => s + f.people.length, 0);
  return (
    <div className="stack">
      <p className="hint">
        {tr(
          "Una fila por persona. Repite la referencia de la familia y escribe primero al adulto responsable, con el importe en euros, los puntos y el correo opcional.",
        )}
      </p>
      <a
        className="link row"
        download="Fila-socios.csv"
        href={
          "data:text/csv;charset=utf-8," +
          encodeURIComponent("\ufeff" + template)
        }
      >
        <Download size={17} />
        {tr("Descargar plantilla CSV")}
      </a>
      <label>
        {tr("Excel (.xlsx) o CSV · hasta 500 personas")}
        <input
          type="file"
          accept=".xlsx,.csv"
          disabled={loading || busy}
          onChange={async (e) => {
            const file = e.target.files?.[0];
            err("");
            set([]);
            if (!file) return;
            wait(true);
            try {
              set(await readFamilies(file));
            } catch (e) {
              err((e as Error).message);
            } finally {
              wait(false);
            }
          }}
        />
      </label>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {loading && <p>{tr("Leyendo archivo…")}</p>}
      {groups.length > 0 && (
        <>
          <strong>
            {count} {tr("socios ·")} {groups.length} {tr("cuotas ·")}{" "}
            {money(groups.reduce((sum, f) => sum + f.due, 0))}
          </strong>
          <div className="club-scroll">
            {groups.map((f) => (
              <div key={f.reference} className="line">
                <span>
                  {f.reference} · {f.people[0][0]}
                  <small>
                    {f.people.length} {tr("integrantes")}
                  </small>
                </span>
                <b>{money(f.due)}</b>
              </div>
            ))}
          </div>
          <p className="hint">
            {tr(
              "Solo se crearán cuotas nuevas. Si alguna referencia ya se importó en esta temporada se cancelará el lote entero.",
            )}
          </p>
          <button
            className="primary"
            disabled={busy}
            onClick={() =>
              save(
                { action: "import", families: groups },
                count + " socios importados",
              )
            }
          >
            {tr("Confirmar importación")}
          </button>
        </>
      )}
    </div>
  );
}
function Review({ data, busy, save }: FormProps) {
  const tr = useText();

  const [target, pick] = useState<Application>();
  const [reject, decline] = useState(false);
  if (!target)
    return (
      <div className="stack">
        {data.club.requests?.map((v) => (
          <button key={v.id} className="line" onClick={() => pick(v)}>
            <span>
              {v.people[0][0]} · {v.people.length} {tr("integrantes")}
              <small>
                {when(v.created)} · {v.email}
              </small>
            </span>
            <ArrowRight size={17} />
          </button>
        ))}
      </div>
    );
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        save(
          {
            action: "decide",
            id: target.id,
            approve: !reject,
            due: Math.round(Number(f.get("due")) * 100),
            award: Number(f.get("award")),
          },
          reject ? "Solicitud rechazada" : "Familia incorporada",
        );
      }}
    >
      <div className="note">
        {target.people.map(([name, m], i) => (
          <p key={i}>
            {name} · {m ? tr("Menor") : i ? tr("Adulto") : tr("Responsable")}
          </p>
        ))}
        <strong>{target.email}</strong>
      </div>
      {reject ? (
        <p>{tr("Se eliminará esta solicitud sin dar de alta a la familia.")}</p>
      ) : (
        <>
          <div className="fields">
            <label>
              {tr("Cuota (€)")}
              <input type="number" step=".01" min=".01" required name="due" />
            </label>
            <label>
              {tr("Puntos")}
              <input type="number" min={0} required name="award" />
            </label>
          </div>
          <p className="hint">
            {tr(
              "La aprobación crea la cuota pendiente. Desde la ficha puedes generar una invitación personal para acceder a la aplicación.",
            )}
          </p>
        </>
      )}
      <button className="primary" disabled={busy}>
        {reject ? tr("Confirmar rechazo") : tr("Aprobar solicitud")}
      </button>
      <button type="button" className="link" onClick={() => decline(!reject)}>
        {reject ? tr("Volver") : tr("Rechazar solicitud")}
      </button>
    </form>
  );
}
export function Families(
  props: ClubProps & {
    selected?: Member;
    clear: () => void;
    card: (m: Member) => void;
    mode: string;
    filter: (v: string) => void;
  },
) {
  const tr = useText();

  const { data, org, selected, clear, busy, card, filter, mode } = props;
  const [form, open] = useState(""),
    [error, err] = useState("");
  const policy = data.club.policy,
    pending = data.club.requests?.length || 0;
  const close = () => {
    clear();
    open("");
    err("");
  };
  const save = async (body: object, msg: string) => {
    err("");
    try {
      await props.submit(body, msg);
      close();
    } catch (e) {
      err((e as Error).message);
    }
  };
  const controls = { ...props, save };
  return (
    <>
      <div className="club-toolbar">
        <div className="club-switch">
          {[
            ["", "Todos"],
            ["family", "Familias"],
            ["child", "Menores"],
            ["off", "Bajas"],
          ].map(([k, v]) => (
            <button key={k} aria-pressed={mode === k} onClick={() => filter(k)}>
              {v}
            </button>
          ))}
        </div>
        {policy && org.active === data.season.yr && (
          <div className="club-actions">
            {pending > 0 && (
              <button
                className="link"
                onClick={() => open("Solicitudes pendientes")}
              >
                <Inbox size={17} />
                {tr("Solicitudes (")}
                {pending})
              </button>
            )}
            {!!policy.manual && !!data.club.renewable?.length && (
              <button className="link" onClick={() => open("Renovar cuotas")}>
                <RefreshCw size={17} />
                {tr("Renovar")}
              </button>
            )}
            {!!policy.imports && (
              <button className="link" onClick={() => open("Importar socios")}>
                <FileUp size={17} />
                {tr("Importar")}
              </button>
            )}
            <button className="link" onClick={() => open("Vías de alta")}>
              <SlidersHorizontal size={17} />
              {tr("Vías de alta")}
            </button>
          </div>
        )}
      </div>
      {(selected || form) && (
        <Modal
          title={selected ? tr("Ficha familiar") : form}
          close={() => {
            if (!busy) close();
          }}
        >
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {selected ? (
            <Edit
              {...controls}
              selected={selected}
              card={(m) => {
                close();
                card(m);
              }}
            />
          ) : form === "Vías de alta" ? (
            <Channels {...controls} />
          ) : form === "Renovar cuotas" ? (
            <Renew {...controls} />
          ) : form === "Importar socios" ? (
            <ImportForm {...controls} />
          ) : (
            <Review {...controls} />
          )}
        </Modal>
      )}
    </>
  );
}
