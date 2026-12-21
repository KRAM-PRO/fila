use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use fila_api::{app, init, seed};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

async fn send(app: &Router, org: &str, age: i64, body: Value) -> (u16, Value) {
    let path = if org.is_empty() {
        "/api/demo".into()
    } else {
        format!("/api/demo/{org}/{}", seed::current() - age)
    };
    let req = if body.is_null() {
        Request::get(path).body(Body::empty()).unwrap()
    } else {
        Request::post(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = to_bytes(res.into_body(), 1024 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}
async fn read(app: &Router) -> Value {
    let (status, s) = send(app, "lluna", 0, Value::Null).await;
    assert_eq!(status, 200, "{s}");
    s
}
async fn post(app: &Router, b: Value, status: u16) {
    let (s, v) = send(app, "lluna", 0, b).await;
    assert_eq!(s, status, "{v}")
}
fn payment(n: i64) -> Value {
    json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":1,"cents":n,"method":"TPV"})
}
fn cart(pass: &Value, items: Value) -> Value {
    json!({"action":"sale","key":Uuid::new_v4().to_string(),"pass":pass,"cart":items})
}
async fn demo() -> Router {
    app(init("sqlite::memory:").await.unwrap())
}
#[tokio::test]
async fn demo_scope() {
    let a = demo().await;
    let index = send(&a, "", 0, Value::Null).await.1;
    assert_eq!(index["orgs"].as_array().unwrap().len(), 3);
    assert_eq!(index["years"].as_array().unwrap().len(), 3);
    let mut total = 0;
    for org in ["lluna", "alba", "torres"] {
        total += send(&a, org, 0, Value::Null).await.1["members"]
            .as_array()
            .unwrap()
            .len()
    }
    assert_eq!(total, 500);
    assert_eq!(send(&a, "lluna", 1, payment(50)).await.0, 422);
    let state = read(&a).await;
    assert_eq!(
        send(
            &a,
            "alba",
            0,
            cart(&state["members"][0]["pass"], json!({"agua":1}))
        )
        .await
        .0,
        422
    );
}
#[tokio::test]
async fn installments_and_idempotence() {
    let a = demo().await;
    let part = payment(5000);
    post(&a, part.clone(), 200).await;
    post(&a, part.clone(), 200).await;
    let mut wrong = part;
    wrong["cents"] = json!(100);
    post(&a, wrong, 422).await;
    let d = read(&a).await;
    assert_eq!(d["fees"][0]["balance"], 0);
    assert_eq!(d["fees"][0]["paid"], 25000);
    post(&a, payment(5100), 422).await;
    let (p, q) = tokio::join!(
        send(&a, "lluna", 0, payment(5000)),
        send(&a, "lluna", 0, payment(5000))
    );
    assert_eq!(p.0 + q.0, 622);
    assert_eq!(read(&a).await["fees"][0]["balance"], 150);
}
#[tokio::test]
async fn rollback_minor_stock_and_family() {
    let a = demo().await;
    let d = read(&a).await;
    let minor = &d["members"][2]["pass"];
    let adult = &d["members"][1]["pass"];
    post(&a, cart(adult, json!({"agua":1})), 422).await;
    post(&a, payment(10000), 200).await;
    post(&a, cart(minor, json!({"agua":1,"cerveza":1})), 422).await;
    post(&a, cart(adult, json!({"agua":500})), 422).await;
    post(&a, cart(adult, json!({"cerveza":100})), 422).await;
    assert_eq!(read(&a).await["items"], d["items"]);
    let s = cart(minor, json!({"agua":2}));
    post(&a, s.clone(), 200).await;
    post(&a, s, 200).await;
    let end = read(&a).await;
    assert_eq!(end["fees"][0]["balance"], 148);
    assert_eq!(end["items"][0]["stock"], 94);
    assert_eq!(end["entries"][0]["member_id"].is_number(), true);
}
#[tokio::test]
async fn methods_and_settings() {
    let a = demo().await;
    let d = read(&a).await;
    let s = &d["season"];
    post(&a,json!({"action":"settings","accent":"#735704","emblem":"sol","methods":["Efectivo"],"starts":s["starts"],"ends":s["ends"]}),200).await;
    post(&a, payment(100), 422).await;
    post(
        &a,
        json!({"action":"enrol","people":[["Joan",false],["Anna",true]],"due":10000,"award":10}),
        200,
    )
    .await;
    assert_eq!(read(&a).await["members"].as_array().unwrap().len(), 182);
    assert_eq!(
        send(&a, "lluna", 1, Value::Null).await.1["members"]
            .as_array()
            .unwrap()
            .len(),
        180
    );
}
