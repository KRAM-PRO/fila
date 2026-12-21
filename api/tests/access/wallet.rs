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

async fn transfer_data(a: &Router, u: &str, change: Value) -> Value {
    let revision = read(a, u).await["revision"].clone();
    call(
        a,
        &path(),
        u,
        json!({"revision":revision,"change":change}),
        200,
    )
    .await
    .0
}

async fn outstanding(a: &Router, u: &str) -> Value {
    read(a, u).await["purse"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["status"] == "open")
        .unwrap()
        .clone()
}

#[tokio::test]
async fn voluntary_transfer_search_scoped_to_adults_and_club_rules() {
    let (a, _) = fixture().await;
    setup(&a).await;
    let alias =
        |member, label: &str| json!({"action":"transfer_alias","member":member,"label":label});
    let find = |member| json!({"action":"find_transfer","member":member,"query":"joa"});
    change(&a, "other", alias(2, "Joàn"), 403).await;
    let mut rules = read(&a, "admin").await["purse"]["rules"].clone();
    rules["transfer"] = json!("club");
    change(&a, "admin", json!({"action":"rules","rules":rules}), 200).await;
    change(&a, "soc", alias(2, "Joàn"), 403).await;
    change(&a, "other", alias(2, "Joàn"), 200).await;
    change(&a, "kid", alias(3, "Joana"), 403).await;
    change(&a, "kid", find(3), 403).await;
    change(&a, "soc", alias(1, "JOAN"), 422).await;
    let before = read(&a, "soc").await;
    assert_eq!(
        transfer_data(&a, "soc", find(1)).await,
        json!({"matches":[[2,"Joàn"]]})
    );
    assert_eq!(read(&a, "soc").await["revision"], before["revision"]);
    change(
        &a,
        "other",
        json!({"action":"card","operation":"block","member":2}),
        200,
    )
    .await;
    assert_eq!(
        transfer_data(&a, "soc", find(1)).await,
        json!({"matches":[]})
    );
    change(&a, "other", alias(2, ""), 200).await;
    assert_eq!(read(&a, "other").await["purse"]["alias"], "");
}

#[tokio::test]
async fn outgoing_transfer_review_binds_lots_cards_and_deadline() {
    let (a, p) = fixture().await;
    setup(&a).await;
    change(&a, "soc", reload(), 200).await;
    let expiry: i64 =
        sqlx::query_scalar("SELECT expires FROM point_lot WHERE origin='bonus' AND member=1")
            .fetch_one(&p)
            .await
            .unwrap();
    sqlx::query("UPDATE point_lot SET expires=$1 WHERE origin='purchase'")
        .bind(expiry)
        .execute(&p)
        .await
        .unwrap();
    let mut gift =
        json!({"action":"preview_transfer","member":1,"target":"#2","points":4,"request":false});
    let info = transfer_data(&a, "soc", gift.clone()).await;
    assert_eq!(info["lot_deadline"], expiry);
    assert_eq!(
        info["parts"],
        json!([{"origin":"purchase","points":4,"meeting":"","expires":expiry}])
    );
    gift["action"] = json!("offer");
    gift["expected"] = info["expected"].clone();
    gift["points"] = json!(5);
    change(&a, "soc", gift.clone(), 422).await;
    gift["points"] = json!(4);
    change(&a, "soc", gift.clone(), 200).await;
    let row = outstanding(&a, "other").await;
    assert_eq!(row["expires"], expiry);
    for hidden in ["proposed_by", "funding", "breakdown"] {
        assert!(row.get(hidden).is_none());
    }
    let mut answer = json!({"action":"answer","id":row["id"],"member":2,"accept":true});
    sqlx::query("UPDATE point_lot SET expires=expires+60 WHERE origin='purchase'")
        .execute(&p)
        .await
        .unwrap();
    change(&a, "other", answer.clone(), 422).await;
    answer["accept"] = json!(false);
    change(&a, "other", answer.clone(), 200).await;
    assert_eq!(
        read(&a, "soc").await["purse"]["requests"][0]["status"],
        "declined"
    );
    change(&a, "soc", gift, 422).await;
    change(
        &a,
        "soc",
        json!({"action":"offer","member":1,"target":"2","points":4,"request":false}),
        200,
    )
    .await;
    let new = outstanding(&a, "other").await;
    change(
        &a,
        "other",
        json!({"action":"card","operation":"renew","member":2}),
        200,
    )
    .await;
    answer["id"] = new["id"].clone();
    answer["accept"] = json!(true);
    change(&a, "other", answer, 422).await;
    assert_eq!(read(&a, "soc").await["purse"]["balances"]["1"]["total"], 12);
}

#[tokio::test]
async fn transfer_requests_keep_sender_private_and_apply_pin_and_incoming_limit() {
    let (a, _) = fixture().await;
    setup(&a).await;
    let mut rules = read(&a, "admin").await["purse"]["rules"].clone();
    rules["incoming"] = json!(5);
    rules["per_transfer"] = json!(4);
    change(&a, "admin", json!({"action":"rules","rules":rules}), 200).await;
    change(
        &a,
        "soc",
        json!({"action":"card","member":1,"operation":"pin","value":"572916"}),
        200,
    )
    .await;
    let mut ask =
        json!({"action":"preview_transfer","member":2,"target":"1","points":4,"request":true});
    let info = transfer_data(&a, "other", ask.clone()).await;
    assert_eq!(info["parts"], json!([]));
    assert_eq!(info["pin"], false);
    ask["action"] = json!("offer");
    ask["points"] = json!(5);
    change(&a, "other", ask.clone(), 422).await;
    ask["points"] = json!(4);
    change(&a, "other", ask.clone(), 200).await;
    change(&a, "soc", reload(), 200).await;
    let row = outstanding(&a, "soc").await;
    let preview = transfer_data(
        &a,
        "soc",
        json!({"action":"preview_transfer","member":1,"id":row["id"]}),
    )
    .await;
    assert_eq!(preview["pin"], true);
    let mut accept = json!({"action":"answer","member":1,"id":row["id"],"accept":true,"expected":preview["expected"]});
    change(&a, "soc", accept.clone(), 422).await;
    accept["pin"] = json!("572916");
    change(&a, "soc", accept.clone(), 200).await;
    ask["points"] = json!(2);
    change(&a, "other", ask, 200).await;
    let next = outstanding(&a, "soc").await;
    change(
        &a,
        "soc",
        json!({"action":"answer","member":1,"id":next["id"],"accept":true,"pin":"572916"}),
        422,
    )
    .await;
    let d = read(&a, "admin").await;
    assert_eq!(d["purse"]["balances"]["1"]["transfer"]["sent"], 4);
    assert_eq!(d["purse"]["balances"]["2"]["transfer"]["received"], 4);
    assert_eq!(d["purse"]["balances"]["1"]["total"], 8);
}

#[tokio::test]
async fn administrator_cannot_accept_both_sides_and_closed_proposals_never_move_points() {
    let (a, p) = fixture().await;
    setup(&a).await;
    change(&a, "soc", reload(), 200).await;
    let offer = json!({"action":"offer","member":1,"target":"2","points":6,"request":false});
    change(&a, "admin", offer.clone(), 200).await;
    let row = outstanding(&a, "admin").await;
    assert_eq!(row["can_answer"], false);
    assert_eq!(
        row["expires"].as_i64().unwrap() - row["created"].as_i64().unwrap(),
        48 * 3600
    );
    change(
        &a,
        "admin",
        json!({"action":"answer","member":2,"id":row["id"],"accept":true}),
        403,
    )
    .await;
    change(
        &a,
        "soc",
        json!({"action":"answer","member":1,"id":row["id"],"accept":false}),
        200,
    )
    .await;
    assert_eq!(
        read(&a, "other").await["purse"]["requests"][0]["status"],
        "cancelled"
    );
    change(&a, "soc", offer, 200).await;
    let next = outstanding(&a, "other").await;
    sqlx::query("UPDATE point_request SET expires=1 WHERE status='open'")
        .execute(&p)
        .await
        .unwrap();
    change(
        &a,
        "other",
        json!({"action":"answer","member":2,"id":next["id"],"accept":true}),
        422,
    )
    .await;
    let d = read(&a, "soc").await;
    assert!(
        d["purse"]["requests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["status"] == "expired")
    );
    assert_eq!(d["purse"]["balances"]["1"]["total"], 12);
}
