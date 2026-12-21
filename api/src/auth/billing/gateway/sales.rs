//! A payment QR can settle exactly one basket. It never grants access to the
//! payer's account or to their reusable spending credential.
use super::*;

pub(super) const STRIPE_TTL: i64 = 40 * 60;
const REDSYS_TTL: i64 = 15 * 60;
const BLOCKED: &str = "Este pedido no admite pagos. Consulta su estado en la barra.";
const BUSY: &str =
    "Ya hay una reserva para este carnet. Consulta el pedido antes de volver a cobrar.";
pub(super) const ORDER: &str = "SELECT 'sale' AS purpose,p.org,p.yr,p.owner,p.request_id AS ref_id,p.order_code,p.channel,p.callback,t.settings,p.cents,p.status,t.enabled,t.adapter,p.created,p.member FROM sale_order p JOIN payment_terminal t ON t.org=p.org AND t.id=p.terminal WHERE t.adapter IN ('redsys-live','stripe-live')";

#[derive(FromRow, Serialize)]
struct Summary {
    order_code: String,
    channel: String,
    cents: i64,
    points: i64,
    status: String,
    issue: String,
    created: i64,
    expires: i64,
    mobile: i64,
    ticket: i64,
    site: String,
    own: i64,
}

async fn merchant(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
) -> Result<Option<(Terminal, bool, bool)>> {
    if !local(c).await? {
        return Ok(None);
    }
    let Some(t) = (Ledger { c, org: o, yr: y }).terminal(v).await? else {
        return Ok(None);
    };
    if !t.config.live() || !t.config.orders || live::require_current(o, &t.config).await.is_err() {
        return Ok(None);
    }
    // The global "tpv" flag disables the simulator in production. Real
    // transactions require the independently provisioned merchant and grants.
    let flags:Option<String>=sqlx::query_scalar("SELECT p.disabled FROM org_policy p JOIN club a ON p.org=a.org WHERE p.org=$1 AND a.active=$2 AND p.paused=0").bind(o).bind(y).fetch_optional(&mut *c).await?;
    let Some(disabled) = flags else {
        return Ok(None);
    };
    let (mobile, bar): (i64, i64) =
        sqlx::query_as("SELECT mobile,bar FROM sale_access WHERE org=$1 AND yr=$2 AND terminal=$3")
            .bind(o)
            .bind(y)
            .bind(&t.id)
            .fetch_optional(c)
            .await?
            .unwrap_or_default();
    Ok(Some((
        t,
        mobile == 1,
        bar == 1 && !disabled.split(',').any(|k| k == "bar"),
    )))
}

pub(crate) async fn access(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
    version: &str,
    mobile: bool,
    bar: bool,
) -> Result<String> {
    require(local(c).await?)?;
    if mobile || bar {
        let (t, _, _) = merchant(c, v, o, y).await?.ok_or(invalid(BLOCKED))?;
        ensure(t.id == version, CHANGED)?;
        sqlx::query("INSERT INTO sale_access(org,yr,terminal,mobile,bar) VALUES($1,$2,$3,$4,$5) ON CONFLICT(org,yr) DO UPDATE SET terminal=excluded.terminal,mobile=excluded.mobile,bar=excluded.bar")
            .bind(o).bind(y).bind(version).bind(i64::from(mobile)).bind(i64::from(bar)).execute(c).await?;
    } else {
        sqlx::query("DELETE FROM sale_access WHERE org=$1 AND yr=$2 AND terminal=$3")
            .bind(o)
            .bind(y)
            .bind(version)
            .execute(c)
            .await?;
    }
    Ok(format!(
        "Pedidos por TPV · temporada {y} · móvil {mobile} · barra {bar}"
    ))
}

pub(crate) async fn overview(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    out: &mut Value,
) -> Result<()> {
    if let Some((t, mobile, bar)) = merchant(c, v, o, y).await? {
        out["gateway"] = json!({"adapter":t.config.adapter,"bizum":t.config.bizum,"mobile":mobile,"bar":bar,"version":if r.admin{&t.id}else{""}});
    }
    let rows:Vec<Summary>=sqlx::query_as("SELECT order_code,channel,cents,points,status,issue,created,expires,mobile,ticket,site,CAST(CASE WHEN owner=$4 THEN 1 ELSE 0 END AS BIGINT) AS own FROM sale_order WHERE org=$1 AND yr=$2 AND ($3=1 OR owner=$4) ORDER BY CASE status WHEN 'review' THEN 0 WHEN 'open' THEN 1 ELSE 2 END,created DESC,order_code DESC LIMIT 100").bind(o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(c).await?;
    out["orders"] = json!(rows);
    Ok(())
}

fn proof(key: &str) -> String {
    digest(&format!("sale:{key}"))
}
fn code() -> String {
    let suffix: String = (&mut OsRng)
        .sample_iter(rand::distributions::Alphanumeric)
        .take(6)
        .map(char::from)
        .collect();
    format!("{:04}{suffix}", OsRng.gen_range(0..10000))
}

pub(crate) async fn start(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    d: &pos::Draft,
    v: &Vault,
    channel: &str,
) -> Result<Value> {
    let (t, mobile, bar) = merchant(c, v, o, y).await?.ok_or(invalid(BLOCKED))?;
    ensure(if d.mobile { mobile } else { bar }, BLOCKED)?;
    if d.member > 0 {
        let enabled:i64=sqlx::query_scalar("SELECT COUNT(*) FROM org_policy WHERE org=$1 AND (','||disabled||',') NOT LIKE '%,wallet,%'").bind(o).fetch_one(&mut *c).await?;
        ensure(enabled == 1, BLOCKED)?;
    }
    let order = code();
    let callback = ops::id();
    let mut result = checkout(&t.config, &order, &order, &callback, channel, d.cents)?;
    let key = token();
    let created = now();
    let expires = created
        + if t.config.stripe() {
            STRIPE_TTL
        } else {
            REDSYS_TTL
        };
    let n=sqlx::query("INSERT INTO sale_order(order_code,callback,org,yr,terminal,request_id,owner,member,guest,site,till,mobile,kitchen,channel,cents,points,fingerprint,access_hash,access_enc,snapshot,created,expires)
      VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22) ON CONFLICT DO NOTHING")
        .bind(&order).bind(callback).bind(o).bind(y).bind(&t.id).bind(&d.key).bind(&d.operator).bind(d.member).bind(&d.guest)
        .bind(&d.site).bind(&d.till).bind(i64::from(d.mobile)).bind(i64::from(d.kitchen)).bind(channel).bind(d.cents).bind(d.points)
        .bind(&d.payload).bind(proof(&key)).bind(v.seal(key.as_bytes())?).bind(ops::encode(d)?).bind(created).bind(expires).execute(&mut *c).await?.rows_affected();
    ensure(n == 1, BUSY)?;
    labels(c, o, y, d, true).await?;
    result["checkout"]["sale"] =
        json!({"key":key,"mobile":d.mobile,"expires":expires,"points":d.points});
    Ok(result)
}

// Only finalized sales count towards warehouse consumption. Held points still
// count against daily limits until the hold is released.
async fn labels(c: &mut AnyConnection, o: &str, y: i64, d: &pos::Draft, hold: bool) -> Result<()> {
    let reserved = "Reserva TPV";
    let visitor = if d.checked {
        "Barra · Edad verificada"
    } else {
        "Barra"
    };
    for (q, regular) in [
        (
            "UPDATE warehouse_event SET reason=$4 WHERE org=$1 AND yr=$2 AND operation=$3 AND reason=$5",
            "Venta",
        ),
        (
            "UPDATE point_movement SET kind=$4 WHERE org=$1 AND yr=$2 AND operation=$3 AND kind=$5",
            "Consumo",
        ),
        (
            "UPDATE visitor_move SET method=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND method=$5",
            visitor,
        ),
    ] {
        let (to, from) = if hold {
            (reserved, regular)
        } else {
            (regular, reserved)
        };
        sqlx::query(q)
            .bind(o)
            .bind(y)
            .bind(&d.key)
            .bind(to)
            .bind(from)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

async fn release(c: &mut AnyConnection, o: &str, y: i64, d: &pos::Draft) -> Result<()> {
    labels(c, o, y, d, false).await?;
    inventory::restore(c, o, y, &d.key).await?;
    sqlx::query("UPDATE warehouse_event SET reason='Reserva anulada' WHERE org=$1 AND yr=$2 AND operation=$3 AND reason='Venta'").bind(o).bind(y).bind(&d.key).execute(&mut *c).await?;
    if !d.guest.is_empty() {
        sqlx::query(
            "UPDATE visitor_move SET method='Reserva anulada' WHERE org=$1 AND yr=$2 AND id=$3",
        )
        .bind(o)
        .bind(y)
        .bind(&d.key)
        .execute(&mut *c)
        .await?;
        if d.points > 0 {
            visitors::adjust(c, o, y, &d.guest, d.points, &ops::id(), "Liberación TPV").await?;
        }
    } else if d.points > 0 {
        wallet::refund(c, o, y, &d.key, d.member).await?;
        sqlx::query("UPDATE point_movement SET kind='Reserva anulada' WHERE org=$1 AND yr=$2 AND operation=$3 AND kind='Consumo'").bind(o).bind(y).bind(&d.key).execute(c).await?;
    }
    Ok(())
}

#[derive(FromRow)]
struct Stored {
    order_code: String,
    org: String,
    yr: i64,
    owner: String,
    status: String,
    expires: i64,
    ticket: i64,
    snapshot: String,
    access_hash: String,
    access_enc: String,
    terminal: String,
}
impl Stored {
    fn draft(&self) -> Result<pos::Draft> {
        ops::decode(&self.snapshot)
    }
    async fn save(
        &self,
        c: &mut AnyConnection,
        state: &str,
        ticket: i64,
        issue: &str,
    ) -> Result<()> {
        // Keep only the digest for short-lived status queries. The clear
        // details now belong to the paid ticket, or are no longer needed.
        let n=sqlx::query("UPDATE sale_order SET status=$2,ticket=$3,issue=$4,decided=$5,snapshot='',access_enc='' WHERE order_code=$1 AND status=$6")
            .bind(&self.order_code).bind(state).bind(ticket).bind(issue).bind(now()).bind(&self.status).execute(c).await?.rows_affected();
        ensure(n == 1, BLOCKED)
    }
    async fn available(&self, c: &mut AnyConnection, v: &Vault, d: &pos::Draft) -> Result<bool> {
        if self.status != "open" || self.expires <= now() {
            return Ok(false);
        }
        let (o, y) = (&self.org, self.yr);
        let Some((t, mobile, bar)) = merchant(c, v, o, y).await? else {
            return Ok(false);
        };
        if t.id != self.terminal || !(if d.mobile { mobile } else { bar }) {
            return Ok(false);
        }
        if !d.mobile {
            let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM till WHERE org=$1 AND yr=$2 AND site=$3 AND id=$4 AND closed=0")
                .bind(o).bind(y).bind(&d.site).bind(&d.till).fetch_one(&mut *c).await?;
            if n == 0 {
                return Ok(false);
            }
        }
        if !d.meeting.is_empty() {
            let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND begins<=$4 AND finishes>=$4")
                .bind(o).bind(y).bind(&d.meeting).bind(club::calendar::stamp()?).fetch_one(&mut *c).await?;
            if n == 0 {
                return Ok(false);
            }
        }
        if d.member > 0 {
            let minor:Option<i64>=sqlx::query_scalar("SELECT r.minor FROM roster r JOIN org_policy p ON p.org=r.org LEFT JOIN credential k ON k.org=r.org AND k.member=r.id WHERE r.org=$1 AND r.yr=$2 AND r.id=$3 AND r.enabled=1 AND COALESCE(k.blocked,0)=0 AND (','||p.disabled||',') NOT LIKE '%,wallet,%'").bind(o).bind(y).bind(d.member).fetch_optional(c).await?;
            return Ok(minor.is_some_and(|m| m == 0 || (!d.mobile && !d.alcohol && d.minor)));
        }
        let guest:Option<visitors::Visitor>=sqlx::query_as("SELECT v.* FROM visitor v JOIN org_policy p ON p.org=v.org WHERE v.org=$1 AND v.yr=$2 AND v.id=$3 AND v.blocked=0 AND (','||p.disabled||',') NOT LIKE '%,guest,%'").bind(o).bind(y).bind(&d.guest).fetch_optional(&mut *c).await?;
        let Some(guest) = guest else { return Ok(false) };
        Ok((!d.mobile || guest.owner == self.owner)
            && (!d.alcohol || visitors::age_ok(c, o, y, &guest, d.checked).await?))
    }
}
async fn stored(c: &mut AnyConnection, code: &str) -> Result<Stored> {
    sqlx::query_as("SELECT * FROM sale_order WHERE order_code=$1")
        .bind(code)
        .fetch_optional(c)
        .await?
        .ok_or_else(denied)
}
async fn locked(c: &mut AnyConnection, o: &str, code: &str) -> Result<Stored> {
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
        .bind(o)
        .execute(&mut *c)
        .await?;
    let row = stored(c, code).await?;
    require(row.org == o)?;
    Ok(row)
}

pub(crate) async fn close(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    code: &str,
    reason: &str,
) -> Result<String> {
    ensure(
        (4..=250).contains(&reason.trim().len()) && reason.len() <= 250,
        "Indica el motivo del cierre tras consultar el TPV.",
    )?;
    let row = stored(c, code).await?;
    require(row.org == o && row.yr == y && local(c).await?)?;
    let next = match row.status.as_str() {
        "open" => {
            release(c, o, y, &row.draft()?).await?;
            "closed"
        }
        "review" => "reviewed",
        _ => return Err(invalid("El pedido ya está cerrado.")),
    };
    row.save(c, next, row.ticket, "").await?;
    Ok(format!(
        "Pedido {code} · cierre tras revisión del comercio · {reason}"
    ))
}

pub(in crate::auth::billing) async fn expire(pool: &AnyPool) -> Result<()> {
    let due:Vec<(String,String)>=sqlx::query_as("SELECT org,order_code FROM sale_order WHERE status='open' AND expires<=$1 ORDER BY expires LIMIT 100").bind(now()).fetch_all(pool).await?;
    for (o, code) in due {
        let mut tx = pool.begin().await?;
        let row = locked(&mut tx, &o, &code).await?;
        if row.status != "open" || row.expires > now() {
            continue;
        }
        release(&mut tx, &o, row.yr, &row.draft()?).await?;
        row.save(&mut tx, "expired", 0, "").await?;
        tx.commit().await?;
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
        order.purpose == "sale"
            && cfg.orders
            && cfg.live()
            && cfg.adapter == order.adapter
            && cfg.stripe() == event.is_some(),
    )?;
    let mut tx = pool.begin().await?;
    let o = &order.org;
    let code = &order.order_code;
    let row = locked(&mut tx, o, code).await?;
    require(row.yr == order.yr && row.terminal == cfg.endpoint && local(&mut tx).await?)?;
    let paid = decision == Decision::Authorized;
    let outcome = if paid { "authorized" } else { "declined" };
    if let Some(id) = event {
        let n=sqlx::query("INSERT INTO sale_event(event_id,order_code,outcome,received) VALUES($1,$2,$3,$4) ON CONFLICT(event_id) DO NOTHING").bind(id).bind(code).bind(outcome).bind(now()).execute(&mut *tx).await?.rows_affected();
        if n == 0 {
            return Ok("OK");
        }
    }
    if row.status == outcome
        || matches!(row.status.as_str(), "review" | "reviewed")
        || (!paid && matches!(row.status.as_str(), "closed" | "expired"))
    {
        return Ok("OK");
    }
    let mut ticket = row.ticket;
    let mut state = "review";
    let mut issue = "Respuestas incompatibles del TPV. Revisa el cargo y el ticket.";
    if row.status == "open" {
        let d = row.draft()?;
        require(d.cents == order.cents && d.key == order.ref_id && d.operator == order.owner)?;
        if paid && row.available(&mut tx, v, &d).await? {
            labels(&mut tx, o, row.yr, &d, false).await?;
            ticket = pos::finish(&mut tx, o, row.yr, &d).await?;
            state = "authorized";
            issue = "";
        } else {
            release(&mut tx, o, row.yr, &d).await?;
            if paid {
                issue = "Pago recibido con reserva inactiva. Sin ticket. Revisa el abono en el TPV."
            } else {
                state = "declined";
                issue = ""
            }
        }
    } else if paid {
        issue = "Pago posterior al cierre. Sin ticket. Revisa el abono en el TPV.";
    }
    row.save(&mut tx, state, ticket, issue).await?;
    audit(
        &mut tx,
        &row.owner,
        o,
        &format!("Pedido por TPV {code} · {state}"),
    )
    .await?;
    tx.commit().await?;
    Ok("OK")
}

async fn order(c: &mut AnyConnection, code: &str) -> Result<Order> {
    Ok(sqlx::query_as(&format!("{ORDER} AND p.order_code=$1"))
        .bind(code)
        .fetch_one(c)
        .await?)
}

async fn response(c: &mut AnyConnection, v: &Vault, row: &Stored, key: &str) -> Result<Value> {
    let mut out = json!({"ok":true,"order":row.order_code,"status":row.status,"ticket":row.ticket,"expires":row.expires});
    if row.status == "open" {
        let d = row.draft()?;
        if row.available(c, v, &d).await? {
            let p = order(c, &row.order_code).await?;
            let cfg = Config::open(v, &p.settings)?;
            let mut pay = checkout(
                &cfg,
                &p.order_code,
                &p.order_code,
                &p.callback,
                &p.channel,
                p.cents,
            )?;
            pay["checkout"]["sale"] =
                json!({"key":key,"mobile":d.mobile,"expires":row.expires,"points":d.points});
            out["checkout"] = pay["checkout"].take();
            out["pending"] = json!(true);
        } else {
            out["status"] = json!(if row.expires <= now() {
                "expired"
            } else {
                "unavailable"
            });
        }
    }
    Ok(out)
}

async fn resume(c: &mut AnyConnection, v: &Vault, row: &Stored) -> Result<Value> {
    let key = if row.status == "open" {
        String::from_utf8(v.open(&row.access_enc)?).map_err(fail)?
    } else {
        String::new()
    };
    response(c, v, row, &key).await
}

pub(crate) async fn repeat(
    c: &mut AnyConnection,
    v: &Vault,
    o: &str,
    y: i64,
    key: &str,
    uid: &str,
    payload: &str,
) -> Result<Option<Value>> {
    let existing:Option<(String,String,String)>=sqlx::query_as("SELECT order_code,owner,fingerprint FROM sale_order WHERE org=$1 AND yr=$2 AND request_id=$3").bind(o).bind(y).bind(key).fetch_optional(&mut *c).await?;
    let Some((code, owner, fingerprint)) = existing else {
        return Ok(None);
    };
    require(owner == uid && fingerprint == payload)?;
    let row = stored(c, &code).await?;
    let mut out = resume(c, v, &row).await?;
    out["repeated"] = json!(true);
    Ok(Some(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "snake_case")]
pub(crate) enum Action {
    Resume { order: String, org: String, yr: i64 },
    Watch { order: String, key: String },
    Status { order: String, key: String },
    Stripe { order: String, key: String },
}
pub(crate) async fn handle(
    State(pool): State<AnyPool>,
    Extension(v): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Action>,
) -> Output {
    let (code, key, launch) = match input {
        Action::Resume {
            order: code,
            org,
            yr,
        } => {
            let u = user(&pool, &h).await?;
            let mut tx = pool.begin().await?;
            let r = team::scope(&mut tx, &u, &org).await?;
            let row = stored(&mut tx, &code).await?;
            require(row.owner == u.uid && row.org == org && row.yr == yr)?;
            if row.status == "open" {
                let d = row.draft()?;
                require(if d.mobile {
                    if d.member > 0 {
                        r.wallet && r.member == d.member
                    } else {
                        r.guest
                    }
                } else {
                    r.bar && r.at("camarero", &d.site, Some(&d.meeting))
                })?;
            }
            return Ok(Json(resume(&mut tx, &v, &row).await?));
        }
        Action::Watch { order, key } => {
            // A polling client needs the outcome only. Never return payment
            // fields, the basket or the full account on this path.
            require(order.len() == 10 && key.len() == 43)?;
            let (mut status,expires,ticket):(String,i64,i64)=sqlx::query_as("SELECT status,expires,ticket FROM sale_order WHERE order_code=$1 AND access_hash=$2 AND expires>$3")
              .bind(&order).bind(proof(&key)).bind(now()-3600).fetch_optional(&pool).await?.ok_or_else(denied)?;
            if status == "open" && expires <= now() {
                status = "expired".into()
            }
            return Ok(Json(json!({"status":status,"order":order,"ticket":ticket})));
        }
        Action::Status { order, key } => (order, key, false),
        Action::Stripe { order, key } => (order, key, true),
    };
    require(code.len() == 10 && key.len() == 43)?;
    let p = {
        let mut tx = pool.begin().await?;
        let row = stored(&mut tx, &code).await?;
        require(row.access_hash == proof(&key) && row.expires + 3600 > now())?;
        if !launch {
            return Ok(Json(response(&mut tx, &v, &row, &key).await?));
        }
        ensure(
            row.status == "open" && row.available(&mut tx, &v, &row.draft()?).await?,
            BLOCKED,
        )?;
        let p = order(&mut tx, &code).await?;
        require(p.adapter == live::STRIPE)?;
        if let Some(url) = stripe::existing(&mut tx, &v, &code, true, true).await? {
            return Ok(Json(json!({"url":url})));
        }
        p
    };
    limit(&pool, &format!("sale-stripe:{code}"), 10).await?;
    let cfg = Config::open(&v, &p.settings)?;
    let session = stripe::for_sale(&cfg, &p).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(&p.org)
        .execute(&mut *tx)
        .await?;
    let row = stored(&mut tx, &code).await?;
    ensure(
        row.status == "open" && row.available(&mut tx, &v, &row.draft()?).await?,
        BLOCKED,
    )?;
    let url = stripe::store_session(&mut tx, &v, &p, &session).await?;
    tx.commit().await?;
    Ok(Json(json!({"url":url})))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Simulate a hold without provisioning a merchant or making network calls.
    async fn pending() -> (AnyPool, Vault, Order) {
        let db = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        let v = Vault::temporary();
        for statement in [
            "INSERT INTO demo_org VALUES('fiesta','Fiesta','#126653','bandera')",
            "INSERT INTO demo_season VALUES('fiesta',2027,'2026-09-01','2027-08-31','Efectivo')",
            "INSERT INTO club(org,active) VALUES('fiesta',2027)",
            "INSERT INTO org_policy(org) VALUES('fiesta')",
            "INSERT INTO visitor(org,yr,id,fingerprint,secret,contact,balance,created) VALUES('fiesta',2027,'guest','fp','','',8,0)",
            "INSERT INTO visitor_move VALUES('fiesta',2027,'cart','guest',0,-2,0,'Reserva TPV')",
            "INSERT INTO demo_item VALUES('fiesta',2027,'water','Agua','Bebida',4,3)",
        ] {
            sqlx::query(statement).execute(&db).await.unwrap();
        }
        let cfg=v.seal(ops::encode(&json!({"adapter":"redsys-live","orders":true,"key":"fixture-only","origin":"https://example.invalid","endpoint":"disabled"})).unwrap().as_bytes()).unwrap();
        sqlx::query("INSERT INTO payment_terminal(org,id,adapter,enabled,settings,created) VALUES('fiesta','disabled','redsys-live',0,$1,0)").bind(cfg).execute(&db).await.unwrap();
        let draft = json!({"key":"cart","member":0,"guest":"guest","operator":"buyer","site":"main","till":"","meeting":"","mobile":true,"place":"","lines":[{"sku":"water","label":"Agua","quantity":1,"price":200,"unit_points":4,"points":2,"cents":100,"zone":"Barra","allergens":""}],"note":"","points":2,"cents":100,"method":"TPV","payload":"request","kitchen":true,"checked":false,"alcohol":false,"minor":false});
        let parts = json!([{"sku":"water","site":"main","quantity":1,"code":"batch","expires":0}]);
        sqlx::query("INSERT INTO warehouse_event VALUES('event','fiesta',2027,0,'main','water',-1,'Reserva TPV','cart',$1)").bind(parts.to_string()).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO sale_order(order_code,callback,org,yr,terminal,request_id,owner,member,guest,site,till,mobile,kitchen,channel,cents,points,fingerprint,access_hash,access_enc,snapshot,created,expires) VALUES('1234ABCDEF','cb','fiesta',2027,'disabled','cart','buyer',0,'guest','main','',1,1,'redsys_live_card',100,2,'request',$1,'',$2,0,1)").bind(proof(&token())).bind(draft.to_string()).execute(&db).await.unwrap();
        let p = sqlx::query_as(ORDER).fetch_one(&db).await.unwrap();
        (db, v, p)
    }

    async fn released(db: &AnyPool, state: &str) {
        let row:(i64,i64,i64,i64,String)=sqlx::query_as("SELECT (SELECT balance FROM visitor),(SELECT stock FROM demo_item),(SELECT COUNT(*) FROM sale_ticket),(SELECT COUNT(*) FROM kitchen),status FROM sale_order")
            .fetch_one(db).await.unwrap();
        assert_eq!(row, (10, 4, 0, 0, state.into()));
    }

    #[tokio::test]
    async fn late_authorization_after_expiry_does_not_send_food_or_restore_twice() {
        let (db, v, p) = pending().await;
        expire(&db).await.unwrap();
        expire(&db).await.unwrap();
        released(&db, "expired").await;
        for _ in 0..2 {
            settle(&db, &v, &p, Decision::Authorized, None)
                .await
                .unwrap();
        }
        released(&db, "review").await;
    }

    #[tokio::test]
    async fn refusal_returns_points_and_batches_once() {
        let (db, v, p) = pending().await;
        settle(&db, &v, &p, Decision::Processing, None)
            .await
            .unwrap();
        let before: i64 = sqlx::query_scalar("SELECT balance FROM visitor")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(before, 8);
        for _ in 0..2 {
            settle(&db, &v, &p, Decision::Declined, None).await.unwrap();
        }
        released(&db, "declined").await;
    }

    #[tokio::test]
    async fn watch_needs_the_private_capability() {
        let (db, v, p) = pending().await;
        let result = handle(
            State(db),
            Extension(v),
            HeaderMap::new(),
            Json(Action::Watch {
                order: p.order_code,
                key: token(),
            }),
        )
        .await;
        assert!(result.is_err());
    }
}
