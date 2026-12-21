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

async fn desk_action(a: &Router, module: &str, actor: &str, change: Value, status: u16) -> Value {
    let revision = read(a, actor).await["revision"].clone();
    call(
        a,
        &format!("/api/{module}/lluna/{}", seed::current()),
        actor,
        json!({"revision":revision,"change":change}),
        status,
    )
    .await
    .0
}

#[tokio::test]
async fn integrated_till_counts_manual_fee_once_and_returns_on_new_opening() {
    let pool = init("sqlite::memory:").await.unwrap();
    for (actor, role) in [("admin", "admin"), ("cash", "cajero"), ("other", "cajero")] {
        common::fixture(&pool, actor, role, None).await;
    }
    let a = app(pool);
    let first = open(&a).await;
    let enable = json!({"action":"integration","enabled":true});
    change(&a, "cash", enable.clone(), 403).await;
    change(&a, "admin", enable, 200).await;
    let mut rules = read(&a, "admin").await["billing"]["rules"].clone();
    rules["cash"] = json!("manual");
    desk_action(
        &a,
        "billing",
        "admin",
        json!({"action":"rules","rules":rules}),
        200,
    )
    .await;
    let path = url("lluna");
    let mut body = json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"method":"Efectivo","cents":750});
    call(&a, &path, "cash", body.clone(), 422).await;
    body["till"] = first.clone();
    call(&a, &path, "other", body.clone(), 403).await;
    let payment = call(&a, &path, "cash", body.clone(), 200).await.0;
    assert_eq!(payment["pending"], true);
    assert_eq!(call(&a, &path, "cash", body, 200).await.0["repeated"], true);
    let data = read(&a, "cash").await;
    assert_eq!(data["pos"]["tills"][0]["expected"], 2750);
    assert!(data["pos"]["linked"].is_null());
    let reference = &payment["reference"];
    desk_action(
        &a,
        "billing",
        "admin",
        json!({"action":"confirm","reference":reference,"reason":"Comprobación de caja"}),
        200,
    )
    .await;
    assert_eq!(read(&a, "cash").await["pos"]["tills"][0]["expected"], 2750);
    change(
        &a,
        "cash",
        json!({"action":"close","id":first,"cents":2750,"note":""}),
        200,
    )
    .await;
    change(
        &a,
        "admin",
        json!({"action":"integration","enabled":false}),
        200,
    )
    .await;
    let mut refund = json!({"action":"return","reference":reference,"reason":"Anulación de prueba","till":first});
    desk_action(&a, "billing", "admin", refund.clone(), 422).await;
    let second = open(&a).await;
    refund["till"] = second.clone();
    desk_action(&a, "billing", "admin", refund.clone(), 200).await;
    desk_action(&a, "billing", "admin", refund, 422).await;
    let state = read(&a, "admin").await;
    let tills = state["pos"]["tills"].as_array().unwrap();
    assert_eq!(
        tills.iter().find(|t| t["id"] == first).unwrap()["expected"],
        2750
    );
    assert_eq!(
        tills.iter().find(|t| t["id"] == second).unwrap()["expected"],
        1250
    );
}

#[tokio::test]
async fn integrated_till_separates_bar_members_and_guests() {
    let a = setup().await;
    let till = open(&a).await;
    change(
        &a,
        "admin",
        json!({"action":"integration","enabled":true}),
        200,
    )
    .await;
    call(&a, &url("lluna"), "bar", purchase(&a, false).await, 200).await;
    let mut rules = read(&a, "admin").await["purse"]["rules"].clone();
    rules["reload"] = json!("fixed");
    desk_action(
        &a,
        "wallet",
        "admin",
        json!({"action":"rules","rules":rules}),
        200,
    )
    .await;
    let mut reload =
        json!({"action":"reload","member":1,"cents":1000,"package":0,"method":"TPV","till":till});
    desk_action(&a, "wallet", "cash", reload.clone(), 422).await;
    reload["method"] = json!("Efectivo");
    desk_action(&a, "wallet", "cash", reload, 200).await;
    desk_action(&a,"visitors","cash",json!({"action":"purchase","pass":"","method":"Efectivo","contact":"","cents":1500,"link":false,"till":till}),200).await;
    let state = read(&a, "admin").await;
    let drawer = &state["pos"]["tills"][0];
    assert_eq!(
        drawer["breakdown"],
        json!({"bar":280,"member":1000,"guest":1500})
    );
    assert_eq!(drawer["expected"], 4780);
    assert!(
        read(&a, "soc").await["pos"]["tills"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn kitchen_corrections_are_zone_scoped_private_and_do_not_repeat_the_sale() {
    let a = setup().await;
    let y = seed::current();
    let mut rule = read(&a, "admin").await["pos"]["config"]["rules"]["*/"].clone();
    rule["mobile"] = json!(true);
    change(
        &a,
        "admin",
        json!({"action":"rules","rule":rule,"site":"*","meeting":""}),
        200,
    )
    .await;
    desk_action(&a,"inventory","admin",json!({"action":"spec","sku":"bocata","price":500,"pack":1,"minimum":1,"cost":200,"zone":"Plancha","allergens":"Gluten","controlled":true,"recipe":{}}),200).await;
    let mut body = purchase(&a, true).await;
    body["cart"]["bocata"] = json!(1);
    body["options"]["applied"]["bocata"] = json!(4);
    body["options"]["expected_points"] = json!(7);
    call(&a, &url("lluna"), "soc", body.clone(), 200).await;
    let original = read(&a, "admin").await;
    let id = body["key"].clone();
    let step = |zone: &str, next: &str, n: i64| json!({"action":"step","id":id,"zone":zone,"status":next,"note":"","version":n});
    for zone in ["Frío", "Plancha"] {
        change(&a, "chef", step(zone, "working", 0), 200).await;
        change(&a, "chef", step(zone, "ready", 0), 200).await;
    }
    let board = "/api/board/lluna";
    let progress = format!("/api/pos/lluna/{y}/pickup");
    let history = format!("/api/pos/lluna/{y}/history");
    let selector = json!({"id":id,"zone":"Plancha"});
    assert_eq!(
        call(&a, board, "", Value::Null, 200).await.0["orders"],
        json!([[1, "ready"]])
    );
    let edit = |sku: &str, note: &str, version: i64, status: &str| json!({"action":"amend","id":id,"zone":"Plancha","status":status,"sku":sku,"note":note,"version":version});
    let first = edit("bocata", "Pan tostado", 0, "ready");
    for account in ["cash", "soc"] {
        change(&a, account, first.clone(), 403).await;
    }
    change(&a, "bar", edit("agua", "Fría", 0, "ready"), 422).await;
    change(&a, "bar", first.clone(), 200).await;
    change(&a, "bar", first, 422).await;
    assert_eq!(
        call(&a, board, "", Value::Null, 200).await.0,
        json!({"orders":[[1,"working"]]})
    );
    let pickup = call(&a, &progress, "soc", Value::Null, 200).await.0;
    assert_eq!(pickup["orders"][0]["progress"], "working");
    assert!(!pickup.to_string().contains("tostado"));
    assert_eq!(
        call(&a, &progress, "kid", Value::Null, 200).await.0["orders"],
        json!([])
    );
    let buyer = read(&a, "soc").await;
    assert!(!buyer["pos"]["jobs"].to_string().contains("tostado"));
    assert!(buyer["pos"]["jobs"][0].get("prep").is_none());
    let chef = read(&a, "chef").await;
    let jobs = chef["pos"]["jobs"].as_array().unwrap();
    let hot = jobs.iter().find(|j| j["zone"] == "Plancha").unwrap();
    assert_eq!(hot["prep"]["items"]["bocata"], "Pan tostado");
    assert_eq!(hot["status"], "working");
    assert_eq!(
        jobs.iter().find(|j| j["zone"] == "Frío").unwrap()["status"],
        "ready"
    );
    change(&a, "chef", step("Plancha", "ready", 1), 422).await;
    change(&a, "bar", edit("bocata", "", 1, "working"), 200).await;
    let ack = |n: i64| json!({"action":"confirm_changes","id":id,"zone":"Plancha","version":n});
    change(&a, "chef", ack(1), 422).await;
    change(&a, "bar", ack(2), 403).await;
    change(&a, "chef", ack(2), 200).await;
    change(&a, "chef", ack(2), 422).await;
    change(&a, "chef", step("Plancha", "ready", 1), 422).await;
    change(&a, "chef", step("Plancha", "ready", 2), 200).await;
    assert_eq!(
        call(&a, &progress, "soc", Value::Null, 200).await.0["orders"][0]["progress"],
        "ready"
    );
    change(&a, "bar", step("Plancha", "served", 2), 200).await;
    change(&a, "bar", edit("bocata", "Otra", 2, "served"), 422).await;
    change(&a, "bar", step("Frío", "served", 0), 200).await;
    call(&a, &history, "soc", selector.clone(), 403).await;
    let timeline = call(&a, &history, "admin", selector.clone(), 200).await.0;
    assert_eq!(timeline["steps"][3]["sku"], "bocata");
    assert_eq!(timeline["steps"][4]["before"], "Pan tostado");
    assert_eq!(timeline["steps"][5]["kind"], "confirm");
    assert!(timeline["steps"][5]["actor"].is_string());
    let crew = call(&a, &history, "chef", selector, 200).await.0;
    assert!(crew["steps"][5].get("actor").is_none());
    let after = read(&a, "admin").await;
    assert_eq!(after["pos"]["tickets"], original["pos"]["tickets"]);
    assert_eq!(
        after["inventory"]["locations"],
        original["inventory"]["locations"]
    );
    assert_eq!(after["fees"][0]["balance"], original["fees"][0]["balance"]);
    assert_eq!(
        call(&a, board, "", Value::Null, 200).await.0["orders"],
        json!([])
    );
}
