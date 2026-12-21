//! One-off, member-initiated SEPA payments. The provider owns the mandate.
//! The bank outcome and the club's decision to advance points are independent.
use super::*;

pub(crate) const CHANNEL: &str = "stripe_live_sepa";
const WAIT: &str = "El cargo SEPA ya está en Stripe. Espera la respuesta del proveedor.";

pub(super) async fn allowed(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    terminal: &str,
) -> Result<bool> {
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM sepa_access a JOIN payment_terminal t ON a.org=t.org AND a.terminal=t.id WHERE a.org=$1 AND a.yr=$2 AND a.terminal=$3 AND t.enabled=1 AND t.adapter='stripe-live'")
        .bind(org).bind(yr).bind(terminal).fetch_one(c).await?;
    Ok(n == 1)
}

impl Ledger<'_> {
    pub(in crate::auth::billing) async fn sepa_permissions(
        &mut self,
        vault: &Vault,
        version: &str,
        enable: bool,
    ) -> Result<String> {
        require(local(self.c).await?)?;
        let t = self.terminal(vault).await?.ok_or_else(denied)?;
        require(t.config.adapter == live::STRIPE && t.config.sepa && version == t.id)?;
        if enable {
            live::require_current(self.org, &t.config).await?;
            let methods: String =
                sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
                    .bind(self.org)
                    .bind(self.yr)
                    .fetch_one(&mut *self.c)
                    .await?;
            ensure(
                methods.split(',').any(|m| m == "Domiciliación"),
                "Activa Domiciliación en los métodos de la temporada.",
            )?;
            sqlx::query("INSERT INTO sepa_access(org,yr,terminal) VALUES($1,$2,$3) ON CONFLICT(org,yr) DO UPDATE SET terminal=excluded.terminal")
                .bind(self.org).bind(self.yr).bind(version).execute(&mut *self.c).await?;
        } else {
            sqlx::query("DELETE FROM sepa_access WHERE org=$1 AND yr=$2 AND terminal=$3")
                .bind(self.org)
                .bind(self.yr)
                .bind(version)
                .execute(&mut *self.c)
                .await?;
        }
        Ok(format!(
            "SEPA · Stripe · {} · {} · {version}",
            self.yr,
            if enable {
                "Activación"
            } else {
                "Desactivación"
            }
        ))
    }
}

pub(crate) async fn adult(c: &mut AnyConnection, org: &str, yr: i64, member: i64) -> Result<()> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1 AND minor=0",
    )
    .bind(org)
    .bind(yr)
    .bind(member)
    .fetch_one(c)
    .await?;
    require(count == 1)
}

async fn phase(l: &mut Ledger<'_>, r: &Receipt) -> Result<String> {
    sqlx::query_scalar("SELECT d.phase FROM payment_order p JOIN stripe_debit d ON d.order_code=p.order_code WHERE p.org=$1 AND p.yr=$2 AND p.ref=$3 AND p.channel=$4")
        .bind(l.org).bind(l.yr).bind(&r.reference).bind(CHANNEL).fetch_optional(&mut *l.c).await?.ok_or_else(denied)
}
pub(in crate::auth::billing) async fn require_paid(l: &mut Ledger<'_>, r: &Receipt) -> Result<()> {
    ensure(phase(l, r).await? == "paid", WAIT)
}
pub(in crate::auth::billing) async fn require_confirmable(
    l: &mut Ledger<'_>,
    r: &Receipt,
) -> Result<()> {
    let phase = phase(l, r).await?;
    ensure(
        phase == "paid" || (phase == "submitted" && r.rule == "sent"),
        WAIT,
    )
}

// Use only identifiers from verified webhooks. Never store an event payload.
pub(super) async fn session(
    pool: &AnyPool,
    t: &str,
    o: &Order,
    event: &str,
    intent: Option<&str>,
    decision: Decision,
    expired: bool,
) -> Result<&'static str> {
    let next = match decision {
        Decision::Authorized => "paid",
        Decision::Processing => "submitted",
        Decision::Declined if expired => "expired",
        Decision::Declined => "failed",
    };
    let hash = match intent {
        Some(id) if stripe::identifier(id, "pi_") => digest(&format!("{t}:{id}")),
        None if expired => String::new(),
        _ => return Err(denied()),
    };
    let mut tx = pool.begin().await?;
    lock(&mut tx, &o.org).await?;
    let buffered: Option<(String, i64)> = sqlx::query_as(
        "SELECT event_id,cents FROM stripe_debit_notice WHERE terminal=$1 AND intent_hash=$2",
    )
    .bind(t)
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((id, cents)) = buffered {
        // A bank return already exists. Never grant points in between events.
        let state = if cents == o.cents && next != "expired" {
            "disputed"
        } else {
            "review"
        };
        apply(&mut tx, o, &id, &hash, state).await?;
        sqlx::query("DELETE FROM stripe_debit_notice WHERE terminal=$1 AND intent_hash=$2")
            .bind(t)
            .bind(&hash)
            .execute(&mut *tx)
            .await?;
    }
    apply(&mut tx, o, event, &hash, next).await?;
    tx.commit().await?;
    Ok("OK")
}

pub(super) async fn dispute(
    pool: &AnyPool,
    t: &str,
    event: &str,
    d: &Value,
) -> Result<&'static str> {
    require(d["object"] == "dispute" && d["livemode"] == true)?;
    let Some(id) = d["payment_intent"].as_str() else {
        return Ok("OK");
    };
    if d["currency"] != "eur"
        || d["payment_method_details"]["type"]
            .as_str()
            .is_some_and(|s| s != "sepa_debit")
    {
        return Ok("OK");
    }
    require(stripe::identifier(id, "pi_"))?;
    let cents = d["amount"].as_i64().filter(|n| *n > 0).ok_or_else(denied)?;
    let hash = digest(&format!("{t}:{id}"));
    let org: String = sqlx::query_scalar(
        "SELECT org FROM payment_terminal WHERE id=$1 AND adapter='stripe-live'",
    )
    .bind(t)
    .fetch_one(pool)
    .await?;
    let mut tx = pool.begin().await?;
    lock(&mut tx, &org).await?;
    let o:Option<Order>=sqlx::query_as(&format!("{ORDER} AND p.terminal=$1 AND p.channel=$2 AND EXISTS(SELECT 1 FROM stripe_debit d WHERE d.order_code=p.order_code AND d.intent_hash=$3)"))
        .bind(t).bind(CHANNEL).bind(&hash).fetch_optional(&mut *tx).await?;
    if let Some(o) = o {
        let state = if o.cents == cents {
            "disputed"
        } else {
            "review"
        };
        apply(&mut tx, &o, event, &hash, state).await?;
    } else {
        // Buffer the endpoint-scoped hash only when a matching
        // Checkout session on this terminal has no intent attached.
        sqlx::query("INSERT INTO stripe_debit_notice(terminal,intent_hash,event_id,cents,received)
            SELECT $1,$2,$3,$4,$5 WHERE EXISTS(SELECT 1 FROM stripe_debit d JOIN payment_order p ON p.order_code=d.order_code
            JOIN receipt r ON p.org=r.org AND p.yr=r.yr AND p.ref=r.ref
            WHERE p.terminal=$1 AND d.phase='hosted' AND r.cents=$4) ON CONFLICT DO NOTHING")
            .bind(t).bind(hash).bind(event).bind(cents).bind(now()).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok("OK")
}

async fn lock(c: &mut AnyConnection, org: &str) -> Result<()> {
    let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 AND paused=0")
        .bind(org)
        .execute(&mut *c)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(Problem(StatusCode::SERVICE_UNAVAILABLE, "Cábila en pausa."));
    }
    require(local(c).await?)
}

fn transition<'a>(old: &str, incoming: &'a str) -> Option<&'a str> {
    if old == incoming
        || old == "review"
        || (old != "hosted" && incoming == "submitted")
        || (old == "disputed" && matches!(incoming, "paid" | "failed"))
    {
        return None;
    }
    Some(match (old, incoming) {
        ("hosted", _) | ("submitted", "paid" | "failed" | "disputed") | ("paid", "disputed") => {
            incoming
        }
        _ => "review",
    })
}

async fn apply(
    c: &mut AnyConnection,
    o: &Order,
    event: &str,
    hash: &str,
    incoming: &str,
) -> Result<()> {
    let (old, previous): (String, String) =
        sqlx::query_as("SELECT phase,intent_hash FROM stripe_debit WHERE order_code=$1")
            .bind(&o.order_code)
            .fetch_one(&mut *c)
            .await?;
    require(previous.is_empty() || hash.is_empty() || previous == hash)?;
    let n=sqlx::query("INSERT INTO stripe_event(event_id,order_code,outcome,received) VALUES($1,$2,$3,$4) ON CONFLICT(event_id) DO NOTHING")
        .bind(event).bind(&o.order_code).bind(incoming).bind(now()).execute(&mut *c).await?.rows_affected();
    if n == 0 {
        return Ok(());
    }
    let Some(mut next) = transition(&old, incoming) else {
        return Ok(());
    };
    let mut l = Ledger {
        c,
        org: &o.org,
        yr: o.yr,
    };
    let mut r = l.receipt(&o.ref_id).await?;
    require(r.provider == CHANNEL && r.method == "Domiciliación" && r.cents == o.cents)?;
    if club::active(l.c, l.org).await? != l.yr
        || matches!(r.status.as_str(), "cancelled" | "returned")
    {
        next = "review";
    }
    let status = match next {
        "submitted" => "open",
        "paid" => "authorized",
        "failed" | "disputed" | "expired" => "declined",
        _ => "review",
    };
    sqlx::query("UPDATE stripe_debit SET phase=$2,intent_hash=CASE WHEN intent_hash='' THEN $3 ELSE intent_hash END,updated=$4 WHERE order_code=$1")
        .bind(&o.order_code).bind(next).bind(hash).bind(now()).execute(&mut *l.c).await?;
    sqlx::query("UPDATE payment_order SET status=$2,decision_at=$3 WHERE order_code=$1")
        .bind(&o.order_code)
        .bind(status)
        .bind(if status == "open" { 0 } else { now() })
        .execute(&mut *l.c)
        .await?;
    let reason = match next {
        "submitted" => "Stripe · Domiciliación enviada al banco",
        "paid" => "Stripe · Domiciliación cobrada",
        "expired" => "Stripe · Autorización SEPA caducada",
        "failed" => "Stripe · Cargo SEPA fallido",
        "disputed" => "Stripe · Devolución bancaria SEPA",
        _ => "Stripe · Revisar el cargo SEPA con el proveedor",
    };
    match next {
        "submitted" if r.rule == "sent" => {
            l.confirm(&r, reason, &Uuid::new_v4().to_string(), "")
                .await?;
        }
        "submitted" => l.status(&r, "sent", reason, 0).await?,
        "paid" if r.status == "confirmed" => l.status(&r, "confirmed", reason, 0).await?,
        "paid" => l.bank_confirmation(&r, reason).await?,
        "failed" | "expired" | "disputed" => {
            // A failed or returned debit was submitted even when its
            // completion notification has not arrived yet.
            if next != "expired" && r.status == "pending" {
                l.status(&r, "sent", reason, 0).await?;
                r.status = "sent".into();
            }
            l.reject(&r, reason).await?;
        }
        _ => {}
    }
    audit(
        l.c,
        "system",
        &o.org,
        &format!("{reason} · {} · {} · {incoming}", o.ref_id, o.order_code),
    )
    .await?;
    Ok(())
}

// Only release abandoned reservations for which no link was issued. Once
// Checkout owns a session, wait for a signed outcome even after its expiry.
pub(in crate::auth::billing) async fn expire(pool: &AnyPool) -> Result<()> {
    sqlx::query("DELETE FROM stripe_debit_notice WHERE received<$1")
        .bind(now() - 90 * 86400)
        .execute(pool)
        .await?;
    let list:Vec<(String,i64,String)>=sqlx::query_as("SELECT p.org,p.yr,p.ref FROM payment_order p JOIN club c ON c.org=p.org AND c.active=p.yr
        JOIN org_policy a ON a.org=p.org AND a.paused=0 LEFT JOIN stripe_session s ON s.order_code=p.order_code
        WHERE p.channel=$1 AND p.status='open' AND p.created<=$2 AND s.order_code IS NULL LIMIT 100")
        .bind(CHANNEL).bind(now()-86400).fetch_all(pool).await?;
    for (org, yr, id) in list {
        let mut tx = pool.begin().await?;
        lock(&mut tx, &org).await?;
        if club::active(&mut tx, &org).await? != yr {
            continue;
        }
        let n=sqlx::query("UPDATE payment_order SET status='cancelled',decision_at=$4 WHERE org=$1 AND yr=$2 AND ref=$3 AND status='open' AND channel=$5
            AND NOT EXISTS(SELECT 1 FROM stripe_session s WHERE s.order_code=payment_order.order_code)")
            .bind(&org).bind(yr).bind(&id).bind(now()).bind(CHANNEL).execute(&mut *tx).await?.rows_affected();
        if n != 1 {
            continue;
        }
        let mut l = Ledger {
            c: &mut tx,
            org: &org,
            yr,
        };
        let r = l.receipt(&id).await?;
        if r.status != "pending" || r.provider != CHANNEL {
            continue;
        }
        l.reject(&r, "Reserva SEPA sin enlace caducada").await?;
        audit(
            &mut tx,
            "system",
            &org,
            &format!("Fin de reserva SEPA sin enlace · {id}"),
        )
        .await?;
        tx.commit().await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_or_contradictory_outcomes_never_issue_a_second_credit() {
        assert_eq!(transition("paid", "submitted"), None);
        assert_eq!(transition("submitted", "paid"), Some("paid"));
        assert_eq!(transition("disputed", "paid"), None);
        assert_eq!(transition("paid", "paid"), None);
        assert_eq!(transition("failed", "paid"), Some("review"));
        assert_eq!(transition("paid", "expired"), Some("review"));
        assert_eq!(transition("review", "paid"), None);
    }

    async fn fixture(rule: &str) -> (AnyPool, Order) {
        let db = crate::init("sqlite::memory:").await.unwrap();
        sqlx::query("UPDATE workspace_mode SET mode='local'")
            .execute(&db)
            .await
            .unwrap();
        let yr = crate::seed::current();
        sqlx::query("UPDATE demo_fee SET due=5000,paid=0,award=50,balance=0 WHERE org='lluna' AND yr=$1 AND household=1").bind(yr).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO payment_terminal(org,id,adapter,enabled,settings,created) VALUES('lluna','term','stripe-live',1,'',0)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO receipt(org,yr,ref,household,member,cents,method,provider,status,rule,created) VALUES('lluna',$1,'ref',1,1,5000,'Domiciliación',$2,'pending',$3,0)").bind(yr).bind(CHANNEL).bind(rule).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO demo_entry VALUES('lluna',$1,'k',1,0,0,0,'Domiciliación','','')")
            .bind(yr)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO payment_order(org,yr,ref,request_id,owner,terminal,channel,order_code,callback,created) VALUES('lluna',$1,'ref','k','member','term',$2,'1234abcdefgh','callback',0)").bind(yr).bind(CHANNEL).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO stripe_session VALUES('1234abcdefgh','cs_live_mock','',1)")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO stripe_debit(order_code,updated) VALUES('1234abcdefgh',0)")
            .execute(&db)
            .await
            .unwrap();
        let order = sqlx::query_as(ORDER).fetch_one(&db).await.unwrap();
        (db, order)
    }
    async fn fee(db: &AnyPool, o: &Order) -> (i64, i64) {
        sqlx::query_as("SELECT paid,balance FROM demo_fee WHERE org=$1 AND yr=$2 AND household=1")
            .bind(&o.org)
            .bind(o.yr)
            .fetch_one(db)
            .await
            .unwrap()
    }
    async fn returned(db: &AnyPool) {
        dispute(db,"term","evt_return",&json!({"object":"dispute","livemode":true,"payment_intent":"pi_1","currency":"eur","amount":5000})).await.unwrap();
    }
    #[tokio::test]
    async fn submitted_then_paid_once_and_returned() {
        for rule in ["bank", "sent", "delay"] {
            let (db, o) = fixture(rule).await;
            session(
                &db,
                "term",
                &o,
                "evt_1",
                Some("pi_1"),
                Decision::Processing,
                false,
            )
            .await
            .unwrap();
            assert_eq!(
                fee(&db, &o).await,
                if rule == "sent" { (5000, 50) } else { (0, 0) }
            );
            assert!(
                session(
                    &db,
                    "term",
                    &o,
                    "evt_wrong",
                    Some("pi_2"),
                    Decision::Authorized,
                    false
                )
                .await
                .is_err()
            );
            for event in ["evt_2", "evt_2", "evt_3"] {
                session(
                    &db,
                    "term",
                    &o,
                    event,
                    Some("pi_1"),
                    Decision::Authorized,
                    false,
                )
                .await
                .unwrap();
            }
            assert_eq!(
                fee(&db, &o).await,
                if rule == "delay" { (0, 0) } else { (5000, 50) }
            );
            returned(&db).await;
            returned(&db).await;
            assert_eq!(fee(&db, &o).await, (0, 0));
        }
    }
    #[tokio::test]
    async fn return_before_completion_prevents_even_early_points() {
        let (db, o) = fixture("sent").await;
        returned(&db).await;
        session(
            &db,
            "term",
            &o,
            "evt_2",
            Some("pi_1"),
            Decision::Processing,
            false,
        )
        .await
        .unwrap();
        session(
            &db,
            "term",
            &o,
            "evt_3",
            Some("pi_1"),
            Decision::Authorized,
            false,
        )
        .await
        .unwrap();
        assert_eq!(fee(&db, &o).await, (0, 0));
        let phase: String = sqlx::query_scalar("SELECT phase FROM stripe_debit")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(phase, "disputed");
    }
}
