//! A payment link can pay for one held place. Only the authenticated buyer
//! or issuing desk receives the admission credential, via event_pass.
use super::*;

pub(super) const ORDER: &str = "SELECT 'entry' AS purpose,p.org,p.yr,p.owner,p.request_id AS ref_id,p.order_code,p.channel,p.callback,t.settings,p.cents,p.status,t.enabled,t.adapter,p.created,p.member FROM entry_order p JOIN payment_terminal t ON t.org=p.org AND t.id=p.terminal WHERE t.adapter IN ('redsys-live','stripe-live')";
const INACTIVE: &str = "El TPV de entradas no está disponible para este evento.";
const UNAVAILABLE: &str = "Reserva no disponible. Revisa el estado de la entrada antes de pagar.";
const FULL: &str =
    "Ya hay una reserva para esta cuenta y evento. Consulta su estado antes de repetir el cobro.";
const REDSYS_TTL: i64 = 900;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Purchase {
    key: String,
    pub meeting: String,
    terminal: String,
    description: String,
    pub cents: i64,
    channel: String,
}
#[derive(Serialize, FromRow)]
struct Info {
    order_code: String,
    channel: String,
    meeting: String,
    yr: i64,
    status: String,
    cents: i64,
    expires: i64,
    own: i64,
    pass_id: String,
    revoked: i64,
}

pub(crate) async fn can_edit(c: &mut AnyConnection, o: &str, y: i64, m: &str) -> Result<()> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entry_order WHERE org=$1 AND yr=$2 AND ($3='' OR meeting=$3)
        AND ((status='open' AND expires>$4) OR status='review' OR refund_held>0)",
    )
    .bind(o)
    .bind(y)
    .bind(m)
    .bind(now())
    .fetch_one(c)
    .await?;
    ensure(
        count == 0,
        "Resuelve las reservas de entradas por TPV y sus incidencias antes de continuar.",
    )
}

async fn merchant(l: &mut Ledger<'_>, v: &Vault) -> Result<Option<Terminal>> {
    if !local(l.c).await? {
        return Ok(None);
    }
    let enabled: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM org_policy p JOIN club a ON p.org=a.org WHERE p.org=$1
        AND a.active=$2 AND p.paused=0 AND (','||p.disabled||',') NOT LIKE '%,gate,%'",
    )
    .bind(l.org)
    .bind(l.yr)
    .fetch_one(&mut *l.c)
    .await?;
    if enabled != 1 {
        return Ok(None);
    }
    let Some(t) = l.terminal(v).await? else {
        return Ok(None);
    };
    if !t.config.entries
        || !t.config.live()
        || live::require_current(l.org, &t.config).await.is_err()
    {
        return Ok(None);
    }
    Ok(Some(t))
}

pub(crate) async fn grant(
    l: &mut Ledger<'_>,
    v: &Vault,
    meeting: &str,
    price: i64,
    terminal: Option<String>,
) -> Result<()> {
    can_edit(l.c, l.org, l.yr, meeting).await?;
    sqlx::query("DELETE FROM entry_access WHERE org=$1 AND yr=$2 AND meeting=$3")
        .bind(l.org)
        .bind(l.yr)
        .bind(meeting)
        .execute(&mut *l.c)
        .await?;
    if let Some(id) = terminal {
        let t = merchant(l, v).await?.ok_or(invalid(INACTIVE))?;
        ensure(
            t.id == id && price > 0 && (!t.config.stripe() || price >= 50),
            "Revisa el comercio y el precio de la entrada. Stripe exige al menos 0,50 €.",
        )?;
        sqlx::query("INSERT INTO entry_access VALUES ($1,$2,$3,$4)")
            .bind(l.org)
            .bind(l.yr)
            .bind(meeting)
            .bind(id)
            .execute(&mut *l.c)
            .await?;
    }
    Ok(())
}

async fn permitted(l: &mut Ledger<'_>, meeting: &str, terminal: &str) -> Result<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM entry_access WHERE org=$1 AND yr=$2 AND meeting=$3 AND terminal=$4",
    )
    .bind(l.org)
    .bind(l.yr)
    .bind(meeting)
    .bind(terminal)
    .fetch_one(&mut *l.c)
    .await?;
    Ok(count == 1)
}
pub(crate) async fn overview(
    l: &mut Ledger<'_>,
    r: &team::Rights,
    u: &User,
    v: &Vault,
) -> Result<Value> {
    if !u.preview_role.is_empty()
        || !(r.admin || r.wallet || r.guest || r.cash)
        || !local(l.c).await?
    {
        return Ok(Value::Null);
    }
    let mut result = json!({});
    if let Some(t) = merchant(l, v).await? {
        let meetings: Vec<String> = sqlx::query_scalar(
            "SELECT meeting FROM entry_access WHERE org=$1 AND yr=$2 AND terminal=$3",
        )
        .bind(l.org)
        .bind(l.yr)
        .bind(&t.id)
        .fetch_all(&mut *l.c)
        .await?;
        if r.admin || !meetings.is_empty() {
            result["gateway"] = json!({"adapter":t.config.adapter,"bizum":t.config.bizum,"version":t.id,"events":meetings,
                "minutes":if t.config.stripe(){sales::STRIPE_TTL/60}else{REDSYS_TTL/60}});
        }
    }
    // Never hide unresolved money behind the limit on recent history. Include
    // delayed callbacks from older seasons in the administrator's queue.
    let rows:Vec<Info>=sqlx::query_as("SELECT p.order_code,p.channel,p.meeting,p.yr,p.status,p.cents,p.expires,
        CAST(CASE WHEN p.owner=$3 THEN 1 ELSE 0 END AS BIGINT) AS own,
        COALESCE(p.pass_id,'') AS pass_id,COALESCE(e.revoked,0) AS revoked
        FROM entry_order p LEFT JOIN event_pass e ON e.id=p.pass_id
        WHERE p.org=$1 AND ($4=1 OR p.owner=$3) AND
        ((p.yr=$2 AND (p.status IN ('open','review') OR p.order_code IN
          (SELECT order_code FROM entry_order WHERE org=$1 AND yr=$2 AND ($4=1 OR owner=$3) ORDER BY created DESC,order_code LIMIT 100)))
          OR ($4=1 AND p.status='review')) ORDER BY p.created DESC,p.order_code")
        .bind(l.org).bind(l.yr).bind(&u.uid).bind(i64::from(r.admin)).fetch_all(&mut *l.c).await?;
    result["orders"] = json!(rows);
    Ok(result)
}

fn proof(key: &str) -> String {
    digest(&format!("entry:{key}"))
}

#[derive(FromRow)]
struct Hold {
    org: String,
    yr: i64,
    meeting: String,
    owner: String,
    member: i64,
    terminal: String,
    order_code: String,
    desk: i64,
    status: String,
    cents: i64,
    access_hash: String,
    access_enc: String,
    label_enc: String,
    expires: i64,
}
async fn load(c: &mut AnyConnection, code: &str) -> Result<Hold> {
    sqlx::query_as("SELECT * FROM entry_order WHERE order_code=$1")
        .bind(code)
        .fetch_optional(c)
        .await?
        .ok_or_else(denied)
}
async fn order(c: &mut AnyConnection, code: &str) -> Result<Order> {
    Ok(sqlx::query_as(&format!("{ORDER} AND p.order_code=$1"))
        .bind(code)
        .fetch_one(c)
        .await?)
}

impl Hold {
    async fn available(&self, c: &mut AnyConnection, v: &Vault) -> Result<bool> {
        if self.status != "open" || self.expires <= now() {
            return Ok(false);
        }
        let mut l = Ledger {
            c,
            org: &self.org,
            yr: self.yr,
        };
        if !permitted(&mut l, &self.meeting, &self.terminal).await?
            || !merchant(&mut l, v)
                .await?
                .is_some_and(|t| t.id == self.terminal)
        {
            return Ok(false);
        }
        let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership a JOIN meeting m ON m.org=a.org
            WHERE m.org=$1 AND m.yr=$2 AND m.id=$3 AND m.cancelled=0 AND m.finishes>=$4 AND a.uid=$5
            AND ($6=1 OR (COALESCE(a.member_id,0)=$7 AND ($7=0 OR EXISTS
                (SELECT 1 FROM roster r WHERE r.org=m.org AND r.yr=m.yr AND r.id=$7 AND r.enabled=1 AND r.minor=0))))")
            .bind(&self.org).bind(self.yr).bind(&self.meeting).bind(club::calendar::stamp()?).bind(&self.owner)
            .bind(self.desk).bind(self.member).fetch_one(c).await?;
        Ok(count == 1)
    }
    async fn response(&self, c: &mut AnyConnection, v: &Vault, key: &str) -> Result<Value> {
        let mut out =
            json!({"status":self.status,"order":self.order_code,"ticket":0,"expires":self.expires});
        if self.status == "open" {
            if self.available(c, v).await? {
                let p = order(c, &self.order_code).await?;
                let cfg = Config::open(v, &p.settings)?;
                let mut pay = checkout(
                    &cfg,
                    &p.order_code,
                    &p.order_code,
                    &p.callback,
                    &p.channel,
                    p.cents,
                )?;
                pay["checkout"]["sale"] = json!({"entry":true,"key":key,"mobile":self.desk==0,"points":0,"expires":self.expires});
                out["checkout"] = pay["checkout"].take();
            } else {
                out["status"] = json!(if self.expires <= now() {
                    "expired"
                } else {
                    "unavailable"
                });
            }
        }
        Ok(out)
    }
    async fn finish(&self, c: &mut AnyConnection, state: &str, pass: Option<String>) -> Result<()> {
        let n=sqlx::query("UPDATE entry_order SET status=$2,pass_id=COALESCE($3,pass_id),decided=$4,label_enc='',access_enc=''
            WHERE order_code=$1 AND status=$5")
            .bind(&self.order_code).bind(state).bind(pass).bind(now()).bind(&self.status)
            .execute(c).await?.rows_affected();
        require(n == 1)
    }
}

pub(crate) async fn start(
    l: &mut Ledger<'_>,
    v: &Vault,
    u: &User,
    r: &team::Rights,
    p: Purchase,
    finishes: &str,
) -> Result<Value> {
    require(u.preview_role.is_empty() && (r.cash || r.guest || r.wallet && r.member > 0))?;
    require(!r.cash || r.ticket_desk(&p.meeting))?;
    if !r.cash && r.member > 0 {
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1 AND minor=0")
            .bind(l.org).bind(l.yr).bind(r.member).fetch_one(&mut *l.c).await?;
        require(n == 1)?;
    }
    let label = name(&p.description)?;
    require(Uuid::parse_str(&p.key).is_ok())?;
    let t = merchant(l, v).await?.ok_or(invalid(INACTIVE))?;
    ensure(
        p.terminal == t.id && permitted(l, &p.meeting, &t.id).await?,
        INACTIVE,
    )?;
    let created = now();
    let ttl = if t.config.stripe() {
        sales::STRIPE_TTL
    } else {
        REDSYS_TTL
    };
    let end = time::PrimitiveDateTime::parse(finishes, club::calendar::FORMAT).map_err(fail)?;
    let here = OffsetDateTime::now_local().map_err(fail)?;
    ensure(
        end.assume_offset(here.offset()).unix_timestamp() >= created + ttl,
        "Queda menos tiempo de evento que el plazo de reserva del TPV. Consulta en caja.",
    )?;
    // One active hold per buyer and event. Clean up a timed-out hold even
    // when the background worker has not yet processed the current minute.
    sqlx::query(
        "UPDATE entry_order SET status='expired',decided=$5,access_enc='',label_enc=''
        WHERE org=$1 AND yr=$2 AND meeting=$3 AND owner=$4 AND expires<=$5 AND status='open'",
    )
    .bind(l.org)
    .bind(l.yr)
    .bind(&p.meeting)
    .bind(&u.uid)
    .bind(created)
    .execute(&mut *l.c)
    .await?;
    let suffix: String = (&mut OsRng)
        .sample_iter(rand::distributions::Alphanumeric)
        .take(5)
        .map(char::from)
        .collect();
    let code = format!("{:04}{suffix}", OsRng.gen_range(0..10000));
    let callback = ops::id();
    checkout(&t.config, &code, &code, &callback, &p.channel, p.cents)?;
    let key = token();
    let n=sqlx::query("INSERT INTO entry_order(order_code,callback,org,yr,meeting,terminal,request_id,owner,member,desk,label_enc,access_hash,access_enc,channel,cents,created,expires)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17) ON CONFLICT DO NOTHING")
        .bind(&code).bind(callback).bind(l.org).bind(l.yr).bind(&p.meeting).bind(t.id)
        .bind(p.key).bind(&u.uid).bind(r.member).bind(i64::from(r.cash)).bind(v.seal(label.as_bytes())?)
        .bind(proof(&key)).bind(v.seal(key.as_bytes())?).bind(p.channel).bind(p.cents).bind(created).bind(created+ttl)
        .execute(&mut *l.c).await?.rows_affected();
    ensure(n == 1, FULL)?;
    let answer = load(l.c, &code).await?.response(l.c, v, &key).await?;
    ensure(answer["checkout"].is_object(), INACTIVE)?;
    Ok(answer)
}

pub(crate) async fn resume(
    l: &mut Ledger<'_>,
    v: &Vault,
    u: &User,
    r: &team::Rights,
    code: &str,
) -> Result<Value> {
    let hold = load(l.c, code).await?;
    require(
        hold.org == l.org
            && hold.yr == l.yr
            && hold.owner == u.uid
            && u.preview_role.is_empty()
            && if hold.desk == 1 {
                r.ticket_desk(&hold.meeting)
            } else {
                r.wallet || r.guest
            },
    )?;
    if hold.status != "open" {
        return Ok(json!({"status":hold.status}));
    }
    let key = String::from_utf8(v.open(&hold.access_enc)?).map_err(fail)?;
    hold.response(l.c, v, &key).await
}

pub(crate) async fn close(l: &mut Ledger<'_>, code: &str, reason: &str) -> Result<String> {
    let row = load(l.c, code).await?;
    require(row.org == l.org)?;
    ensure(
        row.status == "review" || (row.status == "open" && row.yr == l.yr),
        UNAVAILABLE,
    )?;
    row.finish(
        l.c,
        if row.status == "review" {
            "reviewed"
        } else {
            "closed"
        },
        None,
    )
    .await?;
    Ok(format!(
        "Entrada · pedido {code} · cierre tras revisión del comercio · {}",
        note(reason)?
    ))
}

async fn lock(c: &mut AnyConnection, o: &str) -> Result<()> {
    let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
        .bind(o)
        .execute(c)
        .await?
        .rows_affected();
    require(n == 1)
}
pub(in crate::auth::billing) async fn expire(pool: &AnyPool) -> Result<()> {
    let list: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT org FROM entry_order WHERE status='open' AND expires<=$1 LIMIT 100",
    )
    .bind(now())
    .fetch_all(pool)
    .await?;
    for o in list {
        let mut tx = pool.begin().await?;
        lock(&mut tx, &o).await?;
        let n = sqlx::query(
            "UPDATE entry_order SET status='expired',decided=$2,label_enc='',access_enc=''
            WHERE org=$1 AND status='open' AND expires<=$2",
        )
        .bind(&o)
        .bind(now())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if n > 0 {
            tx.commit().await?
        }
    }
    Ok(())
}

pub(super) async fn settle(
    pool: &AnyPool,
    v: &Vault,
    order: &Order,
    decision: Decision,
    event: Option<&str>,
) -> Result<&'static str> {
    if decision == Decision::Processing {
        return Ok("OK");
    }
    let cfg = Config::open(v, &order.settings)?;
    require(
        order.purpose == "entry"
            && cfg.entries
            && cfg.live()
            && cfg.adapter == order.adapter
            && cfg.stripe() == event.is_some(),
    )?;
    let code = &order.order_code;
    let mut tx = pool.begin().await?;
    lock(&mut tx, &order.org).await?;
    let row = load(&mut tx, code).await?;
    require(
        row.org == order.org
            && row.yr == order.yr
            && row.terminal == cfg.endpoint
            && row.cents == order.cents
            && local(&mut tx).await?,
    )?;
    let paid = decision == Decision::Authorized;
    let outcome = if paid { "authorized" } else { "declined" };
    if let Some(eid) = event {
        let n = sqlx::query(
            "INSERT INTO entry_event VALUES ($1,$2,$3,$4) ON CONFLICT(event_id) DO NOTHING",
        )
        .bind(eid)
        .bind(code)
        .bind(outcome)
        .bind(now())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if n == 0 {
            return Ok("OK");
        }
    }
    if row.status == outcome
        || matches!(row.status.as_str(), "review" | "reviewed")
        || (!paid && matches!(row.status.as_str(), "expired" | "closed"))
    {
        return Ok("OK");
    }
    // A tardy authorization never consumes a place now reserved by another
    // customer. Keep any already-issued ticket when callbacks disagree.
    let mut pass_id = None;
    let mut state = "review";
    if row.status == "open" {
        if !paid {
            state = "declined"
        } else if row.available(&mut tx, v).await? {
            let code = ops::id();
            let pass = format!("E-{}", token());
            let owner = if row.desk == 1 { "" } else { &row.owner };
            let label = String::from_utf8(v.open(&row.label_enc)?).map_err(fail)?;
            sqlx::query("INSERT INTO event_pass(org,yr,meeting,id,hash,wallet,issuer,owner,description,cents,method,issued)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'TPV',$11)")
                .bind(&row.org).bind(row.yr).bind(&row.meeting).bind(&code).bind(digest(&pass))
                .bind(v.seal(pass.as_bytes())?).bind(&row.owner).bind(owner).bind(label).bind(row.cents).bind(now())
                .execute(&mut *tx).await?;
            pass_id = Some(code);
            state = "authorized";
        }
    }
    row.finish(&mut tx, state, pass_id).await?;
    audit(
        &mut tx,
        "tpv",
        &row.org,
        &format!("Entrada · {code} · {state} · {} céntimos", row.cents),
    )
    .await?;
    tx.commit().await?;
    Ok("OK")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Public {
    action: String,
    order: String,
    key: String,
}

pub(crate) async fn handle(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Json(input): Json<Public>,
) -> Output {
    let Public {
        action,
        order: code,
        key,
    } = input;
    require(
        code.len() == 9
            && key.len() == 43
            && matches!(action.as_str(), "status" | "watch" | "stripe"),
    )?;
    let p = {
        let mut tx = pool.begin().await?;
        let row = load(&mut tx, &code).await?;
        require(row.access_hash == proof(&key) && row.expires + 3600 > now())?;
        if action == "watch" {
            let status = if row.status == "open" && row.expires <= now() {
                "expired"
            } else {
                &row.status
            };
            return Ok(Json(json!({"order":code,"status":status,"ticket":0})));
        }
        if action == "status" {
            return Ok(Json(row.response(&mut tx, &vault, &key).await?));
        }
        let p = order(&mut tx, &code).await?;
        ensure(
            p.adapter == live::STRIPE && row.available(&mut tx, &vault).await?,
            UNAVAILABLE,
        )?;
        if let Some(url) = stripe::existing(&mut tx, &vault, &code, true, true).await? {
            return Ok(Json(json!({"url":url})));
        }
        p
    };
    limit(&pool, &format!("entry-stripe:{code}"), 10).await?;
    let cfg = Config::open(&vault, &p.settings)?;
    let session = stripe::for_entry(&cfg, &p).await?;
    let mut tx = pool.begin().await?;
    // Serialize the final hand-off with cancellation and timeout without
    // holding a lock during the request to Stripe.
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(&p.org)
        .execute(&mut *tx)
        .await?;
    let current = load(&mut tx, &code).await?;
    ensure(
        current.available(&mut tx, &vault).await? && current.access_hash == proof(&key),
        UNAVAILABLE,
    )?;
    let url = stripe::store_session(&mut tx, &vault, &p, &session).await?;
    tx.commit().await?;
    Ok(Json(json!({"url":url})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn late_notice_after_a_reservation_timeout_does_not_issue_a_ticket() {
        let db = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        let v = Vault::temporary();
        for sql in [
            "INSERT INTO demo_org VALUES('fiesta','Fiesta','#126653','bandera')",
            "INSERT INTO demo_season VALUES('fiesta',2027,'2026-09-01','2027-08-31','Efectivo')",
            "INSERT INTO club(org,active) VALUES('fiesta',2027)",
            "INSERT INTO org_policy(org) VALUES('fiesta')",
            "INSERT INTO meeting VALUES('fiesta',2027,'event','Cena','Sala','2027-01-01T10:00','2027-01-01T23:59',1,0)",
        ] {
            sqlx::query(sql).execute(&db).await.unwrap();
        }
        let cfg = v
            .seal(
                ops::encode(
                    &json!({"adapter":"redsys-live","entries":true,"key":"fixture-only",
            "origin":"https://example.invalid","endpoint":"disabled"}),
                )
                .unwrap()
                .as_bytes(),
            )
            .unwrap();
        sqlx::query(
            "INSERT INTO payment_terminal VALUES('fiesta','disabled','redsys-live',0,$1,0)",
        )
        .bind(cfg)
        .execute(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO entry_order(order_code,callback,org,yr,meeting,terminal,request_id,owner,member,desk,label_enc,access_hash,access_enc,channel,cents,created,expires)
            VALUES('1234ABCDE','disabled','fiesta',2027,'event','disabled','fixture','guest',0,0,'label','proof','secret','redsys_live_card',200,0,1)").execute(&db).await.unwrap();
        let p: Order = sqlx::query_as(ORDER).fetch_one(&db).await.unwrap();
        for _ in 0..2 {
            expire(&db).await.unwrap();
        }
        let before: (String, String, String) =
            sqlx::query_as("SELECT status,label_enc,access_enc FROM entry_order")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(before, ("expired".to_owned(), String::new(), String::new()));
        for _ in 0..2 {
            settle(&db, &v, &p, Decision::Authorized, None)
                .await
                .unwrap();
        }
        let after: (String, i64) =
            sqlx::query_as("SELECT status,(SELECT COUNT(*) FROM event_pass) FROM entry_order")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(after, ("review".to_owned(), 0));
    }
}
