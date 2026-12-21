use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/offline/lluna/{}", seed::current()),
        u,
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0
}
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use sha2::{Digest, Sha256};
async fn setup() -> (Router, Value, Value) {
    let p = init("sqlite::memory:").await.unwrap();
    common::fixture(&p, "admin", "admin", None).await;
    common::fixture(&p, "bar", "camarero", None).await;
    sqlx::query(
        "UPDATE demo_fee SET paid=due,balance=award WHERE org='lluna' AND household=1 AND yr=$1",
    )
    .bind(seed::current())
    .execute(&p)
    .await
    .unwrap();
    let a = app(p);
    let d = read(&a, "admin").await;
    let pass = d["members"][0]["pass"].clone();
    let fingerprint = B64.encode(Sha256::digest(pass.as_str().unwrap().as_bytes()));
    (
        a,
        pass,
        json!({"action":"sync","sale":{"id":Uuid::new_v4().to_string(),"cart":{"agua":1},"points":1,"device":Uuid::new_v4().to_string(),"site":"main","meeting":"","hold":"","fingerprint":fingerprint}}),
    )
}
fn policy(mode: &str, cap: i64) -> Value {
    json!({"action":"policy","meeting":"","rule":{"mode":mode,"cap":cap}})
}
#[tokio::test]
async fn block_cap_conflict_and_replay() {
    let (a, _, mut s) = setup().await;
    change(&a, "bar", s.clone(), 422).await;
    change(&a, "bar", policy("risk", 1), 403).await;
    change(&a, "admin", policy("risk", 1), 200).await;
    change(&a, "bar", s.clone(), 200).await;
    assert_eq!(change(&a, "bar", s.clone(), 200).await["repeated"], true);
    s["sale"]["points"] = json!(2);
    change(&a, "bar", s.clone(), 422).await;
    s["sale"]["id"] = json!(Uuid::new_v4().to_string());
    s["sale"]["points"] = json!(1);
    change(&a, "bar", s, 422).await;
}
#[tokio::test]
async fn reserve_is_exclusive_and_failure_restores_hold() {
    let (a, pass, mut s) = setup().await;
    change(&a, "admin", policy("reserve", 5), 200).await;
    let hold=change(&a,"bar",json!({"action":"reserve","points":5,"pass":pass,"site":"main","device":s["sale"]["device"],"meeting":"","pin":""}),200).await;
    s["sale"]["hold"] = hold["id"].clone();
    change(&a, "admin", s.clone(), 403).await;
    s["sale"]["cart"] = json!({"cerveza":1});
    change(&a, "bar", s.clone(), 422).await;
    s["sale"]["cart"] = json!({"agua":1});
    s["sale"]["points"] = json!(3);
    change(&a, "bar", s.clone(), 422).await;
    assert_eq!(
        read(&a, "bar").await["offline"]["holds"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    s["sale"]["points"] = json!(1);
    change(&a, "bar", s.clone(), 200).await;
    s["sale"]["id"] = json!(Uuid::new_v4().to_string());
    change(&a, "bar", s, 422).await;
    assert!(
        read(&a, "bar").await["offline"]["holds"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

async fn batch(a: &Router, sales: Value, status: u16) -> Value {
    // A disconnected device can be several club revisions behind.
    let change =
        json!({"action":"reconcile","operator":"bar","device":sales[0]["device"],"sales":sales});
    call(
        a,
        &format!("/api/offline/lluna/{}", seed::current()),
        "bar",
        json!({"revision":0,"change":change}),
        status,
    )
    .await
    .0["results"]
        .clone()
}

#[tokio::test]
async fn stale_batch_handles_price_change_and_recovers_identical_tickets() {
    let (a, pass, s) = setup().await;
    change(&a, "admin", policy("risk", 5), 200).await;
    let data = read(&a, "bar").await;
    let view = &data["offline"];
    let nonce = view["eligibility"]["nonce"].as_str().unwrap();
    let token = B64.encode(Sha256::digest(format!(
        "fila-eligible:{nonce}:{}",
        pass.as_str().unwrap()
    )));
    let eligible = view["eligibility"]["valid"].as_array().unwrap();
    assert!(eligible.contains(&json!(token)));
    assert!(!eligible.contains(&s["sale"]["fingerprint"]));
    assert!(
        view["sites"][""]
            .as_array()
            .unwrap()
            .contains(&json!("main"))
    );

    let mut good = s["sale"].clone();
    good["recorded"] = json!(1770000000);
    good["prices"] = json!({"agua":1});
    let mut bad = good.clone();
    bad["id"] = json!(Uuid::new_v4().to_string());
    bad["prices"] = json!({"agua":3});
    let first = batch(&a, json!([bad, good]), 200).await;
    assert_eq!(first[0]["status"], "conflict");
    assert_eq!(first[1]["status"], "confirmed");
    let retry = batch(&a, json!([bad, good]), 200).await;
    assert_eq!(retry[1]["status"], "repeated");
    assert_eq!(retry[1]["ticket"], first[1]["ticket"]);
    let admin = read(&a, "admin").await;
    let issue = &admin["offline"]["reviews"][0];
    assert_eq!(issue["attempts"], 2);
    assert_eq!(issue["basket"], bad["cart"]);
    assert!(issue.get("payload").is_none() && issue.get("fingerprint").is_none());
    let mut modified = bad.clone();
    modified["prices"] = good["prices"].clone();
    assert_eq!(
        batch(&a, json!([modified]), 200).await[0]["status"],
        "invalid"
    );
    let resolve = json!({"action":"resolve","id":bad["id"],"reason":"Precio desactualizado","release_hold":false});
    change(&a, "bar", resolve.clone(), 403).await;
    change(&a, "admin", resolve, 200).await;
    assert_eq!(batch(&a, json!([bad]), 200).await[0]["status"], "dismissed");
    change(&a, "bar", json!({"action":"sync","sale":bad}), 422).await;
    assert_eq!(read(&a, "bar").await["offline"]["used"][0][1], 1);
}
#[tokio::test]
async fn failed_debit_rolls_back_release_and_needs_a_reason() {
    let (a, pass, s) = setup().await;
    change(&a, "admin", policy("reserve", 5), 200).await;
    let mut sale = s["sale"].clone();
    let h=change(&a,"bar",json!({"action":"reserve","points":5,"pass":pass,"site":"main","device":sale["device"],"meeting":"","pin":""}),200).await;
    sale["hold"] = h["id"].clone();
    sale["points"] = json!(3);
    assert_eq!(batch(&a, json!([sale]), 200).await[0]["status"], "conflict");
    assert_eq!(read(&a, "bar").await["offline"]["holds"][0]["id"], h["id"]);
    change(&a, "bar", json!({"action":"release","id":h["id"]}), 422).await;
    let mut close = json!({"action":"resolve","id":sale["id"],"reason":"  ","release_hold":true});
    change(&a, "admin", close.clone(), 422).await;
    close["reason"] = json!("No se ha entregado el pedido");
    change(&a, "admin", close, 200).await;
    let d = read(&a, "bar").await;
    assert_eq!(d["offline"]["holds"], json!([]));
    assert_eq!(d["offline"]["reviews"][0]["state"], "dismissed");
}
#[tokio::test]
async fn batch_requires_one_operator_and_device_and_distinct_ids() {
    let (a, _, s) = setup().await;
    let sale = &s["sale"];
    change(&a, "admin", policy("risk", 5), 200).await;
    change(
        &a,
        "admin",
        json!({"action":"reconcile","operator":"bar","device":sale["device"],"sales":[sale]}),
        403,
    )
    .await;
    batch(&a, json!([sale, sale]), 422).await;
    let mut other = sale.clone();
    other["id"] = json!(Uuid::new_v4().to_string());
    other["device"] = json!(Uuid::new_v4().to_string());
    batch(&a, json!([sale, other]), 422).await;
    assert_eq!(read(&a, "bar").await["offline"]["used"], json!([]));
}

#[tokio::test]
async fn reopen_is_a_scoped_view_and_never_grants_new_points() {
    let (a, pass, s) = setup().await;
    let device = s["sale"]["device"].clone();
    let prepare =
        json!({"action":"prepare","device":device,"operator":"bar","site":"main","meeting":""});
    change(&a, "bar", prepare.clone(), 422).await;
    change(&a, "admin", policy("reserve", 5), 200).await;
    change(&a, "bar", prepare.clone(), 422).await;
    let reservation=change(&a,"bar",json!({"action":"reserve","points":5,"pass":pass,"site":"main","device":device,"meeting":"","pin":""}),200).await;
    change(&a, "admin", prepare.clone(), 403).await;
    let mut other = prepare.clone();
    other["device"] = json!(Uuid::new_v4().to_string());
    change(&a, "bar", other, 422).await;
    let out = change(&a, "bar", prepare, 200).await;
    let v = &out["snapshot"];
    assert_eq!(v["me"], "bar");
    assert_eq!(v["device"], device);
    assert_eq!(v["rule"]["mode"], "reserve");
    assert_eq!(v["holds"][0]["id"], reservation["id"]);
    assert!(v["holds"][0].get("member").is_none());
    assert_eq!(v["holds"][0]["fingerprint"], v["eligibility"]["valid"][0]);
    assert!(
        !v.to_string()
            .contains(s["sale"]["fingerprint"].as_str().unwrap())
    );
    assert!(!v.to_string().contains(pass.as_str().unwrap()));
    let age = v["expires"].as_i64().unwrap() - v["issued"].as_i64().unwrap();
    assert!((1..=14400).contains(&age));
    let items = v["items"].as_array().unwrap();
    assert!(items.iter().any(|i| i["id"] == "agua"));
    assert!(
        !items
            .iter()
            .any(|i| i["id"] == "cerveza" || i["category"] == "Alcohol")
    );
    let data = read(&a, "bar").await;
    assert_eq!(data["offline"]["used"], json!([]));
    assert_eq!(data["offline"]["holds"][0]["id"], reservation["id"]);
}

#[tokio::test]
async fn preparation_requires_the_current_site_event_and_policy() {
    let (a, _, s) = setup().await;
    change(&a, "admin", policy("risk", 5), 200).await;
    let mut p = json!({"action":"prepare","device":s["sale"]["device"],"operator":"bar","site":"main","meeting":"missing"});
    change(&a, "bar", p.clone(), 422).await;
    p["meeting"] = json!("");
    p["site"] = json!("missing");
    change(&a, "bar", p.clone(), 422).await;
    p["site"] = json!("main");
    let result = change(&a, "bar", p, 200).await;
    assert_eq!(result["snapshot"]["holds"], json!([]));
    assert_eq!(result["snapshot"]["rule"]["cap"], 5);
    change(&a, "admin", policy("block", 5), 200).await;
    assert_eq!(
        batch(&a, json!([s["sale"]]), 200).await[0]["status"],
        "conflict"
    );
}
