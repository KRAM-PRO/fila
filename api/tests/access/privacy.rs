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
