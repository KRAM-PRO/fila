use super::*;
async fn read(a: &Router, u: &str) -> Value {
    call(a, &url("lluna"), u, Value::Null, 200).await.0
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    let d = read(a, u).await;
    call(
        a,
        &format!("/api/messages/lluna/{}", seed::current()),
        u,
        json!({"revision":d["revision"],"change":v}),
        status,
    )
    .await
    .0
}
async fn setup() -> (Router, sqlx::AnyPool) {
    let p = init("sqlite::memory:").await.unwrap();
    for (actor, role, m) in [
        ("admin", "admin", None),
        ("soc", "socio", Some(1)),
        ("guest", "invitado", None),
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    (app(p.clone()), p)
}
fn publish(segment: &str, due: i64) -> Value {
    json!({"action":"publish","title":"Aviso general","body":"Puertas abiertas","channels":["inbox","email","sms"],"due":due,"segment":segment,"automatic":false})
}
#[tokio::test]
async fn only_consented_targets_can_read_scheduled_news() {
    let (a, p) = setup().await;
    let pref =
        json!({"action":"preferences","channels":["email","inbox","sms"],"phone":"+34000000000"});
    change(&a, "soc", pref, 200).await;
    let scheduled = publish("socio", fila_api::auth::now() + 1800);
    change(&a, "soc", scheduled.clone(), 403).await;
    change(&a, "admin", scheduled, 200).await;
    assert!(
        read(&a, "soc").await["messages"]["inbox"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    sqlx::query("UPDATE campaign SET due=1")
        .execute(&p)
        .await
        .unwrap();
    for _ in 0..2 {
        fila_api::auth::messages::tick(&p).await.unwrap();
    }
    let d = read(&a, "soc").await;
    assert_eq!(d["messages"]["inbox"].as_array().unwrap().len(), 1);
    assert!(read(&a, "guest").await["messages"]["campaigns"].is_null());
    let change_seen = json!({"action":"seen","id":d["messages"]["inbox"][0][0]});
    change(&a, "guest", change_seen.clone(), 403).await;
    change(&a, "soc", change_seen, 200).await;
    let a1 = read(&a, "admin").await;
    assert_eq!(a1["messages"]["stats"].as_array().unwrap().len(), 3);
    assert!(!a1.to_string().contains("+34000000000"));
    change(
        &a,
        "soc",
        json!({"action":"preferences","channels":["inbox"],"phone":""}),
        200,
    )
    .await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM delivery WHERE status='withdrawn'")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(count, 2);
    call(&a, "/api/relay", "admin", json!({}), 403).await;
}
#[tokio::test]
async fn cancelled_campaign_and_invalid_segments() {
    let (a, p) = setup().await;
    change(&a, "admin", publish("unknown", 0), 422).await;
    change(&a, "admin", publish("all", 0), 200).await;
    let id = read(&a, "admin").await["messages"]["campaigns"][0]["id"].clone();
    change(&a, "admin", json!({"action":"cancel","id":id}), 200).await;
    fila_api::auth::messages::tick(&p).await.unwrap();
    assert!(
        read(&a, "guest").await["messages"]["inbox"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
#[tokio::test]
async fn inbox_poll_never_extends_idle_time() {
    let (a, p) = setup().await;
    let timestamp = fila_api::auth::now() - 600;
    sqlx::query("UPDATE access_session SET seen=$1 WHERE uid='soc'")
        .bind(timestamp)
        .execute(&p)
        .await
        .unwrap();
    let path = format!("/api/messages/lluna/{}", seed::current());
    call(&a, &path, "soc", Value::Null, 200).await;
    let seen: i64 = sqlx::query_scalar("SELECT seen FROM access_session WHERE uid='soc'")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(seen, timestamp);
    sqlx::query("UPDATE access_session SET locked=1 WHERE uid='soc'")
        .execute(&p)
        .await
        .unwrap();
    call(&a, &path, "soc", Value::Null, 403).await;
}

#[tokio::test]
async fn direct_routes_need_a_provisioned_organisation_and_a_review_is_audited() {
    let (a, p) = setup().await;
    let mut untrusted = publish("socio", 0);
    untrusted["sender"] = json!("aviso@otro.example");
    change(&a, "admin", untrusted, 422).await;
    change(
        &a,
        "soc",
        json!({"action":"preferences","channels":["email"],"phone":""}),
        200,
    )
    .await;
    change(&a, "admin", publish("socio", 0), 200).await;
    let mail: String =
        sqlx::query_scalar("SELECT id FROM delivery WHERE uid='soc' AND channel='email'")
            .fetch_one(&p)
            .await
            .unwrap();
    let review = json!({"action":"resolve_mail","id":mail,"note":"Se ha revisado con el emisor"});
    change(&a, "admin", review.clone(), 422).await;
    sqlx::query("UPDATE campaign SET sender='avisos@fila.example'")
        .execute(&p)
        .await
        .unwrap();
    sqlx::query("UPDATE delivery SET tries=1,status='review', mail_issue='invalid' WHERE id=$1")
        .bind(&mail)
        .execute(&p)
        .await
        .unwrap();
    assert!(read(&a, "soc").await["messages"]["mail"].is_null());
    change(&a, "soc", review.clone(), 403).await;
    change(&a, "admin", review.clone(), 200).await;
    change(&a, "admin", review, 422).await;
    let statuses: (String, i64) = sqlx::query_as("SELECT status,tries FROM delivery WHERE id=$1")
        .bind(&mail)
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(statuses, ("reviewed".into(), 1));
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM access_event WHERE org='lluna' AND action LIKE 'Correo revisado%'",
    )
    .fetch_one(&p)
    .await
    .unwrap();
    assert_eq!(n, 1);
}
