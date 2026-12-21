use super::*;
async fn setup() -> (Router, sqlx::AnyPool) {
    let p = init("sqlite::memory:").await.unwrap();
    for (actor, role, m) in [
        ("admin", "admin", None),
        ("ana", "socio", Some(1)),
        ("child", "socio", Some(3)),
        ("bar", "camarero", None),
    ] {
        common::fixture(&p, actor, role, m).await;
    }
    (app(p.clone()), p)
}
async fn change(a: &Router, u: &str, v: Value, status: u16) -> Value {
    call(a, "/api/privacy/lluna", u, v, status).await.0
}
fn field(kind: &str, audience: &str) -> Value {
    json!({"action":"define","label":"Excursión de pruebas","kind":kind,"audience":audience,"days":20})
}
fn save(id: &Value, s: i64, v: &str) -> Value {
    json!({"action":"save","field":id,"subject":s,"value":v,"accepted":true})
}
#[tokio::test]
async fn guardian_consent_requires_active_family_and_named_signature() {
    let (a, p) = setup().await;
    let def = field("guardian", "admin");
    change(&a, "ana", def.clone(), 403).await;
    let d = change(&a, "admin", def, 200).await;
    let id = &d["fields"][0]["id"];
    change(&a, "child", save(id, 3, "child"), 403).await;
    change(&a, "ana", save(id, 2, "ana"), 403).await;
    change(&a, "ana", save(id, 3, "otro"), 422).await;
    let r = change(&a, "ana", save(id, 3, "ana"), 200).await;
    let val = &r["records"][0]["id"];
    let read = json!({"action":"read","id":val});
    change(&a, "bar", read.clone(), 403).await;
    call(&a, "/api/privacy/torres", "admin", read.clone(), 403).await;
    assert_eq!(
        change(&a, "admin", read.clone(), 200).await["details"]["value"],
        "ana"
    );
    change(&a, "ana", json!({"action":"withdraw","id":val}), 200).await;
    change(&a, "admin", read, 403).await;
    sqlx::query("UPDATE access_session SET terminal='lluna' WHERE uid='bar'")
        .execute(&p)
        .await
        .unwrap();
    change(&a, "bar", json!({"action":"list"}), 403).await;
}
#[tokio::test]
async fn private_encrypted_fields_export_expiry_and_approved_erasure() {
    let (a, p) = setup().await;
    let d = change(&a, "admin", field("document", "self"), 200).await;
    let id = &d["fields"][0]["id"];
    change(&a, "ana", save(id, 0, "invalid"), 422).await;
    let data = "JVBERi0xLjQKZmlsYQo=";
    let v = change(&a, "ana", save(id, 0, data), 200).await;
    let sealed: String = sqlx::query_scalar("SELECT sealed FROM privacy_record")
        .fetch_one(&p)
        .await
        .unwrap();
    assert!(!sealed.contains(data));
    let read = json!({"action":"read","id":v["records"][0]["id"]});
    change(&a, "admin", read.clone(), 403).await;
    assert_eq!(
        change(&a, "ana", json!({"action":"export"}), 200).await["details"]["records"][0]["value"],
        data
    );
    let req = change(&a, "ana", json!({"action":"request"}), 200).await;
    change(&a, "ana", save(id, 0, data), 422).await;
    let erase = json!({"action":"erase","id":req["requests"][0][0]});
    change(&a, "bar", erase.clone(), 403).await;
    change(&a, "admin", erase, 200).await;
    change(&a, "ana", read, 403).await;
    change(&a, "ana", save(id, 0, data), 200).await;
    sqlx::query("UPDATE privacy_record SET expires=0")
        .execute(&p)
        .await
        .unwrap();
    assert_eq!(
        change(&a, "ana", json!({"action":"list"}), 200).await["records"],
        json!([])
    );
    fila_api::auth::privacy::purge(&p).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM privacy_record")
            .fetch_one(&p)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn named_receipt_preserves_reviewed_text_and_child_only_for_its_audience() {
    let (a, p) = setup().await;
    let mut def = field("guardian", "self");
    def["declaration"] = json!("Autorizo la excursión.\nRegreso a las 18 h.");
    let d = change(&a, "admin", def, 200).await;
    let id = &d["fields"][0]["id"];
    let result = change(&a, "ana", save(id, 3, "ana"), 200).await;
    let evidence = &result["details"];
    let stmt = &evidence["statement"];
    assert_eq!(stmt["method"], "name");
    assert_eq!(stmt["subject"], 3);
    assert_eq!(stmt["name"], "ana");
    assert_eq!(stmt["field_id"], *id);
    assert_eq!(stmt["season"], seed::current());
    assert_eq!(
        stmt["declaration"],
        "Autorizo la excursión.\nRegreso a las 18 h."
    );
    assert_eq!(
        evidence["expires"].as_i64().unwrap() - evidence["signed_at"].as_i64().unwrap(),
        20 * 86400
    );
    let read = json!({"action":"read","id":evidence["id"]});
    change(&a, "admin", read.clone(), 403).await;
    change(&a, "child", read.clone(), 403).await;
    change(&a, "admin", json!({"action":"retire","id":id}), 200).await;
    change(&a, "ana", save(id, 3, "ana"), 422).await;
    assert_eq!(change(&a, "ana", read, 200).await["details"], *evidence);
    let sealed: String = sqlx::query_scalar("SELECT sealed FROM privacy_record")
        .fetch_one(&p)
        .await
        .unwrap();
    assert!(!sealed.contains("Autorizo"));
    assert_eq!(
        change(&a, "ana", json!({"action":"export"}), 200).await["details"]["records"][0],
        *evidence
    );
}

#[tokio::test]
async fn required_passkey_has_no_named_fallback_and_expires_with_its_session() {
    let (a, p) = setup().await;
    let mut def = field("text", "self");
    def["require_key"] = json!(true);
    change(&a, "admin", def.clone(), 422).await;
    def["kind"] = json!("guardian");
    let d = change(&a, "admin", def, 200).await;
    let id = &d["fields"][0]["id"];
    let mut answer = save(id, 3, "ana");
    change(&a, "ana", answer.clone(), 422).await;
    answer["prepare"] = json!(true);
    change(&a, "ana", answer.clone(), 422).await;
    answer["prepare"] = json!(false);
    answer["approval"] = json!({"ticket":"x".repeat(43),"credential":{}});
    change(&a, "ana", answer, 422).await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM privacy_record")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query(
        "INSERT INTO privacy_approval(org,uid,sid,field_id,ticket_hash,sealed,expires)
        VALUES ('lluna','ana','ana',$1,'fixture','placeholder',0)",
    )
    .bind(id.as_str().unwrap())
    .execute(&p)
    .await
    .unwrap();
    sqlx::query("DELETE FROM access_session WHERE sid='ana'")
        .execute(&p)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM privacy_approval")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn personal_archive_limits_guest_and_staff_history_to_the_account() {
    let (a, p) = setup().await;
    for (owner, points) in [("ana", 22_i64), ("bar", 11_i64)] {
        sqlx::query(
            "INSERT INTO visitor(org,yr,id,fingerprint,secret,contact,owner,balance,created)
            VALUES('lluna',$1,$2,$2,'not-for-export','',$2,$3,10)",
        )
        .bind(seed::current())
        .bind(owner)
        .bind(points)
        .execute(&p)
        .await
        .unwrap();
        sqlx::query("INSERT INTO visitor_move VALUES('lluna',$1,$2,$2,10,$3,500,'Efectivo')")
            .bind(seed::current())
            .bind(owner)
            .bind(points)
            .execute(&p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO sale_ticket(org,yr,id,number,member,operator,site,till,meeting,instant,channel,place,detail,note,points,cents,method,payload,guest)
            VALUES('lluna',$1,$2,$3,0,'bar','main','','',10,'bar','','[]','private note',$3,0,'Puntos','not-for-export',$2)")
            .bind(seed::current()).bind(owner).bind(90000+points).execute(&p).await.unwrap();
    }
    for (uid, points) in [("ana", 22_i64), ("bar", 11_i64)] {
        let v = change(&a, uid, json!({"action":"export"}), 200).await;
        let archive = &v["details"];
        assert_eq!(archive["format"], "fila.personal.v2");
        assert_eq!(archive["guest_wallets"].as_array().unwrap().len(), 1);
        assert_eq!(archive["guest_movements"][0]["points"], points);
        assert!(!archive.to_string().contains("not-for-export"));
        assert!(!archive.to_string().contains("private note"));
        if uid == "bar" {
            assert_eq!(archive["tickets"].as_array().unwrap().len(), 1);
            assert_eq!(archive["tickets"][0]["number"], 90000 + points);
            assert_eq!(archive["fees"], json!([]));
        }
    }
}

async fn cases(a: &Router, actor: &str, body: Value, status: u16) -> Value {
    call(a, "/api/privacy-cases", actor, body, status).await.0
}
fn case_request(topics: &[&str]) -> Value {
    json!({"action":"ask","org":"lluna","topics":topics,"note":"Texto privado de la solicitud"})
}
fn decide(id: &Value, ticket: &Value, applied: &[&str]) -> Value {
    json!({"action":"resolve","org":"lluna","id":id,"ticket":ticket,"applied":applied,
        "reply":"Texto privado de la respuesta administrativa","days":15,"confirmed":true})
}

#[tokio::test]
async fn scoped_cases_check_review_and_deliver_private_receipts() {
    let (a, p) = setup().await;
    let field = change(&a, "admin", field("text", "self"), 200).await;
    let value = save(&field["fields"][0]["id"], 0, "texto no compartido");
    change(&a, "ana", value.clone(), 200).await;
    let ask = case_request(&["documents", "photo"]);
    let created = cases(&a, "ana", ask.clone(), 200).await;
    let id = &created["id"];
    cases(&a, "ana", ask, 422).await;
    change(&a, "ana", value, 422).await;
    change(&a, "admin", json!({"action":"erase","id":id}), 403).await;
    let read = json!({"action":"read","org":"lluna","id":id});
    cases(&a, "bar", read.clone(), 403).await;
    cases(
        &a,
        "ana",
        json!({"action":"read","org":"torres","id":id}),
        403,
    )
    .await;
    let queue = json!({"action":"queue","org":"lluna"});
    cases(&a, "bar", queue.clone(), 403).await;
    assert!(
        !cases(&a, "admin", queue, 200)
            .await
            .to_string()
            .contains("Texto privado")
    );
    let review = json!({"action":"review","id":id,"org":"lluna"});
    let first = cases(&a, "admin", review.clone(), 200).await;
    assert!(!first.to_string().contains("texto no compartido"));
    cases(&a, "admin", decide(id, &first["ticket"], &["contact"]), 403).await;
    sqlx::query(
        "INSERT INTO credential(org,member,photo) VALUES('lluna',1,'new')
        ON CONFLICT(org,member) DO UPDATE SET photo='new'",
    )
    .execute(&p)
    .await
    .unwrap();
    cases(
        &a,
        "admin",
        decide(id, &first["ticket"], &["documents"]),
        422,
    )
    .await;
    let second = cases(&a, "admin", review, 200).await;
    let action = decide(id, &second["ticket"], &["documents"]);
    let result = cases(&a, "admin", action.clone(), 200).await;
    assert_eq!(result["record"]["result"], "partial");
    cases(&a, "admin", action, 422).await;
    assert_eq!(
        cases(&a, "ana", read.clone(), 200).await["record"],
        result["record"]
    );
    let archive = change(&a, "ana", json!({"action":"export"}), 200).await;
    assert_eq!(archive["details"]["privacy_cases"][0], result["record"]);
    assert_eq!(archive["details"]["records"], json!([]));
    let sealed: String = sqlx::query_scalar("SELECT sealed FROM privacy_case WHERE id=$1")
        .bind(id.as_str().unwrap())
        .fetch_one(&p)
        .await
        .unwrap();
    assert!(!sealed.contains("Texto privado"));
    let photo: String =
        sqlx::query_scalar("SELECT photo FROM credential WHERE member=1 AND org='lluna'")
            .fetch_one(&p)
            .await
            .unwrap();
    assert_eq!(photo, "new");
    sqlx::query("UPDATE privacy_case SET created=1,reviewed=1,closed=1,expires=2")
        .execute(&p)
        .await
        .unwrap();
    cases(&a, "ana", read, 403).await;
    fila_api::auth::privacy::purge(&p).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM privacy_case")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn account_receives_response_after_departure_without_member_access() {
    let (a, _) = setup().await;
    let created = cases(&a, "ana", case_request(&["contact", "other"]), 200).await;
    let id = &created["id"];
    let review = json!({"action":"review","id":id,"org":"lluna"});
    let old = cases(&a, "admin", review.clone(), 200).await;
    call(
        &a,
        "/api/team/lluna",
        "admin",
        json!({"action":"remove","uid":"ana"}),
        200,
    )
    .await;
    change(&a, "ana", json!({"action":"list"}), 403).await;
    cases(&a, "admin", decide(id, &old["ticket"], &["contact"]), 422).await;
    let next = cases(&a, "admin", review, 200).await;
    assert_eq!(next["allowed"], json!(["other"]));
    cases(&a, "admin", decide(id, &next["ticket"], &["contact"]), 403).await;
    cases(&a, "admin", decide(id, &next["ticket"], &["other"]), 200).await;
    let mine = cases(&a, "ana", json!({"action":"mine"}), 200).await;
    assert_eq!(mine["rows"][0]["id"], *id);
    let response = cases(
        &a,
        "ana",
        json!({"action":"read","id":id,"org":"lluna"}),
        200,
    )
    .await;
    assert_eq!(response["record"]["result"], "partial");
    cases(&a, "ana", case_request(&["documents"]), 403).await;
}

#[tokio::test]
async fn communication_erasure_respects_the_inbox_and_other_accounts() {
    let (a, p) = setup().await;
    sqlx::query(
        "INSERT INTO contact_opt(org,uid,channels,phone,changed) VALUES
        ('lluna','ana','sms,web','sealed',1),('lluna','bar','inbox,email','',1)",
    )
    .execute(&p)
    .await
    .unwrap();
    let req = cases(&a, "ana", case_request(&["alerts"]), 200).await;
    let id = &req["id"];
    let review = cases(
        &a,
        "admin",
        json!({"action":"review","id":id,"org":"lluna"}),
        200,
    )
    .await;
    let done = cases(&a, "admin", decide(id, &review["ticket"], &["alerts"]), 200).await;
    assert_eq!(done["record"]["result"], "done");
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT channels,phone FROM contact_opt WHERE org='lluna'
        AND uid IN ('ana','bar') ORDER BY uid",
    )
    .fetch_all(&p)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            (String::new(), String::new()),
            ("inbox,email".to_string(), String::new())
        ]
    );
    let again = cases(&a, "ana", case_request(&["alerts"]), 200).await;
    let withdraw = json!({"action":"withdraw","org":"lluna","id":again["id"]});
    cases(&a, "bar", withdraw.clone(), 403).await;
    cases(&a, "ana", withdraw, 200).await;
    sqlx::query("UPDATE access_session SET terminal='lluna' WHERE uid='bar'")
        .execute(&p)
        .await
        .unwrap();
    cases(&a, "bar", json!({"action":"mine"}), 403).await;
}
