//! Direct, opt-in messages to a saved Google Wallet object. The issuer
//! worker checks ownership and the object before calling addMessage.
use super::*;
const STALE: &str = "Revisa el carnet y el emisor de Google Wallet antes de continuar.";
const DAY: i64 = 86400;

fn route(o: &str) -> Option<String> {
    authorized_class(o, "FILA_GOOGLE_NOTIFY_ORGS")
}
pub(super) fn authorized_class(o: &str, setting: &str) -> Option<String> {
    std::env::var(setting)
        .ok()?
        .split(',')
        .any(|v| v.trim() == o)
        .then(issuer_class)
        .flatten()
}
pub(super) fn issuer_class() -> Option<String> {
    let issuer = std::env::var("FILA_GOOGLE_ISSUER").ok()?;
    let class = std::env::var("FILA_GOOGLE_CLASS").ok()?;
    (std::env::var("FILA_PUBLIC_ORIGIN")
        .ok()?
        .starts_with("https://")
        && std::env::var("FILA_RELAY_KEY").ok()?.len() >= 32
        && !issuer.is_empty()
        && issuer.bytes().all(|v| v.is_ascii_digit())
        && !class.is_empty()
        && !class.starts_with(&format!("{issuer}."))
        && class
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b"._-".contains(&v)))
    .then(|| format!("{issuer}.{class}"))
}

pub(super) async fn consent(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    enabled: bool,
    confirm: &str,
    pass_id: &str,
) -> Result<()> {
    if enabled {
        ensure(
            local(c).await? && route(o).as_deref() == Some(confirm),
            STALE,
        )?;
        let serial = serial(c, o, y, uid).await?.ok_or(invalid(STALE))?;
        ensure(
            google_pass::selected(c, o, y, uid, confirm, &serial, pass_id).await?,
            STALE,
        )?;
        sqlx::query("INSERT INTO google_opt(org,uid,serial,class_id,changed,pass_id) VALUES($1,$2,$3,$4,$5,$6)
            ON CONFLICT(org,uid) DO UPDATE SET serial=excluded.serial,class_id=excluded.class_id,changed=excluded.changed,pass_id=excluded.pass_id
            WHERE google_opt.serial<>excluded.serial OR google_opt.class_id<>excluded.class_id OR google_opt.pass_id<>excluded.pass_id")
            .bind(o).bind(uid).bind(serial).bind(confirm).bind(now()).bind(pass_id).execute(c).await?;
    } else {
        sqlx::query("DELETE FROM google_opt WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(uid)
            .execute(c)
            .await?;
    }
    Ok(())
}
pub(super) async fn validate(c: &mut AnyConnection, v: &Campaign) -> Result<()> {
    if accepts(&v.channels, "google_wallet") {
        ensure(
            local(c).await? && route(&v.org).as_ref() == Some(&v.google_class),
            STALE,
        )?;
        ensure(
            !accepts(&v.channels, "wallet"),
            "Elige Google Wallet directo o el relé de pases para evitar duplicados.",
        )?;
        ensure(
            !v.body.contains('<')
                && !v.body.contains('>')
                && !v.title.contains('<')
                && !v.title.contains('>'),
            "Usa texto sin etiquetas en los mensajes de Google Wallet.",
        )?;
    } else {
        ensure(v.google_class.is_empty(), STALE)?;
    }
    Ok(())
}
pub(super) async fn authorized(
    c: &mut AnyConnection,
    v: &Campaign,
    uid: &str,
) -> Result<Option<(String, String)>> {
    if route(&v.org).as_ref() != Some(&v.google_class) {
        return Ok(None);
    }
    let granted: Option<(String, String)> = sqlx::query_as(
        "SELECT serial,pass_id FROM google_opt WHERE org=$1 AND uid=$2 AND class_id=$3",
    )
    .bind(&v.org)
    .bind(uid)
    .bind(&v.google_class)
    .fetch_optional(&mut *c)
    .await?;
    if let Some((qr, pass)) = granted
        && serial(c, &v.org, v.yr, uid).await?.as_ref() == Some(&qr)
        && google_pass::selected(c, &v.org, v.yr, uid, &v.google_class, &qr, &pass).await?
    {
        return Ok(Some((qr, pass)));
    }
    Ok(None)
}
pub(super) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    admin: bool,
    data: &mut Value,
) -> Result<()> {
    if !local(c).await? {
        return Ok(());
    }
    let class = route(o);
    let pass = serial(c, o, y, uid).await?;
    let opt: Option<(String, String, String)> =
        sqlx::query_as("SELECT serial,class_id,pass_id FROM google_opt WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    let active = opt.as_ref().is_some_and(|(s, k, id)| {
        Some(s) == pass.as_ref()
            && Some(k) == class.as_ref()
            && (id.is_empty()
                || (data["google_pass"]["live"] == true
                    && data["google_pass"]["id"].as_str() == Some(id.as_str())))
    });
    let target = opt
        .as_ref()
        .filter(|_| active)
        .map(|p| p.2.as_str())
        .unwrap_or_default();
    if class.is_some() || opt.is_some() {
        data["google_wallet"] =
            json!({"class_id":class,"eligible":pass.is_some(),"active":active,"pass_id":target});
        if !active && let Some(csv) = data["pref"].as_str() {
            data["pref"] = json!(
                csv.split(',')
                    .filter(|v| *v != "google_wallet")
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }
    if admin {
        let rows:Vec<(String,String,String,String,String)>=sqlx::query_as("SELECT d.campaign,d.id,d.status,d.google_issue,a.name FROM delivery d JOIN campaign v ON v.id=d.campaign JOIN account a ON a.uid=d.uid WHERE d.org=$1 AND v.yr=$2 AND d.channel='google_wallet' ORDER BY CASE d.status WHEN 'review' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END,d.instant DESC,d.id LIMIT 150")
            .bind(o).bind(y).fetch_all(c).await?;
        data["google_deliveries"] = json!(rows);
    }
    Ok(())
}
pub(super) async fn resolve(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    key: &str,
    note: &str,
) -> Result<String> {
    ensure(
        (5..=120).contains(&note.trim().chars().count()) && !note.chars().any(char::is_control),
        "Escribe una justificación de 5 a 120 caracteres.",
    )?;
    let n=sqlx::query("UPDATE delivery SET status='reviewed' WHERE id=$1 AND org=$2 AND channel='google_wallet' AND status='review' AND campaign IN (SELECT id FROM campaign WHERE org=$2 AND yr=$3)").bind(key).bind(o).bind(y).execute(c).await?.rows_affected();
    ensure(n == 1, "El aviso de Google Wallet ya no requiere revisión.")?;
    Ok(format!("Google Wallet · cierre {key} · {note}"))
}

pub(super) async fn cleanup(pool: &AnyPool) -> Result<()> {
    // An object may already contain the message after a lost response. Never
    // retry an unacknowledged addMessage. IDs alone are not idempotency keys.
    sqlx::query("UPDATE delivery SET status='review',google_issue='unknown' WHERE channel='google_wallet' AND status='sending' AND retry<=$1").bind(now()).execute(pool).await?;
    sqlx::query("UPDATE delivery SET status='withdrawn',google_issue='expired' WHERE channel='google_wallet' AND status='queued' AND (instant<=$1 OR NOT EXISTS (SELECT 1 FROM campaign v JOIN club b ON b.org=v.org AND b.active=v.yr WHERE v.id=delivery.campaign AND v.cancelled=0))").bind(now()-DAY).execute(pool).await?;
    Ok(())
}

#[derive(FromRow)]
struct Job {
    org: String,
    uid: String,
    google_serial: String,
    google_pass_id: String,
    campaign: String,
    instant: i64,
    tries: i64,
}
async fn skip(c: &mut AnyConnection, key: &str, issue: &str) -> Result<Value> {
    sqlx::query(
        "UPDATE delivery SET status='withdrawn',google_issue=$2,google_reserved=0 WHERE id=$1",
    )
    .bind(key)
    .bind(issue)
    .execute(c)
    .await?;
    Ok(json!({"skipped":true}))
}
async fn lease(c: &mut AnyConnection, worker: &str) -> Result<Value> {
    let stamp = now();
    let row:Option<(String,String)>=sqlx::query_as("SELECT d.id,d.org FROM delivery d JOIN org_policy p ON p.org=d.org
       WHERE d.channel='google_wallet' AND d.status='queued' AND d.retry<=$1 AND p.paused=0 ORDER BY d.instant,d.id LIMIT 1").bind(stamp).fetch_optional(&mut *c).await?;
    let Some((id, o)) = row else {
        return Ok(Value::Null);
    };
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(&o)
        .execute(&mut *c)
        .await?;
    let found:Option<Job>=sqlx::query_as("UPDATE delivery SET status='sending',tries=tries+1,retry=$2,google_reserved=$1,first_attempt=CASE WHEN first_attempt=0 THEN $1 ELSE first_attempt END
        WHERE id=$3 AND channel='google_wallet' AND status='queued' AND retry<=$1 RETURNING org,uid,google_serial,google_pass_id,campaign,instant,tries")
        .bind(stamp).bind(stamp+180).bind(&id).fetch_optional(&mut *c).await?;
    let Some(j) = found else {
        return Ok(json!({"skipped":true}));
    };
    if j.instant + DAY <= stamp {
        return skip(c, &id, "expired").await;
    }
    let v: Campaign = sqlx::query_as("SELECT * FROM campaign WHERE id=$1")
        .bind(&j.campaign)
        .fetch_one(&mut *c)
        .await?;
    if v.org != j.org || v.cancelled != 0 || route(&o).as_ref() != Some(&v.google_class) {
        return skip(c, &id, "route").await;
    }
    ensure(v.google_class == worker, STALE)?;
    if !audience::current(c, &id).await?
        || !authorized(c, &v, &j.uid)
            .await?
            .is_some_and(|(s, k)| s == j.google_serial && k == j.google_pass_id)
    {
        return skip(c, &id, "changed").await;
    }
    let sent:i64=sqlx::query_scalar("SELECT COUNT(*) FROM delivery WHERE channel='google_wallet' AND google_serial=$1 AND google_reserved>$2 AND id<>$3")
        .bind(&j.google_serial).bind(stamp-DAY).bind(&id).fetch_one(&mut *c).await?;
    if sent >= 3 {
        return skip(c, &id, "quota").await;
    }
    let issuer = worker.split_once('.').ok_or(invalid(STALE))?.0;
    let object_id = if j.google_pass_id.is_empty() {
        format!("{issuer}.fila_{}", j.google_serial)
    } else {
        format!("{issuer}.fila_live_{}", j.google_pass_id)
    };
    Ok(
        json!({"driver":"google_wallet","id":id,"attempt":j.tries,"object_id":object_id,"class_id":worker,"qr_hash":j.google_serial,"title":v.title,"body":v.body}),
    )
}
async fn acknowledge(c: &mut AnyConnection, input: &Relay) -> Result<()> {
    let stamp = now();
    let (state, reserve) = match input.issue.as_str() {
        "" if input.accepted => ("accepted", stamp),
        "unknown" => ("review", stamp),
        "missing" | "inactive" => ("withdrawn", 0),
        "network" | "limited" if input.attempt < 4 => ("queued", 0),
        "configuration" | "invalid" | "full" | "network" | "limited" => ("review", 0),
        _ => return Err(invalid("Respuesta de Google Wallet no válida.")),
    };
    sqlx::query("UPDATE delivery SET status=CASE WHEN $3='queued' AND NOT EXISTS (SELECT 1 FROM google_opt t JOIN campaign v ON v.google_class=t.class_id
         WHERE v.id=delivery.campaign AND v.cancelled=0 AND t.org=delivery.org AND t.uid=delivery.uid AND t.serial=delivery.google_serial AND t.pass_id=delivery.google_pass_id) THEN 'withdrawn' ELSE $3 END,
         google_issue=$4,google_reserved=$5,retry=$6 WHERE id=$1 AND channel='google_wallet' AND status='sending' AND tries=$2")
         .bind(&input.id).bind(input.attempt).bind(state).bind(&input.issue).bind(reserve)
         .bind(stamp+input.pause.clamp(300,DAY)).execute(c).await?;
    Ok(())
}
pub(super) async fn step(pool: &AnyPool, input: &Relay) -> Output {
    let mut tx = pool.begin().await?;
    require(local(&mut tx).await?)?;
    let result = if input.id.is_empty() {
        lease(&mut tx, &input.reference).await?
    } else {
        acknowledge(&mut tx, input).await?;
        json!({"ok":true})
    };
    tx.commit().await?;
    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn pending() -> AnyPool {
        let db = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        for statement in [
            "INSERT INTO demo_org VALUES('fiesta','Fiesta','#126653','bandera')",
            "INSERT INTO demo_season VALUES('fiesta',2027,'2026-09-01','2027-08-31','Efectivo')",
            "INSERT INTO club(org,active) VALUES('fiesta',2027)",
            "INSERT INTO org_policy(org) VALUES('fiesta')",
            "INSERT INTO account(uid,email,name,password_hash,created) VALUES('u','a@example.invalid','Cuenta','',0)",
            "INSERT INTO demo_member VALUES('fiesta',1,1,'Nombre',0,'qr')",
            "INSERT INTO demo_fee VALUES('fiesta',2027,1,100,100,4,4)",
            "INSERT INTO roster(org,yr,id,household,fullname,minor) VALUES('fiesta',2027,1,1,'Nombre',0)",
            "INSERT INTO membership(org,uid,roles,member_id) VALUES('fiesta','u','socio',1)",
            "INSERT INTO contact_opt VALUES('fiesta','u','google_wallet','',0)",
            "INSERT INTO google_opt VALUES('fiesta','u','serial','123.main',0,'')",
            "INSERT INTO campaign(org,yr,id,title,body,segment,channels,due,created,google_class) VALUES('fiesta',2027,'c','Fiesta','Inicio','all','google_wallet',0,0,'123.main')",
            "INSERT INTO delivery(org,uid,campaign,id,channel,status,instant,tries,google_serial) VALUES('fiesta','u','c','d','google_wallet','sending',0,1,'serial')",
        ] {
            sqlx::query(statement).execute(&db).await.unwrap();
        }
        db
    }
    #[tokio::test]
    async fn pass_must_belong_to_an_enabled_adult_and_be_unblocked() {
        let db = pending().await;
        let mut c = db.acquire().await.unwrap();
        assert_eq!(
            serial(&mut c, "fiesta", 2027, "u").await.unwrap(),
            Some(digest("qr"))
        );
        sqlx::query("UPDATE roster SET minor=1")
            .execute(&mut *c)
            .await
            .unwrap();
        assert!(serial(&mut c, "fiesta", 2027, "u").await.unwrap().is_none());
        sqlx::query("UPDATE roster SET minor=0")
            .execute(&mut *c)
            .await
            .unwrap();
        sqlx::query("INSERT INTO credential(org,member,blocked) VALUES('fiesta',1,1)")
            .execute(&mut *c)
            .await
            .unwrap();
        assert!(serial(&mut c, "fiesta", 2027, "u").await.unwrap().is_none());
    }
    #[tokio::test]
    async fn a_lost_ack_does_not_restart_the_delivery() {
        let db = pending().await;
        cleanup(&db).await.unwrap();
        let mut c = db.acquire().await.unwrap();
        acknowledge(
            &mut c,
            &Relay {
                id: "d".into(),
                attempt: 1,
                issue: "network".into(),
                ..Relay::default()
            },
        )
        .await
        .unwrap();
        let state: (String, String) = sqlx::query_as("SELECT status,google_issue FROM delivery")
            .fetch_one(&mut *c)
            .await
            .unwrap();
        assert_eq!(state, ("review".into(), "unknown".into()));
    }
    #[tokio::test]
    async fn no_retry_after_withdrawal() {
        let db = pending().await;
        let mut c = db.acquire().await.unwrap();
        consent(&mut c, "fiesta", 2027, "u", false, "", "")
            .await
            .unwrap();
        acknowledge(
            &mut c,
            &Relay {
                id: "d".into(),
                attempt: 1,
                issue: "limited".into(),
                ..Relay::default()
            },
        )
        .await
        .unwrap();
        let state: String = sqlx::query_scalar("SELECT status FROM delivery")
            .fetch_one(&mut *c)
            .await
            .unwrap();
        assert_eq!(state, "withdrawn");
    }
}
