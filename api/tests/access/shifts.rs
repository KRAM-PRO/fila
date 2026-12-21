use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/shifts/lluna/{}", seed::current()),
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
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    sqlx::query(
        "UPDATE calendar SET begins='2020-01-01',finishes='2100-12-31' WHERE org='lluna' AND yr=$1",
    )
    .bind(seed::current())
    .execute(&p)
    .await
    .unwrap();
    app(p)
}
fn duty(uid: &str, role: &str) -> Value {
    let t = fila_api::auth::now();
    json!({"action":"create","role":role,"uid":uid,"begins":t-200,"ends":t+7200,"site":"main","meeting":""})
}
#[tokio::test]
async fn shift_does_not_remove_administration_or_leak_after_checkout() {
    let a = setup().await;
    let policy = json!({"action":"limit","uid":"admin","role":"cajero","limited":true});
    change(&a, "bar", policy.clone(), 403).await;
    change(&a, "admin", policy, 200).await;
    let d = read(&a, "admin").await;
    assert_eq!(d["rights"]["admin"], true);
    assert_eq!(d["rights"]["cash"], false);
    let id = change(&a, "admin", duty("admin", "cajero"), 200).await["id"].clone();
    assert_eq!(read(&a, "admin").await["rights"]["cash"], true);
    change(&a, "admin", duty("admin", "cocina"), 422).await;
    for enter in [true, false] {
        change(
            &a,
            "admin",
            json!({"action":"clock","id":id,"enter":enter}),
            200,
        )
        .await;
    }
    let d = read(&a, "admin").await;
    assert_eq!(d["rights"]["settings"], true);
    assert_eq!(d["rights"]["cash"], false);
    change(
        &a,
        "admin",
        json!({"action":"clock","id":id,"enter":true}),
        422,
    )
    .await;
}
#[tokio::test]
async fn voluntary_replacement_needs_approval_and_uses_availability() {
    let a = setup().await;
    let id = change(&a, "admin", duty("bar", "cajero"), 200).await["id"].clone();
    change(&a, "bar", json!({"action":"offer","id":id}), 200).await;
    let t = fila_api::auth::now();
    change(
        &a,
        "soc",
        json!({"action":"availability","begins":t,"ends":t+600,"available":false}),
        200,
    )
    .await;
    let apply = json!({"action":"apply","id":id});
    change(&a, "guest", apply.clone(), 403).await;
    change(&a, "soc", apply.clone(), 422).await;
    let key = read(&a, "soc").await["shifts"]["availability"][0][0].clone();
    change(
        &a,
        "soc",
        json!({"action":"remove_availability","id":key}),
        200,
    )
    .await;
    change(&a, "soc", apply, 200).await;
    assert_eq!(read(&a, "soc").await["rights"]["cash"], false);
    let approve = json!({"action":"approve","id":id});
    change(&a, "soc", approve.clone(), 403).await;
    change(&a, "admin", approve, 200).await;
    assert_eq!(read(&a, "soc").await["rights"]["cash"], true);
    assert_eq!(read(&a, "bar").await["rights"]["cash"], false);
    change(&a, "admin", json!({"action":"cancel","id":id}), 200).await;
    assert_eq!(read(&a, "soc").await["rights"]["cash"], false);
}
