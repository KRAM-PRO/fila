use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/visitors/lluna/{}", seed::current()),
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
        ("guest", "invitado", None),
        ("bar", "camarero", None),
        ("cash", "cajero", None),
        ("door", "acceso", None),
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    sqlx::query("INSERT INTO meeting(org,yr,id,title,place,begins,finishes,capacity) VALUES('lluna',$1,'test','Prueba','Cábila','2020-01-01T10:00','2100-12-31T22:00',1)").bind(seed::current()).execute(&p).await.unwrap();
    app(p)
}
fn policy(age: &str) -> Value {
    json!({"action":"policy","guests":{"age":age,"web":true,"cap":10000,"rate":2,"verify_hours":4}})
}
fn sale(qr: &Value, k: &str) -> Value {
    json!({"action":"sale","pass":qr,"cart":{(k):1},"key":Uuid::new_v4().to_string()})
}
#[tokio::test]
async fn visitor_web_ticket_qr_share_balance_and_claim_once() {
    let a = setup().await;
    let url_public = "/api/visitor/lluna";
    let session = "/api/visitor/alba";
    let body =
        json!({"cents":1000,"key":Uuid::new_v4().to_string(),"contact":"test@example.invalid"});
    call(&a, url_public, "", body.clone(), 403).await;
    change(&a, "admin", policy("block"), 200).await;
    let result = call(&a, url_public, "", body.clone(), 200).await.0;
    call(&a, url_public, "", body, 422).await;
    let qr = &result["pass"];
    assert_eq!(result["balance"], 20);
    let ticket = change(&a, "cash", json!({"action":"lookup","pass":qr}), 200).await;
    assert_eq!(qr, &ticket["pass"]);
    call(&a, session, "", json!({"pass":qr}), 422).await;
    let before = read(&a, "admin").await["club"]["calendar"][0]["consumed"]
        .as_i64()
        .unwrap();
    let s = sale(qr, "agua");
    call(&a, &url("lluna"), "bar", s.clone(), 200).await;
    call(&a, &url("lluna"), "bar", s.clone(), 200).await;
    let web = call(&a, url_public, "", json!({"pass":qr}), 200).await.0;
    assert_eq!(web["balance"], 19);
    assert_eq!(
        read(&a, "admin").await["club"]["calendar"][0]["consumed"],
        before + 1
    );
    assert!(!web.to_string().contains("example.invalid"));
    change(&a, "guest", json!({"action":"link","pass":qr}), 200).await;
    change(&a, "guest", json!({"action":"link","pass":qr}), 403).await;
    assert_eq!(
        read(&a, "guest").await["visitors"]["visitors"][0]["pass"],
        *qr
    );
    assert!(
        !read(&a, "cash")
            .await
            .to_string()
            .contains(qr.as_str().unwrap())
    );
    let rev = read(&a, "admin").await["revision"].clone();
    call(&a,&format!("/api/pos/lluna/{}",seed::current()),"admin",json!({"revision":rev,"change":{"action":"refund","id":s["key"],"reason":"Error en barra","restock":true}}),200).await;
    assert_eq!(
        read(&a, "admin").await["club"]["calendar"][0]["consumed"],
        before
    );
    assert_eq!(
        call(&a, url_public, "", json!({"pass":qr}), 200).await.0["balance"],
        20
    );
}
#[tokio::test]
async fn alcohol_needs_verification_and_minors_always_blocked() {
    let a = setup().await;
    let qr=change(&a,"cash",json!({"action":"purchase","pass":"","method":"Efectivo","contact":"","cents":1500,"link":false}),200).await["pass"].clone();
    call(&a, &url("lluna"), "bar", sale(&qr, "cerveza"), 422).await;
    change(&a, "admin", policy("desk"), 200).await;
    let age = |v: &str| json!({"action":"verify","pass":qr,"age":v});
    change(&a, "cash", age("adult"), 200).await;
    call(&a, &url("lluna"), "bar", sale(&qr, "cerveza"), 200).await;
    change(&a, "cash", age("minor"), 200).await;
    change(&a, "cash", age("adult"), 403).await;
    change(&a, "admin", policy("each"), 200).await;
    let mut order = sale(&qr, "cerveza");
    order["options"] = json!({"checked":true,"method":"Puntos","expected":0,"expected_points":2,"applied":{},"meeting":"","place":"","note":"","mobile":false});
    call(&a, &url("lluna"), "bar", order, 422).await;
}
#[tokio::test]
async fn event_tickets_capacity_exits_and_reentry() {
    let a = setup().await;
    let rule = |reentry: bool| json!({"action":"door","meeting":"test","rule":{"price":500,"paid":false,"pass_only":false,"reentry":reentry,"advance":true}});
    change(&a, "admin", rule(false), 200).await;
    let issue = json!({"action":"issue","meeting":"test","description":"Asistente","method":"TPV"});
    let qr = change(&a, "guest", issue.clone(), 200).await["pass"].clone();
    change(&a, "cash", issue, 422).await;
    let scan = |pass: &Value, enter: bool| json!({"action":"scan","meeting":"test","pass":pass,"enter":enter});
    let member = read(&a, "soc").await["members"][0]["pass"].clone();
    change(&a, "guest", scan(&qr, true), 403).await;
    assert_eq!(change(&a, "door", scan(&qr, true), 200).await["inside"], 1);
    change(&a, "door", scan(&qr, true), 422).await;
    change(&a, "door", scan(&member, true), 422).await;
    change(&a, "door", scan(&qr, false), 200).await;
    change(&a, "door", scan(&qr, true), 422).await;
    change(&a, "admin", rule(true), 200).await;
    assert_eq!(change(&a, "door", scan(&qr, true), 200).await["inside"], 1);
    assert!(
        !read(&a, "door")
            .await
            .to_string()
            .contains(qr.as_str().unwrap())
    );
}

#[tokio::test]
async fn unused_entry_refund_requires_open_drawer_even_after_policy_change() {
    let a = setup().await;
    let pos = format!("/api/pos/lluna/{}", seed::current());
    let mut till = Value::Null;
    for command in [
        json!({"action":"integration","enabled":true}),
        json!({"action":"open","site":"main","cents":1000}),
    ] {
        let rev = read(&a, "admin").await["revision"].clone();
        till = call(
            &a,
            &pos,
            "admin",
            json!({"revision":rev,"change":command}),
            200,
        )
        .await
        .0["id"]
            .clone();
    }
    change(&a,"admin",json!({"action":"door","meeting":"test","rule":{"price":500,"paid":false,"pass_only":false,"reentry":false,"advance":true}}),200).await;
    change(&a,"admin",json!({"action":"issue","meeting":"test","description":"Asistente","method":"Efectivo","till":till}),200).await;
    let data = read(&a, "admin").await;
    let entry = &data["visitors"]["tickets"][0]["id"];
    assert_eq!(data["pos"]["tills"][0]["expected"], 1500);
    call(
        &a,
        &pos,
        "admin",
        json!({"revision":data["revision"],"change":{"action":"integration","enabled":false}}),
        200,
    )
    .await;
    change(&a, "admin", json!({"action":"revoke","id":entry}), 422).await;
    change(
        &a,
        "admin",
        json!({"action":"revoke","id":entry,"till":till}),
        200,
    )
    .await;
    let data = read(&a, "admin").await;
    assert_eq!(data["pos"]["tills"][0]["expected"], 1000);
    assert_eq!(data["pos"]["tills"][0]["breakdown"]["refund"], -500);
}
