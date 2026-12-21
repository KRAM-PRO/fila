//! Stripe Terminal, server-driven. This path shares the reservation and
//! settlement ledger with online orders, but never offers hosted checkout.
use super::*;
use std::time::Duration;

pub(super) const TTL: i64 = 15 * 60;
const ROOT: &str = "https://api.stripe.com/v1";
const RETRY: &str =
    "Stripe no ha confirmado la operación. Consulta este pedido antes de volver a cobrar.";
const OCCUPIED: &str = "El datáfono está ocupado. Espera y consulta el mismo pedido.";
const LOCK: i64 = 75;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(in crate::auth::billing::gateway) struct Reader {
    pub(super) id: String,
    pub(super) label: String,
}

pub(in crate::auth::billing::gateway) fn validate(c: &Config) -> Result<()> {
    if c.readers.is_empty() {
        return Ok(());
    }
    let mut ids = std::collections::BTreeSet::new();
    ensure(
        c.adapter == live::STRIPE
            && c.orders
            && c.readers.len() <= 32
            && c.readers.iter().all(|(site, r)| {
                !site.is_empty()
                    && site.len() <= 100
                    && !site.chars().any(char::is_control)
                    && stripe::identifier(&r.id, "tmr_")
                    && ids.insert(&r.id)
                    && (2..=64).contains(&r.label.trim().chars().count())
                    && !r.label.chars().any(char::is_control)
            }),
        "Revisa los datáfonos del comercio Stripe.",
    )
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Operation {
    Send,
    Sync,
    Cancel,
}

struct OperationData {
    order: Order,
    config: Config,
    reader: String,
    intent: String,
    lease: i64,
}

fn request(
    client: &reqwest::Client,
    cfg: &Config,
    path: &str,
    key: Option<String>,
) -> reqwest::RequestBuilder {
    let url = format!("{ROOT}/{path}");
    let builder = match key {
        Some(id) => client.post(url).header("Idempotency-Key", id),
        None => client.get(url),
    };
    builder.basic_auth(&cfg.key, Some(""))
}

async fn stripe_call(builder: reqwest::RequestBuilder) -> Result<Value> {
    let mut res = builder.send().await.map_err(|_| invalid(RETRY))?;
    ensure(res.status().is_success(), RETRY)?;
    let mut raw = Vec::new();
    while let Some(bytes) = res.chunk().await.map_err(|_| invalid(RETRY))? {
        ensure(raw.len() + bytes.len() <= 128 * 1024, RETRY)?;
        raw.extend_from_slice(&bytes);
    }
    serde_json::from_slice(&raw).map_err(|_| invalid(RETRY))
}

fn create(client: &reqwest::Client, d: &OperationData) -> reqwest::RequestBuilder {
    let order = &d.order;
    request(
        client,
        &d.config,
        "payment_intents",
        Some(format!("fila-intent-{}", order.callback)),
    )
    .form(&[
        ("amount", order.cents.to_string()),
        ("currency", "eur".into()),
        ("payment_method_types[0]", "card_present".into()),
        ("capture_method", "automatic".into()),
        ("metadata[fila_order]", order.order_code.clone()),
        ("metadata[fila_callback]", order.callback.clone()),
    ])
}

fn intent_matches(input: &Value, o: &Order) -> bool {
    o.purpose == "sale"
        && o.adapter == live::STRIPE
        && o.channel == stripe::LIVE_CHANNEL
        && input["object"] == "payment_intent"
        && input["livemode"] == true
        && input["id"]
            .as_str()
            .is_some_and(|id| stripe::identifier(id, "pi_"))
        && input["currency"] == "eur"
        && input["amount"] == o.cents
        && input["capture_method"] == "automatic"
        && input["payment_method_types"] == json!(["card_present"])
        && input["metadata"]["fila_order"] == o.order_code
        && input["metadata"]["fila_callback"] == o.callback
}

fn decision(input: &Value, o: &Order) -> Result<Decision> {
    require(intent_matches(input, o))?;
    match input["status"].as_str() {
        Some("succeeded") if input["amount_received"] == o.cents => Ok(Decision::Authorized),
        Some("canceled") if input["amount_received"] == 0 => Ok(Decision::Declined),
        Some(
            "processing" | "requires_confirmation" | "requires_action" | "requires_payment_method",
        ) => Ok(Decision::Processing),
        _ => Err(denied()),
    }
}

// The parent has verified the raw webhook signature, mode and endpoint.
// Ignore unrelated Stripe products on a shared merchant account.
pub(in crate::auth::billing::gateway) async fn notify(
    pool: &AnyPool,
    v: &Vault,
    endpoint: &str,
    eid: &str,
    kind: &str,
    obj: &Value,
) -> Result<&'static str> {
    let Some(pi) = obj["id"].as_str() else {
        return Err(denied());
    };
    let Some(order)=sqlx::query_as::<_,Order>(&format!("{ORDER} AND p.terminal=$1 AND EXISTS (SELECT 1 FROM sale_reader r WHERE r.order_code=p.order_code AND r.intent_id=$2)"))
        .bind(endpoint).bind(pi).fetch_optional(pool).await? else{return Ok("OK")};
    let result = decision(obj, &order)?;
    require(matches!(
        (kind, result),
        ("payment_intent.succeeded", Decision::Authorized)
            | ("payment_intent.canceled", Decision::Declined)
    ))?;
    settle(pool, v, &order, result, Some(eid)).await
}

async fn guard(c: &mut AnyConnection, o: &str) -> Result<()> {
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(o)
        .execute(c)
        .await?;
    Ok(())
}

async fn begin(
    pool: &AnyPool,
    v: &Vault,
    u: &User,
    code: &str,
    op: Operation,
) -> Result<OperationData> {
    let org: String = sqlx::query_scalar("SELECT org FROM sale_order WHERE order_code=$1")
        .bind(code)
        .fetch_optional(pool)
        .await?
        .ok_or_else(denied)?;
    let mut c = pool.begin().await?;
    guard(&mut c, &org).await?;
    let r = team::scope(&mut c, u, &org).await?;
    let row = stored(&mut c, code).await?;
    require(
        row.org == org && !row.reader.is_empty() && row.status == "open" && local(&mut c).await?,
    )?;
    let draft = row.draft()?;
    require(
        !draft.mobile
            && draft.operator == row.owner
            && ((row.owner == u.uid
                && r.bar
                && r.at("camarero", &draft.site, Some(&draft.meeting)))
                || (op != Operation::Send && r.admin)),
    )?;
    if op == Operation::Send {
        ensure(
            row.expires > now() + 45 && row.available(&mut c, v, &draft).await?,
            BLOCKED,
        )?;
    }
    let order = order(&mut c, code).await?;
    let config = Config::open(v, &order.settings)?;
    require(
        order.channel == stripe::LIVE_CHANNEL
            && config.orders
            && config.adapter == live::STRIPE
            && config.endpoint == row.terminal
            && order.cents == draft.cents
            && order.ref_id == draft.key,
    )?;
    let expected = config.readers.get(&draft.site).ok_or_else(denied)?;
    let lease = now() + LOCK;
    let (reader,intent):(String,String)=sqlx::query_as(
        "UPDATE sale_reader SET busy_until=$2 WHERE order_code=$1 AND active=1 AND busy_until<=$3 RETURNING reader_id,intent_id")
        .bind(code).bind(lease).bind(now()).fetch_optional(&mut *c).await?.ok_or(invalid(OCCUPIED))?;
    require(
        reader == expected.id
            && stripe::identifier(&reader, "tmr_")
            && (intent.is_empty() || stripe::identifier(&intent, "pi_")),
    )?;
    let label = match op {
        Operation::Send => "Envío",
        Operation::Sync => "Consulta",
        Operation::Cancel => "Cancelación solicitada",
    };
    audit(
        &mut c,
        &u.uid,
        &org,
        &format!("Datáfono · {label} · {code}"),
    )
    .await?;
    c.commit().await?;
    Ok(OperationData {
        order,
        config,
        reader,
        intent,
        lease,
    })
}

async fn prepare(pool: &AnyPool, v: &Vault, d: &OperationData, u: &User, pi: &str) -> Result<i64> {
    let mut c = pool.begin().await?;
    guard(&mut c, &d.order.org).await?;
    let row = stored(&mut c, &d.order.order_code).await?;
    ensure(row.status == "open" && row.expires > now() + 20, BLOCKED)?;
    let draft = row.draft()?;
    let r = team::scope(&mut c, u, &row.org).await?;
    require(row.owner == u.uid && r.bar && r.at("camarero", &draft.site, Some(&draft.meeting)))?;
    ensure(row.available(&mut c, v, &draft).await?, BLOCKED)?;
    // No action can be sent to a reader until the association is durable.
    let attempt:i64=sqlx::query_scalar("UPDATE sale_reader SET intent_id=$2,attempts=attempts+1
        WHERE order_code=$1 AND (intent_id='' OR intent_id=$2) AND active=1 AND busy_until=$3 AND busy_until>$4
        RETURNING attempts").bind(&row.order_code).bind(pi).bind(d.lease).bind(now()+12)
        .fetch_optional(&mut *c).await?.ok_or(invalid(OCCUPIED))?;
    c.commit().await?;
    Ok(attempt)
}

async fn release_without_intent(pool: &AnyPool, d: &OperationData, u: &User) -> Result<()> {
    let mut c = pool.begin().await?;
    let row = locked(&mut c, &d.order.org, &d.order.order_code).await?;
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM sale_reader WHERE order_code=$1 AND active=1 AND intent_id='' AND busy_until=$2 AND busy_until>$3")
        .bind(&row.order_code).bind(d.lease).bind(now()).fetch_one(&mut *c).await?;
    ensure(row.status == "open" && n == 1, BLOCKED)?;
    release(&mut c, &row.org, row.yr, &row.draft()?).await?;
    row.save(&mut c, "closed", 0, "").await?;
    audit(
        &mut c,
        &u.uid,
        &row.org,
        &format!(
            "Datáfono · Reserva cancelada antes del envío · {}",
            row.order_code
        ),
    )
    .await?;
    c.commit().await?;
    Ok(())
}

fn in_progress(device: &Value, reader: &str, pi: &str) -> Result<bool> {
    require(
        device["object"] == "terminal.reader"
            && device["id"] == reader
            && device["livemode"] == true,
    )?;
    let action = &device["action"];
    if action["status"] == "in_progress" {
        ensure(
            !pi.is_empty()
                && action["type"] == "process_payment_intent"
                && action["process_payment_intent"]["payment_intent"] == pi,
            OCCUPIED,
        )?;
        return Ok(true);
    }
    ensure(
        action.is_null() || matches!(action["status"].as_str(), Some("succeeded" | "failed")),
        RETRY,
    )?;
    Ok(false)
}

async fn reconcile(pool: &AnyPool, v: &Vault, d: &OperationData, obj: &Value) -> Result<bool> {
    require(!d.intent.is_empty() && obj["id"] == d.intent)?;
    let result = decision(obj, &d.order)?;
    if result == Decision::Processing {
        return Ok(false);
    }
    let event = format!(
        "sync:{}:{}",
        d.intent,
        if result == Decision::Authorized {
            "paid"
        } else {
            "cancel"
        }
    );
    settle(pool, v, &d.order, result, Some(&event)).await?;
    Ok(true)
}

async fn run(
    pool: &AnyPool,
    v: &Vault,
    u: &User,
    d: &OperationData,
    op: Operation,
) -> Result<&'static str> {
    if d.intent.is_empty() && op != Operation::Send {
        if op == Operation::Cancel {
            release_without_intent(pool, d, u).await?;
            return Ok("done");
        }
        return Ok("new");
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(fail)?;
    let source = if !d.intent.is_empty() {
        let obj = stripe_call(request(
            &client,
            &d.config,
            &format!("payment_intents/{}", d.intent),
            None,
        ))
        .await?;
        if reconcile(pool, v, d, &obj).await? {
            return Ok("done");
        }
        if obj["status"] != "requires_payment_method" {
            return Ok("processing");
        }
        Some(obj)
    } else {
        None
    };
    let device = stripe_call(request(
        &client,
        &d.config,
        &format!("terminal/readers/{}", d.reader),
        None,
    ))
    .await?;
    if in_progress(&device, &d.reader, &d.intent)? {
        return Ok(if op == Operation::Cancel {
            "cancel_on_reader"
        } else {
            "waiting"
        });
    }
    if op == Operation::Sync {
        return Ok("ready");
    }
    if op == Operation::Cancel {
        // Never cancel an arbitrary current action on the physical reader.
        // Cancel only the exact payment intent after the prompt has stopped.
        let obj = stripe_call(
            request(
                &client,
                &d.config,
                &format!("payment_intents/{}/cancel", d.intent),
                Some(format!("fila-stop-{}", d.order.callback)),
            )
            .form(&[] as &[(&str, &str)]),
        )
        .await?;
        ensure(reconcile(pool, v, d, &obj).await?, RETRY)?;
        return Ok("done");
    }
    ensure(
        device["status"] == "online",
        "El datáfono está desconectado. Revisa la red del lector.",
    )?;
    let intent = match source {
        Some(obj) => obj,
        None => stripe_call(create(&client, d)).await?,
    };
    require(intent_matches(&intent, &d.order) && intent["status"] == "requires_payment_method")?;
    let pi = intent["id"].as_str().ok_or_else(denied)?;
    let number = prepare(pool, v, d, u, pi).await?;
    let result = stripe_call(
        request(
            &client,
            &d.config,
            &format!("terminal/readers/{}/process_payment_intent", d.reader),
            Some(format!("fila-present-{}-{number}", d.order.callback)),
        )
        .form(&[
            ("payment_intent", pi),
            ("process_config[enable_customer_cancellation]", "true"),
            ("process_config[skip_tipping]", "true"),
        ]),
    )
    .await?;
    ensure(
        result["action"]["process_payment_intent"]["payment_intent"] == pi,
        RETRY,
    )?;
    if in_progress(&result, &d.reader, pi)? {
        return Ok("waiting");
    }
    Ok(if result["action"]["status"] == "failed" {
        "ready"
    } else {
        "processing"
    })
}

pub(super) async fn operate(
    pool: &AnyPool,
    v: &Vault,
    h: &HeaderMap,
    code: &str,
    op: Operation,
) -> Output {
    require(code.len() == 10)?;
    let u = user(pool, h).await?;
    limit(pool, &format!("reader:{}:{code}", u.uid), 40).await?;
    let data = begin(pool, v, &u, code, op).await?;
    let result = run(pool, v, &u, &data, op).await;
    sqlx::query("UPDATE sale_reader SET busy_until=0 WHERE order_code=$1 AND busy_until=$2")
        .bind(code)
        .bind(data.lease)
        .execute(pool)
        .await?;
    let mut c = pool.acquire().await?;
    let row = stored(&mut c, code).await?;
    let phase = if row.status == "open" {
        result?
    } else {
        "done"
    };
    Ok(Json(
        json!({"status":row.status,"order":code,"ticket":row.ticket,"phase":phase}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_live_order_merchant_can_assign_unique_readers() {
        let mut cfg: Config = serde_json::from_value(json!({
            "adapter": "stripe-live", "key": "fixture-only", "origin": "https://example.invalid",
            "orders": true, "readers": {"main":{"id":"tmr_A","label":"Barra"}}
        }))
        .unwrap();
        assert!(validate(&cfg).is_ok());
        cfg.orders = false;
        assert!(validate(&cfg).is_err());
        cfg.orders = true;
        cfg.adapter = stripe::ADAPTER.into();
        assert!(validate(&cfg).is_err());
        cfg.adapter = live::STRIPE.into();
        cfg.readers.insert(
            "terrace".into(),
            Reader {
                id: "tmr_A".into(),
                label: "Patio".into(),
            },
        );
        assert!(validate(&cfg).is_err());
        cfg.readers.get_mut("terrace").unwrap().id = "tmr_B/other".into();
        assert!(validate(&cfg).is_err());
    }

    #[test]
    fn reader_never_takes_over_another_action() {
        let mut device = json!({"object":"terminal.reader","id":"tmr_A","livemode":true,
            "action":{"type":"process_payment_intent", "status":"in_progress",
            "process_payment_intent":{"payment_intent":"pi_sale"}}});
        assert_eq!(in_progress(&device, "tmr_A", "pi_sale").unwrap(), true);
        assert!(in_progress(&device, "tmr_A", "pi_other").is_err());
        assert!(in_progress(&device, "tmr_A", "").is_err());
        assert!(in_progress(&device, "tmr_B", "pi_sale").is_err());
        device["action"]["status"] = json!("failed");
        assert!(!in_progress(&device, "tmr_A", "pi_sale").unwrap());
        device["livemode"] = json!(false);
        assert!(in_progress(&device, "tmr_A", "pi_sale").is_err());
    }

    #[test]
    fn final_amount_currency_and_metadata_must_match() {
        let order = Order {
            purpose: "sale".into(),
            org: "fiesta".into(),
            yr: 2027,
            owner: "owner".into(),
            ref_id: "cart".into(),
            order_code: "1234ABCDEF".into(),
            channel: stripe::LIVE_CHANNEL.into(),
            callback: ops::id(),
            settings: String::new(),
            cents: 250,
            status: "open".into(),
            enabled: 1,
            adapter: live::STRIPE.into(),
            created: now(),
            member: 1,
        };
        let mut obj = json!({"object":"payment_intent","id":"pi_example","livemode":true,"amount":250,
            "amount_received":250,"currency":"eur","payment_method_types":["card_present"],
            "capture_method":"automatic","status":"succeeded","metadata":{
                "fila_order":order.order_code,"fila_callback":order.callback}});
        assert_eq!(decision(&obj, &order).unwrap(), Decision::Authorized);
        for (key, value) in [
            ("id", json!("cs_example")),
            ("livemode", json!(false)),
            ("amount", json!(251)),
            ("amount_received", json!(249)),
            ("currency", json!("usd")),
            ("payment_method_types", json!(["card"])),
            ("capture_method", json!("manual")),
            (
                "metadata",
                json!({"fila_order":order.order_code,"fila_callback":"other"}),
            ),
        ] {
            let mut changed = obj.clone();
            changed[key] = value;
            assert!(decision(&changed, &order).is_err(), "{key}");
        }
        obj["status"] = json!("canceled");
        assert!(decision(&obj, &order).is_err());
        obj["amount_received"] = json!(0);
        assert_eq!(decision(&obj, &order).unwrap(), Decision::Declined);
        obj["status"] = json!("requires_payment_method");
        assert_eq!(decision(&obj, &order).unwrap(), Decision::Processing);
    }
}
