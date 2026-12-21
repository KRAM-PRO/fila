//! Payment initiation and settlement are separate transactions. A redirect
//! initiates checkout. A browser return never settles one.
use super::*;
pub(crate) mod debit;
pub(crate) mod entries;
pub(crate) mod live;
pub(crate) mod sales;
pub(crate) mod stripe;
pub(crate) mod topups;
use rand::Rng;
use redsys::{Decision, Merchant, Method, Payment};

const ADAPTER: &str = "redsys-test";
const BAD: &str = "Revisa el comercio, terminal, clave de firma y origen HTTPS del TPV.";
const CHANGED: &str = "Ha cambiado el TPV de cuotas. Actualiza la pantalla y revisa el método.";
#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    #[serde(default = "default_adapter")]
    adapter: String,
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    webhook: String,
    #[serde(default)]
    fuc: String,
    #[serde(default)]
    terminal: String,
    key: String,
    origin: String,
    #[serde(default)]
    bizum: bool,
    #[serde(default)]
    topups: bool,
    #[serde(default)]
    sepa: bool,
    #[serde(default)]
    orders: bool,
    #[serde(default)]
    entries: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    readers: std::collections::BTreeMap<String, sales::reader::Reader>,
}
fn default_adapter() -> String {
    ADAPTER.into()
}
impl Config {
    fn live(&self) -> bool {
        matches!(self.adapter.as_str(), live::REDSYS | live::STRIPE)
    }
    fn stripe(&self) -> bool {
        matches!(self.adapter.as_str(), stripe::ADAPTER | live::STRIPE)
    }
    fn stripe_channel(&self) -> &'static str {
        if self.live() {
            stripe::LIVE_CHANNEL
        } else {
            stripe::CHANNEL
        }
    }
    fn redsys_target(&self) -> &'static str {
        if self.live() {
            redsys::LIVE
        } else {
            redsys::SANDBOX
        }
    }
    fn merchant<'a>(&'a self, notification: &'a str) -> Merchant<'a> {
        Merchant {
            fuc: &self.fuc,
            terminal: &self.terminal,
            key: &self.key,
            notification,
        }
    }
    fn notify(&self, id: &str) -> String {
        format!("{}/api/payments/redsys/{id}", self.origin)
    }
    fn validate(&self) -> Result<()> {
        let url = url::Url::parse(&self.origin).map_err(|_| invalid(BAD))?;
        ensure(
            url.origin().ascii_serialization() == self.origin
                && url.scheme() == "https"
                && (16..=128).contains(&self.key.len()),
            BAD,
        )?;
        if self.live() {
            ensure(
                Uuid::parse_str(&self.endpoint)
                    .is_ok_and(|v| v.get_version_num() == 4 && v.to_string() == self.endpoint)
                    && url.host_str().is_some_and(|host| {
                        host != "localhost" && host.contains('.') && !host.ends_with(".invalid")
                    }),
                BAD,
            )?;
        }
        ensure(!self.sepa || self.adapter == live::STRIPE, BAD)?;
        sales::reader::validate(self)?;
        if self.stripe() {
            return stripe::validate(self);
        }
        ensure(
            self.webhook.is_empty()
                && ((self.adapter == ADAPTER && self.endpoint.is_empty())
                    || (self.adapter == live::REDSYS && self.fuc != "999008881")),
            BAD,
        )?;
        self.merchant(&self.notify(&Uuid::new_v4().to_string()))
            .validate(&Payment {
                order: "123456789012",
                method: Method::Card,
                cents: 1,
            })
            .map_err(|_| invalid(BAD))
    }
    fn open(vault: &Vault, raw: &str) -> Result<Self> {
        serde_json::from_slice(&vault.open(raw)?).map_err(fail)
    }
    fn method(&self, channel: &str) -> Result<Method> {
        match (self.adapter.as_str(), channel) {
            (ADAPTER, "redsys_card") | (live::REDSYS, "redsys_live_card") => Ok(Method::Card),
            (ADAPTER, "redsys_bizum") | (live::REDSYS, "redsys_live_bizum") if self.bizum => {
                Ok(Method::Bizum)
            }
            _ => Err(invalid(CHANGED)),
        }
    }
}
pub(crate) struct Terminal {
    id: String,
    config: Config,
}

#[derive(FromRow)]
struct Order {
    purpose: String,
    org: String,
    yr: i64,
    owner: String,
    ref_id: String,
    order_code: String,
    channel: String,
    callback: String,
    settings: String,
    cents: i64,
    status: String,
    enabled: i64,
    adapter: String,
    created: i64,
    member: i64,
}
const ORDER:&str="SELECT 'fee' AS purpose,p.org,p.yr,p.owner,p.ref AS ref_id,p.order_code,p.channel,p.callback,t.settings,r.cents,p.status,t.enabled,t.adapter,p.created,r.member
    FROM payment_order p JOIN payment_terminal t ON t.org=p.org AND t.id=p.terminal
    JOIN receipt r ON p.org=r.org AND p.yr=r.yr AND p.ref=r.ref
    WHERE t.adapter IN ('redsys-test','stripe-test','redsys-live','stripe-live')";

fn checkout(
    config: &Config,
    reference: &str,
    order: &str,
    callback: &str,
    channel: &str,
    cents: i64,
) -> Result<Value> {
    if config.stripe() {
        if channel == debit::CHANNEL {
            require(config.sepa && config.adapter == live::STRIPE && order.len() == 12)?;
            ensure(
                (50..=1_000_000).contains(&cents),
                "El importe SEPA debe estar entre 0,50 € y 10.000 €.",
            )?;
        } else {
            ensure(
                channel == config.stripe_channel() && (50..=99_999_999).contains(&cents),
                "El importe de Stripe debe estar entre 0,50 € y 999.999,99 €.",
            )?;
        }
        return Ok(
            json!({"ok":true,"reference":reference,"pending":true,"grant":0,
            "checkout":{"order":order,"channel":channel,"cents":cents}}),
        );
    }
    let p = Payment {
        order,
        cents,
        method: config.method(channel)?,
    };
    let form = config
        .merchant(&config.notify(callback))
        .form(&p)
        .map_err(|_| invalid(BAD))?;
    Ok(
        json!({"ok":true,"reference":reference,"pending":true,"grant":0,
        "checkout":{"order":order,"channel":channel,"cents":cents,"action":config.redsys_target(),"fields":form}}),
    )
}
impl Ledger<'_> {
    pub(super) async fn configure_terminal(
        &mut self,
        vault: &Vault,
        config: Option<Config>,
    ) -> Result<String> {
        sqlx::query("UPDATE payment_terminal SET enabled=0 WHERE org=$1 AND enabled=1")
            .bind(self.org)
            .execute(&mut *self.c)
            .await?;
        if let Some(config) = config {
            config.validate()?;
            let production = config.live();
            require(production == local(self.c).await?)?;
            let (id, name) = if production {
                (
                    config.endpoint.clone(),
                    if config.stripe() { "Stripe" } else { "Redsys" },
                )
            } else if config.stripe() {
                let taken: i64 =
                    sqlx::query_scalar("SELECT COUNT(*) FROM payment_terminal WHERE id=$1")
                        .bind(&config.endpoint)
                        .fetch_one(&mut *self.c)
                        .await?;
                ensure(
                    taken == 0,
                    "Genera una nueva dirección de notificación para este terminal.",
                )?;
                (config.endpoint.clone(), "Stripe")
            } else {
                (Uuid::new_v4().to_string(), "Redsys")
            };
            let sealed = vault.seal(&serde_json::to_vec(&config).map_err(fail)?)?;
            sqlx::query("INSERT INTO payment_terminal(org,id,adapter,enabled,settings,created) VALUES($1,$2,$3,1,$4,$5)")
                .bind(self.org).bind(id).bind(config.adapter).bind(sealed).bind(now()).execute(&mut *self.c).await?;
            Ok(if production {
                format!("TPV real de cuotas · {name} · {}", config.endpoint)
            } else {
                format!("TPV de cuotas · {name} de pruebas configurado")
            })
        } else {
            Ok("TPV de cuotas · vuelta al simulador local".to_owned())
        }
    }
    async fn terminal(&mut self, vault: &Vault) -> Result<Option<Terminal>> {
        let record: Option<(String, String, String)> = sqlx::query_as(
            "SELECT id,adapter,settings FROM payment_terminal WHERE org=$1 AND enabled=1",
        )
        .bind(self.org)
        .fetch_optional(&mut *self.c)
        .await?;
        let Some((id, adapter, secret)) = record else {
            return Ok(None);
        };
        let config = Config::open(vault, &secret)?;
        ensure(adapter == config.adapter, CHANGED)?;
        Ok(Some(Terminal { id, config }))
    }
    pub(super) async fn checkouts(
        &mut self,
        response: &mut Value,
        rights: &team::Rights,
        vault: &Vault,
        uid: &str,
    ) -> Result<()> {
        let production = local(self.c).await?;
        response["production"] = json!(production);
        if production && rights.admin {
            response["merchant"] = live::preview(self.org).await;
        }
        if let Some(t) = self.terminal(vault).await? {
            require(t.config.live() == production)?;
            let mut details = json!({"adapter":t.config.adapter,"bizum":t.config.bizum});
            if production && t.config.sepa {
                let allowed = debit::allowed(self.c, self.org, self.yr, &t.id).await?;
                if rights.admin {
                    details["sepa_available"] = json!(true);
                    details["sepa_approved"] = json!(allowed);
                }
                details["sepa_active"] = json!(
                    allowed
                        && rights.debit
                        && rights.fee_tpv
                        && live::require_current(self.org, &t.config).await.is_ok()
                );
            }
            if rights.admin {
                if t.config.stripe() {
                    details["webhookUrl"] =
                        json!(format!("{}/api/payments/stripe/{}", t.config.origin, t.id));
                }
                if production {
                    details["topups"] = json!(t.config.topups);
                    details["orders"] = json!(t.config.orders);
                    details["version"] = json!(t.id);
                }
                details["terminal"] = json!(t.config.terminal);
                details["fuc"] = json!(t.config.fuc);
                details["origin"] = json!(t.config.origin);
            }
            response["terminal"] = details;
        }
        let mut rows: Vec<Summary>=sqlx::query_as("SELECT p.ref AS reference,p.order_code AS code,p.channel,p.status,p.created,r.member,r.cents,r.status AS receipt_status,
         COALESCE(d.phase,'') AS debit_phase,
         CASE WHEN p.owner=$3 AND t.enabled=1 AND p.status='open' AND r.status='pending' THEN p.request_id ELSE '' END AS resume
         FROM payment_order p JOIN receipt r ON p.org=r.org AND p.yr=r.yr AND p.ref=r.ref
         JOIN payment_terminal t ON t.org=p.org AND t.id=p.terminal
         LEFT JOIN stripe_debit d ON d.order_code=p.order_code
         WHERE p.org=$1 AND p.yr=$2 AND ($4=1 OR (p.owner=$3 AND ($5=1 OR r.member=$6))) ORDER BY p.created DESC,p.order_code")
         .bind(self.org).bind(self.yr).bind(uid).bind(i64::from(rights.admin)).bind(i64::from(rights.cash)).bind(if rights.wallet{rights.member}else{0}).fetch_all(&mut *self.c).await?;
        for row in &mut rows {
            if row.channel == debit::CHANNEL
                && (response["terminal"]["sepa_active"] != true
                    || rights.member != row.member
                    || !rights.wallet)
            {
                row.resume.clear();
            }
        }
        response["orders"] = json!(rows);
        Ok(())
    }
    pub(crate) async fn checkout_terminal(
        &mut self,
        method: &str,
        channel: Option<&str>,
        vault: &Vault,
    ) -> Result<Option<Terminal>> {
        if channel == Some(debit::CHANNEL) {
            require(method == "Domiciliación" && local(self.c).await?)?;
            let t = self.terminal(vault).await?.ok_or_else(denied)?;
            require(
                t.config.adapter == live::STRIPE
                    && t.config.sepa
                    && debit::allowed(self.c, self.org, self.yr, &t.id).await?,
            )?;
            live::require_current(self.org, &t.config).await?;
            return Ok(Some(t));
        }
        if method != "TPV" {
            ensure(channel.is_none(), CHANGED)?;
            return Ok(None);
        }
        let current = self.terminal(vault).await?;
        match (&current, channel) {
            (None, None) => {
                require(!local(self.c).await?)?;
            }
            (Some(t), Some(name)) => {
                require(t.config.live() == local(self.c).await?)?;
                live::require_current(self.org, &t.config).await?;
                if t.config.stripe() {
                    ensure(name == t.config.stripe_channel(), CHANGED)?;
                } else {
                    t.config.method(name)?;
                }
            }
            _ => return Err(invalid(CHANGED)),
        }
        Ok(current)
    }
    pub(crate) async fn start_checkout(
        &mut self,
        terminal: &Terminal,
        uid: &str,
        key: &str,
        reference: &str,
        channel: &str,
    ) -> Result<Value> {
        let r = self.receipt(reference).await?;
        ensure(
            r.status == "pending"
                && r.provider == channel
                && (if channel == debit::CHANNEL {
                    r.method == "Domiciliación" && terminal.config.sepa
                } else {
                    r.method == "TPV" && r.rule.starts_with("gateway")
                }),
            CHANGED,
        )?;
        let suffix: String = (&mut OsRng)
            .sample_iter(rand::distributions::Alphanumeric)
            .take(8)
            .map(char::from)
            .collect();
        let order = format!("{:04}{suffix}", OsRng.gen_range(0..10000));
        let callback = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO payment_order(org,yr,ref,request_id,owner,terminal,channel,order_code,callback,created)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(self.org).bind(self.yr).bind(reference).bind(key).bind(uid)
            .bind(&terminal.id).bind(channel).bind(&order).bind(&callback).bind(now()).execute(&mut *self.c).await?;
        checkout(
            &terminal.config,
            reference,
            &order,
            &callback,
            channel,
            r.cents,
        )
    }
    pub(crate) async fn resume_checkout(
        &mut self,
        vault: &Vault,
        uid: &str,
        key: &str,
    ) -> Result<Value> {
        let order: Order = sqlx::query_as(&format!(
            "{ORDER} AND p.org=$1 AND p.yr=$2 AND p.request_id=$3"
        ))
        .bind(self.org)
        .bind(self.yr)
        .bind(key)
        .fetch_one(&mut *self.c)
        .await?;
        let config = Config::open(vault, &order.settings)?;
        require(
            uid == order.owner
                && config.live() == local(self.c).await?
                && config.adapter == order.adapter,
        )?;
        if order.status != "open" || order.enabled == 0 {
            return Ok(json!({"ok":true,"reference":order.ref_id,"status":order.status}));
        }
        live::require_current(self.org, &config).await?;
        let methods: String =
            sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
                .bind(self.org)
                .bind(self.yr)
                .fetch_one(&mut *self.c)
                .await?;
        if order.channel == debit::CHANNEL {
            require(
                config.sepa
                    && methods.split(',').any(|m| m == "Domiciliación")
                    && debit::allowed(self.c, self.org, self.yr, &config.endpoint).await?,
            )?;
            if self.receipt(&order.ref_id).await?.status != "pending" {
                return Ok(json!({"ok":true,"reference":order.ref_id,"status":"submitted"}));
            }
        } else {
            require(methods.split(',').any(|m| m == "TPV"))?;
        }
        checkout(
            &config,
            &order.ref_id,
            &order.order_code,
            &order.callback,
            &order.channel,
            order.cents,
        )
    }
    pub(super) async fn cancel_checkout(&mut self, r: &Receipt) -> Result<()> {
        if r.provider == debit::CHANNEL {
            if matches!(r.status.as_str(), "confirmed" | "waiting") {
                debit::require_paid(self, r).await?;
            } else {
                let n=sqlx::query("UPDATE payment_order SET status='cancelled',decision_at=$4 WHERE org=$1 AND yr=$2 AND ref=$3 AND status='open' AND NOT EXISTS (SELECT 1 FROM stripe_session s WHERE s.order_code=payment_order.order_code)")
                    .bind(self.org).bind(self.yr).bind(&r.reference).bind(now()).execute(&mut *self.c).await?.rows_affected();
                ensure(
                    n == 1,
                    "El cargo SEPA ya está en Stripe. Espera la respuesta del proveedor.",
                )?;
            }
        }
        if r.rule.starts_with("gateway") {
            sqlx::query("UPDATE payment_order SET status='cancelled',decision_at=$4 WHERE org=$1 AND yr=$2 AND ref=$3 AND status='open'")
                .bind(self.org).bind(self.yr).bind(&r.reference).bind(now()).execute(&mut *self.c).await?;
        }
        Ok(())
    }
}
#[derive(FromRow, Serialize)]
struct Summary {
    reference: String,
    code: String,
    channel: String,
    status: String,
    created: i64,
    member: i64,
    cents: i64,
    debit_phase: String,
    receipt_status: String,
    resume: String,
}

/// Independent of any user session. Invalid notices do not obtain a write
/// lock. Verification always uses the terminal version attached at creation.
pub(crate) async fn notify(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Path(callback): Path<String>,
    axum::Form(form): axum::Form<redsys::Form>,
) -> Result<&'static str> {
    require(Uuid::parse_str(&callback).is_ok())?;
    let order: Order = match sqlx::query_as(&format!("{ORDER} AND p.callback=$1"))
        .bind(&callback)
        .fetch_optional(&pool)
        .await?
    {
        Some(order) => order,
        None => match sqlx::query_as(&format!("{} AND p.callback=$1", topups::ORDER))
            .bind(&callback)
            .fetch_optional(&pool)
            .await?
        {
            Some(order) => order,
            None => sqlx::query_as(&format!(
                "{} AND p.callback=$1 UNION ALL {} AND p.callback=$1",
                sales::ORDER,
                entries::ORDER
            ))
            .bind(&callback)
            .fetch_optional(&pool)
            .await?
            .ok_or_else(denied)?,
        },
    };
    let config = Config::open(&vault, &order.settings)?;
    require(config.adapter == order.adapter)?;
    let p = Payment {
        order: &order.order_code,
        cents: order.cents,
        method: config.method(&order.channel)?,
    };
    let decision = config
        .merchant(&config.notify(&callback))
        .check(&p, &form)
        .map_err(|_| denied())?;
    if order.purpose == "entry" {
        return entries::settle(&pool, &vault, &order, decision, None).await;
    }
    if order.purpose == "sale" {
        return sales::settle(&pool, &vault, &order, decision, None).await;
    }
    if order.purpose != "fee" {
        return topups::settle(&pool, &vault, &order, decision, None).await;
    }
    settle(&pool, &order, decision, None).await
}

async fn settle(
    pool: &AnyPool,
    order: &Order,
    decision: Decision,
    event: Option<&str>,
) -> Result<&'static str> {
    let callback = order.callback.as_str();
    let provider = if event.is_some() { "Stripe" } else { "Redsys" };
    let state = match decision {
        Decision::Processing => return Ok("OK"),
        Decision::Authorized => "authorized",
        Decision::Declined => "declined",
    };
    let mut tx = pool.begin().await?;
    // The same organization lock serializes receipts, admin actions and callbacks.
    let locked = sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 AND paused=0")
        .bind(&order.org)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if locked == 0 {
        return Err(Problem(StatusCode::SERVICE_UNAVAILABLE, "Cábila en pausa."));
    }
    let production = matches!(order.adapter.as_str(), live::REDSYS | live::STRIPE);
    require(local(&mut tx).await? == production)?;
    let provider = if production {
        format!("{provider} · producción")
    } else {
        format!("{provider} de pruebas")
    };
    if let Some(id) = event {
        let written=sqlx::query("INSERT INTO stripe_event(event_id,order_code,outcome,received) VALUES($1,$2,$3,$4) ON CONFLICT(event_id) DO NOTHING")
            .bind(id).bind(&order.order_code).bind(state).bind(now()).execute(&mut *tx).await?.rows_affected();
        if written == 0 {
            tx.rollback().await?;
            return Ok("OK");
        }
    }
    let current: String = sqlx::query_scalar("SELECT status FROM payment_order WHERE callback=$1")
        .bind(callback)
        .fetch_one(&mut *tx)
        .await?;
    if current == state || current == "review" || (current == "cancelled" && state == "declined") {
        tx.rollback().await?;
        return Ok("OK");
    }
    let mut l = Ledger {
        c: &mut tx,
        org: &order.org,
        yr: order.yr,
    };
    let r = l.receipt(&order.ref_id).await?;
    let live = current == "open"
        && r.status == "pending"
        && r.rule.starts_with("gateway")
        && club::active(l.c, l.org).await? == l.yr;
    let next = if live { state } else { "review" };
    sqlx::query("UPDATE payment_order SET status=$2,decision_at=$3 WHERE callback=$1")
        .bind(callback)
        .bind(next)
        .bind(now())
        .execute(&mut *l.c)
        .await?;
    let outcome = if !live {
        if decision == Decision::Authorized {
            "Autorización tardía · revisar con el proveedor"
        } else {
            "Denegación contradictoria · revisar con el proveedor"
        }
    } else if decision == Decision::Declined {
        l.reject(&r, &format!("{provider} · pago denegado o caducado"))
            .await?;
        "Denegado"
    } else if r.rule == "gateway_manual" {
        l.status(
            &r,
            "pending",
            "TPV autorizado · falta confirmación manual",
            0,
        )
        .await?;
        "Autorizado · en espera de confirmación manual"
    } else {
        l.confirm(
            &r,
            &format!("{provider} · notificación verificada"),
            &Uuid::new_v4().to_string(),
            "",
        )
        .await?;
        "Autorizado y aplicado"
    };
    audit(
        &mut tx,
        "system",
        &order.org,
        &format!(
            "{provider} · {} · {} · {outcome}",
            order.order_code, order.ref_id
        ),
    )
    .await?;
    tx.commit().await?;
    Ok("OK")
}
