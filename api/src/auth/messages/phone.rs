use super::*;

// This process knows the permitted routes. Only the worker gets API keys.
// The stored fingerprint prevents a scheduled campaign silently switching
// senders, accounts, destinations or approved WhatsApp templates.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Routes {
    account: String,
    prefixes: Vec<String>,
    #[serde(default)]
    sms: String,
    #[serde(default)]
    whatsapp: String,
    #[serde(default)]
    template: String,
    #[serde(default)]
    text: String,
}

fn sid(s: &str, prefix: &str) -> bool {
    s.len() == 34 && s.starts_with(prefix) && s[2..].bytes().all(|n| n.is_ascii_hexdigit())
}

fn prefix(s: &str) -> bool {
    (2..=16).contains(&s.len())
        && s.starts_with('+')
        && !s.starts_with("+0")
        && s[1..].bytes().all(|n| n.is_ascii_digit())
}

pub(super) fn international(s: &str) -> bool {
    s.len() >= 9 && prefix(s)
}

impl Routes {
    fn fingerprint(&self, channel: &str) -> Option<String> {
        if !sid(&self.account, "AC")
            || self.prefixes.is_empty()
            || !self.prefixes.iter().all(|p| prefix(p))
        {
            return None;
        }
        let source = match channel {
            "sms" if international(&self.sms) => json!([self.sms]),
            "whatsapp"
                if international(&self.whatsapp)
                    && sid(&self.template, "HX")
                    && self.text.matches("{{1}}").count() == 1
                    && self.text.matches("{{2}}").count() == 1
                    && !self
                        .text
                        .replace("{{1}}", "")
                        .replace("{{2}}", "")
                        .contains(['{', '}'])
                    && self.text.chars().count() <= 1024 =>
            {
                json!([self.whatsapp, self.template, self.text])
            }
            _ => return None,
        };
        Some(digest(
            &json!([self.account, channel, self.prefixes, source]).to_string(),
        ))
    }

    fn destination(&self, number: &str) -> bool {
        international(number) && self.prefixes.iter().any(|p| number.starts_with(p))
    }

    fn valid_text(&self, channel: &str, title: &str, body: &str) -> bool {
        if channel == "sms" {
            return title.encode_utf16().count() + 1 + body.encode_utf16().count() <= 1600;
        }
        if channel != "whatsapp"
            || [title, body].iter().any(|v| {
                v.chars().any(char::is_control)
                    || v.contains("    ")
                    || v.contains("{{")
                    || v.contains("}}")
            })
        {
            return false;
        }
        self.text
            .replace("{{1}}", title)
            .replace("{{2}}", body)
            .encode_utf16()
            .count()
            <= 1024
    }
}

async fn configured(c: &mut AnyConnection, org: &str) -> Result<Option<Routes>> {
    if !std::env::var("FILA_PUBLIC_ORIGIN").is_ok_and(|s| s.starts_with("https://"))
        || !std::env::var("FILA_RELAY_KEY").is_ok_and(|s| s.len() >= 32)
        || !local(c).await?
    {
        return Ok(None);
    }
    Ok(std::env::var("FILA_TWILIO_ROUTES")
        .ok()
        .and_then(|v| serde_json::from_str::<Map<String, Value>>(&v).ok())
        .and_then(|mut map| map.remove(org))
        .and_then(|v| serde_json::from_value(v).ok()))
}

pub(super) async fn validate(c: &mut AnyConnection, v: &Campaign) -> Result<()> {
    if v.sms_route.is_empty() && v.whatsapp_route.is_empty() {
        return Ok(());
    }
    let cfg = configured(c, &v.org).await?.ok_or(invalid(
        "Esta cábila no tiene una ruta de Twilio configurada.",
    ))?;
    for (channel, route) in [("sms", &v.sms_route), ("whatsapp", &v.whatsapp_route)] {
        if route.is_empty() {
            continue;
        }
        ensure(
            accepts(&v.channels, channel) && cfg.fingerprint(channel).as_ref() == Some(route),
            "Revisa los canales y el remitente de Twilio. Actualiza la pantalla si la configuración ha cambiado.",
        )?;
        ensure(
            cfg.valid_text(channel, &v.title, &v.body),
            if channel == "sms" {
                "El título y el mensaje de SMS juntos superan el límite de 1600 caracteres."
            } else {
                "En WhatsApp usa una línea por variable, sin tabuladores, llaves dobles ni cuatro espacios seguidos. Máximo de 1024 caracteres con la plantilla."
            },
        )?;
    }
    Ok(())
}

pub(super) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    data: &mut Value,
) -> Result<()> {
    if let Some(cfg) = configured(c, o).await? {
        let sms = cfg.fingerprint("sms");
        let whatsapp = cfg.fingerprint("whatsapp");
        if sms.is_some() || whatsapp.is_some() {
            data["twilio"] = json!({"sms":sms, "whatsapp":whatsapp, "prefixes":cfg.prefixes,
                "text": if whatsapp.is_some() {cfg.text.as_str()} else {""}});
        }
    }
    let rows:Vec<(String,String,String,String,String,String,String)>=sqlx::query_as(
        "SELECT d.campaign,d.id,d.channel,d.status,d.phone_issue,d.provider_ref,a.name
        FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org JOIN account a ON a.uid=d.uid
        WHERE d.org=$1 AND v.yr=$2 AND d.twilio_route<>'' AND d.tries>0
        ORDER BY CASE d.status WHEN 'review' THEN 0 WHEN 'sending' THEN 1 ELSE 2 END,d.first_attempt DESC,d.id LIMIT 150"
    ).bind(o).bind(y).fetch_all(&mut *c).await?;
    data["phone_deliveries"] = json!(rows);
    Ok(())
}

pub(super) async fn resolve(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    id: &str,
    note: &str,
) -> Result<String> {
    let note = note.trim();
    ensure(
        (5..=120).contains(&note.chars().count()) && !note.chars().any(char::is_control),
        "Indica el resultado de la revisión en 5 a 120 caracteres.",
    )?;
    let n=sqlx::query("UPDATE delivery SET status='reviewed' WHERE org=$1 AND id=$2 AND twilio_route<>'' AND status='review' AND campaign IN (SELECT id FROM campaign WHERE org=$1 AND yr=$3)")
        .bind(o).bind(id).bind(y).execute(c).await?.rows_affected();
    ensure(
        n == 1,
        "El aviso ya se ha revisado o pertenece a otra temporada.",
    )?;
    Ok(format!("Incidencia de Twilio revisada · {id} · {note}"))
}

// Only a queued message can be submitted. Once it leaves the API there
// is no safe retry of the provider POST, even if the worker vanishes.
async fn claim(c: &mut AnyConnection, vault: &Vault, stamp: i64) -> Result<Value> {
    sqlx::query(
        "UPDATE delivery SET status='review',phone_issue='unknown',retry=0
        WHERE twilio_route<>'' AND status='sending' AND retry<=$1",
    )
    .bind(stamp)
    .execute(&mut *c)
    .await?;
    let row:Option<(String,String,String,String)>=sqlx::query_as(
        "UPDATE delivery SET status='sending',tries=1,first_attempt=$1,retry=$2
        WHERE id=(SELECT d.id FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org
        JOIN org_policy p ON p.org=d.org JOIN club b ON b.org=d.org AND b.active=v.yr
        JOIN membership m ON m.org=d.org AND m.uid=d.uid JOIN contact_opt t ON t.org=d.org AND t.uid=d.uid
        LEFT JOIN roster r ON r.org=d.org AND r.yr=v.yr AND r.id=m.member_id
        WHERE d.twilio_route<>'' AND d.status='queued' AND d.tries=0 AND p.paused=0 AND v.cancelled=0
        AND d.channel IN ('sms','whatsapp') AND (m.member_id IS NULL OR (r.enabled=1 AND r.minor=0))
        AND (','||t.channels||',') LIKE ('%,'||d.channel||',%')
        ORDER BY d.instant,d.id LIMIT 1)
        AND status='queued' AND tries=0 AND twilio_route<>''
        RETURNING id,org,channel,twilio_route"
    ).bind(stamp).bind(stamp+120).fetch_optional(&mut *c).await?;
    let Some((id, org, ch, route)) = row else {
        return Ok(Value::Null);
    };
    if !audience::current(c, &id).await? {
        sqlx::query("UPDATE delivery SET status='withdrawn',retry=0 WHERE id=$1")
            .bind(&id)
            .execute(c)
            .await?;
        return Ok(json!({"skipped":true}));
    }
    let (title, body, phone): (String, String, String) = sqlx::query_as(
        "SELECT v.title,v.body,p.phone FROM delivery d JOIN campaign v ON v.id=d.campaign
         JOIN contact_opt p ON p.org=d.org AND p.uid=d.uid WHERE d.id=$1",
    )
    .bind(&id)
    .fetch_one(&mut *c)
    .await?;
    let Some(cfg) = configured(c, &org)
        .await?
        .filter(|v| v.fingerprint(&ch).as_ref() == Some(&route))
    else {
        return skip(c, &id, "route").await;
    };
    let number = vault
        .open(&phone)
        .ok()
        .and_then(|b| String::from_utf8(b).ok());
    let Some(number) = number.filter(|v| cfg.destination(v)) else {
        return skip(c, &id, "number").await;
    };
    if !cfg.valid_text(&ch, &title, &body) {
        return skip(c, &id, "invalid").await;
    }
    let payload = if ch == "sms" {
        json!({"From":cfg.sms,"To":number,"Body":format!("{title}\n{body}")})
    } else {
        json!({"From":format!("whatsapp:{}",cfg.whatsapp),"To":format!("whatsapp:{number}"),
             "ContentSid":cfg.template,"ContentVariables":json!({"1":title,"2":body}).to_string()})
    };
    sqlx::query("UPDATE delivery SET twilio_account=$2 WHERE id=$1")
        .bind(&id)
        .bind(&cfg.account)
        .execute(c)
        .await?;
    Ok(json!({"driver":"twilio","id":id,"attempt":1,"account":cfg.account,"payload":payload}))
}

async fn skip(c: &mut AnyConnection, id: &str, issue: &str) -> Result<Value> {
    sqlx::query("UPDATE delivery SET status='review',phone_issue=$2,retry=0 WHERE id=$1")
        .bind(id)
        .bind(issue)
        .execute(c)
        .await?;
    Ok(json!({"skipped":true}))
}

fn message_sid(s: &str) -> bool {
    sid(s, "SM") || sid(s, "MM")
}

// Receipts use a read-only request by Message SID. Never enqueue another POST.
async fn receipt(c: &mut AnyConnection, stamp: i64) -> Result<Value> {
    let row: Option<(String, String, String, i64)> = sqlx::query_as(
        "UPDATE delivery SET receipt_round=receipt_round+1,receipt_open=1,retry=$2
        WHERE id=(SELECT d.id FROM delivery d JOIN org_policy p ON p.org=d.org
        WHERE d.twilio_route<>'' AND d.provider_ref<>'' AND p.paused=0
        AND d.status IN ('accepted','sent','delivered') AND d.retry>0 AND d.retry<=$1
        AND d.first_attempt>=$3 AND d.receipt_round<10
        ORDER BY d.retry,d.id LIMIT 1)
        AND status IN ('accepted','sent','delivered') AND retry>0 AND retry<=$1
        RETURNING id,twilio_account,provider_ref,receipt_round",
    )
    .bind(stamp)
    .bind(stamp + 120)
    .bind(stamp - 86400)
    .fetch_optional(c)
    .await?;
    let Some((id, account, reference, attempt)) = row else {
        return Ok(Value::Null);
    };
    Ok(
        json!({"driver":"twilio_status","id":id,"account":account,"reference":reference,"attempt":attempt}),
    )
}

fn next_state(previous: &str, value: &str, whatsapp: bool) -> Result<(&'static str, &'static str)> {
    let next = match value {
        "accepted" | "queued" | "sending" | "scheduled" => "accepted",
        "sent" => "sent",
        "delivered" => "delivered",
        "read" if whatsapp => "read",
        "failed" | "undelivered" | "canceled" => return Ok(("review", "undelivered")),
        _ => return Err(invalid("Estado de Twilio incorrecto.")),
    };
    Ok((
        match (previous, next) {
            ("delivered", "sent" | "accepted") => "delivered",
            ("sent", "accepted") => "sent",
            _ => next,
        },
        "",
    ))
}

async fn result(c: &mut AnyConnection, input: &Relay, stamp: i64) -> Result<()> {
    let lookup = input.driver == "twilio_status";
    let (state, ch, reference, round, waiting): (String, String, String, i64, i64) =
        sqlx::query_as(
            "SELECT status,channel,provider_ref,receipt_round,receipt_open FROM delivery
         WHERE id=$1 AND twilio_route<>'' AND tries=1 AND twilio_account<>''",
        )
        .bind(&input.id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or(invalid("Envío desconocido."))?;
    if lookup {
        ensure(
            waiting == 1
                && round == input.attempt
                && matches!(state.as_str(), "accepted" | "sent" | "delivered")
                && message_sid(&reference)
                && reference == input.reference,
            "Consulta de estado caducada.",
        )?;
    } else {
        ensure(
            state == "sending" && input.attempt == 1 && reference.is_empty(),
            "El envío ya está cerrado.",
        )?;
    }
    let (after, issue) = if input.issue.is_empty() {
        ensure(
            message_sid(&input.reference),
            "Falta la referencia de Twilio.",
        )?;
        next_state(&state, &input.receipt, ch == "whatsapp")?
    } else if lookup {
        (state.as_str(), "lookup")
    } else {
        ensure(
            input.reference.is_empty()
                && matches!(
                    input.issue.as_str(),
                    "configuration" | "unknown" | "limited" | "invalid"
                ),
            "Error de envío desconocido.",
        )?;
        ("review", input.issue.as_str())
    };
    let again = matches!(after, "accepted" | "sent") || (after == "delivered" && ch == "whatsapp");
    let retry = if again && round < 10 {
        stamp
            + match round {
                0 => 60,
                1 => 300,
                2 => 900,
                3 => 3600,
                _ => 10800,
            }
    } else {
        0
    };
    let n = sqlx::query(
        "UPDATE delivery SET status=$2,provider_ref=$3,phone_issue=$4,retry=$5,receipt_open=0
        WHERE id=$1 AND status=$6 AND receipt_round=$7 AND receipt_open=$8 AND twilio_route<>''",
    )
    .bind(&input.id)
    .bind(after)
    .bind(&input.reference)
    .bind(issue)
    .bind(retry)
    .bind(&state)
    .bind(round)
    .bind(waiting)
    .execute(c)
    .await?
    .rows_affected();
    ensure(n == 1, "Otro proceso ya actualizó el envío.")
}

pub(super) async fn step(pool: &AnyPool, vault: &Vault, input: &Relay) -> Output {
    let mut c = pool.begin().await?;
    require(local(&mut c).await?)?;
    let stamp = now();
    let value = if !input.id.is_empty() {
        result(&mut c, input, stamp).await?;
        json!({"ok":true})
    } else if input.driver == "twilio_status" {
        receipt(&mut c, stamp).await?
    } else {
        claim(&mut c, vault, stamp).await?
    };
    c.commit().await?;
    Ok(Json(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route() -> Routes {
        Routes {
            account: format!("AC{}", "1".repeat(32)),
            sms: "+34900000000".into(),
            whatsapp: "+34900000001".into(),
            prefixes: vec!["+34".into()],
            template: format!("HX{}", "2".repeat(32)),
            text: "Asociación. Asunto {{1}}. Aviso {{2}}. Fin.".into(),
        }
    }
    #[test]
    fn restrict_destinations_and_freeze_each_route() {
        let mut cfg = route();
        assert!(cfg.destination("+34600000000"));
        for bad in [
            "+341",
            "+012345678",
            "+33600000000",
            "+34 600000000",
            "whatsapp:+34600000000",
        ] {
            assert!(!cfg.destination(bad));
        }
        let sms = cfg.fingerprint("sms").unwrap();
        let wa = cfg.fingerprint("whatsapp").unwrap();
        cfg.text.push('!');
        assert_ne!(wa, cfg.fingerprint("whatsapp").unwrap());
        assert_eq!(sms, cfg.fingerprint("sms").unwrap());
        cfg.prefixes.push("+33".into());
        assert_ne!(sms, cfg.fingerprint("sms").unwrap());
        cfg.text.push_str("{{3}}");
        assert!(cfg.fingerprint("whatsapp").is_none());
    }
    #[test]
    fn different_constraints_for_sms_and_template() {
        let cfg = route();
        assert!(cfg.valid_text("whatsapp", "Turno", "Nos vemos a las seis"));
        assert!(!cfg.valid_text("whatsapp", "Turno", "Hola\nmañana"));
        assert!(!cfg.valid_text("whatsapp", "Turno", "Hola    mañana"));
        assert!(cfg.valid_text("sms", "Turno", "Hola\nmañana"));
        assert!(!cfg.valid_text("sms", "Turno", &"🚀".repeat(800)));
    }
    #[test]
    fn acceptance_is_not_delivery_and_receipts_never_trigger_send() {
        assert_eq!(
            next_state("sending", "queued", false).ok(),
            Some(("accepted", ""))
        );
        assert_eq!(
            next_state("sent", "undelivered", false).ok(),
            Some(("review", "undelivered"))
        );
        assert_eq!(
            next_state("delivered", "sent", true).ok(),
            Some(("delivered", ""))
        );
        assert_eq!(
            next_state("delivered", "read", true).ok(),
            Some(("read", ""))
        );
        assert!(next_state("sent", "read", false).is_err());
        assert!(!message_sid("SM1"));
    }
}
