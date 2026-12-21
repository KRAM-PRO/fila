//! Hosted purchases of points. A fee receipt and a purchase of points have
//! distinct ledgers, consents, permissions and provider reference spaces.
use super::*;

pub(super) const ORDER: &str =
    "SELECT p.org,p.yr,p.owner,p.purpose,p.order_code AS ref_id,p.order_code,p.channel,
            p.callback,t.settings,p.cents,p.status,t.enabled,t.adapter,p.created,p.member
     FROM topup_order p JOIN payment_terminal t ON t.id=p.terminal AND t.org=p.org
     WHERE t.adapter IN ('redsys-live','stripe-live')";
const INACTIVE: &str = "El cobro de recargas no está activo para este monedero.";
const BUSY: &str =
    "Ya hay una recarga pendiente para este monedero. Consulta el pedido antes de volver a pagar.";
const INVALID: &str = "Pedido no disponible. Revisa el enlace privado de tu compra.";
const TTL: i64 = 24 * 3600;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "snake_case")]
pub(crate) enum Action {
    Guest {
        key: String,
        pass: String,
        contact: String,
        cents: i64,
        rate: i64,
        channel: String,
        yr: i64,
    },
    Member {
        key: String,
        member: i64,
        cents: i64,
        package: i64,
        channel: String,
        yr: i64,
    },
    Status {
        order: String,
        #[serde(default)]
        key: String,
    },
    Stripe {
        order: String,
        #[serde(default)]
        key: String,
    },
}

#[derive(FromRow, Serialize)]
struct Info {
    order_code: String,
    purpose: String,
    channel: String,
    status: String,
    member: i64,
    points: i64,
    bonus: i64,
    cents: i64,
    created: i64,
    credited: i64,
}
const INFO: &str = "SELECT order_code,purpose,channel,status,member,points,bonus,cents,created,credited FROM topup_order";

async fn permissions(c: &mut AnyConnection, o: &str, y: i64) -> Result<(bool, bool)> {
    let (a, b): (i64, i64) = sqlx::query_as(
        "SELECT a.members,a.guests FROM topup_access a
         JOIN payment_terminal t ON a.org=t.org AND t.id=a.terminal
         WHERE a.org=$1 AND a.yr=$2 AND t.enabled=1",
    )
    .bind(o)
    .bind(y)
    .fetch_optional(c)
    .await?
    .unwrap_or_default();
    Ok((a == 1, b == 1))
}

impl Ledger<'_> {
    pub(in crate::auth::billing) async fn topup_permissions(
        &mut self,
        vault: &Vault,
        version: &str,
        members: bool,
        guests: bool,
    ) -> Result<String> {
        require(local(self.c).await?)?;
        let t = self.terminal(vault).await?.ok_or(invalid(INACTIVE))?;
        ensure(t.id == version && t.config.live(), CHANGED)?;
        if members || guests {
            ensure(t.config.topups, INACTIVE)?;
            live::require_current(self.org, &t.config).await?;
        }
        sqlx::query("INSERT INTO topup_access(org,yr,terminal,members,guests) VALUES($1,$2,$3,$4,$5)
             ON CONFLICT(org,yr) DO UPDATE SET terminal=excluded.terminal,members=excluded.members,guests=excluded.guests")
            .bind(self.org).bind(self.yr).bind(version).bind(i64::from(members)).bind(i64::from(guests))
            .execute(&mut *self.c).await?;
        Ok(format!(
            "TPV de recargas · temporada {} · socios {members} · invitados {guests} · {version}",
            self.yr
        ))
    }

    pub(in crate::auth::billing) async fn topup_history(
        &mut self,
        out: &mut Value,
        admin: bool,
        uid: &str,
    ) -> Result<()> {
        let (members, guests) = permissions(self.c, self.org, self.yr).await?;
        let rows: Vec<Info> = sqlx::query_as(&format!("{INFO} WHERE org=$1 AND yr=$2 AND ($3=1 OR owner=$4)
            ORDER BY CASE status WHEN 'review' THEN 0 WHEN 'open' THEN 1 ELSE 2 END, created DESC,order_code DESC LIMIT 100"))
            .bind(self.org).bind(self.yr).bind(i64::from(admin)).bind(uid).fetch_all(&mut *self.c).await?;
        out["topups"] = json!({"members":members,"guests":guests,"orders":rows});
        Ok(())
    }

    pub(in crate::auth::billing) async fn close_topup(
        &mut self,
        code: &str,
        reason: &str,
    ) -> Result<String> {
        require(local(self.c).await?)?;
        let n=sqlx::query("UPDATE topup_order SET status=CASE WHEN status='review' THEN 'reviewed' ELSE 'closed' END,decided=$4,contact='' WHERE org=$1 AND yr=$2 AND order_code=$3 AND status IN ('open','review')")
            .bind(self.org).bind(self.yr).bind(code).bind(now()).execute(&mut *self.c).await?.rows_affected();
        ensure(
            n == 1,
            "Solo se puede cerrar una recarga pendiente o en revisión.",
        )?;
        Ok(format!(
            "Recarga {code} · cierre sin modificar el saldo tras revisión del comercio · {reason}"
        ))
    }
}

async fn merchant(
    c: &mut AnyConnection,
    vault: &Vault,
    o: &str,
    y: i64,
    kind: &str,
) -> Result<Option<Terminal>> {
    let (members, guests) = permissions(c, o, y).await?;
    if !(if kind == "guest" { guests } else { members }) || !local(c).await? {
        return Ok(None);
    }
    let disabled:Option<String>=sqlx::query_scalar("SELECT p.disabled FROM org_policy p JOIN club a ON p.org=a.org WHERE p.org=$1 AND a.active=$2 AND p.paused=0")
        .bind(o).bind(y).fetch_optional(&mut *c).await?;
    let Some(disabled) = disabled else {
        return Ok(None);
    };
    if disabled
        .split(',')
        .any(|v| v == if kind == "guest" { "guest" } else { "wallet" })
    {
        return Ok(None);
    }
    let Some(t) = (Ledger { c, org: o, yr: y }).terminal(vault).await? else {
        return Ok(None);
    };
    if !t.config.live() || !t.config.topups || live::require_current(o, &t.config).await.is_err() {
        return Ok(None);
    }
    Ok(Some(t))
}

pub(crate) async fn shop(c: &mut AnyConnection, vault: &Vault, o: &str, y: i64) -> Result<Value> {
    Ok(match merchant(c, vault, o, y, "guest").await? {
        Some(t) => json!({"adapter":t.config.adapter,"bizum":t.config.bizum,"yr":y}),
        None => Value::Null,
    })
}

fn proof(key: &str) -> Result<String> {
    ensure(
        key.len() == 64 && key.bytes().all(|v| v.is_ascii_hexdigit()),
        INVALID,
    )?;
    Ok(digest(&format!("topup:{key}")))
}

async fn lock(c: &mut AnyConnection, o: &str) -> Result<()> {
    let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1 AND paused=0")
        .bind(o)
        .execute(c)
        .await?
        .rows_affected();
    require(n == 1)
}

async fn opened(
    c: &mut AnyConnection,
    org: &str,
    code: &str,
    key: &str,
    actor: Option<&User>,
) -> Result<Order> {
    let order:Order=sqlx::query_as(&format!("{ORDER} AND p.org=$1 AND p.order_code=$2 AND EXISTS(SELECT 1 FROM org_policy x WHERE x.org=p.org AND x.paused=0)"))
        .bind(org).bind(code).fetch_optional(&mut *c).await?.ok_or(invalid(INVALID))?;
    if order.purpose == "guest" {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM topup_order WHERE order_code=$1 AND request_hash=$2",
        )
        .bind(code)
        .bind(proof(key)?)
        .fetch_one(c)
        .await?;
        ensure(n == 1, INVALID)?;
    } else {
        let user = actor.ok_or_else(denied)?;
        require(order.owner == user.uid)?;
        let r = team::scope(c, user, org).await?;
        require(r.cash || r.wallet)?;
        if order.status == "open" {
            wallet::may_reload(c, org, order.yr, &r, order.member).await?;
        }
    }
    Ok(order)
}

async fn usable(c: &mut AnyConnection, vault: &Vault, order: &Order) -> Result<bool> {
    if order.status != "open" || order.enabled != 1 || order.created + TTL <= now() {
        return Ok(false);
    }
    let Some(t) = merchant(c, vault, &order.org, order.yr, &order.purpose).await? else {
        return Ok(false);
    };
    if t.config != Config::open(vault, &order.settings)? {
        return Ok(false);
    }
    if order.purpose == "guest" {
        let blocked:i64=sqlx::query_scalar("SELECT COUNT(*) FROM topup_order p JOIN visitor v ON v.id=p.guest WHERE p.order_code=$1 AND v.blocked=1")
           .bind(&order.order_code).fetch_one(&mut *c).await?;
        return Ok(blocked == 0);
    }
    let methods: String =
        sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
            .bind(&order.org)
            .bind(order.yr)
            .fetch_one(c)
            .await?;
    Ok(methods.split(',').any(|m| m == "TPV"))
}

async fn response(c: &mut AnyConnection, vault: &Vault, order: &Order) -> Result<Value> {
    let row: Info = sqlx::query_as(&format!("{INFO} WHERE order_code=$1"))
        .bind(&order.order_code)
        .fetch_one(&mut *c)
        .await?;
    let mut result = json!({"receipt":row});
    if row.status == "open" && usable(c, vault, order).await? {
        let cfg = Config::open(vault, &order.settings)?;
        result["checkout"] = checkout(
            &cfg,
            &order.ref_id,
            &order.order_code,
            &order.callback,
            &order.channel,
            order.cents,
        )?["checkout"]
            .take();
    }
    if row.purpose == "guest" && row.credited == 1 {
        let sealed:Option<String>=sqlx::query_scalar("SELECT v.secret FROM visitor v JOIN topup_order p ON p.guest=v.id AND p.org=v.org AND v.yr=p.yr
          JOIN club a ON a.org=v.org AND a.active=v.yr JOIN org_policy x ON x.org=v.org
          WHERE p.order_code=$1 AND v.blocked=0 AND (','||x.disabled||',') NOT LIKE '%,guest,%'")
            .bind(&order.order_code).fetch_optional(c).await?;
        if let Some(raw) = sealed {
            result["pass"] = json!(String::from_utf8(vault.open(&raw)?).map_err(fail)?);
        }
    }
    Ok(result)
}

async fn create(
    pool: &AnyPool,
    vault: &Vault,
    org: &str,
    actor: Option<&User>,
    a: &Action,
) -> Output {
    let (purpose, key, cents, channel, y) = match a {
        Action::Guest {
            key,
            cents,
            channel,
            yr,
            ..
        } => ("guest", key, *cents, channel, *yr),
        Action::Member {
            key,
            cents,
            channel,
            yr,
            ..
        } => ("member", key, *cents, channel, *yr),
        _ => return Err(denied()),
    };
    let requested = proof(key)?;
    let owner = actor.map(|u| u.uid.as_str()).unwrap_or("");
    let fingerprint = digest(&serde_json::to_string(&(org, owner, a)).map_err(fail)?);
    let mut tx = pool.begin().await?;
    lock(&mut tx, org).await?;
    let prior: Option<(String, String)> =
        sqlx::query_as("SELECT order_code,fingerprint FROM topup_order WHERE request_hash=$1")
            .bind(&requested)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some((code, saved)) = prior {
        ensure(
            saved == fingerprint,
            "Esta solicitud ya corresponde a otra compra. Recupera el pedido anterior.",
        )?;
        let order = opened(&mut tx, org, &code, key, actor).await?;
        return Ok(Json(response(&mut tx, vault, &order).await?));
    }
    let merchant = merchant(&mut tx, vault, org, y, purpose)
        .await?
        .ok_or(invalid(INACTIVE))?;
    let mut contact = String::new();
    let mut guest = None;
    let mut member = 0;
    let (points, bonus, meeting, terms) = match a {
        Action::Member {
            member: id,
            package,
            ..
        } => {
            member = *id;
            let info = wallet::online_quote(
                &mut tx,
                org,
                y,
                actor.ok_or_else(denied)?,
                member,
                cents,
                *package,
            )
            .await?;
            (
                info.points,
                info.bonus,
                info.event.clone(),
                ops::encode(&info)?,
            )
        }
        Action::Guest {
            pass,
            contact: mail,
            rate,
            ..
        } => {
            guest = visitors::online_quote(&mut tx, org, y, pass, cents, *rate).await?;
            if !mail.trim().is_empty() {
                require(guest.is_none())?;
                contact = vault.seal(email(mail)?.as_bytes())?;
            }
            (cents / 100 * rate, 0, String::new(), String::new())
        }
        _ => return Err(denied()),
    };
    let suffix: String = (&mut OsRng)
        .sample_iter(rand::distributions::Alphanumeric)
        .take(7)
        .map(char::from)
        .collect();
    let code = format!("{:04}{suffix}", OsRng.gen_range(0..10000));
    let callback = Uuid::new_v4().to_string();
    // Reject a client-chosen method or price inconsistent with the merchant before writing.
    checkout(&merchant.config, &code, &code, &callback, channel, cents)?;
    let n=sqlx::query("INSERT INTO topup_order(order_code,callback,org,yr,terminal,purpose,owner,member,guest,contact,request_hash,fingerprint,channel,cents,points,bonus,meeting,terms,created)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19) ON CONFLICT DO NOTHING")
        .bind(&code).bind(callback).bind(org).bind(y).bind(&merchant.id).bind(purpose)
        .bind(owner).bind(member).bind(guest).bind(contact).bind(requested).bind(fingerprint)
        .bind(channel).bind(cents).bind(points).bind(bonus).bind(meeting).bind(terms).bind(now())
        .execute(&mut *tx).await?.rows_affected();
    ensure(n == 1, BUSY)?;
    let order = opened(&mut tx, org, &code, key, actor).await?;
    let result = response(&mut tx, vault, &order).await?;
    audit(
        &mut tx,
        if owner.is_empty() { "guest" } else { owner },
        org,
        &format!("Recarga {code} · pendiente · {cents} céntimos"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub(crate) async fn handle(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Path(org): Path<String>,
    h: HeaderMap,
    Json(input): Json<Action>,
) -> Output {
    let (code, key, launch) = match &input {
        Action::Guest { .. } | Action::Member { .. } => {
            let actor = if matches!(&input, Action::Member { .. }) {
                Some(user(&pool, &h).await?)
            } else {
                None
            };
            // Limit issuance, never signed callbacks or read-only recovery of a receipt.
            let active: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM org_policy WHERE org=$1 AND paused=0")
                    .bind(&org)
                    .fetch_one(&pool)
                    .await?;
            require(active == 1)?;
            let who = actor.as_ref().map(|u| u.uid.as_str()).unwrap_or("guest");
            limit(
                &pool,
                &format!("topup:{org}:{who}"),
                if actor.is_some() { 60 } else { 300 },
            )
            .await?;
            return create(&pool, &vault, &org, actor.as_ref(), &input).await;
        }
        Action::Status { order, key } => (order, key, false),
        Action::Stripe { order, key } => (order, key, true),
    };
    ensure(
        code.len() == 11 && code.bytes().all(|v| v.is_ascii_alphanumeric()),
        INVALID,
    )?;
    let actor = if key.is_empty() {
        Some(user(&pool, &h).await?)
    } else {
        None
    };
    let order = {
        let mut c = pool.begin().await?;
        let order = opened(&mut c, &org, code, key, actor.as_ref()).await?;
        if !launch {
            return Ok(Json(response(&mut c, &vault, &order).await?));
        }
        ensure(
            order.adapter == live::STRIPE && usable(&mut c, &vault, &order).await?,
            INACTIVE,
        )?;
        if let Some(link) = stripe::existing(&mut c, &vault, code, true, true).await? {
            return Ok(Json(json!({"url":link})));
        }
        order
    };
    ensure(
        now() - order.created < 23 * 3600,
        "El pedido no admite otra sesión de pago.",
    )?;
    limit(&pool, &format!("topup-stripe:{code}"), 10).await?;
    let config = Config::open(&vault, &order.settings)?;
    require(config.adapter == order.adapter)?;
    // No database transaction spans the external request. The stored callback
    // UUID is the provider's idempotency key even after a timeout.
    let session = stripe::for_topup(&config, &order).await?;
    let mut tx = pool.begin().await?;
    lock(&mut tx, &org).await?;
    let current = opened(&mut tx, &org, code, key, actor.as_ref()).await?;
    ensure(usable(&mut tx, &vault, &current).await?, INACTIVE)?;
    let url = stripe::store_session(&mut tx, &vault, &current, &session).await?;
    tx.commit().await?;
    Ok(Json(json!({"url":url})))
}

#[derive(FromRow)]
struct Stored {
    guest: Option<String>,
    contact: String,
    terms: String,
    status: String,
    points: i64,
    bonus: i64,
    credited: i64,
}

// Only after the provider's signature, currency, amount, order and merchant
// have all been verified. Re-fetch under the same lock as cash sales.
pub(super) async fn settle(
    pool: &AnyPool,
    vault: &Vault,
    order: &Order,
    decision: Decision,
    event: Option<&str>,
) -> Result<&'static str> {
    if decision == Decision::Processing {
        return Ok("OK");
    }
    let cfg = Config::open(vault, &order.settings)?;
    require(
        cfg.live() && cfg.topups && cfg.adapter == order.adapter && cfg.stripe() == event.is_some(),
    )?;
    let mut tx = pool.begin().await?;
    let o = &order.org;
    let y = order.yr;
    let code = &order.order_code;
    let disabled: Option<String> = sqlx::query_scalar(
        "UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 AND paused=0 RETURNING disabled",
    )
    .bind(o)
    .fetch_optional(&mut *tx)
    .await?;
    let disabled = disabled.ok_or(Problem(StatusCode::SERVICE_UNAVAILABLE, "Cábila en pausa."))?;
    require(local(&mut tx).await?)?;
    let saved:Stored=sqlx::query_as("SELECT guest,contact,terms,status,points,bonus,credited FROM topup_order WHERE order_code=$1 AND callback=$2")
        .bind(code).bind(&order.callback).fetch_one(&mut *tx).await?;
    let paid = decision == Decision::Authorized;
    let outcome = if paid { "authorized" } else { "declined" };
    if let Some(id) = event {
        let n=sqlx::query("INSERT INTO topup_event(event_id,order_code,outcome,received) VALUES($1,$2,$3,$4) ON CONFLICT(event_id) DO NOTHING")
            .bind(id).bind(code).bind(outcome).bind(now()).execute(&mut *tx).await?.rows_affected();
        if n == 0 {
            return Ok("OK");
        }
    }
    if saved.status == outcome
        || matches!(saved.status.as_str(), "review" | "reviewed")
        || (!paid && matches!(saved.status.as_str(), "closed" | "expired"))
    {
        return Ok("OK");
    }
    let mut guest = saved.guest;
    let mut credited = saved.credited;
    let mut result = "review";
    let module = if order.purpose == "guest" {
        "guest"
    } else {
        "wallet"
    };
    if saved.status == "open" && !paid {
        result = "declined";
    } else if saved.status == "open"
        && paid
        && credited == 0
        && order.created + TTL > now()
        && club::active(&mut tx, o).await? == y
        && !disabled.split(',').any(|v| v == module)
    {
        let ok = if order.purpose == "guest" {
            let receiver = visitors::credit_online(
                &mut tx,
                o,
                y,
                vault,
                visitors::WebCredit {
                    guest: guest.clone(),
                    contact: &saved.contact,
                    cents: order.cents,
                    points: saved.points,
                    code,
                },
            )
            .await?;
            if receiver.is_some() {
                guest = receiver;
                true
            } else {
                false
            }
        } else {
            let terms: wallet::ReloadTerms = ops::decode(&saved.terms)?;
            require(terms.points == saved.points && terms.bonus == saved.bonus)?;
            wallet::credit_online(&mut tx, o, y, order.member, order.cents, terms, code).await?
        };
        if ok {
            credited = 1;
            result = "authorized";
        }
    }
    sqlx::query("UPDATE topup_order SET status=$2,decided=$3,guest=$4,credited=$5,contact='' WHERE order_code=$1")
      .bind(code).bind(result).bind(now()).bind(guest).bind(credited).execute(&mut *tx).await?;
    audit(
        &mut tx,
        "system",
        o,
        &format!(
            "Recarga {code} · {} · {outcome} · {result} · {} céntimos",
            order.channel, order.cents
        ),
    )
    .await?;
    tx.commit().await?;
    Ok("OK")
}

pub(in crate::auth::billing) async fn expire(pool: &AnyPool) -> Result<()> {
    let orgs: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT org FROM topup_order WHERE status='open' AND created<=$1 LIMIT 100",
    )
    .bind(now() - TTL)
    .fetch_all(pool)
    .await?;
    for o in orgs {
        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
            .bind(&o)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE topup_order SET status='expired',contact='',decided=$2 WHERE org=$1 AND status='open' AND created<=$3")
            .bind(o).bind(now()).bind(now()-TTL).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exercise the post-signature transaction in a private in-memory database.
    // These fixtures never provision a merchant or make a provider request.
    async fn pending() -> (AnyPool, Vault, Order, String) {
        let db = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        let vault = Vault::temporary();
        for statement in [
            "INSERT INTO demo_org VALUES('fiesta','Fiesta','#126653','bandera')",
            "INSERT INTO demo_season VALUES('fiesta',2027,'2026-09-01','2027-08-31','Efectivo')",
            "INSERT INTO club(org,active) VALUES('fiesta',2027)",
            "INSERT INTO org_policy(org) VALUES('fiesta')",
        ] {
            sqlx::query(statement).execute(&db).await.unwrap();
        }
        let key = "a".repeat(64);
        let cfg = vault
            .seal(
                serde_json::to_string(&json!({
                    "adapter":"redsys-live","topups":true,"key":"fixture-only",
                    "origin":"https://example.invalid","endpoint":"disabled"
                }))
                .unwrap()
                .as_bytes(),
            )
            .unwrap();
        sqlx::query("INSERT INTO payment_terminal(org,id,adapter,enabled,settings,created) VALUES('fiesta','disabled','redsys-live',0,$1,0)")
          .bind(cfg).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO topup_order(order_code,callback,org,yr,terminal,purpose,owner,request_hash,fingerprint,channel,cents,points,bonus,meeting,terms,created)
            VALUES('0001AAAAAAA','private','fiesta',2027,'disabled','guest','',$1,'request','redsys_live_card',2000,40,0,'','',$2)")
            .bind(proof(&key).unwrap()).bind(now()).execute(&db).await.unwrap();
        let o = sqlx::query_as::<_, Order>(ORDER)
            .fetch_one(&db)
            .await
            .unwrap();
        (db, vault, o, key)
    }

    #[tokio::test]
    async fn one_payment_one_guest_even_with_repeated_callbacks() {
        let (db, vault, o, key) = pending().await;
        settle(&db, &vault, &o, Decision::Processing, None)
            .await
            .unwrap();
        let count = || sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM visitor").fetch_one(&db);
        assert_eq!(count().await.unwrap(), 0);
        for _ in 0..2 {
            settle(&db, &vault, &o, Decision::Authorized, None)
                .await
                .unwrap();
        }
        assert_eq!(count().await.unwrap(), 1);
        let totals:(i64,i64,i64)=sqlx::query_as("SELECT v.balance, m.points, m.cents FROM visitor v JOIN visitor_move m ON m.guest=v.id")
            .fetch_one(&db).await.unwrap();
        assert_eq!(totals, (40, 40, 2000));
        let mut c = db.acquire().await.unwrap();
        assert!(
            opened(&mut c, "fiesta", &o.order_code, &"b".repeat(64), None)
                .await
                .is_err()
        );
        let access = opened(&mut c, "fiesta", &o.order_code, &key, None)
            .await
            .unwrap();
        let result = response(&mut c, &vault, &access).await.unwrap();
        assert!(result["pass"].as_str().unwrap().starts_with("G-"));
        assert_eq!(result["receipt"]["status"], "authorized");
        assert!(result.get("checkout").is_none());
    }

    #[tokio::test]
    async fn late_approval_never_mints_a_second_or_closed_balance() {
        let (db, vault, o, _) = pending().await;
        sqlx::query("UPDATE topup_order SET status='closed'")
            .execute(&db)
            .await
            .unwrap();
        settle(&db, &vault, &o, Decision::Authorized, None)
            .await
            .unwrap();
        let row: (String, i64, i64) = sqlx::query_as(
            "SELECT status,credited,(SELECT COUNT(*) FROM visitor_move) FROM topup_order",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(row, ("review".to_string(), 0, 0));
    }
}
