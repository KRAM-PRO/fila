use super::*;

// All credentials stay with the worker. A configured sender is an opt-in per
// organisation. Never route a previously queued relay message through Resend.
pub(in crate::auth) fn address(raw: &str) -> bool {
    let Some((user, domain)) = raw.split_once('@') else {
        return false;
    };
    raw.len() <= 240
        && (1..=64).contains(&user.len())
        && !user.starts_with('.')
        && !user.ends_with('.')
        && !user.contains("..")
        && user
            .bytes()
            .all(|n| n.is_ascii_alphanumeric() || b"._+-'".contains(&n))
        && domain.contains('.')
        && domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|n| n.is_ascii_alphanumeric() || n == b'-')
        })
}

pub(super) async fn sender(c: &mut AnyConnection, org: &str) -> Result<Option<String>> {
    let Some(refs) = std::env::var("FILA_RESEND_SENDERS")
        .ok()
        .and_then(|v| serde_json::from_str::<Map<String, String>>(&v).ok())
    else {
        return Ok(None);
    };
    let Some(addr) = refs.get(org).filter(|v| address(v)) else {
        return Ok(None);
    };
    if !std::env::var("FILA_PUBLIC_ORIGIN").is_ok_and(|s| s.starts_with("https://"))
        || !std::env::var("FILA_RELAY_KEY").is_ok_and(|s| s.len() >= 32)
        || !local(c).await?
    {
        return Ok(None);
    }
    Ok(Some(addr.clone()))
}

pub(super) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    data: &mut Value,
) -> Result<()> {
    let sending = sender(c, o).await?;
    if sending.is_some() {
        let until: i64 = sqlx::query_scalar("SELECT resume_at FROM mail_pause WHERE singleton=1")
            .fetch_one(&mut *c)
            .await?;
        if until > now() {
            data["mail_pause"] = json!(until);
        }
    }
    data["sender"] = json!(sending);
    let status:Vec<(String,String,String,String,i64,i64,String,String)>=sqlx::query_as(
        "SELECT d.campaign,d.id,d.status,d.mail_issue,d.tries,d.retry,d.provider_ref,a.name
        FROM delivery d JOIN campaign v ON v.id=d.campaign JOIN account a ON a.uid=d.uid
        WHERE d.org=$1 AND v.yr=$2 AND v.sender<>'' AND d.channel='email' AND d.tries>0
        ORDER BY CASE d.status WHEN 'review' THEN 0 WHEN 'queued' THEN 1 WHEN 'sending' THEN 2 ELSE 3 END,d.first_attempt DESC,d.id LIMIT 150"
    ).bind(o).bind(y).fetch_all(&mut *c).await?;
    data["mail"] = json!(status);
    Ok(())
}

#[derive(FromRow)]
struct Letter {
    id: String,
    org: String,
    tries: i64,
    first_attempt: i64,
    mail_digest: String,
}
fn hold(tries: i64, first: i64, stamp: i64) -> bool {
    tries > 12 || first > stamp || stamp - first >= 23 * 3600
}
async fn result(c: &mut AnyConnection, input: &Relay, stamp: i64) -> Result<()> {
    ensure(
        input.attempt > 0 && input.attempt <= 12,
        "Intento incorrecto.",
    )?;
    let (state, issue, reference, retry) = if input.accepted {
        let reference = Uuid::parse_str(&input.reference)
            .map_err(|_| invalid("Referencia de envío no válida."))?;
        ("accepted", "", reference.to_string(), 0)
    } else {
        let transient = matches!(
            input.issue.as_str(),
            "network" | "limited" | "busy" | "service"
        );
        ensure(
            transient
                || matches!(
                    input.issue.as_str(),
                    "configuration" | "invalid" | "conflict" | "response"
                ),
            "Respuesta de correo desconocida.",
        )?;
        let delay = input.pause.clamp(300, 86400);
        if transient && input.attempt < 12 {
            ("queued", input.issue.as_str(), String::new(), stamp + delay)
        } else {
            ("review", input.issue.as_str(), String::new(), 0)
        }
    };
    let n = sqlx::query(
        "UPDATE delivery SET status=$2,mail_issue=$3,provider_ref=$4,retry=$5
         WHERE id=$1 AND tries=$6 AND status='sending' AND channel='email'
         AND campaign IN (SELECT id FROM campaign WHERE sender<>'')",
    )
    .bind(&input.id)
    .bind(state)
    .bind(issue)
    .bind(reference)
    .bind(retry)
    .bind(input.attempt)
    .execute(&mut *c)
    .await?
    .rows_affected();
    ensure(n == 1, "Intento desconocido o ya cerrado.")?;
    if matches!(
        issue,
        "limited" | "configuration" | "service" | "network" | "response"
    ) {
        let until = stamp + input.pause.clamp(300, 86400);
        sqlx::query("UPDATE mail_pause SET resume_at=$1 WHERE singleton=1 AND resume_at<$1")
            .bind(until)
            .execute(&mut *c)
            .await?;
    }
    if state == "queued" {
        sqlx::query(
            "UPDATE delivery SET status='withdrawn' WHERE id=$1 AND status='queued'
             AND (stop_retry=1 OR campaign IN (SELECT id FROM campaign WHERE cancelled<>0) OR NOT EXISTS
             (SELECT 1 FROM contact_opt p WHERE p.org=delivery.org AND p.uid=delivery.uid AND (','||p.channels||',') LIKE '%,email,%'))"
        ).bind(&input.id).execute(c).await?;
    }
    Ok(())
}

pub(super) async fn step(pool: &AnyPool, input: &Relay) -> Output {
    let mut c = pool.begin().await?;
    let stamp = now();
    if !input.id.is_empty() {
        result(&mut c, input, stamp).await?;
        c.commit().await?;
        return Ok(Json(json!({"ok":true})));
    }
    // A worker can disappear after submitting a message. Reclaim the attempt
    // with the same idempotency key and stop well before the provider's limit.
    let row: Option<Letter> = sqlx::query_as(
        "UPDATE delivery SET status='sending',tries=tries+1,retry=$2,
            first_attempt=CASE WHEN first_attempt=0 THEN $1 ELSE first_attempt END
         WHERE id=(SELECT d.id FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org
           JOIN org_policy p ON p.org=d.org JOIN club b ON b.org=d.org AND b.active=v.yr
           JOIN contact_opt t ON t.org=d.org AND t.uid=d.uid
           JOIN membership m ON m.org=d.org AND m.uid=d.uid
           LEFT JOIN roster r ON r.org=d.org AND r.yr=v.yr AND r.id=m.member_id
           WHERE d.status IN ('sending','queued') AND d.retry<=$1 AND p.paused=0
           AND v.cancelled=0 AND v.sender<>'' AND d.channel='email'
           AND (SELECT resume_at FROM mail_pause WHERE singleton=1)<=$1
           AND (m.member_id IS NULL OR (r.enabled=1 AND r.minor=0))
           AND (','||t.channels||',') LIKE '%,email,%'
           ORDER BY d.instant,d.id LIMIT 1)
         AND status IN ('sending','queued') AND retry<=$1
         RETURNING id,org,tries,first_attempt,mail_digest",
    )
    .bind(stamp)
    .bind(stamp + 120)
    .fetch_optional(&mut *c)
    .await?;
    let Some(d) = row else {
        return Ok(Json(Value::Null));
    };
    if !audience::current(&mut c, &d.id).await? || !reminders::current(&mut c, &d.id, stamp).await?
    {
        sqlx::query("UPDATE delivery SET status=CASE WHEN tries=1 THEN 'withdrawn' ELSE 'review' END,mail_issue='changed',retry=0 WHERE id=$1")
            .bind(&d.id).execute(&mut *c).await?;
        c.commit().await?;
        return Ok(Json(json!({"skipped":true})));
    }
    let (from, to, title, body): (String, String, String, String) = sqlx::query_as(
        "SELECT v.sender,a.email,v.title,v.body FROM delivery d JOIN campaign v ON v.id=d.campaign
         JOIN account a ON a.uid=d.uid WHERE d.id=$1",
    )
    .bind(&d.id)
    .fetch_one(&mut *c)
    .await?;
    let body = super::signed_body(&mut c, &d.org, body).await?;
    let payload = json!({"from":from,"to":[to],"subject":title,"text":body});
    let hash = digest(&payload.to_string());
    let issue = if hold(d.tries, d.first_attempt, stamp) {
        "expired"
    } else if sender(&mut c, &d.org).await?.as_deref() != Some(from.as_str()) {
        "sender"
    } else if !address(&to) {
        "recipient"
    } else if !d.mail_digest.is_empty() && d.mail_digest != hash {
        "changed"
    } else {
        ""
    };
    if !issue.is_empty() {
        sqlx::query("UPDATE delivery SET status='review',mail_issue=$2,retry=0 WHERE id=$1")
            .bind(&d.id)
            .bind(issue)
            .execute(&mut *c)
            .await?;
        c.commit().await?;
        return Ok(Json(json!({"skipped":true})));
    }
    sqlx::query("UPDATE delivery SET mail_digest=$2,mail_issue='' WHERE id=$1")
        .bind(&d.id)
        .bind(hash)
        .execute(&mut *c)
        .await?;
    c.commit().await?;
    Ok(Json(
        json!({"id":d.id,"driver":"resend","attempt":d.tries,"payload":payload}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_plain_address_per_delivery() {
        assert!(address("asamblea+2026@avisos.example.org"));
        for bad in [
            "a..b@example.org",
            "dos@example.org,otro@example.org",
            "a@b.c\nBcc:a@b.es",
            "a@.com",
            "A <a@b.es>",
        ] {
            assert!(!address(bad));
        }
    }
    #[test]
    fn stop_before_expiry() {
        assert!(!hold(12, 1, 23 * 3600));
        assert!(hold(13, 1, 2));
        assert!(hold(2, 1, 1 + 23 * 3600));
        assert!(hold(2, 10, 9));
    }
}
