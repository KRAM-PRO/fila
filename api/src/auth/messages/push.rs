//! Browser subscriptions are independent from inbox delivery. The VAPID
//! private key is only available to the delivery worker.
use super::*;

const BAD: &str =
    "No se puede registrar este navegador. Revisa el permiso y el servicio de avisos.";
const STALE: &str = "La configuración de avisos ha cambiado. Actualiza la página.";
const LIFE: i64 = 86400;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Keys {
    auth: String,
    p256dh: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Subscription {
    endpoint: String,
    keys: Keys,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Registration {
    subscription: Subscription,
    app_key: String,
    label: String,
    preview: bool,
}

fn public(raw: &str) -> bool {
    B64.decode(raw).is_ok_and(|v| v.len() == 65 && v[0] == 4)
}
fn config(org: &str) -> Option<String> {
    let app = std::env::var("FILA_PUSH_PUBLIC").ok()?;
    let orgs = std::env::var("FILA_PUSH_ORGS").ok()?;
    (std::env::var("FILA_PUBLIC_ORIGIN")
        .ok()?
        .starts_with("https://")
        && std::env::var("FILA_RELAY_KEY").ok()?.len() >= 32
        && public(&app)
        && orgs.split(',').any(|v| v.trim() == org))
    .then_some(app)
}

// Do not hand a client-supplied arbitrary destination to a privileged worker.
// Restrict paths as well as origins. The worker repeats this check before I/O.
fn destination(raw: &str) -> bool {
    if !(32..=2048).contains(&raw.len())
        || !raw.is_ascii()
        || raw.contains(['#', '@', '\\'])
        || raw.bytes().any(|b| b <= 32 || b == 127)
    {
        return false;
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https"
        || url.as_str() != raw
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let path = url.path();
    match url.host_str().unwrap_or("") {
        "fcm.googleapis.com" => {
            url.query().is_none() && (path.starts_with("/fcm/send/") || path.starts_with("/wp/"))
        }
        "updates.push.services.mozilla.com" => url.query().is_none() && path.starts_with("/wpush/"),
        "web.push.apple.com" => {
            url.query().is_none() && path.len() > 10 && !path[1..].contains('/')
        }
        host if host.ends_with(".notify.windows.com") => {
            path == "/w/" && url.query().is_some_and(|q| q.starts_with("token="))
        }
        _ => false,
    }
}
async fn eligible(c: &mut AnyConnection, o: &str, y: i64, uid: &str) -> Result<bool> {
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership m LEFT JOIN roster r ON r.org=m.org AND r.yr=$2 AND r.id=m.member_id WHERE m.org=$1 AND m.uid=$3 AND (m.member_id IS NULL OR (r.enabled=1 AND r.minor=0))")
        .bind(o).bind(y).bind(uid).fetch_one(c).await?;
    Ok(n == 1)
}
pub(super) async fn register(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
    uid: &str,
    input: Registration,
) -> Result<String> {
    let Registration {
        subscription,
        app_key,
        label,
        preview,
    } = input;
    let label = label.trim();
    ensure(
        local(c).await? && config(o).as_deref() == Some(app_key.as_str()),
        STALE,
    )?;
    ensure(
        (1..=48).contains(&label.chars().count())
            && !label.chars().any(char::is_control)
            && destination(&subscription.endpoint)
            && public(&subscription.keys.p256dh)
            && B64
                .decode(&subscription.keys.auth)
                .is_ok_and(|v| v.len() == 16),
        BAD,
    )?;
    let pref: Option<String> =
        sqlx::query_scalar("SELECT channels FROM contact_opt WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    ensure(
        pref.is_some_and(|s| accepts(&s, "web")) && eligible(c, o, y, uid).await?,
        "Activa primero los avisos del navegador en tus preferencias de la cábila.",
    )?;
    let hash = digest(&subscription.endpoint);
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM push_device WHERE org=$1 AND uid=$2 AND fingerprint<>$3",
    )
    .bind(o)
    .bind(uid)
    .bind(&hash)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        count < 10,
        "Ya tienes diez dispositivos. Desvincula uno para continuar.",
    )?;
    let sealed = v.seal(encode(&subscription)?.as_bytes())?;
    let n=sqlx::query("INSERT INTO push_endpoint(fingerprint,uid,sealed,app_key,created) VALUES($1,$2,$3,$4,$5)
        ON CONFLICT(fingerprint) DO UPDATE SET sealed=excluded.sealed WHERE push_endpoint.uid=excluded.uid AND push_endpoint.app_key=excluded.app_key")
        .bind(&hash).bind(uid).bind(sealed).bind(app_key).bind(now()).execute(&mut *c).await?.rows_affected();
    ensure(
        n == 1,
        "Este navegador está vinculado a otra cuenta o clave. Usa un perfil personal o retira la vinculación anterior.",
    )?;
    sqlx::query("INSERT INTO push_device(id,org,uid,fingerprint,label,preview,changed) VALUES($1,$2,$3,$4,$5,$6,$7)
       ON CONFLICT(org,fingerprint) DO UPDATE SET label=excluded.label,preview=excluded.preview,changed=excluded.changed")
       .bind(id()).bind(o).bind(uid).bind(hash).bind(label).bind(i64::from(preview)).bind(now()).execute(c).await?;
    Ok(format!(
        "Avisos Web Push · dispositivo autorizado · vista previa {preview}"
    ))
}
pub(super) async fn remove(
    c: &mut AnyConnection,
    o: &str,
    uid: &str,
    key: Option<&str>,
) -> Result<String> {
    let target = key.unwrap_or("");
    ensure(key.is_none() || Uuid::parse_str(target).is_ok(), BAD)?;
    sqlx::query(
        "UPDATE push_job SET status='withdrawn',changed=$4 WHERE status='queued' AND device IN
        (SELECT id FROM push_device WHERE org=$1 AND uid=$2 AND ($3='' OR id=$3))",
    )
    .bind(o)
    .bind(uid)
    .bind(target)
    .bind(now())
    .execute(&mut *c)
    .await?;
    let n = sqlx::query("DELETE FROM push_device WHERE org=$1 AND uid=$2 AND ($3='' OR id=$3)")
        .bind(o)
        .bind(uid)
        .bind(target)
        .execute(&mut *c)
        .await?
        .rows_affected();
    ensure(
        key.is_none() || n == 1,
        "El dispositivo ya no está vinculado a esta cábila.",
    )?;
    sqlx::query("DELETE FROM push_endpoint WHERE uid=$1 AND NOT EXISTS (SELECT 1 FROM push_device w WHERE w.fingerprint=push_endpoint.fingerprint)").bind(uid).execute(c).await?;
    Ok("Avisos Web Push · autorización retirada".into())
}

pub(super) async fn device_counts(c: &mut AnyConnection, o: &str) -> Result<Map<String, i64>> {
    let Some(app) = config(o) else {
        return Ok(Map::new());
    };
    let rows:Vec<(String,i64)>=sqlx::query_as("SELECT w.uid,COUNT(*) FROM push_device w JOIN push_endpoint e ON e.fingerprint=w.fingerprint AND e.uid=w.uid WHERE w.org=$1 AND e.app_key=$2 GROUP BY w.uid")
        .bind(o).bind(app).fetch_all(c).await?;
    Ok(rows.into_iter().collect())
}
pub(super) async fn enqueue(
    c: &mut AnyConnection,
    o: &str,
    uid: &str,
    delivery: &str,
) -> Result<()> {
    let Some(app) = config(o) else { return Ok(()) };
    let devices:Vec<String>=sqlx::query_scalar("SELECT w.id FROM push_device w JOIN push_endpoint e ON e.fingerprint=w.fingerprint AND e.uid=w.uid WHERE w.org=$1 AND w.uid=$2 AND e.app_key=$3").bind(o).bind(uid).bind(app).fetch_all(&mut *c).await?;
    let stamp = now();
    for device in devices {
        sqlx::query("INSERT INTO push_job(id,delivery_id,device,status,deadline,changed) VALUES($1,$2,$3,'queued',$4,$5) ON CONFLICT DO NOTHING")
            .bind(id()).bind(delivery).bind(device).bind(stamp+LIFE).bind(stamp).execute(&mut *c).await?;
    }
    Ok(())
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
    let key = config(o);
    let devices:Vec<(String,String,String,i64,i64,String)>=sqlx::query_as("SELECT w.id,w.label,w.fingerprint,w.preview,w.changed,e.app_key FROM push_device w JOIN push_endpoint e ON e.fingerprint=w.fingerprint AND e.uid=w.uid WHERE w.org=$1 AND w.uid=$2 ORDER BY w.changed DESC,w.id")
        .bind(o).bind(uid).fetch_all(&mut *c).await?;
    if key.is_some() || !devices.is_empty() {
        data["push"] = json!({"key":key,"eligible":eligible(c,o,y,uid).await?,"devices":devices.into_iter().map(|(id,label,fingerprint,preview,changed,app)|json!({"id":id,"label":label,"fingerprint":fingerprint,"preview":preview==1,"changed":changed,"current":Some(&app)==key.as_ref()})).collect::<Vec<_>>()});
    }
    if admin {
        let stats:Vec<(String,String,String,i64)>=sqlx::query_as("SELECT d.campaign,j.status,j.issue,COUNT(*) FROM push_job j JOIN delivery d ON d.id=j.delivery_id JOIN campaign v ON v.id=d.campaign WHERE d.org=$1 AND v.yr=$2 GROUP BY d.campaign,j.status,j.issue").bind(o).bind(y).fetch_all(c).await?;
        data["push_stats"] = json!(stats);
    }
    Ok(())
}

pub(super) async fn cleanup(pool: &AnyPool) -> Result<()> {
    let mut c = pool.begin().await?;
    sqlx::query("UPDATE push_job SET status='withdrawn',changed=$1 WHERE status IN ('queued','sending') AND (status='queued' OR retry<=$1) AND (device IS NULL OR EXISTS (SELECT 1 FROM delivery d JOIN campaign v ON v.id=d.campaign JOIN club b ON b.org=d.org WHERE d.id=push_job.delivery_id AND (d.status<>'ready' OR d.seen<>0 OR v.cancelled<>0 OR b.active<>v.yr)))").bind(now()).execute(&mut *c).await?;
    sqlx::query("UPDATE push_job SET status='expired',changed=$1 WHERE status IN ('queued','sending') AND deadline<=$1 AND (status='queued' OR retry<=$1)").bind(now()).execute(&mut *c).await?;
    sqlx::query("DELETE FROM push_endpoint WHERE NOT EXISTS (SELECT 1 FROM push_device w WHERE w.fingerprint=push_endpoint.fingerprint)").execute(&mut *c).await?;
    c.commit().await?;
    Ok(())
}

#[derive(FromRow)]
struct Item {
    delivery_id: String,
    org: String,
    app_key: String,
    sealed: String,
    preview: i64,
    title: String,
    body: String,
}
async fn acknowledge(c: &mut AnyConnection, input: &Relay) -> Result<()> {
    let job:Option<(i64,String)>=sqlx::query_as("SELECT deadline,COALESCE(device,'') FROM push_job WHERE id=$1 AND tries=$2 AND status='sending'").bind(&input.id).bind(input.attempt).fetch_optional(&mut *c).await?;
    let Some((deadline, device)) = job else {
        return Ok(());
    };
    let stamp = now();
    let next = stamp
        + input.pause.clamp(0, 86400).max(match input.attempt {
            1 => 60,
            2 => 300,
            3 => 900,
            _ => 3600,
        });
    let status = match input.issue.as_str() {
        "" if input.accepted => "accepted",
        "gone" => "expired",
        "invalid" | "configuration" => "failed",
        "limited" | "service" | "network"
            if input.attempt < 5 && next < deadline && !device.is_empty() =>
        {
            "queued"
        }
        "limited" | "service" | "network" => "failed",
        _ => return Err(invalid("Respuesta del servicio Web Push desconocida.")),
    };
    let n=sqlx::query("UPDATE push_job SET status=$3,issue=$4,retry=$5,changed=$6 WHERE id=$1 AND tries=$2 AND status='sending'")
        .bind(&input.id).bind(input.attempt).bind(status).bind(&input.issue).bind(next).bind(stamp).execute(&mut *c).await?.rows_affected();
    if n == 1 && input.issue == "gone" {
        // A 404/410 retires this exact browser endpoint, including its
        // links to other clubs. A later registration uses a new device ID.
        sqlx::query("DELETE FROM push_endpoint WHERE fingerprint=(SELECT fingerprint FROM push_device WHERE id=$1)").bind(device).execute(c).await?;
    }
    Ok(())
}
pub(super) async fn step(pool: &AnyPool, v: &Vault, input: &Relay) -> Output {
    let mut tx = pool.begin().await?;
    require(local(&mut tx).await?)?;
    if !input.id.is_empty() {
        acknowledge(&mut tx, input).await?;
        tx.commit().await?;
        return Ok(Json(json!({"ok":true})));
    }
    let app = std::env::var("FILA_PUSH_PUBLIC").unwrap_or_default();
    ensure(public(&app) && input.reference == app, STALE)?;
    let stamp = now();
    // Lease at most one device. The attempt counter prevents an old worker
    // response from overwriting the result of a more recent claim.
    let lease:Option<(String,i64,i64)>=sqlx::query_as("UPDATE push_job SET status='sending',tries=tries+1,retry=$2,changed=$1
        WHERE id=(SELECT j.id FROM push_job j JOIN delivery d ON d.id=j.delivery_id JOIN org_policy p ON p.org=d.org
            WHERE j.status IN ('queued','sending') AND j.retry<=$1 AND j.deadline>$1 AND p.paused=0 ORDER BY j.retry,j.deadline,j.id LIMIT 1)
        AND status IN ('queued','sending') AND retry<=$1 AND deadline>$1 RETURNING id,tries,deadline")
        .bind(stamp).bind(stamp+120).fetch_optional(&mut *tx).await?;
    let Some((id, attempt, deadline)) = lease else {
        return Ok(Json(Value::Null));
    };
    let item:Option<Item>=sqlx::query_as("SELECT j.delivery_id,d.org,e.app_key,e.sealed,w.preview,v.title,v.body FROM push_job j
       JOIN delivery d ON d.id=j.delivery_id JOIN campaign v ON v.id=d.campaign AND v.org=d.org
       JOIN push_device w ON w.id=j.device AND w.org=d.org AND w.uid=d.uid
       JOIN push_endpoint e ON e.fingerprint=w.fingerprint AND e.uid=d.uid
       JOIN contact_opt t ON t.org=d.org AND t.uid=d.uid
       JOIN membership m ON m.org=d.org AND m.uid=d.uid
       JOIN club b ON b.org=d.org AND b.active=v.yr JOIN org_policy p ON p.org=d.org
       LEFT JOIN roster r ON r.org=d.org AND r.yr=v.yr AND r.id=m.member_id
       WHERE j.id=$1 AND v.cancelled=0 AND p.paused=0 AND d.seen=0 AND d.channel='web' AND d.status='ready'
         AND (','||t.channels||',') LIKE '%,web,%' AND (m.member_id IS NULL OR (r.enabled=1 AND r.minor=0))")
        .bind(&id).fetch_optional(&mut *tx).await?;
    let Some(item) = item.filter(|a| config(&a.org).as_ref() == Some(&a.app_key) && attempt <= 5)
    else {
        sqlx::query("UPDATE push_job SET status=$2 WHERE id=$1")
            .bind(&id)
            .bind(if attempt > 5 { "failed" } else { "withdrawn" })
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(Json(json!({"skipped":true})));
    };
    if !audience::current(&mut tx, &item.delivery_id).await?
        || !reminders::current(&mut tx, &item.delivery_id, stamp).await?
    {
        sqlx::query("UPDATE push_job SET status='withdrawn' WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(Json(json!({"skipped":true})));
    }
    let subscription: Subscription =
        serde_json::from_slice(&v.open(&item.sealed)?).map_err(fail)?;
    require(destination(&subscription.endpoint))?;
    let mut payload = json!({"org":item.org,"tag":id});
    if item.preview == 1 {
        payload["title"] = json!(item.title);
        payload["body"] = json!(item.body.chars().take(180).collect::<String>());
    }
    tx.commit().await?;
    Ok(Json(
        json!({"driver":"web_push","id":id,"attempt":attempt,"ttl":deadline-stamp,"subscription":subscription,"payload":payload}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_dedicated_push_origins_and_paths() {
        for url in [
            "https://fcm.googleapis.com/fcm/send/browser-token",
            "https://fcm.googleapis.com/wp/browser-token",
            "https://updates.push.services.mozilla.com/wpush/v2/browser-token",
            "https://web.push.apple.com/browser-token",
            "https://wns2.example.notify.windows.com/w/?token=browser-token",
        ] {
            assert!(destination(url))
        }
        for url in [
            "https://example.invalid/wp/browser-token",
            "https://fcm.googleapis.com/other/example",
            "http://web.push.apple.com/browser-token",
            "https://web.push.apple.com.example.invalid/browser-token",
            "https://web.push.apple.com:444/browser-token",
            "https://updates.push.services.mozilla.com/wpush/v2/browser-token#fragment",
        ] {
            assert!(!destination(url))
        }
    }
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
            "INSERT INTO membership(org,uid,roles) VALUES('fiesta','u','invitado')",
            "INSERT INTO contact_opt VALUES('fiesta','u','web','',0)",
            "INSERT INTO campaign(org,yr,id,title,body,segment,channels,due,created) VALUES('fiesta',2027,'c','Fiesta','Inicio','all','web',0,0)",
            "INSERT INTO delivery(org,uid,campaign,id,channel,status,instant) VALUES('fiesta','u','c','d','web','ready',0)",
            "INSERT INTO push_endpoint VALUES('hash','u','sealed','app',0)",
            "INSERT INTO push_device VALUES('device','fiesta','u','hash','phone',0,0)",
            "INSERT INTO push_job(id,delivery_id,device,status,deadline,changed,tries) VALUES('job','d','device','sending',4102444800,0,2)",
        ] {
            sqlx::query(statement).execute(&db).await.unwrap();
        }
        db
    }
    #[tokio::test]
    async fn stale_ack_does_not_remove_device_and_expiry_leaves_inbox_intact() {
        let db = pending().await;
        let mut c = db.acquire().await.unwrap();
        let mut ack = Relay {
            id: "job".into(),
            attempt: 1,
            issue: "gone".into(),
            ..Relay::default()
        };
        acknowledge(&mut c, &ack).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM push_device")
                .fetch_one(&mut *c)
                .await
                .unwrap(),
            1
        );
        ack.attempt = 2;
        acknowledge(&mut c, &ack).await.unwrap();
        let state:(String,String,i64)=sqlx::query_as("SELECT j.status,d.status,(SELECT COUNT(*) FROM push_device) FROM push_job j JOIN delivery d ON d.id=j.delivery_id").fetch_one(&mut *c).await.unwrap();
        assert_eq!(state, ("expired".into(), "ready".into(), 0));
    }
    #[tokio::test]
    async fn withdrawing_consent_cancels_retry_and_deletes_destination() {
        let db = pending().await;
        let mut c = db.acquire().await.unwrap();
        acknowledge(
            &mut c,
            &Relay {
                id: "job".into(),
                attempt: 2,
                issue: "limited".into(),
                pause: 400,
                ..Relay::default()
            },
        )
        .await
        .unwrap();
        remove(&mut c, "fiesta", "u", None).await.unwrap();
        let state: (String, i64) =
            sqlx::query_as("SELECT status,(SELECT COUNT(*) FROM push_endpoint) FROM push_job")
                .fetch_one(&mut *c)
                .await
                .unwrap();
        assert_eq!(state, ("withdrawn".into(), 0));
    }
}
