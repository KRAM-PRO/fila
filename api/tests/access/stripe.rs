use super::*;
use fila_api::auth::now;

const WH: &str = "whsec_pruebasLocales000";
const API_KEY: &str = "rk_test_pruebasLocales000";
fn config(id: &str) -> Value {
    json!({"action":"terminal","config":{"adapter":"stripe-test","origin":"https://demo.example.invalid","key":API_KEY,"webhook":WH,"endpoint":id}})
}
fn endpoint(id: &str) -> String {
    format!("/api/payments/stripe/{id}")
}

async fn reserve(a: &Router, p: &sqlx::AnyPool) -> Value {
    let pay = order("stripe_card", 10000);
    let response = call(a, &url("lluna"), "soc", pay.clone(), 200).await.0;
    assert_eq!(response["pending"], true);
    let checkout = &response["checkout"];
    assert_eq!(checkout["channel"], "stripe_card");
    assert_eq!(
        call(a, &url("lluna"), "soc", pay, 200).await.0["checkout"],
        *checkout
    );
    let code = checkout["order"].as_str().unwrap();
    let id = format!("cs_test_{code}");
    // Mock only the session binding. These tests never contact a processor.
    sqlx::query("INSERT INTO stripe_session(order_code,session_id,sealed_url,expires) VALUES($1,$2,'test',0)").bind(code).bind(&id).execute(p).await.unwrap();
    json!({"object":"event","type":"checkout.session.completed","livemode":false,"id":format!("evt_{code}"),
           "data":{"object":{"object":"checkout.session","mode":"payment","id":id,"livemode":false,"client_reference_id":code,"currency":"eur","amount_total":10000,"status":"complete","payment_status":"paid","expires_at":now()+3600}}})
}

async fn send(a: &Router, id: &str, event: &Value, offset: i64, tamper: bool) -> u16 {
    let mut body = serde_json::to_string_pretty(event).unwrap();
    let t = now() + offset;
    let key = PKey::hmac(WH.as_bytes()).unwrap();
    let mut mac = Signer::new(MessageDigest::sha256(), &key).unwrap();
    let raw = mac
        .sign_oneshot_to_vec(format!("{t}.{body}").as_bytes())
        .unwrap();
    let sig: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    if tamper {
        body.push(' ');
    }
    let req = Request::post(endpoint(id))
        .header("content-type", "application/json")
        .header(
            "Stripe-Signature",
            format!("t={t},v0=unused,v1={},v1={sig}", "0".repeat(64)),
        )
        .body(Body::from(body))
        .unwrap();
    a.clone().oneshot(req).await.unwrap().status().as_u16()
}

#[tokio::test]
async fn stripe_checkout_requires_valid_keys_owner_and_bound_session() {
    let (a, p) = fixture().await;
    let id = Uuid::new_v4().to_string();
    for (field, val) in [
        ("origin", "http://demo.example.invalid"),
        ("key", "sk_live_Ficticia00000"),
        ("key", "pk_test_Ficticia00000"),
        ("webhook", "otraClaveNoValida"),
        ("endpoint", "1234"),
    ] {
        let mut c = config(&id);
        c["config"][field] = json!(val);
        api(&a, c, 422).await;
    }
    api(&a, config(&id), 200).await;
    api(&a, config(&id), 422).await;
    let admin = read(&a).await;
    assert_eq!(
        admin["billing"]["terminal"]["webhookUrl"],
        format!("https://demo.example.invalid{}", endpoint(&id))
    );
    let buyer = call(&a, &url("lluna"), "soc", Value::Null, 200).await.0;
    assert!(buyer["billing"]["terminal"]["webhookUrl"].is_null());
    let raw: String = sqlx::query_scalar("SELECT settings FROM payment_terminal")
        .fetch_one(&p)
        .await
        .unwrap();
    for secret in [WH, API_KEY] {
        assert!(!raw.contains(secret));
        assert!(!admin.to_string().contains(secret));
        assert!(!buyer.to_string().contains(secret));
    }
    call(&a, &url("lluna"), "soc", order("redsys_card", 10000), 422).await;
    call(&a, &url("lluna"), "soc", order("stripe_card", 49), 422).await;
    let event = reserve(&a, &p).await;
    let code = event["data"]["object"]["client_reference_id"]
        .as_str()
        .unwrap();
    let path = format!("/api/billing/lluna/{}/stripe/{code}", seed::current());
    call(&a, &path, "admin", json!({}), 403).await;
    call(&a, &path, "soc", json!({}), 422).await;
    let before = read(&a).await;
    for (field, value) in [
        ("amount_total", json!(9999)),
        ("currency", json!("usd")),
        ("livemode", json!(true)),
        ("mode", json!("setup")),
        ("id", json!("cs_test_other")),
        ("client_reference_id", json!("wrong")),
        ("status", json!("open")),
    ] {
        let mut bad = event.clone();
        bad["data"]["object"][field] = value;
        assert_eq!(send(&a, &id, &bad, 0, false).await, 403);
    }
    for (offset, tamper) in [(-340, false), (340, false), (0, true)] {
        assert_eq!(send(&a, &id, &event, offset, tamper).await, 403);
    }
    assert_eq!(read(&a).await["revision"], before["revision"]);
    let id2 = Uuid::new_v4().to_string();
    api(&a, config(&id2), 200).await;
    assert_eq!(send(&a, &id2, &event, 0, false).await, 403);
    assert_eq!(send(&a, &id, &event, 0, false).await, 200);
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
}

#[tokio::test]
async fn stripe_pending_then_async_success_applies_once_under_concurrency() {
    let (a, p) = fixture().await;
    let id = Uuid::new_v4().to_string();
    api(&a, config(&id), 200).await;
    let mut event = reserve(&a, &p).await;
    let mut pending = event.clone();
    pending["data"]["object"]["payment_status"] = json!("unpaid");
    assert_eq!(send(&a, &id, &pending, 0, false).await, 200);
    let before = read(&a).await;
    assert_eq!(before["fees"][0]["balance"], 0);
    event["type"] = json!("checkout.session.async_payment_succeeded");
    event["id"] = json!("evt_approved");
    let results = tokio::join!(
        send(&a, &id, &event, 0, false),
        send(&a, &id, &event, 0, false)
    );
    assert_eq!(results, (200, 200));
    event["id"] = json!("evt_second");
    assert_eq!(send(&a, &id, &event, 0, false).await, 200);
    assert_eq!(send(&a, &id, &pending, 0, false).await, 200);
    let after = read(&a).await;
    assert_eq!(after["fees"][0]["balance"], 150);
    assert_eq!(
        after["revision"].as_i64().unwrap(),
        before["revision"].as_i64().unwrap() + 1
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM stripe_event")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn stripe_expired_failed_manual_and_late_notifications() {
    let (a, p) = fixture().await;
    let id = Uuid::new_v4().to_string();
    api(&a, config(&id), 200).await;
    for (kind, status) in [("expired", "expired"), ("async_payment_failed", "complete")] {
        let mut event = reserve(&a, &p).await;
        event["type"] = json!(format!("checkout.session.{kind}"));
        event["data"]["object"]["payment_status"] = json!("unpaid");
        event["data"]["object"]["status"] = json!(status);
        assert_eq!(send(&a, &id, &event, 0, false).await, 200);
        assert_eq!(read(&a).await["billing"]["quotes"][0]["pending"], 0);
    }
    let event = reserve(&a, &p).await;
    let find = |value: Value, evt: &Value| {
        value["billing"]["orders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["code"] == evt["data"]["object"]["client_reference_id"])
            .unwrap()
            .clone()
    };
    let r = find(read(&a).await, &event);
    api(&a, action("return", &r["reference"]), 200).await;
    assert_eq!(send(&a, &id, &event, 0, false).await, 200);
    assert_eq!(find(read(&a).await, &event)["status"], "review");
    let mut rule = rules("bank");
    rule["rules"]["tpv"] = json!("manual");
    api(&a, rule, 200).await;
    let evt = reserve(&a, &p).await;
    assert_eq!(send(&a, &id, &evt, 0, false).await, 200);
    let d = read(&a).await;
    assert_eq!(d["fees"][0]["balance"], 0);
    api(&a, action("confirm", &find(d, &evt)["reference"]), 200).await;
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
}
