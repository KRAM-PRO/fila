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

#[tokio::test]
async fn preview_is_read_only_scoped_and_counts_accounts_across_channels() {
    let (a, p) = setup().await;
    change(
        &a,
        "soc",
        json!({"action":"preferences","channels":["inbox","web"],"phone":""}),
        200,
    )
    .await;
    let draft = json!({"title":"Cambio de hora","body":"La música empieza a las seis.","segment":"all","channels":["web","inbox","email"],"automatic":false,"due":0});
    let preview = json!({"action":"preview_campaign","draft":draft});
    change(&a, "guest", preview.clone(), 403).await;
    let before = read(&a, "admin").await["revision"].clone();
    let data = change(&a, "admin", preview.clone(), 200).await;
    let after = read(&a, "admin").await;
    assert_eq!(before, after["revision"]);
    assert!(
        after["messages"]["campaigns"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(data["reach"]["channels"]["web"], 1);
    assert_eq!(
        data["reach"]["deliveries"].as_i64().unwrap(),
        data["reach"]["people"].as_i64().unwrap() + 1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM delivery")
            .fetch_one(&p)
            .await
            .unwrap(),
        0
    );
    let mut send = draft.clone();
    send["action"] = json!("publish");
    send["expected"] = data["expected"].clone();
    change(
        &a,
        "soc",
        json!({"action":"preferences","channels":["web"],"phone":""}),
        200,
    )
    .await;
    change(&a, "admin", send.clone(), 422).await;
    change(
        &a,
        "soc",
        json!({"action":"preferences","channels":["web","inbox"],"phone":""}),
        200,
    )
    .await;
    send["expected"] = change(&a, "admin", preview, 200).await["expected"].clone();
    change(&a, "admin", send, 200).await;
    let inbox = read(&a, "soc").await["messages"].clone();
    assert_eq!(inbox["inbox"].as_array().unwrap().len(), 2);
    assert!(inbox.get("reach").is_none());
    change(
        &a,
        "soc",
        json!({"action":"seen","id":inbox["inbox"][0][0]}),
        200,
    )
    .await;
    let admin = read(&a, "admin").await["messages"].clone();
    let id = admin["campaigns"][0]["id"].as_str().unwrap();
    assert_eq!(admin["reach"][id]["people"], data["reach"]["people"]);
    assert_eq!(admin["reach"][id]["read"], 1);
    assert_eq!(admin["reach"][id]["app_read"], 1);
    assert_eq!(admin["reach"][id]["first"], data["reach"]);
}

#[tokio::test]
async fn event_target_is_deduplicated_and_recalculated_before_distribution() {
    let (a, p) = setup().await;
    let y = seed::current();
    sqlx::query("INSERT INTO meeting(org,yr,id,title,place,begins,finishes,capacity) VALUES('lluna',$1,'fiesta','Fiesta','Plaza','2020-01-01T10:00','2100-12-31T22:00',100)")
        .bind(y).execute(&p).await.unwrap();
    sqlx::query("INSERT INTO booking VALUES('lluna',$1,'fiesta',1)")
        .bind(y)
        .execute(&p)
        .await
        .unwrap();
    sqlx::query("INSERT INTO event_pass(org,yr,meeting,id,hash,issuer,owner,description,cents,method,issued) VALUES('lluna',$1,'fiesta','entry','hash','soc','soc','Entrada',0,'Gratis',1)")
        .bind(y).execute(&p).await.unwrap();
    sqlx::query("INSERT INTO duty(org,yr,id,duty_role,begins,ends,site,meeting,assignee) VALUES('lluna',$1,'staff','cajero',10,20,'main','fiesta','admin')")
        .bind(y).execute(&p).await.unwrap();
    let draft = |group: &str| {
        json!({"title":"Ensayo","body":"A las 18 h","segment":group,"meeting":"fiesta",
        "channels":["inbox"],"automatic":false,"due":fila_api::auth::now()+1800})
    };
    for group in ["booking", "ticket", "participants", "staff"] {
        let selected = change(
            &a,
            "admin",
            json!({"action":"preview_campaign","draft":draft(group)}),
            200,
        )
        .await;
        assert_eq!(selected["reach"]["selected"], 1);
    }
    change(
        &a,
        "admin",
        json!({"action":"preview_campaign","draft":draft("all")}),
        422,
    )
    .await;
    let mut send = draft("participants");
    send["action"] = json!("publish");
    change(&a, "admin", send, 200).await;
    sqlx::query("DELETE FROM booking WHERE meeting='fiesta'")
        .execute(&p)
        .await
        .unwrap();
    sqlx::query("UPDATE event_pass SET revoked=1 WHERE id='entry'")
        .execute(&p)
        .await
        .unwrap();
    sqlx::query("UPDATE campaign SET due=1")
        .execute(&p)
        .await
        .unwrap();
    fila_api::auth::messages::tick(&p).await.unwrap();
    let data = read(&a, "admin").await;
    let first = &data["messages"]["campaigns"][0];
    assert_eq!(first["automatic"], "done");
    assert_eq!(
        data["messages"]["reach"][first["id"].as_str().unwrap()]["first"]["people"],
        0
    );
    assert!(
        read(&a, "soc").await["messages"]["inbox"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    sqlx::query("UPDATE meeting SET cancelled=1 WHERE id='fiesta'")
        .execute(&p)
        .await
        .unwrap();
    change(
        &a,
        "admin",
        json!({"action":"preview_campaign","draft":draft("staff")}),
        422,
    )
    .await;
}
#[tokio::test]
async fn phone_change_prevents_retargeting_a_relay_retry() {
    let (a, p) = setup().await;
    let phone = |n: &str| json!({"action":"preferences","channels":["sms"],"phone":n});
    change(&a, "soc", phone("+34000000001"), 200).await;
    change(&a, "admin", publish("socio", 0), 200).await;
    sqlx::query("UPDATE delivery SET status='sending',tries=1,retry=1 WHERE channel='sms'")
        .execute(&p)
        .await
        .unwrap();
    change(&a, "soc", phone("+34000000002"), 200).await;
    fila_api::auth::messages::tick(&p).await.unwrap();
    let state: (String, i64) =
        sqlx::query_as("SELECT status,stop_retry FROM delivery WHERE channel='sms'")
            .fetch_one(&p)
            .await
            .unwrap();
    assert_eq!(state, ("withdrawn".into(), 1));
    let mine = read(&a, "soc").await["messages"]["choices"].clone();
    assert_eq!(mine.as_array().unwrap().len(), 2);
    assert!(!mine.to_string().contains("+34"));
    assert!(
        read(&a, "admin").await["messages"]["choices"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
