use super::*;
async fn fixture() -> Router {
    let p = init("sqlite::memory:").await.unwrap();
    for (actor, role) in [("admin", "admin"), ("bar", "camarero"), ("cash", "cajero")] {
        common::fixture(&p, actor, role, None).await
    }
    app(p)
}
fn path() -> String {
    format!("/api/inventory/lluna/{}", seed::current())
}
async fn read(a: &Router) -> Value {
    call(a, &url("lluna"), "admin", Value::Null, 200).await.0
}
async fn send(a: &Router, v: Value, status: u16) -> Value {
    let d = read(a).await;
    call(
        a,
        &path(),
        "admin",
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0["id"]
        .clone()
}
fn movement(key: &str, n: i64, kind: &str, to: &str, until: &str) -> Value {
    json!({"action":"move","sku":key,"site":"main","quantity":n,"kind":kind,"to":to,"reason":"Prueba","code":"L-8","until":until})
}
#[tokio::test]
async fn cocktail_at_second_bar_is_atomic_idempotent_and_protects_minors() {
    let a = fixture().await;
    let site = send(&a, json!({"action":"site","label":"Terraza"}), 200).await;
    let site = site.as_str().unwrap();
    let mat=send(&a,json!({"action":"material","label":"Ginebra","unit":"ml","pack":700,"cost":1400,"alcohol":true}),200).await;
    let sku = format!("mat-{}", mat.as_str().unwrap());
    send(&a, movement(&sku, 700, "in", "", ""), 200).await;
    send(&a, movement(&sku, 200, "move", site, ""), 200).await;
    send(&a, movement("agua", 4, "move", site, ""), 200).await;
    send(&a,json!({"action":"spec","sku":"cola","minimum":1,"pack":1,"cost":0,"price":700,"controlled":true,"recipe":{(sku.clone()):50,"agua":1},"zone":"Barra","allergens":""}),200).await;
    call(&a,&url("lluna"),"admin",json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"method":"TPV","cents":10000}),200).await;
    let d = read(&a).await;
    assert_eq!(d["inventory"]["locations"][site]["cola"], 4);
    assert_eq!(d["inventory"]["costs"]["cola"], 100);
    let order = |i: usize, n: i64| json!({"action":"sale","pass":d["members"][i]["pass"],"key":Uuid::new_v4().to_string(),"cart":{"cola":n},"site":site});
    call(&a, &url("lluna"), "bar", order(2, 1), 422).await;
    call(&a, &url("lluna"), "bar", order(0, 5), 422).await;
    let sale = order(0, 2);
    for _ in 0..2 {
        call(&a, &url("lluna"), "bar", sale.clone(), 200).await;
    }
    let state = read(&a).await;
    let loc = &state["inventory"]["locations"];
    assert_eq!(loc[site][&sku], 100);
    assert_eq!(loc["main"][&sku], 500);
    assert_eq!(loc[site]["agua"], 2);
    assert_eq!(loc["main"]["agua"], 92);
    let other = call(&a, &url("lluna"), "bar", Value::Null, 200).await.0;
    assert!(other["inventory"].get("book").is_none());
}
#[tokio::test]
async fn expiry_counts_and_replay_protection() {
    let a = fixture().await;
    let d = read(&a).await;
    let body = json!({"revision":d["revision"],"change":movement("agua",12,"in","","2021-01-01")});
    call(&a, &path(), "cash", body.clone(), 403).await;
    call(&a, &path(), "admin", body.clone(), 200).await;
    call(&a, &path(), "admin", body, 409).await;
    send(&a, movement("agua", 12, "waste", "", ""), 200).await;
    assert_eq!(read(&a).await["inventory"]["locations"]["main"]["agua"], 96);
    send(&a, movement("agua", 9, "count", "", ""), 200).await;
    assert_eq!(read(&a).await["inventory"]["locations"]["main"]["agua"], 9);
}
#[tokio::test]
async fn deposits_discounts_returned_goods_and_protected_attachments() {
    let a = fixture().await;
    let vendor = send(
        &a,
        json!({"action":"vendor","label":"Bebidas de prueba"}),
        200,
    )
    .await;
    let order=send(&a,json!({"action":"order","sku":"agua","supplier":vendor,"units":10,"price":100,"site":"main","tax":100,"deposit":150,"discount":50,"shipping":100}),200).await;
    let receive = json!({"action":"receive","order":order,"note":"A-003","code":"L-2","until":""});
    send(&a, receive.clone(), 200).await;
    send(&a, receive, 422).await;
    let settle = |paid: i64| json!({"action":"settle","order":order,"invoice":"FAC-001","returned":2,"credit":150,"paid":paid});
    send(&a, settle(951), 422).await;
    send(&a, settle(950), 200).await;
    let doc = send(
        &a,
        json!({"action":"attach","mime":"application/pdf","order":order,"base64":"JVBERi0xLjQ="}),
        200,
    )
    .await;
    let key = format!("{}/{}", path(), doc.as_str().unwrap());
    call(&a, &key, "bar", json!({}), 403).await;
    let bytes = call(&a, &key, "admin", json!({}), 200).await.0;
    assert_eq!(bytes["data"], "JVBERi0xLjQ=");
    let d = read(&a).await;
    assert_eq!(d["inventory"]["book"]["orders"][0]["state"], "closed");
    assert_eq!(d["inventory"]["locations"]["main"]["agua"], 104);
    assert!(!d.to_string().contains("JVBERi0xLjQ="));
}
