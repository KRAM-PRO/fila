//! Personal updatable passes have their own random Google object ID. We never
//! add points to a static pass already issued to a parent or administrator.
use super::*;
use crate::Member;

const DRIVER: &str = "google_sync";
const CLOSE: &str = "inactive";
const STALE: &str = "El carnet de Google Wallet ha cambiado. Actualiza la pantalla.";
fn holder(o: &str, uid: &str) -> String {
    digest(&format!("google-pass:{o}:{uid}"))
}
fn route(o: &str) -> Option<String> {
    (std::env::var("FILA_GOOGLE_BRIDGE").ok()?.len() >= 32).then_some(())?;
    google::authorized_class(o, "FILA_GOOGLE_UPDATE_ORGS")
}
pub(crate) fn trusted(h: &HeaderMap) -> bool {
    std::env::var("FILA_GOOGLE_BRIDGE").is_ok_and(|k| {
        k.len() >= 32
            && h.get("x-fila-google-bridge")
                .is_some_and(|v| v.to_str().is_ok_and(|s| digest(s) == digest(&k)))
    })
}
#[derive(FromRow)]
struct Pass {
    id: String,
    org: String,
    yr: i64,
    member: i64,
    holder: String,
    qr: String,
    class_id: String,
    closed: i64,
    state: String,
    saved: String,
    pending: String,
    attempts: i64,
    retry: i64,
}

async fn owner(c: &mut AnyConnection, p: &Pass) -> Result<Option<Member>> {
    if p.closed != 0 || route(&p.org).as_ref() != Some(&p.class_id) {
        return Ok(None);
    }
    let uid: Option<String> =
        sqlx::query_scalar("SELECT uid FROM membership WHERE org=$1 AND member_id=$2")
            .bind(&p.org)
            .bind(p.member)
            .fetch_optional(&mut *c)
            .await?;
    let Some(uid) = uid.filter(|u| holder(&p.org, u) == p.holder) else {
        return Ok(None);
    };
    if serial(c, &p.org, p.yr, &uid).await?.as_ref() != Some(&p.qr) {
        return Ok(None);
    }
    let m: Option<Member> = sqlx::query_as(
        "SELECT r.*,d.pass FROM roster r JOIN demo_member d ON d.org=r.org AND d.id=r.id
        WHERE r.org=$1 AND r.yr=$2 AND r.id=$3 AND r.enabled=1 AND r.minor=0",
    )
    .bind(&p.org)
    .bind(p.yr)
    .bind(p.member)
    .fetch_optional(c)
    .await?;
    Ok(m.filter(|m| digest(&m.pass) == p.qr))
}
async fn snapshot(c: &mut AnyConnection, p: &Pass) -> Result<(String, Value)> {
    let Some(m) = owner(c, p).await? else {
        return Ok((CLOSE.into(), Value::Null));
    };
    let card = wallet::pass_card(c, &p.org, p.member, &m.fullname, &m.pass).await?;
    // Only the issuer needs the raw QR. The worker patches display fields.
    let fields = json!({"name":m.fullname,"club":card["club"],"accent":card["accent"],"number":m.id,
        "points":wallet::pass_points(c,&p.org,p.yr,&m).await?,"year":p.yr});
    Ok((digest(&encode(&fields)?), fields))
}
async fn withdraw(c: &mut AnyConnection, key: &str) -> Result<()> {
    sqlx::query("DELETE FROM google_opt WHERE pass_id=$1")
        .bind(key)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE delivery SET status='withdrawn',google_issue='changed' WHERE google_pass_id=$1 AND channel='google_wallet' AND status='queued'")
        .bind(key).execute(c).await?;
    Ok(())
}
async fn job(c: &mut AnyConnection, p: &Pass, issuing: bool) -> Result<Value> {
    let (pending, fields) = snapshot(c, p).await?;
    let retiring = pending == CLOSE;
    if issuing {
        ensure(!retiring, STALE)?
    }
    let reference = id();
    let stamp = now();
    if retiring {
        withdraw(c, &p.id).await?;
    }
    let attempts = if issuing || p.pending != pending {
        1
    } else {
        p.attempts + 1
    };
    sqlx::query(
        "UPDATE google_pass SET pending=$2,lease=$3,state='sending',attempts=$4,retry=$5,
        closed=CASE WHEN closed=0 AND $2='inactive' THEN $6 ELSE closed END WHERE id=$1",
    )
    .bind(&p.id)
    .bind(&pending)
    .bind(&reference)
    .bind(attempts)
    .bind(stamp + 180)
    .bind(stamp)
    .execute(c)
    .await?;
    let issuer = p.class_id.split_once('.').ok_or(invalid(STALE))?.0;
    Ok(
        json!({"driver":DRIVER,"id":p.id,"reference":reference,"attempt":attempts,"object_id":format!("{issuer}.fila_live_{}",p.id),
        "class_id":p.class_id,"qr_hash":p.qr,"retire":retiring,"fields":fields}),
    )
}
pub(crate) async fn issue(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    m: &Member,
) -> Result<Value> {
    let class = route(o).ok_or(invalid(STALE))?;
    require(local(c).await?)?;
    let stamp = now();
    let p: Pass = sqlx::query_as(
        "INSERT INTO google_pass(id,org,yr,member,holder,qr,class_id,created)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(org,yr,member,holder,qr,class_id) WHERE closed=0
        DO UPDATE SET scan_due=0 RETURNING *",
    )
    .bind(id())
    .bind(o)
    .bind(y)
    .bind(m.id)
    .bind(holder(o, uid))
    .bind(digest(&m.pass))
    .bind(&class)
    .bind(stamp)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        p.state != "sending" || p.retry <= stamp,
        "El pase ya se está actualizando. Espera un momento.",
    )?;
    let mut intent = job(c, &p, true).await?;
    intent["create_qr"] = json!(m.pass);
    Ok(intent)
}
async fn acknowledge(c: &mut AnyConnection, input: &Relay, actor: Option<&str>) -> Result<bool> {
    let found: Option<Pass> = sqlx::query_as(
        "UPDATE google_pass SET lease='' WHERE id=$1 AND lease=$2 AND attempts=$3
        AND state='sending' RETURNING *",
    )
    .bind(&input.id)
    .bind(&input.reference)
    .bind(input.attempt)
    .fetch_optional(&mut *c)
    .await?;
    let Some(p) = found else { return Ok(false) };
    if let Some(uid) = actor {
        require(holder(&p.org, uid) == p.holder)?;
    }
    let retiring = p.pending == CLOSE;
    let stamp = now();
    // An opt-out, block or replacement may have occurred during the API call.
    if !retiring && owner(c, &p).await?.is_none() {
        sqlx::query(
            "UPDATE google_pass SET state='queued',closed=$2,retry=0,attempts=0 WHERE id=$1",
        )
        .bind(&p.id)
        .bind(stamp)
        .execute(&mut *c)
        .await?;
        withdraw(c, &p.id).await?;
        return Ok(false);
    }
    let accepted =
        (input.accepted && input.issue.is_empty()) || (retiring && input.issue == "missing");
    if accepted {
        sqlx::query("UPDATE google_pass SET saved=pending,state=$2,attempts=0,issue='',synced=$3,scan_due=$4,retry=0 WHERE id=$1")
            .bind(&p.id).bind(if retiring {"retired"}else{"current"}).bind(stamp).bind(stamp+60).execute(c).await?;
        return Ok(!retiring);
    }
    let state = match input.issue.as_str() {
        "limited" | "network" if input.attempt < 5 => "queued",
        "limited" | "network" | "configuration" | "missing" | "invalid" | "mismatch"
        | "inactive" => "review",
        _ => return Err(invalid("Respuesta de actualización no válida.")),
    };
    sqlx::query("UPDATE google_pass SET state=$2,issue=$3,scan_due=$4,retry=$5 WHERE id=$1")
        .bind(&p.id)
        .bind(state)
        .bind(&input.issue)
        .bind(stamp + 60)
        .bind(stamp + input.pause.clamp(60, 86400))
        .execute(c)
        .await?;
    Ok(false)
}
pub(crate) async fn complete(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Json(input): Json<Relay>,
) -> Output {
    require(trusted(&h) && input.driver == DRIVER && !input.id.is_empty())?;
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty())?;
    let mut c = pool.begin().await?;
    let accepted = acknowledge(&mut c, &input, Some(&u.uid)).await?;
    c.commit().await?;
    Ok(Json(json!({"accepted":accepted})))
}
async fn lease(c: &mut AnyConnection, worker: &str) -> Result<Value> {
    let stamp = now();
    let row: Option<Pass> = sqlx::query_as(
        "UPDATE google_pass SET scan_due=$3 WHERE id=(
        SELECT id FROM google_pass WHERE class_id=$1 AND state IN ('queued','sending') AND retry<=$2
        ORDER BY CASE WHEN closed>0 THEN 0 ELSE 1 END,retry,created LIMIT 1)
        AND state IN ('queued','sending') AND retry<=$2 RETURNING *",
    )
    .bind(worker)
    .bind(stamp)
    .bind(stamp + 180)
    .fetch_optional(&mut *c)
    .await?;
    let Some(p) = row else { return Ok(Value::Null) };
    job(c, &p, false).await
}
pub(super) async fn step(pool: &AnyPool, input: &Relay) -> Output {
    let mut c = pool.begin().await?;
    require(local(&mut c).await?)?;
    let result = if input.id.is_empty() {
        require(google::issuer_class().as_ref() == Some(&input.reference))?;
        lease(&mut c, &input.reference).await?
    } else {
        acknowledge(&mut c, input, None).await?;
        json!({"ok":true})
    };
    c.commit().await?;
    Ok(Json(result))
}

pub(super) async fn scan(pool: &AnyPool) -> Result<()> {
    let Some(class) = google::issuer_class() else {
        return Ok(());
    };
    if std::env::var("FILA_GOOGLE_UPDATE_ORGS").is_err() {
        return Ok(());
    }
    let stamp = now();
    let rows:Vec<String>=sqlx::query_scalar("SELECT id FROM google_pass WHERE class_id=$1 AND closed=0 AND state IN ('current','review')
        AND scan_due<=$2 ORDER BY scan_due,id LIMIT 150").bind(&class).bind(stamp).fetch_all(pool).await?;
    for key in rows {
        let mut c = pool.begin().await?;
        let p:Option<Pass>=sqlx::query_as("UPDATE google_pass SET scan_due=$2 WHERE id=$1 AND closed=0 AND state IN ('current','review') AND scan_due<=$3 RETURNING *")
            .bind(key).bind(stamp+60).bind(stamp).fetch_optional(&mut *c).await?;
        if let Some(p) = p {
            let (hash, _) = snapshot(&mut c, &p).await?;
            if hash == CLOSE || (p.state == "current" && hash != p.saved) {
                let closed = if hash == CLOSE {
                    withdraw(&mut c, &p.id).await?;
                    stamp
                } else {
                    0
                };
                sqlx::query("UPDATE google_pass SET state='queued',retry=0,attempts=0,closed=$2 WHERE id=$1")
                    .bind(&p.id).bind(closed).execute(&mut *c).await?;
            }
        }
        c.commit().await?;
    }
    Ok(())
}
pub(super) async fn selected(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    class: &str,
    qr: &str,
    key: &str,
) -> Result<bool> {
    if key.is_empty() {
        return Ok(true);
    }
    if route(o).as_deref() != Some(class) {
        return Ok(false);
    }
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM google_pass p JOIN membership m ON p.org=m.org AND p.member=m.member_id
        WHERE p.id=$1 AND p.org=$2 AND p.yr=$3 AND p.holder=$4 AND p.class_id=$5 AND p.qr=$6 AND p.closed=0 AND m.uid=$7 AND p.synced>0")
        .bind(key).bind(o).bind(y).bind(holder(o,uid)).bind(class).bind(qr).bind(uid).fetch_one(c).await?;
    Ok(n == 1)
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
    let latest:Option<(String,String,String,i64,String,String)>=sqlx::query_as("SELECT id,state,issue,synced,class_id,qr FROM google_pass
        WHERE org=$1 AND yr=$2 AND holder=$3 AND closed=0 ORDER BY CASE WHEN class_id=$4 AND qr=$5 THEN 0 ELSE 1 END,created DESC LIMIT 1")
        .bind(o).bind(y).bind(holder(o,uid)).bind(class.as_deref().unwrap_or("")).bind(pass.as_deref().unwrap_or("")).fetch_optional(&mut *c).await?;
    let closing:i64=sqlx::query_scalar("SELECT COUNT(*) FROM google_pass WHERE org=$1 AND holder=$2 AND closed>0 AND state<>'retired'")
        .bind(o).bind(holder(o,uid)).fetch_one(&mut *c).await?;
    if class.is_some() || latest.is_some() || closing > 0 {
        let (key, state, issue, synced, issued, hash) = latest.unwrap_or_default();
        let live = synced > 0 && class.as_ref() == Some(&issued) && pass.as_ref() == Some(&hash);
        data["google_pass"] = json!({"id":key,"closing":closing,"state":state,"issue":issue,"synced":synced,"live":live,
            "eligible":class.is_some()&&pass.is_some()});
    }
    if admin {
        let entries: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT state,issue,COUNT(*) FROM google_pass WHERE org=$1
            AND (yr=$2 OR (closed>0 AND state<>'retired')) GROUP BY state,issue",
        )
        .bind(o)
        .bind(y)
        .fetch_all(c)
        .await?;
        if class.is_some() || !entries.is_empty() {
            data["google_pass_stats"] = json!(entries);
        }
    }
    Ok(())
}
pub(super) async fn stop(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    key: &str,
) -> Result<String> {
    let n=sqlx::query("UPDATE google_pass SET closed=$5,state=CASE WHEN state='sending' THEN state ELSE 'queued' END,
        retry=CASE WHEN state='sending' THEN retry ELSE 0 END WHERE org=$1 AND yr=$2 AND holder=$3 AND id=$4 AND closed=0")
        .bind(o).bind(y).bind(holder(o,uid)).bind(key).bind(now()).execute(&mut *c).await?.rows_affected();
    ensure(n == 1, STALE)?;
    withdraw(c, key).await?;
    Ok("Google Wallet · baja del pase con saldo".into())
}
pub(super) async fn retry(c: &mut AnyConnection, o: &str) -> Result<String> {
    let class = google::issuer_class().ok_or(invalid(STALE))?;
    let n=sqlx::query("UPDATE google_pass SET state='queued',attempts=0,retry=0 WHERE org=$1 AND class_id=$2 AND state='review'")
        .bind(o).bind(class).execute(c).await?.rows_affected();
    ensure(
        n > 0,
        "Sin incidencias de este emisor. Revisa la clase del pase.",
    )?;
    Ok(format!("Google Wallet · reintentar {n} actualizaciones"))
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn database() -> AnyPool {
        let pool = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        sqlx::query("INSERT INTO google_pass(id,org,yr,member,holder,qr,class_id,created,saved,synced,state)
            VALUES('first','one',2027,7,$1,'fingerprint','123.main',1,'balance',1,'current')")
            .bind(holder("one","member")).execute(&pool).await.unwrap();
        pool
    }
    #[tokio::test]
    async fn only_holder_can_close_their_own_card() {
        let pool = database().await;
        let mut c = pool.acquire().await.unwrap();
        for (org, y, u) in [
            ("two", 2027, "member"),
            ("one", 2027, "other"),
            ("one", 2026, "member"),
        ] {
            assert!(stop(&mut c, org, y, u, "first").await.is_err());
        }
        stop(&mut c, "one", 2027, "member", "first").await.unwrap();
        let task = lease(&mut c, "123.main").await.unwrap();
        assert_eq!(task["retire"], true);
        assert!(task["fields"].is_null() && task.get("create_qr").is_none());
        assert_eq!(task["object_id"], "123.fila_live_first");
        assert!(lease(&mut c, "123.main").await.unwrap().is_null());
        let mut ack = Relay {
            id: "first".into(),
            attempt: 1,
            issue: "missing".into(),
            reference: "stale".into(),
            ..Relay::default()
        };
        acknowledge(&mut c, &ack, None).await.unwrap();
        let status: String = sqlx::query_scalar("SELECT state FROM google_pass")
            .fetch_one(&mut *c)
            .await
            .unwrap();
        assert_eq!(status, "sending");
        ack.reference = task["reference"].as_str().unwrap().to_string();
        acknowledge(&mut c, &ack, None).await.unwrap();
        let status: String = sqlx::query_scalar("SELECT state FROM google_pass")
            .fetch_one(&mut *c)
            .await
            .unwrap();
        assert_eq!(status, "retired");
    }
    #[tokio::test]
    async fn withdrawal_during_update_queues_invalidation_before_another_write() {
        let pool = database().await;
        let mut c = pool.acquire().await.unwrap();
        sqlx::query("UPDATE google_pass SET state='sending',lease='task',attempts=1,retry=$1,pending='next'")
            .bind(now()+90).execute(&mut *c).await.unwrap();
        stop(&mut c, "one", 2027, "member", "first").await.unwrap();
        assert!(lease(&mut c, "123.main").await.unwrap().is_null());
        let ack = Relay {
            id: "first".into(),
            attempt: 1,
            accepted: true,
            reference: "task".into(),
            ..Relay::default()
        };
        assert!(!acknowledge(&mut c, &ack, Some("member")).await.unwrap());
        assert_eq!(lease(&mut c, "123.main").await.unwrap()["retire"], true);
    }
}
