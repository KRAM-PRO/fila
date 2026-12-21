use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/pos/lluna/{}", seed::current()),
        u,
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0
}
async fn setup() -> Router {
    let p = init("sqlite::memory:").await.unwrap();
    for (actor, role, m) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("kid", "socio", Some(3)),
        ("bar", "camarero", None),
        ("cash", "cajero", None),
        ("chef", "cocina", None),
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    let a = app(p);
    call(&a,&url("lluna"),"admin",json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"method":"TPV","cents":10000}),200).await;
    call(&a,&url("lluna"),"admin",json!({"action":"product","id":"agua","label":"Agua","cost":5,"stock":96,"original":96,"category":"Bebida"}),200).await;
    let d = read(&a, "admin").await;
    call(&a,&format!("/api/inventory/lluna/{}",seed::current()),"admin",json!({"revision":d["revision"],"change":{"action":"spec","sku":"agua","price":700,"pack":1,"minimum":1,"cost":200,"zone":"Frío","allergens":"","controlled":true,"recipe":{}}}),200).await;
    a
}
async fn purchase(a: &Router, mobile: bool) -> Value {
    let d = read(a, "soc").await;
    json!({"action":"sale","pass":d["members"][0]["pass"],"key":Uuid::new_v4().to_string(),"cart":{"agua":1},"options":{"method":if mobile{"TPV"}else{"Efectivo"},"applied":{"agua":3},"expected":280,"expected_points":3,"meeting":"","mobile":mobile,"place":"","note":"Sin hielo"}})
}
async fn open(a: &Router) -> Value {
    change(
        a,
        "cash",
        json!({"action":"open","site":"main","cents":2000}),
        200,
    )
    .await["id"]
        .clone()
}
#[tokio::test]
async fn mixed_3_of_5_means_280_cents_and_till_needs_explanation() {
    let a = setup().await;
    let body = purchase(&a, false).await;
    call(&a, &url("lluna"), "bar", body.clone(), 422).await;
    let till = open(&a).await;
    let mut wrong = body.clone();
    wrong["options"]["expected"] = json!(2);
    call(&a, &url("lluna"), "bar", wrong, 422).await;
    let r = call(&a, &url("lluna"), "bar", body.clone(), 200).await.0;
    assert_eq!(r["cents"], 280);
    assert_eq!(r["points"], 3);
    call(&a, &url("lluna"), "bar", body, 200).await;
    let d = read(&a, "admin").await;
    assert_eq!(d["pos"]["tills"][0]["expected"], 2280);
    assert_eq!(d["fees"][0]["balance"], 147);
    assert_eq!(d["items"][0]["stock"], 95);
    let mut close = json!({"action":"close","id":till,"cents":2250,"note":""});
    change(&a, "cash", close.clone(), 422).await;
    close["note"] = json!("Faltan treinta céntimos");
    assert_eq!(change(&a, "cash", close, 200).await["difference"], -30);
}
#[tokio::test]
async fn authorized_void_restores_both_ledgers_once() {
    let a = setup().await;
    open(&a).await;
    let body = purchase(&a, false).await;
    let before = read(&a, "admin").await["club"]["calendar"][0]["consumed"]
        .as_i64()
        .unwrap();
    call(&a, &url("lluna"), "bar", body.clone(), 200).await;
    assert_eq!(
        read(&a, "admin").await["club"]["calendar"][0]["consumed"],
        before + 3
    );
    let refund =
        json!({"action":"refund","id":body["key"],"reason":"Error de prueba","restock":true});
    change(&a, "cash", refund.clone(), 403).await;
    change(&a, "admin", refund.clone(), 200).await;
    change(&a, "admin", refund, 422).await;
    let d = read(&a, "admin").await;
    assert_eq!(d["club"]["calendar"][0]["consumed"], before);
    assert_eq!(d["pos"]["tills"][0]["expected"], 2000);
    assert_eq!(d["fees"][0]["balance"], 150);
    assert_eq!(d["items"][0]["stock"], 96);
}
#[tokio::test]
async fn mobile_kitchen_capacity_and_anonymous_board() {
    let a = setup().await;
    let mut rule = read(&a, "admin").await["pos"]["config"]["rules"]["*/"].clone();
    rule["mobile"] = json!(true);
    rule["limit"] = json!(1);
    change(
        &a,
        "admin",
        json!({"action":"rules","rule":rule,"site":"*","meeting":""}),
        200,
    )
    .await;
    let v = purchase(&a, true).await;
    call(&a, &url("lluna"), "kid", v.clone(), 403).await;
    call(&a, &url("lluna"), "soc", v.clone(), 200).await;
    call(&a, &url("lluna"), "soc", purchase(&a, true).await, 422).await;
    let chef = read(&a, "chef").await;
    assert_eq!(chef["pos"]["tickets"][0]["cents"], 0);
    assert_eq!(chef["pos"]["jobs"][0]["zone"], "Frío");
    for (status, visible) in [
        ("working", json!([[1, "working"]])),
        ("ready", json!([[1, "ready"]])),
        ("served", json!([])),
    ] {
        change(
            &a,
            "chef",
            json!({"action":"step","id":v["key"],"zone":"Frío","status":status,"note":"Sin hielo"}),
            200,
        )
        .await;
        assert_eq!(
            call(&a, "/api/board/lluna", "", Value::Null, 200).await.0,
            json!({"orders":visible})
        );
    }
}
#[tokio::test]
async fn per_item_mixed_payment_restriction_overrides_default() {
    let a = setup().await;
    open(&a).await;
    change(&a,"admin",json!({"action":"override","scope":"sku:agua","conversion":{"mixed":"none","rate":100,"round":"up"}}),200).await;
    call(&a, &url("lluna"), "bar", purchase(&a, false).await, 422).await;
    change(&a,"admin",json!({"action":"override","scope":"sku:agua","conversion":{"mixed":"fixed","rate":100,"round":"nearest"}}),200).await;
    let mut body = purchase(&a, false).await;
    body["options"]["expected"] = json!(400);
    call(&a, &url("lluna"), "bar", body, 200).await;
}
