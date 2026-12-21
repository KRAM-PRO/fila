import { useText } from "./language";
import { useState } from "react";
import type { State, Template } from "./messages-model";

export function MessageDraft({
  template,
  publish,
  twilio,
}: {
  template?: Template;
  publish: boolean;
  twilio: State["twilio"];
}) {
  const tr = useText();

  const [title, setTitle] = useState(template?.title || "");
  const [body, setBody] = useState(template?.body || "");
  const [sms, setSms] = useState("none");
  const [whatsapp, setWhatsapp] = useState("none");
  const smsDirect = !!twilio?.sms && sms === twilio.sms;
  const waDirect = !!twilio?.whatsapp && whatsapp === twilio.whatsapp;
  const preview =
    twilio?.text.replace(/\{\{([12])\}\}/g, (_match, field) =>
      field === "1" ? title.trim() || "Título" : body.trim() || "Mensaje",
    ) || "";
  const smsText = title.trim() + "\n" + body.trim();
  return (
    <>
      <label>
        {tr("Título")}
        <input
          name="title"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          minLength={2}
          maxLength={90}
          required
        />
      </label>
      <label>
        {tr("Mensaje")}
        <textarea
          name="body"
          value={body}
          onChange={(e) => setBody(e.target.value)}
          minLength={2}
          maxLength={1600}
          rows={4}
          required
        />
      </label>
      {publish && (
        <>
          <label>
            SMS
            <select
              name="sms"
              value={sms}
              onChange={(e) => setSms(e.target.value)}
            >
              <option value="none">{tr("Sin SMS")}</option>
              {twilio?.sms && (
                <option value={twilio.sms}>{tr("Twilio · SMS directo")}</option>
              )}
              <option value="relay">{tr("Relé HTTPS del servidor")}</option>
            </select>
          </label>
          {smsDirect && (
            <div className="p-mode">
              <div>
                <strong>SMS · {smsText.length} / 1600</strong>
                <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                  {smsText}
                </p>
                <small>
                  {tr(
                    "Los mensajes largos pueden dividirse en varios SMS con coste por segmento.",
                  )}
                </small>
              </div>
            </div>
          )}
          <label>
            WhatsApp Business
            <select
              name="whatsapp"
              value={whatsapp}
              onChange={(e) => setWhatsapp(e.target.value)}
            >
              <option value="none">{tr("Sin WhatsApp")}</option>
              {twilio?.whatsapp && (
                <option value={twilio.whatsapp}>
                  {tr("Twilio · Plantilla de WhatsApp")}
                </option>
              )}
              <option value="relay">{tr("Relé HTTPS del servidor")}</option>
            </select>
          </label>
          {waDirect && (
            <div className="p-mode">
              <div>
                <strong>
                  {tr("Plantilla de WhatsApp ·")} {preview.length} / 1024
                </strong>
                <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                  {preview}
                </p>
                <small>
                  {tr(
                    "Usa una sola línea en cada campo. El proveedor completa la plantilla aprobada con el título y el mensaje.",
                  )}
                </small>
              </div>
            </div>
          )}
          {(smsDirect || waDirect) && (
            <div className="stack">
              <small>
                {tr("Prefijos autorizados ·")} {twilio?.prefixes.join(", ")}
                {tr(
                  ". Solo reciben el aviso las cuentas que han activado ese canal.",
                )}
              </small>
              <label className="row">
                <input
                  type="checkbox"
                  name="confirm_phone"
                  required
                  key={sms + whatsapp}
                />
                {tr(
                  "Autorizo este envío por Twilio con las tarifas de la cuenta configurada.",
                )}
              </label>
            </div>
          )}
        </>
      )}
    </>
  );
}
