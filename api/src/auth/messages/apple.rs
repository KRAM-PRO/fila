//! Device registrations and pass revisions. Only the local web signer knows
//! the bridge key. Native Wallet clients authenticate with ApplePass instead
//! of a browser session. The APNs worker receives a push token, never a QR.
use super::*;
use crate::Member;

const STALE: &str = "Guarda tu carnet actualizado en Apple Wallet y revisa los permisos.";
fn issuer() -> Option<String> {
    let t = std::env::var("FILA_APPLE_TYPE").ok()?;
    (std::env::var("FILA_PUBLIC_ORIGIN")
        .ok()?
        .starts_with("https://")
        && std::env::var("FILA_APPLE_BRIDGE").ok()?.len() >= 32
        && std::env::var("FILA_RELAY_KEY").ok()?.len() >= 32
        && t.starts_with("pass.")
        && t.len() <= 255
        && t.bytes()
            .all(|v| v.is_ascii_alphanumeric() || b".-".contains(&v)))
    .then_some(t)
}
fn route(o: &str) -> Option<String> {
    std::env::var("FILA_APPLE_UPDATE_ORGS")
        .ok()?
        .split(',')
        .any(|v| v.trim() == o)
        .then(issuer)
        .flatten()
}
pub(crate) fn trusted(h: &HeaderMap) -> bool {
    std::env::var("FILA_APPLE_BRIDGE").is_ok_and(|key| {
        key.len() >= 32
            && h.get("x-fila-apple-bridge")
                .is_some_and(|v| v.to_str().is_ok_and(|s| digest(s) == digest(&key)))
    })
}

#[derive(FromRow)]
struct Pass {
    serial: String,
    org: String,
    uid: String,
    yr: i64,
    member: i64,
    pass_type: String,
    qr: String,
    secret: String,
    auth_hash: String,
    fingerprint: String,
    modified: i64,
    collision: i64,
    opted: i64,
    notice: String,
}
async fn revision(c: &mut AnyConnection) -> Result<i64> {
    Ok(
        sqlx::query_scalar("UPDATE apple_clock SET rev=rev+1 WHERE singleton=1 RETURNING rev")
            .fetch_one(c)
            .await?,
    )
}

async fn active(c: &mut AnyConnection, p: &Pass) -> Result<bool> {
    Ok(route(&p.org).as_ref() == Some(&p.pass_type)
        && serial(c, &p.org, p.yr, &p.uid).await?.as_ref() == Some(&p.qr))
}

async fn render(c: &mut AnyConnection, p: &Pass) -> Result<Value> {
    let m:Option<Member>=sqlx::query_as("SELECT r.*,d.pass FROM roster r JOIN demo_member d ON d.org=r.org AND d.id=r.id
        JOIN membership a ON a.org=d.org AND a.member_id=d.id WHERE r.org=$1 AND r.yr=$2 AND r.id=$3 AND a.uid=$4 AND r.enabled=1 AND r.minor=0")
        .bind(&p.org).bind(p.yr).bind(p.member).bind(&p.uid).fetch_optional(&mut *c).await?;
    let Some(m) = m.filter(|m| digest(&m.pass) == p.qr) else {
        return voided(c, p).await;
    };
    if !active(c, p).await? {
        return voided(c, p).await;
    }
    let mut card = wallet::pass_card(c, &p.org, m.id, &m.fullname, &m.pass).await?;
    card["points"] = json!(wallet::pass_points(c, &p.org, p.yr, &m).await?);
    if p.opted != 0 && !p.notice.is_empty() && audience::current(c, &p.notice).await? {
        let msg:Option<(String,String)>=sqlx::query_as("SELECT v.title,v.body FROM delivery d JOIN campaign v ON v.id=d.campaign
            JOIN contact_opt t ON t.org=d.org AND t.uid=d.uid WHERE d.org=$1 AND d.uid=$2 AND d.id=$3 AND v.yr=$4
            AND d.status='published' AND v.cancelled=0 AND d.channel='apple_wallet' AND v.apple_type=$5 AND (','||t.channels||',') LIKE '%,apple_wallet,%'")
            .bind(&p.org).bind(&p.uid).bind(&p.notice).bind(p.yr).bind(&p.pass_type).fetch_optional(c).await?;
        if let Some((title, body)) = msg {
            card["notice"] = json!({"title":title,"body":body});
        }
    }
    Ok(card)
}
async fn voided(c: &mut AnyConnection, p: &Pass) -> Result<Value> {
    if p.opted != 0 {
        clear(c, &p.org, &p.uid, Some(&p.serial)).await?;
    }
    // A suspended club's artwork and data must not be fetched.
    Ok(json!({"voided":true,"club":"Filà","title":"Carnet inactivo","accent":"#475569"}))
}

// Recompute from the current roster on each download. A replacement credential
// must never be copied into an old pass, even between two scheduled scans.
async fn refresh(c: &mut AnyConnection, p: &Pass) -> Result<Value> {
    let mut card = render(c, p).await?;
    card["serial"] = json!(p.serial);
    card["year"] = json!(p.yr);
    card["type"] = json!(p.pass_type);
    card["service"] = json!(format!(
        "{}/apple-wallet",
        std::env::var("FILA_PUBLIC_ORIGIN").map_err(fail)?
    ));
    let hash = digest(&encode(&card)?);
    let stamp = now();
    if p.fingerprint != hash {
        let collision = i64::from(stamp <= p.modified);
        sqlx::query("UPDATE apple_pass SET fingerprint=$2,modified=$3,collision=$4,scan_due=$5 WHERE serial=$1")
            .bind(&p.serial).bind(hash).bind(stamp).bind(collision).bind(stamp+60).execute(&mut *c).await?;
        let rev = revision(c).await?;
        sqlx::query("UPDATE apple_registration SET rev=$2,job=$3,state='queued',attempts=0,retry=0 WHERE serial=$1")
            .bind(&p.serial).bind(rev).bind(id()).execute(c).await?;
        card["modified"] = json!(stamp);
        card["collision"] = json!(collision);
    } else {
        sqlx::query("UPDATE apple_pass SET scan_due=$2 WHERE serial=$1")
            .bind(&p.serial)
            .bind(stamp + 60)
            .execute(c)
            .await?;
        card["modified"] = json!(p.modified);
        card["collision"] = json!(p.collision);
    }
    Ok(card)
}
pub(crate) async fn issue(
    c: &mut AnyConnection,
    vault: &Vault,
    o: &str,
    y: i64,
    uid: &str,
    m: &Member,
) -> Result<Value> {
    let kind = route(o).ok_or(invalid(STALE))?;
    require(local(c).await?)?;
    let secret = token();
    let p:Pass=sqlx::query_as("INSERT INTO apple_pass(serial,org,uid,yr,member,pass_type,qr,secret,auth_hash)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(org,uid,yr,member,pass_type,qr) DO UPDATE SET scan_due=0 RETURNING *")
        .bind(token()).bind(o).bind(uid).bind(y).bind(m.id).bind(&kind).bind(digest(&m.pass))
        .bind(vault.seal(secret.as_bytes())?).bind(digest(&secret)).fetch_one(&mut *c).await?;
    let mut result = refresh(c, &p).await?;
    require(result["voided"] != true)?;
    result["authentication"] = json!(String::from_utf8(vault.open(&p.secret)?).map_err(fail)?);
    Ok(result)
}
pub(super) async fn scan(pool: &AnyPool) -> Result<()> {
    let Some(t) = issuer() else { return Ok(()) };
    let serials:Vec<String>=sqlx::query_scalar("SELECT serial FROM apple_pass p WHERE pass_type=$1 AND scan_due<=$2
        AND EXISTS(SELECT 1 FROM apple_registration r WHERE r.serial=p.serial) ORDER BY scan_due,serial LIMIT 150")
        .bind(&t).bind(now()).fetch_all(pool).await?;
    for serial in serials {
        let mut c = pool.begin().await?;
        if let Some(p) = sqlx::query_as::<_, Pass>(
            "UPDATE apple_pass SET scan_due=$2 WHERE serial=$1 AND scan_due<=$3 RETURNING *",
        )
        .bind(serial)
        .bind(now() + 60)
        .bind(now())
        .fetch_optional(&mut *c)
        .await?
        {
            refresh(&mut c, &p).await?;
        }
        c.commit().await?;
    }
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RequestData {
    action: String,
    kind: String,
    serial: String,
    device: String,
    auth: String,
    push: String,
    since: i64,
}
async fn changed(c: &mut AnyConnection, device: &str, kind: &str, since: i64) -> Result<Value> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT r.serial,r.rev FROM apple_registration r JOIN apple_pass p ON p.serial=r.serial
        WHERE r.device=$1 AND p.pass_type=$2 AND r.rev>$3 ORDER BY r.rev",
    )
    .bind(device)
    .bind(kind)
    .bind(since)
    .fetch_all(c)
    .await?;
    let Some((_, last)) = rows.last() else {
        return Ok(json!({"status":204}));
    };
    Ok(
        json!({"status":200,"list":{"lastUpdated":last.to_string(),"serialNumbers":rows.iter().map(|(s,_)|s).collect::<Vec<_>>()}}),
    )
}
async fn detach(c: &mut AnyConnection, serial: &str, device: &str) -> Result<()> {
    sqlx::query("DELETE FROM apple_registration WHERE serial=$1 AND device=$2")
        .bind(serial)
        .bind(device)
        .execute(&mut *c)
        .await?;
    let empty:Option<(String,String)>=sqlx::query_as("SELECT org,uid FROM apple_pass WHERE serial=$1 AND opted<>0 AND NOT EXISTS(SELECT 1 FROM apple_registration WHERE serial=$1)")
        .bind(serial).fetch_optional(&mut *c).await?;
    if let Some((o, uid)) = empty {
        clear(c, &o, &uid, Some(serial)).await?;
    }
    Ok(())
}
async fn register(
    c: &mut AnyConnection,
    vault: &Vault,
    serial: &str,
    device: &str,
    push: &str,
) -> Result<i64> {
    ensure(
        (32..=512).contains(&push.len())
            && push.len() % 2 == 0
            && push.bytes().all(|v| v.is_ascii_hexdigit()),
        STALE,
    )?;
    let hash = digest(push);
    let old: Option<String> = sqlx::query_scalar(
        "SELECT push_hash FROM apple_registration WHERE serial=$1 AND device=$2",
    )
    .bind(serial)
    .bind(device)
    .fetch_optional(&mut *c)
    .await?;
    if old.as_ref() == Some(&hash) {
        return Ok(200);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM apple_registration WHERE serial=$1")
        .bind(serial)
        .fetch_one(&mut *c)
        .await?;
    ensure(
        old.is_some() || count < 10,
        "Demasiados dispositivos registrados.",
    )?;
    let rev = revision(c).await?;
    sqlx::query("INSERT INTO apple_registration(serial,device,push_key,push_hash,id,rev) VALUES($1,$2,$3,$4,$5,$6)
        ON CONFLICT(serial,device) DO UPDATE SET push_key=excluded.push_key,push_hash=excluded.push_hash,id=excluded.id,
        rev=excluded.rev,state=CASE WHEN apple_registration.job='' THEN 'idle' ELSE 'queued' END,attempts=0,retry=0")
        .bind(serial).bind(device).bind(vault.seal(push.as_bytes())?).bind(hash).bind(id()).bind(rev).execute(c).await?;
    Ok(if old.is_some() { 200 } else { 201 })
}
pub(crate) async fn bridge(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Json(req): Json<RequestData>,
) -> Output {
    require(
        trusted(&h)
            && !h.contains_key("origin")
            && !h.contains_key("cookie")
            && issuer().as_ref() == Some(&req.kind),
    )?;
    let mut c = pool.begin().await?;
    require(local(&mut c).await?)?;
    let device = digest(&req.device);
    if req.action != "fetch" {
        require((8..=512).contains(&req.device.len()))?;
    }
    if req.action == "list" {
        require(req.since >= 0)?;
        let result = changed(&mut c, &device, &req.kind, req.since).await?;
        c.commit().await?;
        return Ok(Json(result));
    }
    let p:Option<Pass>=sqlx::query_as("UPDATE apple_pass SET scan_due=scan_due WHERE serial=$1 AND pass_type=$2 AND auth_hash=$3 RETURNING *")
        .bind(&req.serial).bind(&req.kind).bind(digest(&req.auth)).fetch_optional(&mut *c).await?;
    let Some(p) = p.filter(|p| p.auth_hash == digest(&req.auth)) else {
        return Err(out());
    };
    let value = match req.action.as_str() {
        "register" => {
            require(active(&mut c, &p).await?)?;
            let status = register(&mut c, &vault, &p.serial, &device, &req.push).await?;
            json!({"status":status})
        }
        "unregister" => {
            detach(&mut c, &p.serial, &device).await?;
            json!({"status":200})
        }
        "fetch" => {
            let mut card = refresh(&mut c, &p).await?;
            if card["voided"] == true {
                card["icons"] = json!(crate::brand::inactive_pass_icons()?);
            }
            card["authentication"] = json!(req.auth);
            json!({"status":200,"card":card})
        }
        _ => return Err(denied()),
    };
    c.commit().await?;
    Ok(Json(value))
}

// Authorisation is tied to the precise pass, never inherited from a relay
// preference, another family member, another season or a replacement QR.
async fn current(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    kind: &str,
) -> Result<Option<(String, i64, i64)>> {
    let Some(qr) = serial(c, o, y, uid).await? else {
        return Ok(None);
    };
    Ok(sqlx::query_as("SELECT p.serial,p.opted,(SELECT COUNT(*) FROM apple_registration r WHERE r.serial=p.serial)
        FROM apple_pass p JOIN membership a ON a.org=p.org AND a.uid=p.uid AND a.member_id=p.member
        WHERE p.org=$1 AND p.uid=$2 AND p.yr=$3 AND p.pass_type=$4 AND p.qr=$5")
        .bind(o).bind(uid).bind(y).bind(kind).bind(qr).fetch_optional(c).await?)
}
async fn clear(c: &mut AnyConnection, o: &str, uid: &str, serial: Option<&str>) -> Result<()> {
    let only = serial.unwrap_or("");
    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE channel='apple_wallet' AND status='published' AND id IN
        (SELECT notice FROM apple_pass WHERE org=$1 AND uid=$2 AND ($3='' OR serial=$3))")
        .bind(o).bind(uid).bind(only).execute(&mut *c).await?;
    sqlx::query("UPDATE apple_pass SET opted=0,notice='',scan_due=0 WHERE org=$1 AND uid=$2 AND ($3='' OR serial=$3) AND (opted<>0 OR notice<>'')")
        .bind(o).bind(uid).bind(only).execute(c).await?;
    Ok(())
}
pub(super) async fn consent(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
    enabled: bool,
    confirm: &str,
) -> Result<()> {
    if !enabled {
        return clear(c, o, uid, None).await;
    }
    let t = route(o).ok_or(invalid(STALE))?;
    ensure(local(c).await?, STALE)?;
    let (serial, opted, n) = current(c, o, y, uid, &t).await?.ok_or(invalid(STALE))?;
    ensure(serial == confirm && n > 0, STALE)?;
    if opted == 0 {
        clear(c, o, uid, None).await?;
        let n=sqlx::query("UPDATE apple_pass SET opted=$2 WHERE serial=$1 AND EXISTS(SELECT 1 FROM apple_registration WHERE serial=$1)")
            .bind(serial).bind(now()).execute(c).await?.rows_affected();
        ensure(n == 1, STALE)?;
    }
    Ok(())
}
pub(super) async fn validate(c: &mut AnyConnection, v: &Campaign) -> Result<()> {
    if accepts(&v.channels, "apple_wallet") {
        ensure(
            local(c).await? && route(&v.org).as_ref() == Some(&v.apple_type),
            STALE,
        )?;
        ensure(
            !accepts(&v.channels, "wallet"),
            "Elige Apple Wallet directo o el relé de pases para evitar duplicados.",
        )?;
        ensure(
            !v.title.contains(['<', '>']) && !v.body.contains(['<', '>']),
            "Usa texto sin etiquetas para Apple Wallet.",
        )?;
    } else {
        ensure(v.apple_type.is_empty(), STALE)?
    }
    Ok(())
}
pub(super) async fn authorized(
    c: &mut AnyConnection,
    v: &Campaign,
    uid: &str,
) -> Result<Option<String>> {
    if route(&v.org).as_ref() != Some(&v.apple_type) {
        return Ok(None);
    }
    Ok(current(c, &v.org, v.yr, uid, &v.apple_type)
        .await?
        .filter(|(_, opted, n)| *opted > 0 && *n > 0)
        .map(|p| p.0))
}
pub(super) async fn publish(c: &mut AnyConnection, serial: &str, delivery: &str) -> Result<()> {
    let old: Option<String> =
        sqlx::query_scalar("SELECT notice FROM apple_pass WHERE serial=$1 AND opted>0")
            .bind(serial)
            .fetch_optional(&mut *c)
            .await?;
    let result=sqlx::query("UPDATE apple_pass SET notice=$2,scan_due=0 WHERE serial=$1 AND opted>0 AND EXISTS(SELECT 1 FROM apple_registration WHERE serial=$1)")
        .bind(serial).bind(delivery).execute(&mut *c).await?;
    if result.rows_affected() == 0 {
        sqlx::query("UPDATE delivery SET status='withdrawn' WHERE id=$1")
            .bind(delivery)
            .execute(c)
            .await?;
    } else if let Some(old) = old.filter(|v| !v.is_empty()) {
        sqlx::query("UPDATE delivery SET status='replaced' WHERE id=$1 AND status='published'")
            .bind(old)
            .execute(c)
            .await?;
    }
    Ok(())
}
pub(super) async fn cancel(c: &mut AnyConnection, key: &str) -> Result<()> {
    sqlx::query("UPDATE apple_pass SET notice='',scan_due=0 WHERE notice IN (SELECT id FROM delivery WHERE campaign=$1 AND channel='apple_wallet')")
        .bind(key).execute(&mut *c).await?;
    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE campaign=$1 AND channel='apple_wallet' AND status='published'")
        .bind(key).execute(c).await?;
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
    let mut active = false;
    if let Some(t) = route(o) {
        let eligible = serial(c, o, y, uid).await?.is_some();
        let (serial, opted, devices) = current(c, o, y, uid, &t).await?.unwrap_or_default();
        active = opted > 0 && devices > 0;
        data["apple_wallet"] =
            json!({"type":t,"eligible":eligible,"devices":devices,"active":active,"serial":serial});
        if admin {
            let stats:Vec<(String,i64)>=sqlx::query_as("SELECT r.state,COUNT(*) FROM apple_registration r JOIN apple_pass p ON p.serial=r.serial
                WHERE p.org=$1 AND p.yr=$2 AND p.pass_type=$3 GROUP BY r.state")
                .bind(o).bind(y).bind(t).fetch_all(c).await?;
            data["apple_stats"] = json!(stats);
        }
    }
    if !active && let Some(csv) = data["pref"].as_str() {
        data["pref"] = json!(
            csv.split(',')
                .filter(|v| *v != "apple_wallet")
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    Ok(())
}

async fn lease(c: &mut AnyConnection, vault: &Vault, kind: &str) -> Result<Value> {
    let stamp = now();
    let row:Option<(String,String,i64,String)>=sqlx::query_as("UPDATE apple_registration SET state='sending',attempts=attempts+1,retry=$2 WHERE id=(
        SELECT r.id FROM apple_registration r JOIN apple_pass p ON p.serial=r.serial WHERE p.pass_type=$3
        AND r.state IN ('queued','sending') AND r.retry<=$1 ORDER BY r.retry,r.rev LIMIT 1)
        AND state IN ('queued','sending') AND retry<=$1 RETURNING id,job,attempts,push_key")
        .bind(stamp).bind(stamp+180).bind(kind).fetch_optional(c).await?;
    let Some((id, job, attempt, push)) = row else {
        return Ok(Value::Null);
    };
    Ok(
        json!({"driver":"apple_wallet","id":id,"attempt":attempt,"reference":job,"type":kind,
        "push":String::from_utf8(vault.open(&push)?).map_err(fail)?}),
    )
}
async fn acknowledge(c: &mut AnyConnection, input: &Relay) -> Result<()> {
    let stamp = now();
    if input.issue == "gone" {
        // A late response cannot remove a new registration or supersede a newer revision.
        let row:Option<(String,String)>=sqlx::query_as("SELECT serial,device FROM apple_registration WHERE id=$1 AND job=$2 AND attempts=$3 AND state='sending'")
            .bind(&input.id).bind(&input.reference).bind(input.attempt).fetch_optional(&mut *c).await?;
        if let Some((serial, device)) = row {
            let n = sqlx::query("UPDATE apple_pass SET scan_due=scan_due WHERE serial=$1")
                .bind(&serial)
                .execute(&mut *c)
                .await?
                .rows_affected();
            if n > 0 {
                let deleted=sqlx::query("DELETE FROM apple_registration WHERE id=$1 AND job=$2 AND attempts=$3 AND state='sending'")
                    .bind(&input.id).bind(&input.reference).bind(input.attempt).execute(&mut *c).await?.rows_affected();
                if deleted == 1 {
                    detach(c, &serial, &device).await?;
                }
            }
        }
        return Ok(());
    }
    let state = match input.issue.as_str() {
        "" if input.accepted => "accepted",
        "limited" | "network" | "service" if input.attempt < 5 => "queued",
        "limited" | "network" | "service" | "configuration" => "review",
        _ => return Err(invalid("Respuesta APNs desconocida.")),
    };
    sqlx::query("UPDATE apple_registration SET state=$4,retry=$5 WHERE id=$1 AND job=$2 AND attempts=$3 AND state='sending'")
        .bind(&input.id).bind(&input.reference).bind(input.attempt).bind(state)
        .bind(stamp+input.pause.clamp(60,86400)).execute(c).await?;
    Ok(())
}
pub(super) async fn step(pool: &AnyPool, vault: &Vault, input: &Relay) -> Output {
    let mut c = pool.begin().await?;
    require(local(&mut c).await?)?;
    let result = if input.id.is_empty() {
        require(issuer().as_ref() == Some(&input.reference))?;
        lease(&mut c, vault, &input.reference).await?
    } else {
        acknowledge(&mut c, input).await?;
        json!({"ok":true})
    };
    c.commit().await?;
    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn database() -> AnyPool {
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
            "INSERT INTO membership(org,uid,roles,member_id) VALUES('fiesta','u','socio',1)",
            "INSERT INTO apple_pass(serial,org,uid,yr,member,pass_type,qr,secret,auth_hash) VALUES('pass1','fiesta','u',2027,1,'pass.es.example','qrhash','sealed','hash')",
        ] {
            sqlx::query(statement).execute(&db).await.unwrap();
        }
        db
    }
    #[tokio::test]
    async fn scoped_revisions_and_consent_on_last_removal() {
        let db = database().await;
        let mut c = db.acquire().await.unwrap();
        let vault = Vault::temporary();
        let push = "ab".repeat(32);
        assert_eq!(
            register(&mut c, &vault, "pass1", "d1", &push)
                .await
                .unwrap(),
            201
        );
        assert_eq!(
            register(&mut c, &vault, "pass1", "d1", &push)
                .await
                .unwrap(),
            200
        );
        let list = changed(&mut c, "d1", "pass.es.example", 0).await.unwrap();
        assert_eq!(list["list"]["serialNumbers"], json!(["pass1"]));
        for (device, kind, since) in [
            ("d1", "pass.es.example", 1),
            ("d2", "pass.es.example", 0),
            ("d1", "pass.es.other", 0),
        ] {
            assert_eq!(
                changed(&mut c, device, kind, since).await.unwrap()["status"],
                204
            );
        }
        register(&mut c, &vault, "pass1", "d2", &"bc".repeat(32))
            .await
            .unwrap();
        sqlx::query("UPDATE apple_pass SET opted=1")
            .execute(&mut *c)
            .await
            .unwrap();
        for (device, kept) in [("d1", 1), ("d2", 0)] {
            detach(&mut c, "pass1", device).await.unwrap();
            let opted: i64 = sqlx::query_scalar("SELECT opted FROM apple_pass")
                .fetch_one(&mut *c)
                .await
                .unwrap();
            assert_eq!(opted, kept);
        }
    }
    #[tokio::test]
    async fn late_invalidation_cannot_remove_a_rotated_push_token() {
        let db = database().await;
        let mut c = db.acquire().await.unwrap();
        let vault = Vault::temporary();
        register(&mut c, &vault, "pass1", "device", &"ab".repeat(32))
            .await
            .unwrap();
        sqlx::query("UPDATE apple_registration SET job='first',state='queued'")
            .execute(&mut *c)
            .await
            .unwrap();
        let old = lease(&mut c, &vault, "pass.es.example").await.unwrap();
        register(&mut c, &vault, "pass1", "device", &"bc".repeat(32))
            .await
            .unwrap();
        acknowledge(
            &mut c,
            &Relay {
                id: old["id"].as_str().unwrap().into(),
                attempt: 1,
                reference: "first".into(),
                issue: "gone".into(),
                ..Relay::default()
            },
        )
        .await
        .unwrap();
        let new = lease(&mut c, &vault, "pass.es.example").await.unwrap();
        assert_eq!(new["push"], "bc".repeat(32));
        assert_ne!(new["id"], old["id"]);
        assert!(new.get("serial").is_none());
    }
}
