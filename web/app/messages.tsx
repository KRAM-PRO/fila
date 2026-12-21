import { useText, translateLabels } from "./language";
import { FormEvent, useState, useEffect } from "react";
import { Mail, Check, Bell } from "lucide-react";
import { api, Data, when } from "./model";
import { PushDevices, PushStats, hasPush } from "./push";
import {
  AudiencePicker,
  CampaignComposer,
  CampaignExport,
  CampaignReach,
} from "./campaign";
import { MessageDraft } from "./message-draft";
import { ReminderChoices, Reminders } from "./reminders";
import type { Letter } from "./messages-model";
import {
  PanelProps,
  fields,
  input,
  pick,
  check,
  tabs,
  usePanel,
} from "./operations";
const baseChannels: Record<string, string> = {
  inbox: "Buzón interno",
  web: "Aviso del navegador",
  email: "Correo electrónico",
  sms: "SMS",
  whatsapp: "WhatsApp Business",
  wallet: "Actualización de pase por relé",
  google_wallet: "Mensaje directo en Google Wallet",
  apple_wallet: "Avisos en Apple Wallet",
};
const baseGroups: Record<string, string> = {
  reminder_instalment: "Vencimiento de cuota",
  reminder_overdue: "Plazo pendiente",
  reminder_expiry: "Caducidad de puntos",
  reminder_shift: "Próximo turno",
  all: "Todas las cuentas",
  booking: "Con reserva",
  ticket: "Con entrada vigente",
  participants: "Con reserva o entrada",
  staff: "Personal con turno asignado",
  admin: "Administración",
  camarero: "Barra",
  cajero: "Caja",
  cocina: "Cocina",
  acceso: "Control de acceso",
  socio: "Socios",
  invitado: "Invitados con cuenta",
  unpaid: "Cuota pendiente",
  expiry: "Puntos que caducan en siete días",
  shift: "Turno en las próximas 24 horas",
};
const baseStatuses: Record<string, string> = {
  current: "Al día en Google",
  retired: "Desactivados",
  published: "Disponibles para descargar",
  replaced: "Sustituidos por otro aviso",
  idle: "Sin cambios",
  ready: "En la aplicación",
  queued: "En cola",
  withdrawn: "Retirados",
  sending: "En proceso",
  accepted: "Aceptados por el proveedor",
  sent: "Enviados al operador",
  delivered: "Entregados",
  read: "Leídos",
  review: "Para revisar",
  reviewed: "Revisados",
};
const issues: Record<string, string> = {
  network: "Fallo de conexión",
  limited: "Límite del proveedor",
  service: "Servicio interrumpido",
  busy: "El proveedor sigue procesando el envío",
  configuration: "Revisar el dominio y la clave del servidor",
  invalid: "Mensaje rechazado",
  conflict: "El proveedor detectó datos distintos para la misma referencia",
  response: "Respuesta sin referencia de envío",
  expired: "Agotado el plazo de reintento",
  changed: "Ha cambiado el mensaje o el destinatario",
  sender: "El remitente ya no está habilitado",
  recipient: "Dirección de correo no admitida",
};
const phoneIssues: Record<string, string> = {
  route: "La ruta de la cábila ha cambiado. El mensaje no se envió.",
  number: "Número incorrecto o prefijo no autorizado.",
  unknown:
    "Sin confirmación del proveedor. Consulta Twilio antes de repetir el comunicado.",
  configuration: "Comprueba la clave de Twilio y sus permisos.",
  invalid: "Revisa el remitente, el destino y el contenido del aviso.",
  limited: "La cuenta alcanzó el límite de solicitudes.",
  lookup: "No se pudo actualizar el estado. Se muestra el último recibido.",
  undelivered: "El proveedor informó de un fallo de entrega.",
};
const passIssues: Record<string, string> = {
  configuration: "Revisa los permisos de la cuenta de servicio y la clase.",
  inactive:
    "El emisor ha inactivado el pase. Da de baja este pase y solicita otro.",
  mismatch:
    "El pase de Google difiere del registro de Filà. Revisa el emisor y la clase.",
  missing:
    "El pase no existe en Google. El titular puede volver a solicitarlo.",
  network: "Google Wallet no responde.",
  limited: "Google ha limitado las solicitudes.",
  invalid: "Revisa los datos del carnet y el formato de la clase.",
};
const googleIssues: Record<string, string> = {
  quota:
    "Se ha alcanzado el límite de tres notificaciones por pase en 24 horas.",
  changed: "El carnet se ha bloqueado o cambiado, o se retiró la autorización.",
  missing: "El pase no existe en la cuenta del emisor.",
  inactive:
    "El pase no está activo, no se ha guardado o no coincide con el carnet.",
  invalid: "Google rechazó el formato del mensaje.",
  configuration: "Revisa los permisos de la cuenta de servicio y la clase.",
  unknown:
    "Google podría haber añadido el mensaje. Comprueba el pase antes de volver a publicar.",
  network: "No se pudo consultar la pasarela.",
  limited: "Google ha limitado las solicitudes.",
  full: "El pase ya contiene diez mensajes. Revisa el historial en Google Wallet.",
  route: "El emisor o la clase han cambiado.",
  expired: "Se ha agotado el plazo del aviso o ha terminado la temporada.",
};
const titles = {
  reminder_choices: "Silenciar recordatorios",
  stop_google_pass: "Desactivar el pase con saldo de Google Wallet",
  retry_google_passes: "Reintentar actualizaciones de Google Wallet",
  resolve_google: "Cerrar incidencia de Google Wallet",
  publish: "Nuevo comunicado",
  template: "Nueva plantilla",
  preferences: "Mis preferencias",
  cancel: "Retirar comunicado",
  resolve_mail: "Cerrar incidencia de correo",
  resolve_phone: "Cerrar incidencia de Twilio",
  remove: "Eliminar plantilla",
};

export function InboxWatcher({
  current,
  data,
  org,
  open,
  update,
}: {
  current: boolean;
  data: Data;
  org: string;
  open: () => void;
  update: (s: Letter[]) => void;
}) {
  const tr = useText();

  const initial = data.messages?.inbox;
  useEffect(() => {
    if (!initial) return;
    let active = true;
    const linked = hasPush(data.messages.push).catch(() => true);
    async function notify(values: Letter[]) {
      if ((await linked) || !active) return;
      if (data.messages.push) {
        try {
          if (sessionStorage.getItem("fila-al-frente-" + org) !== "1") return;
        } catch {
          return;
        }
      }
      if (!("Notification" in window) || Notification.permission !== "granted")
        return;
      for (const [id, title, body, , , channel] of values
        .filter((v) => !v[4] && v[5] === "web")
        .slice(0, 3)) {
        try {
          if (sessionStorage.getItem("seen-" + id) || channel !== "web")
            continue;
          const n = new Notification(data.messages.push ? "Filà" : title, {
            body: data.messages.push
              ? "Tienes un nuevo comunicado. Abre Filà para consultarlo."
              : body,
            tag: id,
            icon: "/fila.svg",
          });
          n.onclick = () => {
            window.focus();
            open();
            n.close();
          };
          sessionStorage.setItem("seen-" + id, "1");
        } catch {}
      }
    }
    notify(initial);
    const timer = setInterval(async () => {
      try {
        const values = await api<Letter[]>(
          "/api/messages/" + org + "/" + data.season.yr,
        );
        if (active && JSON.stringify(values) !== JSON.stringify(initial)) {
          update(values);
          notify(values);
        }
      } catch {}
    }, 30000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [org, data.season.yr, initial, data.messages?.push]);
  const unread = initial?.filter((v) => v[5] === "inbox" && !v[4]).length;
  return !current && unread ? (
    <button className="note row" onClick={open}>
      <Mail size={17} />
      {unread === 1
        ? tr("Tienes un comunicado sin leer")
        : unread + " " + tr("comunicados sin leer")}
    </button>
  ) : null;
}
export function MessagesPanel(props: PanelProps & { refresh: () => void }) {
  const tr = useText();
  const channels = translateLabels(tr, baseChannels);
  const groups = translateLabels(tr, baseGroups);
  const statuses = translateLabels(tr, baseStatuses);

  const {
    data: {
      messages: s,
      rights: { admin },
    },
    busy,
    archived,
  } = props;
  const {
    tab,
    show,
    mode,
    key,
    button,
    modal,
    notice,
    send,
    open,
    tell: confirm,
  } = usePanel(props, "messages", titles);
  const [info, tell] = useState("");
  const [filter, chooseFilter] = useState("all");
  const [limit, more] = useState(15);
  const review = new Set(
    s.stats?.filter((row) => row[2] === "review").map((row) => row[0]),
  );
  const campaigns = (s.campaigns ?? []).filter((c) => {
    if (filter === "review") return review.has(c.id);
    const reminder = c.segment.startsWith("reminder_");
    return filter === "all" || (filter === "reminder" ? reminder : !reminder);
  });
  const pref = s.pref.split(",");
  async function save(e: FormEvent<HTMLFormElement>) {
    const { v, all } = fields(e),
      action = mode,
      title = v("title"),
      body = v("body"),
      channels = all("channels");
    if (action === "stop_google_pass")
      await send(
        { action, id: key },
        "Baja solicitada. Google recibirá la actualización en el siguiente envío.",
      );
    if (action === "retry_google_passes")
      await send({ action }, "Actualizaciones devueltas a la cola");
    if (action === "template") await send({ action, title, body });
    if (action === "reminder_choices")
      await send({ action, muted: all("muted") }, tr("Preferencias guardadas"));
    if (
      action === "resolve_mail" ||
      action === "resolve_phone" ||
      action === "resolve_google"
    )
      await send({ action, id: key, note: v("note") }, "Revisión guardada");
    const google_class = channels.includes("google_wallet")
      ? s.google_wallet?.class_id || ""
      : "";
    if (action === "preferences")
      await send({
        action,
        channels,
        google_class,
        google_pass_id: channels.includes("google_wallet")
          ? v("google_pass_id")
          : "",
        apple_serial: channels.includes("apple_wallet")
          ? s.apple_wallet?.serial
          : "",
        phone: v("phone"),
      });
    if (action === "remove" || action === "cancel")
      await send({ action, id: key });
  }
  const box = s.inbox.filter((v) => v[5] === "inbox"),
    web = s.inbox.filter((v) => v[5] === "web");
  const tpl = s.templates?.[key];
  function pane(items: Letter[]) {
    return items.map(([id, title, body, time, seen]) => (
      <article key={id} className="bill-record stack">
        <div className="line bill-wrap">
          <strong>{title}</strong>
          <small>{when(time)}</small>
        </div>
        <span style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
          {body}
        </span>
        {seen ? (
          <small className="row">
            <Check size={16} />
            {tr("Leído ·")} {when(seen)}
          </small>
        ) : (
          !archived && (
            <button
              className="link"
              disabled={busy}
              onClick={() => send({ action: "seen", id }, "Marcado como leído")}
            >
              {tr("Marcar como leído")}
            </button>
          )
        )}
      </article>
    ));
  }
  const editor = (
    <>
      {mode === "reminder_choices" && (
        <ReminderChoices muted={s.muted_reminders ?? []} />
      )}
      {["publish", "template"].includes(mode) && (
        <MessageDraft
          key={mode + key}
          template={tpl}
          publish={mode === "publish"}
          twilio={s.twilio}
        />
      )}
      {mode === "publish" && (
        <>
          <AudiencePicker
            groups={groups}
            events={props.data.club.events || []}
          />
          {pick(
            tr("Correo electrónico"),
            "mail",
            {
              none: "Sin correo electrónico",
              ...(s.sender ? { direct: "Resend · " + s.sender } : {}),
              relay: "Relé HTTPS del servidor",
            },
            "none",
          )}
          {s.sender && (
            <small>
              {tr(
                "Resend enviará un correo individual a cada destinatario que lo haya autorizado. Se aplican las condiciones de tu proveedor.",
              )}
            </small>
          )}
          {input(
            tr("Programar para · vacío para ahora"),
            "due",
            "",
            "datetime-local",
            true,
          )}
        </>
      )}
      {["publish", "preferences"].includes(mode) && (
        <>
          {Object.entries(channels)
            .filter(
              ([k]) =>
                k !== "google_wallet" &&
                k !== "apple_wallet" &&
                (mode !== "publish" ||
                  !["email", "sms", "whatsapp"].includes(k)),
            )
            .map(([k, label]) =>
              check(
                label,
                "channels",
                mode === "publish" ? k === "inbox" : pref.includes(k),
                k,
              ),
            )}
          {s.apple_wallet &&
            (mode === "publish" || s.apple_wallet.devices > 0) && (
              <div className="note stack">
                {check(
                  mode === "publish"
                    ? tr("Actualizar el aviso de Apple Wallet")
                    : tr("Autorizo avisos en mi pase de Apple Wallet"),
                  "channels",
                  mode === "preferences" && s.apple_wallet.active,
                  "apple_wallet",
                )}
                <small>
                  {mode === "publish"
                    ? tr(
                        "Solo para cambios relacionados con el carnet. El último aviso sustituye al anterior. Evita promociones y datos personales. No combines el envío directo con el relé.",
                      )
                    : tr(
                        "El aviso será visible en todos los dispositivos que hayan guardado el pase. Si retiras el permiso se borrará en la siguiente actualización.",
                      )}
                </small>
              </div>
            )}
          {s.google_wallet?.class_id &&
            (mode === "publish" || s.google_wallet.eligible) && (
              <div className="note stack">
                {check(
                  mode === "publish"
                    ? tr("Publicar en Google Wallet y solicitar notificación")
                    : tr("Autorizo mensajes en mi pase de Google Wallet"),
                  "channels",
                  mode === "preferences" && s.google_wallet.active,
                  "google_wallet",
                )}
                {mode === "preferences" &&
                  s.google_pass?.live &&
                  pick(
                    tr("Pase que recibirá los mensajes"),
                    "google_pass_id",
                    {
                      "": "Solo carnet",
                      [s.google_pass.id]: "Carnet con saldo",
                    },
                    s.google_wallet.active
                      ? s.google_wallet.pass_id
                      : s.google_pass.id,
                  )}
                <small>
                  {tr(
                    "Todos los que hayan guardado el pase podrán leer el aviso.",
                  )}{" "}
                  {mode === "publish"
                    ? tr(
                        "Usa solo información relacionada con el carnet y evita datos personales. Evita combinar el envío directo con el relé. Se admiten tres avisos en 24 horas y diez mensajes en el pase.",
                      )
                    : tr(
                        "Si desactivas este canal, los mensajes ya publicados permanecerán en el pase.",
                      )}
                </small>
              </div>
            )}
          {s.push && (
            <p className="hint">
              {mode === "publish"
                ? tr(
                    "Aviso del navegador envía también una notificación a cada dispositivo vinculado.",
                  )
                : tr(
                    "Si desmarcas Aviso del navegador se desvincularán todos tus dispositivos de esta cábila.",
                  )}
            </p>
          )}
          {mode === "preferences" && (
            <>
              {input(
                tr("Teléfono para SMS o WhatsApp"),
                "phone",
                s.phone,
                "tel",
                true,
              )}
              <p className="hint">
                {tr("Autorizo a")} {props.org.label}{" "}
                {tr(
                  "a enviarme avisos por los canales seleccionados. Para SMS y WhatsApp Business indico mi número con prefijo internacional. Puedo retirar cada permiso desmarcándolo. Si cambio de número, se retiran los mensajes pendientes al anterior.",
                )}
              </p>
            </>
          )}
        </>
      )}
      {(mode === "resolve_mail" ||
        mode === "resolve_phone" ||
        mode === "resolve_google") && (
        <>
          <p>
            {tr("Revisa el envío en")}{" "}
            {mode === "resolve_google"
              ? "Google Wallet"
              : mode === "resolve_mail"
                ? "Resend"
                : "Twilio"}{" "}
            {tr(
              "antes de cerrar la incidencia. El cierre queda registrado y conserva el historial sin reenviar el mensaje.",
            )}
          </p>
          <small style={{ overflowWrap: "anywhere" }}>{key}</small>
          <label>
            {tr("Resolución")}
            <input
              name="note"
              minLength={5}
              maxLength={120}
              required
              placeholder={tr("Resultado de la revisión")}
            />
          </label>
        </>
      )}
      {mode === "stop_google_pass" && (
        <p>
          {tr(
            "Se retirarán el saldo y el QR del pase con actualizaciones. Filà dejará de enviarle avisos. Tu cuenta, el carnet web y tus puntos se conservarán. Si has perdido el dispositivo, bloquea el carnet y regenera el QR.",
          )}
        </p>
      )}
      {mode === "retry_google_passes" && (
        <p>
          {tr(
            "Se volverá a solicitar a Google la actualización de los pases en revisión de esta cábila para la clase configurada. Los comunicados quedan fuera de este reintento.",
          )}
        </p>
      )}
      {mode === "cancel" && (
        <p>
          {tr(
            "Se retirará del buzón y se cancelarán los envíos pendientes. Las entregas en curso o procesadas no se pueden recuperar.",
          )}
        </p>
      )}
      {mode === "remove" && (
        <p>
          {tr("Se eliminará esta plantilla. Se conservarán sus comunicados.")}
        </p>
      )}
    </>
  );
  return (
    <div className="billing ops stack">
      {notice}
      <section className="card">
        {tabs(
          [
            "Buzón",
            "Preferencias",
            ...(admin ? ["Comunicados", "Plantillas", "Recordatorios"] : []),
          ],
          tab,
          show,
        )}
        <div className="padding stack">
          {tab === 4 && admin && <Reminders {...props} />}
          {tab === 0 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Buzón de la cábila")}</h2>
                {admin && button("publish", "", "Redactar", "primary")}
              </div>
              {!box.length && !web.length && (
                <p className="empty">{tr("Todavía no tienes comunicados.")}</p>
              )}
              {pane(box)}
              {!!web.length && (
                <details
                  open={
                    new URLSearchParams(location.search).has("avisos") ||
                    !box.length
                  }
                >
                  <summary>
                    {tr("Avisos del navegador ·")} {web.length}
                  </summary>
                  {pane(web)}
                </details>
              )}
            </>
          )}
          {tab === 1 && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Mis canales")}</h2>
                {button("preferences", "", "Editar")}
              </div>
              {Object.entries(channels)
                .filter(
                  ([k]) =>
                    (k !== "google_wallet" || !!s.google_wallet) &&
                    (k !== "apple_wallet" || !!s.apple_wallet),
                )
                .map(([k, label]) => (
                  <div key={k} className="bill-record">
                    <strong>{label}</strong>
                    <small>
                      {pref.includes(k) ? tr("Activado") : tr("Desactivado")}
                    </small>
                  </div>
                ))}
              {s.choices?.length > 0 && (
                <details>
                  <summary>{tr("Cambios en mis canales")}</summary>
                  {s.choices.map(([stamp, list, phone], i) => (
                    <div key={i} className="bill-record">
                      <div>
                        <strong>
                          {new Date(stamp * 1000).toLocaleString()}
                        </strong>
                        <small>
                          {list
                            ? list
                                .split(",")
                                .map((k) => channels[k])
                                .join(" · ")
                            : tr("Sin canales activos")}
                        </small>
                        {phone === 1 && (
                          <small>
                            {tr("Se actualizó el teléfono de avisos.")}
                          </small>
                        )}
                      </div>
                    </div>
                  ))}
                </details>
              )}
              <div className="bill-record bill-wrap">
                <div>
                  <strong>{tr("Recordatorios")}</strong>
                  <small>
                    {tr("Tipos silenciados")} · {s.muted_reminders?.length ?? 0}
                  </small>
                </div>
                {button(
                  "reminder_choices",
                  "",
                  "Silenciar recordatorios",
                  "link",
                )}
              </div>
              {s.apple_wallet && (
                <div className="note stack">
                  <strong>
                    Apple Wallet · {s.apple_wallet.devices}{" "}
                    {s.apple_wallet.devices === 1
                      ? tr("dispositivo")
                      : tr("dispositivos")}
                  </strong>
                  <small>
                    {!s.apple_wallet.eligible
                      ? tr(
                          "Las actualizaciones requieren un carnet propio de socio adulto.",
                        )
                      : s.apple_wallet.devices
                        ? tr(
                            "En Editar puedes elegir si la cábila puede publicar avisos en tu pase. El saldo se actualiza por separado.",
                          )
                        : tr(
                            "Desde tu carnet, elige Guardar con actualizaciones y añade el pase a Apple Wallet. Vuelve a abrir Preferencias para activar los avisos.",
                          )}
                  </small>
                </div>
              )}
              {!!s.google_pass?.closing && (
                <p className="note">
                  {tr("Bajas de pases pendientes en Google Wallet ·")}{" "}
                  {s.google_pass.closing}
                  {tr(
                    ". Si has perdido el teléfono, bloquea el carnet y regenera el QR.",
                  )}
                </p>
              )}
              {s.google_pass &&
                (s.google_pass.eligible || s.google_pass.id) && (
                  <div className="note stack">
                    <strong>{tr("Google Wallet · Carnet con saldo")}</strong>
                    {s.google_pass.id ? (
                      <>
                        <span>
                          {statuses[s.google_pass.state] || s.google_pass.state}
                        </span>
                        {!!s.google_pass.synced && (
                          <small>
                            {tr("Última actualización aceptada por Google el")}{" "}
                            {when(s.google_pass.synced)}
                          </small>
                        )}
                        {s.google_pass.issue && (
                          <small>
                            {passIssues[s.google_pass.issue] ||
                              "Revisa el pase en Google Wallet."}
                          </small>
                        )}
                        <small>
                          {tr(
                            "Desactiva aquí el pase con saldo si dejas de usarlo, aunque lo hayas borrado del teléfono.",
                          )}
                        </small>
                        {button(
                          "stop_google_pass",
                          s.google_pass.id,
                          "Desactivar pase con saldo",
                        )}
                      </>
                    ) : (
                      <small>
                        {tr(
                          "Desde tu carnet, elige Google Wallet · Guardar con actualizaciones. Puedes utilizar el saldo sin recibir comunicados.",
                        )}
                      </small>
                    )}
                  </div>
                )}
              {s.google_wallet?.class_id && (
                <p className="hint">
                  {s.google_wallet.eligible
                    ? tr(
                        "Guarda primero el carnet en Google Wallet. El permiso de envío está vinculado a ese carnet. Si lo sustituyes, vuelve a autorizarlo en Editar.",
                      )
                    : tr(
                        "Los mensajes de Google Wallet necesitan un carnet de socio activo para una persona adulta.",
                      )}
                </p>
              )}
              {!!s.changed && (
                <small>
                  {tr("Preferencias actualizadas el")} {when(s.changed)}
                </small>
              )}
              {s.push && (
                <PushDevices
                  settings={s.push}
                  enabled={pref.includes("web")}
                  submit={props.submit}
                  disabled={busy || archived}
                />
              )}
              {pref.includes("web") && (!s.push || s.push.eligible) && (
                <button
                  className="secondary"
                  onClick={async () => {
                    try {
                      const granted =
                        (await Notification.requestPermission()) === "granted";
                      if (granted && s.push)
                        sessionStorage.setItem(
                          "fila-al-frente-" + props.org.org,
                          "1",
                        );
                      tell(
                        granted
                          ? "Avisos autorizados en este navegador."
                          : "No se han autorizado los avisos.",
                      );
                    } catch {
                      tell("Este navegador no permite notificaciones aquí.");
                    }
                  }}
                >
                  <Bell size={16} />
                  {s.push
                    ? tr("Permitir avisos con Filà abierta en esta pestaña")
                    : tr("Autorizar en este navegador")}
                </button>
              )}
              {info && <p className="note">{info}</p>}
              <p className="hint">
                {s.push?.key
                  ? tr(
                      "En iPhone y iPad, instala Filà en la pantalla de inicio y ábrela desde el icono.",
                    )
                  : tr(
                      "Los avisos web en primer plano requieren permiso y la aplicación abierta.",
                    )}{" "}
                {tr(
                  "Los demás canales externos necesitan un proveedor configurado.",
                )}
              </p>
            </>
          )}
          {tab === 2 && admin && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Envíos y programación")}</h2>
                {button("publish", "", "Redactar", "primary")}
              </div>
              {s.apple_wallet && (
                <div className="bill-record stack">
                  <strong>
                    {tr("Apple Wallet · Actualizaciones de los dispositivos")}
                  </strong>
                  {!s.apple_stats?.length && (
                    <span>{tr("Sin pases vinculados esta temporada.")}</span>
                  )}
                  {s.apple_stats?.map(([state, count]) => (
                    <span key={state}>
                      {statuses[state] || state} · {count}
                    </span>
                  ))}
                  <small>
                    {tr(
                      "El estado corresponde al último cambio de cada dispositivo, incluido el saldo. Apple puede aceptar una actualización aunque el teléfono aún no la haya descargado.",
                    )}
                  </small>
                  {s.apple_stats?.some(([state]) => state === "review") && (
                    <small>
                      {tr(
                        "Revisa el certificado y el servicio de envíos. El próximo cambio del pase generará un nuevo aviso.",
                      )}
                    </small>
                  )}
                </div>
              )}
              {s.google_pass_stats && (
                <div className="bill-record stack">
                  <strong>
                    {tr("Google Wallet · Estado de los pases con saldo")}
                  </strong>
                  {!s.google_pass_stats.length && (
                    <span>{tr("Sin pases con saldo esta temporada.")}</span>
                  )}
                  {s.google_pass_stats.map(([state, issue, n]) => (
                    <div key={state + "-" + issue} className="stack">
                      <span>
                        {statuses[state] || state} · {n}
                      </span>
                      {issue && <small>{passIssues[issue]}</small>}
                    </div>
                  ))}
                  <small>
                    {tr(
                      "Incluye las bajas pendientes de temporadas anteriores. El estado refleja la respuesta de Google y el teléfono puede tardar en mostrar los cambios.",
                    )}
                  </small>
                  {s.google_pass_stats.some(([state]) => state === "review") &&
                    button(
                      "retry_google_passes",
                      "",
                      "Reintentar actualizaciones",
                    )}
                </div>
              )}
              {s.google_wallet?.class_id && (
                <div className="bill-record stack">
                  <strong>{tr("Google Wallet · Mensajes en el pase")}</strong>
                  <span>
                    {tr("Clase")} {s.google_wallet.class_id}
                  </span>
                  <small>
                    {tr(
                      "Elige el canal al redactar. Cada persona debe autorizarlo para su carnet. El contenido se muestra a todos los que hayan guardado el mismo pase.",
                    )}
                  </small>
                </div>
              )}
              {s.sender && (
                <div className="bill-record stack">
                  <strong>{tr("Correo directo · Resend")}</strong>
                  <span>{s.sender}</span>
                  <small>
                    {tr(
                      "Selecciona el envío directo al redactar. Cada persona debe activar el correo en Preferencias.",
                    )}
                  </small>
                  {!!s.mail_pause && (
                    <p className="note">
                      {tr("Envío directo en pausa hasta")} {when(s.mail_pause)}.
                    </p>
                  )}
                </div>
              )}
              {s.twilio && (
                <div className="bill-record stack">
                  <strong>
                    Twilio ·{" "}
                    {[
                      s.twilio.sms && "SMS",
                      s.twilio.whatsapp && "WhatsApp Business",
                    ]
                      .filter(Boolean)
                      .join(" y ")}
                  </strong>
                  <small>
                    {tr("Prefijos permitidos ·")} {s.twilio.prefixes.join(", ")}
                    {tr(". Elige el proveedor al redactar cada comunicado.")}
                  </small>
                </div>
              )}
              <div className="line bill-wrap">
                <select
                  className="ops-select"
                  aria-label={tr("Envíos y programación")}
                  value={filter}
                  onChange={(e) => {
                    chooseFilter(e.target.value);
                    more(15);
                  }}
                >
                  <option value="all">
                    {tr("Todos")} · {s.campaigns.length}
                  </option>
                  <option value="manual">{tr("Comunicados")}</option>
                  <option value="reminder">{tr("Recordatorios")}</option>
                  <option value="review">
                    {tr("Para revisar")} · {review.size}
                  </option>
                </select>
                <CampaignExport
                  campaigns={campaigns}
                  state={s}
                  groups={groups}
                  labels={channels}
                  states={statuses}
                  events={props.data.club.events || []}
                  year={props.data.season.yr}
                />
                <button
                  type="button"
                  className="link"
                  disabled={busy}
                  onClick={props.refresh}
                >
                  {tr("Actualizar")}
                </button>
              </div>
              {campaigns.slice(0, limit).map((c) => (
                <article className="bill-record stack" key={c.id}>
                  <div className="line bill-wrap">
                    <strong>{c.title}</strong>
                    <b>
                      {c.cancelled
                        ? tr("Retirado")
                        : c.automatic === "done"
                          ? tr("Procesado")
                          : c.automatic === "watch"
                            ? tr("Automático")
                            : tr("Programado")}
                    </b>
                  </div>
                  <span>
                    {groups[c.segment]}{" "}
                    {c.meeting &&
                      " · " +
                        (props.data.club.events?.find((m) => m.id === c.meeting)
                          ?.title || tr("Evento"))}{" "}
                    · {when(c.due)}
                  </span>
                  <small>
                    {c.channels
                      .split(",")
                      .map((k) => channels[k])
                      .join(" · ")}
                  </small>
                  {c.channels.split(",").includes("sms") && (
                    <small>
                      SMS · {c.sms_route ? "Twilio" : tr("Relé HTTPS")}
                    </small>
                  )}
                  {c.channels.split(",").includes("whatsapp") && (
                    <small>
                      WhatsApp Business ·{" "}
                      {c.whatsapp_route ? "Twilio" : tr("Relé HTTPS")}
                    </small>
                  )}
                  {c.channels.split(",").includes("email") && (
                    <small>
                      {c.sender
                        ? "Resend · " + c.sender
                        : tr("Correo por relé HTTPS")}
                    </small>
                  )}
                  <p
                    style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
                  >
                    {c.body}
                  </p>
                  <CampaignReach
                    campaign={c}
                    metrics={s.reach?.[c.id]}
                    labels={channels}
                    states={statuses}
                    stats={s.stats}
                  />
                  {s.stats
                    .filter((a) => a[0] === c.id)
                    .map(([, ch, state, n, seen]) => (
                      <small key={ch + state}>
                        {channels[ch]} · {statuses[state]} {n}{" "}
                        {state === "ready" && "· " + tr("Leídos") + " " + seen}
                      </small>
                    ))}
                  <PushStats
                    stats={s.push_stats?.filter((row) => row[0] === c.id) || []}
                  />
                  {!!c.google_class &&
                    s.google_deliveries?.some((row) => row[0] === c.id) && (
                      <details>
                        <summary>{tr("Seguimiento de Google Wallet")}</summary>
                        {s.google_deliveries
                          .filter((row) => row[0] === c.id)
                          .map(([, id, state, issue, name]) => (
                            <div className="bill-record stack" key={id}>
                              <strong>
                                {name} · {statuses[state] || state}
                              </strong>
                              <small style={{ overflowWrap: "anywhere" }}>
                                {tr("Mensaje fila_")}
                                {id}
                              </small>
                              {issue && (
                                <small>{googleIssues[issue] || issue}</small>
                              )}
                              {state === "review" &&
                                button(
                                  "resolve_google",
                                  id,
                                  "Cerrar incidencia",
                                  "link",
                                )}
                            </div>
                          ))}
                      </details>
                    )}
                  {!!c.sender && s.mail?.some((a) => a[0] === c.id) && (
                    <details>
                      <summary>{tr("Seguimiento del correo")}</summary>
                      {s.mail
                        .filter((a) => a[0] === c.id)
                        .map(
                          ([
                            ,
                            id,
                            state,
                            issue,
                            tries,
                            retry,
                            reference,
                            name,
                          ]) => (
                            <div
                              key={id}
                              className="bill-record stack"
                              style={{ overflowWrap: "anywhere" }}
                            >
                              <strong>
                                {name} · {statuses[state]}
                              </strong>
                              <small>
                                {tr("Intentos")} {tries} {tr("· Envío")} {id}
                              </small>
                              {!!reference && (
                                <small>
                                  {tr("Referencia de Resend ·")} {reference}
                                </small>
                              )}
                              {!!issue && (
                                <span>
                                  {issues[issue] || "Revisar con el proveedor"}
                                </span>
                              )}
                              {state === "queued" && !!retry && (
                                <small>
                                  {tr("Próximo intento a partir de")}{" "}
                                  {when(retry)}
                                </small>
                              )}
                              {state === "review" &&
                                button(
                                  "resolve_mail",
                                  id,
                                  "Cerrar incidencia",
                                  "link",
                                )}
                            </div>
                          ),
                        )}
                    </details>
                  )}
                  {s.phone_deliveries?.some((a) => a[0] === c.id) && (
                    <details>
                      <summary>{tr("Seguimiento de SMS y WhatsApp")}</summary>
                      {s.phone_deliveries
                        .filter((a) => a[0] === c.id)
                        .map(([, id, ch, state, issue, reference, name]) => (
                          <div className="bill-record stack" key={id}>
                            <strong>
                              {name} · {channels[ch]} · {statuses[state]}
                            </strong>
                            {reference ? (
                              <small>
                                {tr("Referencia de Twilio ·")} {reference}
                              </small>
                            ) : (
                              <small>
                                {tr("Envío de Filà ·")} {id}
                              </small>
                            )}
                            {!!issue && (
                              <span>
                                {phoneIssues[issue] ||
                                  "Revisar con el proveedor"}
                              </span>
                            )}
                            {state === "review" &&
                              button(
                                "resolve_phone",
                                id,
                                "Cerrar incidencia",
                                "link",
                              )}
                          </div>
                        ))}
                    </details>
                  )}
                  {!c.cancelled && button("cancel", c.id, "Retirar", "link")}
                </article>
              ))}
              {campaigns.length > limit && (
                <button
                  type="button"
                  className="more"
                  onClick={() => more(limit + 15)}
                >
                  {tr("Mostrar más")} · {limit} / {campaigns.length}
                </button>
              )}
              <p className="hint">
                {tr(
                  "Los totales incluyen todos los envíos. El detalle muestra hasta 150 registros por proveedor y temporada, con prioridad para las incidencias. La aceptación del proveedor es el primer paso. Las confirmaciones de entrega y lectura dependen del operador y del dispositivo.",
                )}
              </p>
            </>
          )}
          {tab === 3 && admin && (
            <>
              <div className="line bill-wrap">
                <h2>{tr("Plantillas")}</h2>
                {button("template", "", "Crear plantilla", "primary")}
              </div>
              {Object.entries(s.templates).map(([id, t]) => (
                <article className="bill-record stack" key={id}>
                  <strong>{t.title}</strong>
                  <span>{t.body}</span>
                  <div className="club-actions">
                    {button("publish", id, "Usar")}
                    {button("remove", id, "Eliminar", "link")}
                  </div>
                </article>
              ))}
            </>
          )}
        </div>
      </section>
      {mode === "publish" ? (
        <CampaignComposer
          props={props}
          close={() => open("")}
          success={() => {
            open("");
            confirm(tr("Comunicado guardado"));
          }}
          groups={groups}
          labels={channels}
        >
          {editor}
        </CampaignComposer>
      ) : (
        modal(
          save,
          editor,
          mode === "stop_google_pass"
            ? "Desactivar pase"
            : mode === "retry_google_passes"
              ? "Reintentar actualizaciones"
              : "Guardar",
        )
      )}
    </div>
  );
}
