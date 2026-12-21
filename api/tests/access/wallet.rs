use super::*;
async fn fixture() -> (Router, sqlx::AnyPool) {
    let p = init("sqlite::memory:").await.unwrap();
    for (id, roles, m) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("other", "socio", Some(2)),
        ("kid", "socio", Some(3)),
        ("cash", "cajero", None),
        ("bar", "camarero", None),
    ] {
        common::fixture(&p, id, roles, m).await;
    }
    (app(p.clone()), p)
}
fn path() -> String {
    format!("/api/wallet/lluna/{}", seed::current())
}
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) {
    let rev = read(a, u).await["revision"].clone();
    call(a, &path(), u, json!({"revision":rev,"change":v}), status).await;
}
async fn sell(a: &Router, pass: &Value, n: i64, pin: &str, status: u16) {
    call(a,&url("lluna"),"bar",json!({"action":"sale","key":Uuid::new_v4().to_string(),"pass":pass,"cart":{"agua":n},"pin":pin}),status).await;
}
fn reload() -> Value {
    json!({"action":"reload","member":1,"cents":1000,"package":0,"method":"TPV"})
}
async fn setup(a: &Router) {
    let mut rules = read(a, "soc").await["purse"]["rules"].clone();
    rules["reload"] = json!("packs");
    rules["pending"] = json!("allow");
    rules["transfer"] = json!("family");
    rules["days"] = json!(30);
    rules["promo_days"] = json!(1);
    rules["cap"] = json!(1000);
    rules["packs"] = json!([{"title":"Prueba","points":10,"bonus":2,"cents":1000,"cap":0,"meeting":"","until":""}]);
    change(a, "admin", json!({"action":"rules","rules":rules}), 200).await;
}
#[tokio::test]
async fn expiry_bonus_first_limits_and_pending_fee() {
    let (a, p) = fixture().await;
    change(&a, "soc", reload(), 422).await;
    setup(&a).await;
    change(&a, "other", reload(), 403).await;
    change(&a, "soc", reload(), 200).await;
    change(&a, "cash", reload(), 422).await;
    let d = read(&a, "soc").await;
    assert_eq!(d["purse"]["balances"]["1"]["total"], 12);
    assert_eq!(d["fees"][0]["balance"], 0);
    let qr = &d["members"][0]["pass"];
    sell(&a, qr, 1, "", 200).await;
    let n: i64 = sqlx::query_scalar("SELECT remaining FROM point_lot WHERE origin='bonus'")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(n, 1);
    sqlx::query("UPDATE point_lot SET expires=1 WHERE origin='bonus'")
        .execute(&p)
        .await
        .unwrap();
    sell(&a, qr, 11, "", 422).await;
    sell(&a, qr, 10, "", 200).await;
    assert_eq!(read(&a, "soc").await["purse"]["balances"]["1"]["total"], 0);
    assert!(read(&a, "bar").await["purse"].is_null());
}
#[tokio::test]
async fn transfer_requires_other_party_and_keeps_source_expiry() {
    let (a, p) = fixture().await;
    setup(&a).await;
    change(&a, "soc", reload(), 200).await;
    let mut offer = json!({"action":"offer","member":1,"target":"3","points":6,"request":false});
    change(&a, "soc", offer.clone(), 422).await;
    offer["target"] = json!("2");
    change(&a, "soc", offer, 200).await;
    let id = read(&a, "other").await["purse"]["requests"][0]["id"].clone();
    let mut answer = json!({"action":"answer","id":id,"member":1,"accept":true});
    change(&a, "soc", answer.clone(), 403).await;
    answer["member"] = json!(2);
    change(&a, "other", answer.clone(), 200).await;
    change(&a, "other", answer, 422).await;
    let d = read(&a, "admin").await;
    assert_eq!(d["purse"]["balances"]["1"]["total"], 6);
    assert_eq!(d["purse"]["balances"]["2"]["total"], 6);
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(DISTINCT expires) FROM point_lot WHERE origin='purchase'")
            .fetch_one(&p)
            .await
            .unwrap();
    assert_eq!(n, 1);
}
#[tokio::test]
async fn individual_family_allocation_and_product_limits() {
    let (a, _) = fixture().await;
    let d = read(&a, "admin").await;
    let qr = &d["members"][2]["pass"];
    call(&a,&url("lluna"),"soc",json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"method":"TPV","cents":10000}),200).await;
    change(
        &a,
        "admin",
        json!({"action":"family","member":1,"mode":"individual","until":""}),
        200,
    )
    .await;
    sell(&a, qr, 1, "", 422).await;
    let mut v = json!({"action":"share","member":3,"reserved":10,"daily":4,"denied":"Bebida","denied_item":""});
    change(&a, "kid", v.clone(), 403).await;
    change(&a, "soc", v.clone(), 200).await;
    sell(&a, qr, 1, "", 422).await;
    v["denied"] = json!("");
    change(&a, "soc", v, 200).await;
    sell(&a, qr, 3, "", 200).await;
    sell(&a, qr, 2, "", 422).await;
    let d = read(&a, "soc").await;
    assert_eq!(d["purse"]["balances"]["3"]["total"], 7);
    assert_eq!(d["purse"]["balances"]["1"]["total"], 140);
}
#[tokio::test]
async fn pin_dynamic_expiry_reissue_and_gate() {
    let (a, p) = fixture().await;
    let pass = read(&a, "admin").await["members"][0]["pass"].clone();
    setup(&a).await;
    change(&a, "soc", reload(), 200).await;
    let temp = || async {
        call(&a, &format!("{}/1", path()), "soc", json!({}), 200)
            .await
            .0["pass"]
            .clone()
    };
    let q = temp().await;
    sell(&a, &q, 1, "", 200).await;
    sqlx::query("UPDATE rotating SET expires=0")
        .execute(&p)
        .await
        .unwrap();
    sell(&a, &q, 1, "", 422).await;
    let q = temp().await;
    let card = |operation: &str, value: &str| json!({"action":"card","member":1,"operation":operation,"value":value});
    change(&a, "soc", card("block", ""), 200).await;
    for k in [&pass, &q] {
        call(&a, "/api/check/lluna", "admin", json!({"pass":k}), 422).await;
    }
    change(&a, "soc", card("renew", ""), 200).await;
    sell(&a, &pass, 1, "", 422).await;
    let new = read(&a, "soc").await["members"][0]["pass"].clone();
    change(&a, "soc", card("pin", "572916"), 200).await;
    sell(&a, &new, 1, "", 422).await;
    sell(&a, &new, 1, "000000", 422).await;
    sell(&a, &new, 1, "572916", 200).await;
    let contents: Vec<String> =
        sqlx::query_scalar("SELECT payload FROM demo_entry WHERE method='Puntos'")
            .fetch_all(&p)
            .await
            .unwrap();
    assert!(!contents.join("").contains("572916"));
    assert_eq!(read(&a, "soc").await["purse"]["balances"]["1"]["total"], 10);
}
