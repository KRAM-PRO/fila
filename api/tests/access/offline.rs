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
