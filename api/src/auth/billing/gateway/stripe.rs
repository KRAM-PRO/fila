//! Hosted card and SEPA payments. No client-supplied destination or amount.
use super::*;
use openssl::{hash::MessageDigest, memcmp, pkey::PKey, sign::Signer};
use std::time::Duration;

pub(super) const ADAPTER: &str = "stripe-test";
pub(super) const CHANNEL: &str = "stripe_card";
pub(super) const LIVE_CHANNEL: &str = "stripe_live_card";
fn prefix(production: bool) -> &'static str {
    if production { "cs_live_" } else { "cs_test_" }
}
const API: &str = "https://api.stripe.com/v1/checkout/sessions";
const EXPIRED: &str =
    "El enlace ha caducado. Consulta el estado del pedido antes de volver a pagar.";
const UNAVAILABLE: &str = "No se pudo obtener el enlace de Stripe. Reintenta con el mismo pedido o consulta con tesorería.";

pub(super) fn identifier(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|s| {
        !s.is_empty() && s.len() <= 200 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    })
}

pub(super) fn validate(c: &Config) -> Result<()> {
    ensure(
        (if c.live() {
            identifier(&c.key, "sk_live_") || identifier(&c.key, "rk_live_")
        } else {
            identifier(&c.key, "sk_test_") || identifier(&c.key, "rk_test_")
        }) && identifier(&c.webhook, "whsec_")
            && c.webhook.len() >= 16
            && Uuid::parse_str(&c.endpoint)
                .is_ok_and(|v| v.get_version_num() == 4 && v.to_string() == c.endpoint)
            && !c.bizum
            && c.fuc.is_empty()
            && c.terminal.is_empty(),
        "Revisa las claves y la dirección de notificación de Stripe.",
    )
}

fn request(c: &Config, order: &Order) -> Result<reqwest::RequestBuilder> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(fail)?;
    let (home, label) = match order.purpose.as_str() {
        "guest" => (
            format!("{}/invitado?cabila={}&retorno=1", c.origin, order.org),
            "Puntos de invitado · Filà",
        ),
        "member" => (format!("{}/", c.origin), "Recarga de puntos · Filà"),
        "entry" => (
            format!("{}/pedido?entrada=1", c.origin),
            "Entrada de evento · Filà",
        ),
        "sale" => (format!("{}/pedido", c.origin), "Pedido de barra · Filà"),
        _ => (format!("{}/", c.origin), "Cuota Filà"),
    };
    let sepa = order.channel == debit::CHANNEL;
    if sepa {
        require(
            c.sepa
                && c.adapter == live::STRIPE
                && order.purpose == "fee"
                && (50..=1_000_000).contains(&order.cents),
        )?;
    }
    let params = [
        ("mode", "payment"),
        (
            "payment_method_types[0]",
            if sepa { "sepa_debit" } else { "card" },
        ),
        ("client_reference_id", &order.order_code),
        ("line_items[0][price_data][currency]", "eur"),
        (
            "line_items[0][price_data][unit_amount]",
            &order.cents.to_string(),
        ),
        ("line_items[0][price_data][product_data][name]", label),
        ("line_items[0][quantity]", "1"),
        ("success_url", &home),
        ("cancel_url", &home),
    ];
    let mut fields = params.to_vec();
    if sepa {
        fields.push(("billing_address_collection", "required"));
    }
    let value;
    if order.purpose != "fee" {
        // Keep retry parameters stable and close the hosted page before the
        // reservation expires. Stripe allows 30 minutes to 24 hours.
        let expiry = order.created
            + if matches!(order.purpose.as_str(), "sale" | "entry") {
                sales::STRIPE_TTL - 120
            } else {
                24 * 3600 - 300
            };
        ensure(expiry >= now() + 31 * 60, EXPIRED)?;
        value = expiry.to_string();
        fields.push(("expires_at", &value));
    }
    Ok(client
        .post(API)
        .basic_auth(&c.key, Some(""))
        .header("Idempotency-Key", &order.callback)
        .form(&fields))
}

fn trusted(link: &str, id: &str, production: bool) -> bool {
    identifier(id, prefix(production))
        && link.len() <= 8192
        && link.starts_with("https://checkout.stripe.com/c/pay/")
        && url::Url::parse(link)
            .is_ok_and(|u| u.path() == format!("/c/pay/{id}") && u.as_str() == link)
}

#[derive(Deserialize)]
pub(super) struct Session {
    object: String,
    id: String,
    mode: String,
    livemode: bool,
    currency: String,
    amount_total: i64,
    client_reference_id: String,
    status: String,
    payment_status: String,
    expires_at: i64,
    url: Option<String>,
    #[serde(default)]
    payment_method_types: Vec<String>,
    payment_intent: Option<String>,
}
impl Session {
    fn matches(&self, o: &Order) -> bool {
        self.object == "checkout.session"
            && self.mode == "payment"
            && self.livemode == (o.adapter == live::STRIPE)
            && (if o.channel == debit::CHANNEL {
                o.purpose == "fee" && self.livemode && self.payment_method_types == ["sepa_debit"]
            } else {
                self.payment_method_types.is_empty() || self.payment_method_types == ["card"]
            })
            && self.currency == "eur"
            && self.amount_total == o.cents
            && self.client_reference_id == o.order_code
            && identifier(&self.id, prefix(self.livemode))
    }
    fn link(&self, o: &Order) -> Result<&str> {
        let link = self.url.as_deref().unwrap_or_default();
        ensure(
            self.matches(o)
                && self.status == "open"
                && self.payment_status == "unpaid"
                && self.expires_at > now()
                && (!matches!(o.purpose.as_str(), "sale" | "entry")
                    || self.expires_at <= o.created + sales::STRIPE_TTL - 120)
                && trusted(link, &self.id, self.livemode),
            UNAVAILABLE,
        )?;
        Ok(link)
    }
}

async fn permitted(
    c: &mut AnyConnection,
    actor: &User,
    org: &str,
    yr: i64,
    code: &str,
) -> Result<Order> {
    let rights = team::scope(c, actor, org).await?;
    require(rights.fee_tpv && club::active(c, org).await? == yr)?;
    let o:Order=sqlx::query_as(&format!("{ORDER} AND p.org=$1 AND p.yr=$2 AND p.order_code=$3 AND t.adapter IN ('stripe-test','stripe-live') AND r.status='pending' AND p.status='open' AND t.enabled=1"))
        .bind(org).bind(yr).bind(code).fetch_optional(&mut *c).await?.ok_or_else(denied)?;
    let production = local(c).await?;
    let sepa = o.channel == debit::CHANNEL;
    require(
        o.owner == actor.uid
            && if production {
                o.adapter == live::STRIPE && (o.channel == LIVE_CHANNEL || sepa)
            } else {
                o.adapter == ADAPTER && o.channel == CHANNEL
            },
    )?;
    if sepa {
        require(
            actor.terminal.is_empty() && rights.debit && rights.wallet && rights.member == o.member,
        )?;
        debit::adult(c, org, yr, o.member).await?;
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM payment_order p JOIN sepa_access a ON p.org=a.org AND p.yr=a.yr AND p.terminal=a.terminal WHERE p.order_code=$1")
            .bind(code).fetch_one(&mut *c).await?;
        require(n == 1)?;
    }
    if !rights.cash {
        require(rights.wallet && rights.member == o.member)?;
        let minor: i64 = sqlx::query_scalar("SELECT minor FROM demo_member WHERE org=$1 AND id=$2")
            .bind(org)
            .bind(o.member)
            .fetch_one(&mut *c)
            .await?;
        require(minor == 0)?;
    }
    let methods: String =
        sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
            .bind(org)
            .bind(yr)
            .fetch_one(&mut *c)
            .await?;
    require(
        methods
            .split(',')
            .any(|v| v == if sepa { "Domiciliación" } else { "TPV" }),
    )?;
    Ok(o)
}

pub(super) async fn existing(
    c: &mut AnyConnection,
    vault: &Vault,
    code: &str,
    production: bool,
    topup: bool,
) -> Result<Option<String>> {
    let row: Option<(String, String, i64)> = sqlx::query_as(if topup && code.len() == 9 {
        "SELECT session_id,sealed_url,expires FROM entry_stripe WHERE order_code=$1"
    } else if topup && code.len() == 10 {
        "SELECT session_id,sealed_url,expires FROM sale_stripe WHERE order_code=$1"
    } else if topup {
        "SELECT session_id,sealed_url,expires FROM topup_stripe WHERE order_code=$1"
    } else {
        "SELECT session_id,sealed_url,expires FROM stripe_session WHERE order_code=$1"
    })
    .bind(code)
    .fetch_optional(c)
    .await?;
    let Some((id, sealed, expiry)) = row else {
        return Ok(None);
    };
    ensure(expiry > now(), EXPIRED)?;
    let link = String::from_utf8(vault.open(&sealed)?).map_err(fail)?;
    ensure(trusted(&link, &id, production), UNAVAILABLE)?;
    Ok(Some(link))
}

pub(super) async fn store_session(
    c: &mut AnyConnection,
    vault: &Vault,
    order: &Order,
    s: &Session,
) -> Result<String> {
    let link = s.link(order)?;
    let topup = order.purpose != "fee";
    sqlx::query(if order.purpose=="entry" {"INSERT INTO entry_stripe(order_code,session_id,sealed_url,expires) VALUES($1,$2,$3,$4) ON CONFLICT(order_code) DO NOTHING"} else if order.purpose=="sale" {"INSERT INTO sale_stripe(order_code,session_id,sealed_url,expires) VALUES($1,$2,$3,$4) ON CONFLICT(order_code) DO NOTHING"} else if topup {"INSERT INTO topup_stripe(order_code,session_id,sealed_url,expires) VALUES($1,$2,$3,$4) ON CONFLICT(order_code) DO NOTHING"} else {"INSERT INTO stripe_session(order_code,session_id,sealed_url,expires) VALUES($1,$2,$3,$4) ON CONFLICT(order_code) DO NOTHING"})
        .bind(&order.order_code).bind(&s.id).bind(vault.seal(link.as_bytes())?).bind(s.expires_at).execute(&mut *c).await?;
    if order.channel == debit::CHANNEL {
        sqlx::query("INSERT INTO stripe_debit(order_code,updated) VALUES($1,$2) ON CONFLICT(order_code) DO NOTHING")
            .bind(&order.order_code).bind(now()).execute(&mut *c).await?;
    }
    let saved = existing(
        c,
        vault,
        &order.order_code,
        order.adapter == live::STRIPE,
        topup,
    )
    .await?
    .ok_or_else(|| invalid(UNAVAILABLE))?;
    ensure(saved == link, UNAVAILABLE)?;
    Ok(saved)
}

pub(crate) async fn launch(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Path((org, yr, code)): Path<(String, i64, String)>,
    h: HeaderMap,
) -> Output {
    process(pool, vault, (org, yr, code), h, send).await
}

pub(super) async fn for_entry(config: &Config, order: &Order) -> Result<Session> {
    require(
        config.entries
            && config.adapter == live::STRIPE
            && order.channel == LIVE_CHANNEL
            && order.purpose == "entry",
    )?;
    config.validate()?;
    send(request(config, order)?).await
}

pub(super) async fn for_sale(config: &Config, order: &Order) -> Result<Session> {
    require(
        config.orders
            && config.adapter == live::STRIPE
            && order.channel == LIVE_CHANNEL
            && order.purpose == "sale",
    )?;
    config.validate()?;
    send(request(config, order)?).await
}

pub(super) async fn for_topup(config: &Config, order: &Order) -> Result<Session> {
    require(
        config.topups
            && config.adapter == live::STRIPE
            && order.channel == LIVE_CHANNEL
            && order.purpose != "fee",
    )?;
    config.validate()?;
    send(request(config, order)?).await
}

async fn send(req: reqwest::RequestBuilder) -> Result<Session> {
    let response = req.send().await.map_err(|_| invalid(UNAVAILABLE))?;
    ensure(response.status().is_success(), UNAVAILABLE)?;
    response.json().await.map_err(|_| invalid(UNAVAILABLE))
}

async fn process<F: Future<Output = Result<Session>>>(
    pool: AnyPool,
    vault: Vault,
    (org, yr, code): (String, i64, String),
    h: HeaderMap,
    transport: impl FnOnce(reqwest::RequestBuilder) -> F,
) -> Output {
    let actor = user(&pool, &h).await?;
    let order = {
        let mut c = pool.acquire().await?;
        let o = permitted(&mut c, &actor, &org, yr, &code).await?;
        let config = Config::open(&vault, &o.settings)?;
        require(config.adapter == o.adapter)?;
        live::require_current(&org, &config).await?;
        if let Some(link) = existing(&mut c, &vault, &code, config.live(), false).await? {
            return Ok(Json(json!({"url":link})));
        }
        o
    };
    // Never attempt another POST after the provider's idempotency window.
    ensure(now() - order.created < 23 * 3600, EXPIRED)?;
    limit(&pool, &format!("stripe:{}:{}", actor.uid, org), 20).await?;
    let config = Config::open(&vault, &order.settings)?;
    require(config.stripe() && config.adapter == order.adapter)?;
    config.validate()?;
    // No DB connection or lock is held during the provider call.
    let session = transport(request(&config, &order)?).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    let order = permitted(&mut tx, &actor, &org, yr, &code).await?;
    let link = store_session(&mut tx, &vault, &order, &session).await?;
    tx.commit().await?;
    Ok(Json(json!({"url":link})))
}

fn verify(secret: &str, signature: &str, body: &[u8]) -> Result<()> {
    let mut fields = signature
        .split(',')
        .filter_map(|s| s.trim().split_once('='));
    let mut times = fields.clone().filter(|(k, _)| *k == "t");
    let (_, t) = times.next().ok_or_else(denied)?;
    let stamp = t.parse::<i64>().map_err(|_| denied())?;
    require(times.next().is_none() && stamp.abs_diff(now()) <= 300)?;
    let key = PKey::hmac(secret.as_bytes()).map_err(fail)?;
    let mut mac = Signer::new(MessageDigest::sha256(), &key).map_err(fail)?;
    mac.update(t.as_bytes()).map_err(fail)?;
    mac.update(b".").map_err(fail)?;
    mac.update(body).map_err(fail)?;
    let bytes = mac.sign_to_vec().map_err(fail)?;
    let expected: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    require(fields.any(|(k, v)| {
        k == "v1" && v.len() == expected.len() && memcmp::eq(v.as_bytes(), expected.as_bytes())
    }))
}

pub(crate) async fn notify(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Path(id): Path<String>,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Result<&'static str> {
    require(Uuid::parse_str(&id).is_ok())?;
    let signature = h
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(denied)?;
    let raw: String = sqlx::query_scalar(
        "SELECT settings FROM payment_terminal WHERE id=$1 AND adapter IN ('stripe-test','stripe-live')",
    )
    .bind(&id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(denied)?;
    let config = Config::open(&vault, &raw)?;
    verify(&config.webhook, signature, &body)?;
    let event: Value = serde_json::from_slice(&body).map_err(|_| denied())?;
    let eid = event["id"].as_str().ok_or_else(denied)?;
    require(
        identifier(eid, "evt_") && event["livemode"] == config.live() && event["object"] == "event",
    )?;
    let kind = event["type"].as_str().ok_or_else(denied)?;
    if kind == "charge.dispute.created" && config.sepa && config.adapter == live::STRIPE {
        return debit::dispute(&pool, &id, eid, &event["data"]["object"]).await;
    }
    if matches!(kind, "payment_intent.succeeded" | "payment_intent.canceled") {
        if config.adapter != live::STRIPE || config.readers.is_empty() {
            return Ok("OK");
        }
        return sales::reader::notify(&pool, &vault, &id, eid, kind, &event["data"]["object"])
            .await;
    }
    if !matches!(
        kind,
        "checkout.session.completed"
            | "checkout.session.async_payment_succeeded"
            | "checkout.session.async_payment_failed"
            | "checkout.session.expired"
    ) {
        return Ok("OK");
    }
    let s: Session =
        serde_json::from_value(event["data"]["object"].clone()).map_err(|_| denied())?;
    // Separate namespaces. Bind the reference to this exact hosted session.
    let (select, sessions) = match s.client_reference_id.len() {
        9 => (entries::ORDER, "entry_stripe"),
        10 => (sales::ORDER, "sale_stripe"),
        11 => (topups::ORDER, "topup_stripe"),
        12 => (ORDER, "stripe_session"),
        _ => return Err(denied()),
    };
    let channel = if s.payment_method_types == ["sepa_debit"] {
        require(
            config.sepa && config.adapter == live::STRIPE && s.client_reference_id.len() == 12,
        )?;
        debit::CHANNEL
    } else {
        config.stripe_channel()
    };
    let order:Order=sqlx::query_as(&format!("{select} AND p.terminal=$1 AND p.order_code=$2 AND p.channel=$4 AND EXISTS (SELECT 1 FROM {sessions} s WHERE s.order_code=p.order_code AND s.session_id=$3)"))
        .bind(&id).bind(&s.client_reference_id).bind(&s.id).bind(channel).fetch_optional(&pool).await?.ok_or_else(denied)?;
    require(config.stripe() && config.adapter == order.adapter && s.matches(&order))?;
    let decision = match (kind, s.status.as_str(), s.payment_status.as_str()) {
        (
            "checkout.session.completed" | "checkout.session.async_payment_succeeded",
            "complete",
            "paid",
        ) => Decision::Authorized,
        ("checkout.session.completed", "complete", "unpaid") => Decision::Processing,
        ("checkout.session.async_payment_failed", "complete", "unpaid")
        | ("checkout.session.expired", "expired", "unpaid") => Decision::Declined,
        _ => return Err(denied()),
    };
    if order.channel == debit::CHANNEL {
        return debit::session(
            &pool,
            &id,
            &order,
            eid,
            s.payment_intent.as_deref(),
            decision,
            kind == "checkout.session.expired",
        )
        .await;
    }
    if order.purpose == "entry" {
        return entries::settle(&pool, &vault, &order, decision, Some(eid)).await;
    }
    if order.purpose == "sale" {
        return sales::settle(&pool, &vault, &order, decision, Some(eid)).await;
    }
    if order.purpose != "fee" {
        return topups::settle(&pool, &vault, &order, decision, Some(eid)).await;
    }
    settle(&pool, &order, decision, Some(eid)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[tokio::test]
    async fn checkout_request_and_encrypted_resume_without_a_network_connection() {
        let pool = crate::init("sqlite::memory:").await.unwrap();
        sqlx::query("INSERT INTO account(uid,email,name,password_hash,created) VALUES('buyer','test@example.invalid','Demo','',0)").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO access_session(digest,sid,uid,device,created,seen) VALUES ($1,'sid','buyer','test',$2,$2)").bind(digest("cookie")).bind(now()).execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO membership(org,uid,roles,member_id) VALUES('lluna','buyer','socio',1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let yr = crate::seed::current();
        let vault = Vault::temporary();
        let c=serde_json::from_value(json!({"adapter":ADAPTER,"origin":"https://demo.example.invalid","key":"rk_test_fictitious000","webhook":"whsec_fictitious000","endpoint":Uuid::new_v4().to_string()})).unwrap();
        Ledger {
            c: &mut pool.acquire().await.unwrap(),
            org: "lluna",
            yr,
        }
        .configure_terminal(&vault, Some(c))
        .await
        .unwrap();
        let mut h = HeaderMap::new();
        h.insert("cookie", "fila_session=cookie".parse().unwrap());
        let action = crate::write::Action::Payment {
            key: Uuid::new_v4().to_string(),
            method: "TPV".into(),
            member: 1,
            till: None,
            cents: 10000,
            channel: Some(CHANNEL.into()),
        };
        let Json(data) = crate::write::change(
            State(pool.clone()),
            Path(("lluna".into(), yr)),
            h.clone(),
            Extension(vault.clone()),
            Json(action),
        )
        .await
        .unwrap();
        let code = data["checkout"]["order"].as_str().unwrap();
        let path = ("lluna".to_string(), yr, code.to_string());
        let callback: String = sqlx::query_scalar("SELECT callback FROM payment_order")
            .fetch_one(&pool)
            .await
            .unwrap();
        let public = "https://checkout.stripe.com/c/pay/cs_test_sample#test";
        let mock = |req: reqwest::RequestBuilder| async move {
            let r = req.build().unwrap();
            assert_eq!(r.url().as_str(), API);
            assert_eq!(r.headers()["Idempotency-Key"], callback);
            assert!(
                r.headers()["Authorization"]
                    .to_str()
                    .unwrap()
                    .starts_with("Basic ")
            );
            let fields: BTreeMap<_, _> =
                url::form_urlencoded::parse(r.body().unwrap().as_bytes().unwrap()).collect();
            assert_eq!(fields["client_reference_id"], code);
            assert_eq!(fields["line_items[0][price_data][unit_amount]"], "10000");
            assert_eq!(fields["line_items[0][price_data][currency]"], "eur");
            assert_eq!(fields["success_url"], "https://demo.example.invalid/");
            assert_eq!(fields.len(), 9);
            Ok(serde_json::from_value(json!({"object":"checkout.session","id":"cs_test_sample","url":public,"client_reference_id":code,"amount_total":10000,"currency":"eur","mode":"payment","livemode":false,"status":"open","payment_status":"unpaid","expires_at":now()+3600})).unwrap())
        };
        let Json(first) = process(pool.clone(), vault.clone(), path.clone(), h.clone(), mock)
            .await
            .unwrap();
        assert_eq!(first["url"], public);
        let raw: String = sqlx::query_scalar("SELECT sealed_url FROM stripe_session")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!raw.contains("checkout.stripe"));
        let never = |_| async { panic!("Repeated provider request") };
        let Json(second) = process(pool.clone(), vault.clone(), path.clone(), h.clone(), never)
            .await
            .unwrap();
        assert_eq!(first, second);
        sqlx::query("UPDATE stripe_session SET expires=0")
            .execute(&pool)
            .await
            .unwrap();
        assert!(process(pool, vault, path, h, never).await.is_err());
    }
    #[test]
    fn only_a_hosted_test_session_bound_to_its_id() {
        let id = "cs_test_ok";
        for bad in [
            "https://checkout.stripe.com.ejemplo.es/c/pay/cs_test_ok",
            "http://checkout.stripe.com/c/pay/cs_test_ok",
            "https://checkout.stripe.com/c/pay/cs_live_ok",
            "https://checkout.stripe.com/c/pay/cs_test_otro",
            "https://checkout.stripe.com/c/pay/cs_test_ok/../cs_test_ok",
        ] {
            assert!(!trusted(bad, id, false));
        }
    }
}
