mod common;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use common::init;
use fila_api::{app, seed};
use serde_json::{Value, json};
use totp_rs::TOTP;
use tower::ServiceExt;
use uuid::Uuid;
async fn call(a: &Router, p: &str, s: &str, data: Value, status: u16) -> (Value, String) {
    let mut req = if data.is_null() {
        Request::get(p)
    } else {
        Request::post(p)
    };
    req = req
        .header("x-fila-client", "web")
        .header("content-type", "application/json")
        .header("cookie", format!("fila_session={s}"));
    let resp = a
        .clone()
        .oneshot(req.body(Body::from(data.to_string())).unwrap())
        .await
        .unwrap();
    let code = resp.status().as_u16();
    assert_eq!(resp.headers()["x-fila-origin"], "KSI-FILA-C62D-47E3");
    assert_eq!(resp.headers()["cache-control"], "private, no-store");
    let cookie = resp
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap())
        .unwrap_or("");
    if !cookie.is_empty() {
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"))
    }
    let key = cookie
        .split(';')
        .next()
        .unwrap()
        .trim_start_matches("fila_session=")
        .to_owned();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        code,
        status,
        "{p} {}",
        value.get("error").unwrap_or(&Value::Null)
    );
    (value, key)
}
fn url(org: &str) -> String {
    format!("/api/demo/{org}/{}", seed::current())
}
#[tokio::test]
async fn role_and_household_boundaries() {
    let pool = init("sqlite::memory:").await.unwrap();
    for (id, role, member) in [
        ("ana", "socio", Some(1)),
        ("child", "socio", Some(3)),
        ("bar", "camarero", None),
        ("cash", "cajero", None),
        ("door", "acceso", None),
        ("owner", "admin", None),
        ("food", "cocina", None),
        ("guest", "invitado", None),
    ] {
        common::fixture(&pool, id, role, member).await;
    }
    let a = app(pool.clone());
    let p = &url("lluna");
    call(&a, p, "", Value::Null, 401).await;
    call(&a, &url("alba"), "ana", Value::Null, 403).await;
    let (data, _) = call(&a, p, "ana", Value::Null, 200).await;
    assert_eq!(data["fees"].as_array().unwrap().len(), 1);
    assert_eq!(data["members"].as_array().unwrap().len(), 3);
    assert_eq!(data["members"][1]["pass"], "");
    let child = call(&a, p, "child", Value::Null, 200).await.0;
    assert_eq!(child["members"][0]["pass"], "");
    let payment = |member, method: &str| json!({"action":"payment","key":Uuid::new_v4().to_string(),"member":member,"cents":100,"method":method});
    call(&a, p, "ana", payment(4, "TPV"), 403).await;
    call(&a, p, "ana", payment(1, "Efectivo"), 403).await;
    call(&a, p, "child", payment(3, "TPV"), 403).await;
    call(&a, p, "ana", payment(1, "TPV"), 200).await;
    call(&a, p, "cash", payment(1, "Efectivo"), 200).await;
    let cash = call(&a, p, "cash", Value::Null, 200).await.0;
    assert!(
        cash["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["pass"] == "")
    );
    for who in ["bar", "food", "guest", "door"] {
        let d = call(&a, p, who, Value::Null, 200).await.0;
        for key in ["entries", "members", "fees"] {
            assert_eq!(d[key], json!([]))
        }
        call(&a, p, who, payment(1, "TPV"), 403).await;
    }
    let qr = data["members"][0]["pass"].clone();
    call(&a, "/api/check/lluna", "door", json!({"pass":qr}), 200).await;
    call(&a, "/api/check/lluna", "bar", json!({"pass":qr}), 403).await;
    let sale =
        || json!({"action":"sale","key":Uuid::new_v4().to_string(),"pass":qr,"cart":{"agua":1}});
    call(&a, p, "owner", payment(1, "Domiciliación").clone(), 200).await;
    call(&a, p, "cash", sale(), 403).await;
    call(&a, p, "bar", sale(), 422).await;
    call(&a, "/api/team/lluna", "bar", Value::Null, 403).await;
    call(
        &a,
        "/api/team/lluna",
        "owner",
        json!({"action":"update","uid":"bar","assignment":{"roles":["acceso"]}}),
        200,
    )
    .await;
    call(&a, p, "bar", sale(), 403).await;
    call(
        &a,
        "/api/team/lluna",
        "owner",
        json!({"action":"remove","uid":"ana"}),
        200,
    )
    .await;
    call(&a, p, "ana", Value::Null, 403).await;
}
#[tokio::test]
async fn session_timeout_and_csrf() {
    let pool = init("sqlite::memory:").await.unwrap();
    common::fixture(&pool, "a", "admin", None).await;
    let a = app(pool.clone());
    let resp = a
        .clone()
        .oneshot(
            Request::post("/api/auth/logout")
                .header("cookie", "fila_session=a")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
    let resp = a
        .clone()
        .oneshot(
            Request::post("/api/auth/logout")
                .header("cookie", "fila_session=a")
                .header("x-fila-client", "web")
                .header("Origin", "https://example.invalid")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 403);
    sqlx::query("UPDATE access_session SET seen=0")
        .execute(&pool)
        .await
        .unwrap();
    call(&a, "/api/demo", "a", Value::Null, 401).await;
}
#[tokio::test]
async fn first_owner_mfa_invites_multi_org_and_revocation() {
    let pool = init("sqlite::memory:").await.unwrap();
    let a = app(pool.clone());
    let mail = "owner@example.invalid";
    let pwd = Uuid::new_v4().to_string();
    let start = call(&a, "/api/auth/start", "", json!({"email":mail}), 200)
        .await
        .0;
    let totp = TOTP::from_url(start["uri"].as_str().unwrap()).unwrap();
    let reg = |code: &str| json!({"email":mail,"name":"Primera cuenta","ticket":start["ticket"],"password":pwd,"code":code});
    call(&a, "/api/auth/register", "", reg("invalid"), 422).await;
    let (receipt, root) = call(
        &a,
        "/api/auth/register",
        "",
        reg(&totp.generate_current().unwrap()),
        200,
    )
    .await;
    assert_eq!(receipt["codes"].as_array().unwrap().len(), 6);
    let info = call(&a, "/api/demo", &root, Value::Null, 200).await.0;
    assert_eq!(info["user"]["root"], true);
    call(
        &a,
        "/api/organizations",
        &root,
        json!({"org":"nova","label":"Filà Nova","starts":"2026-02-01","ends":"2027-04-04"}),
        200,
    )
    .await;
    let d = call(&a, &url("nova"), &root, Value::Null, 200).await.0;
    assert_eq!(d["members"], json!([]));
    let login = |c: &str| json!({"email":mail,"password":pwd,"code":c});
    let (step, s) = call(&a, "/api/auth/login", "", login(""), 200).await;
    assert_eq!(step["factor"], true);
    assert!(s.is_empty());
    let rescue = receipt["codes"][0].as_str().unwrap();
    let (_, second) = call(&a, "/api/auth/login", "", login(rescue), 200).await;
    call(&a, "/api/auth/login", "", login(rescue), 422).await;
    let account = call(&a, "/api/auth/account", &root, Value::Null, 200)
        .await
        .0;
    let other = account["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["current"] == false)
        .unwrap();
    call(
        &a,
        "/api/auth/account",
        &root,
        json!({"action":"revoke","sid":other["sid"]}),
        200,
    )
    .await;
    call(&a, "/api/demo", &second, Value::Null, 401).await;
    let addr = "socio@example.invalid";
    let invite = |role: &str| json!({"action":"invite","email":addr,"assignment":{"roles":[role],"member":1}});
    let invitation = call(&a, "/api/team/lluna", &root, invite("socio"), 200)
        .await
        .0;
    let (_, member) = call(
        &a,
        "/api/auth/register",
        "",
        json!({"email":addr,"name":"Prueba","password":pwd,"invitation":invitation["invitation"]}),
        200,
    )
    .await;
    call(&a, "/api/invitations", &member, invitation, 422).await;
    let mut assignment = invite("camarero");
    assignment["assignment"]["grants"] = json!(["catalog", "settings"]);
    let inv = call(&a, "/api/team/alba", &root, assignment, 200).await.0;
    call(&a, "/api/invitations", &member, inv, 200).await;
    let orgs = call(&a, "/api/demo", &member, Value::Null, 200).await.0;
    assert_eq!(orgs["orgs"].as_array().unwrap().len(), 2);
    assert_eq!(orgs["orgs"][0]["rights"]["wallet"], true);
    assert_eq!(orgs["orgs"][1]["rights"]["bar"], true);
    assert_eq!(orgs["orgs"][1]["rights"]["settings"], true);
    assert_eq!(orgs["orgs"][0]["rights"]["settings"], false);
    assert_eq!(orgs["orgs"][1]["rights"]["catalog"], true);
    call(
        &a,
        "/api/auth/key",
        &member,
        json!({"action":"enrol","password":pwd}),
        200,
    )
    .await;
    call(
        &a,
        "/api/auth/account",
        &member,
        json!({"action":"pin","current":pwd,"pin":"829351"}),
        200,
    )
    .await;
    call(
        &a,
        "/api/auth/account",
        &root,
        json!({"action":"lock","org":"alba"}),
        200,
    )
    .await;
    call(&a, "/api/demo", &root, Value::Null, 401).await;
    let (_, staff) = call(
        &a,
        "/api/auth/pin",
        &root,
        json!({"email":addr,"pin":"829351"}),
        200,
    )
    .await;
    call(&a, &url("lluna"), &staff, Value::Null, 403).await;
    let restricted = call(&a, &url("alba"), &staff, Value::Null, 200).await.0;
    assert_eq!(restricted["rights"]["catalog"], false);
    assert_eq!(restricted["rights"]["settings"], false);
    assert_eq!(restricted["rights"]["bar"], true);
    call(&a, "/api/auth/account", &staff, Value::Null, 403).await;
    call(&a, "/api/auth/logout", &staff, json!({}), 200).await;
    call(&a, "/api/demo", &staff, Value::Null, 401).await;
}

#[tokio::test]
async fn delegated_permissions_are_scoped_and_can_be_removed() {
    let pool = init("sqlite::memory:").await.unwrap();
    common::fixture(&pool, "owner", "admin", None).await;
    common::fixture(&pool, "cook", "cocina", None).await;
    let a = app(pool.clone());
    let path = "/api/team/lluna";
    let p = &url("lluna");
    let edit = |grants: Value| json!({"action":"update","uid":"cook","assignment":{"roles":["cocina"],"grants":grants}});
    let add = json!({"action":"product","id":"","label":"Paella","category":"Comida","stock":7,"cost":2,"original":0});
    call(&a, p, "cook", add.clone(), 403).await;
    call(&a, path, "owner", edit(json!(["root"])), 422).await;
    call(&a, path, "owner", edit(json!(["enrol"])), 422).await;
    let before = call(&a, "/api/auth/status", "cook", Value::Null, 200)
        .await
        .0;
    call(&a, path, "owner", edit(json!(["catalog"])), 200).await;
    let after = call(&a, "/api/auth/status", "cook", Value::Null, 200)
        .await
        .0;
    assert_ne!(before["revision"], after["revision"]);
    call(&a, p, "cook", add.clone(), 200).await;
    let group = call(&a, path, "owner", Value::Null, 200).await.0;
    let cook = group["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["uid"] == "cook")
        .unwrap();
    assert_eq!(cook["grants"], json!(["catalog"]));
    let limited = call(&a, p, "cook", Value::Null, 200).await.0;
    assert_eq!(limited["rights"]["settings"], false);
    assert_eq!(limited["members"], json!([]));
    call(&a, path, "cook", Value::Null, 403).await;
    call(&a, &url("alba"), "cook", add.clone(), 403).await;
    call(&a, path, "owner", edit(json!([])), 200).await;
    call(&a, p, "cook", add, 403).await;
}

#[tokio::test]
async fn revoked_and_expired_invitations_cannot_create_accounts() {
    let pool = init("sqlite::memory:").await.unwrap();
    common::fixture(&pool, "owner", "admin", None).await;
    let a = app(pool.clone());
    let path = "/api/team/lluna";
    let mail = "miembro@example.invalid";
    let invite = json!({"action":"invite","email":mail,"assignment":{"roles":["cajero"],"grants":["enrol"]}});
    let register = |inv: &Value| json!({"name":"Prueba","email":mail,"password":Uuid::new_v4().to_string(),"invitation":inv["invitation"]});
    let token = call(&a, path, "owner", invite.clone(), 200).await.0;
    let list = call(&a, path, "owner", Value::Null, 200).await.0;
    call(
        &a,
        path,
        "owner",
        json!({"action":"cancel","id":list["invites"][0][0]}),
        200,
    )
    .await;
    call(&a, "/api/auth/register", "", register(&token), 422).await;
    let expired = call(&a, path, "owner", invite.clone(), 200).await.0;
    sqlx::query("UPDATE invitation SET expires=0")
        .execute(&pool)
        .await
        .unwrap();
    call(&a, "/api/auth/register", "", register(&expired), 422).await;
    let fresh = call(&a, path, "owner", invite, 200).await.0;
    let (_, s) = call(&a, "/api/auth/register", "", register(&fresh), 200).await;
    let orgs = call(&a, "/api/demo", &s, Value::Null, 200).await.0;
    assert_eq!(orgs["orgs"][0]["rights"]["enrol"], true);
    assert_eq!(orgs["orgs"][0]["rights"]["catalog"], false);
}

#[path = "access/platform.rs"]
mod platform;

#[path = "access/club.rs"]
mod club;

#[path = "access/billing.rs"]
mod billing;
#[path = "access/inventory.rs"]
mod inventory;
#[path = "access/pos.rs"]
mod pos;
#[path = "access/visitors.rs"]
mod visitors;
#[path = "access/wallet.rs"]
mod wallet;

#[path = "access/shifts.rs"]
mod shifts;

#[path = "access/finance.rs"]
mod finance;

#[path = "access/messages.rs"]
mod messages;

#[path = "access/offline.rs"]
mod offline;

#[tokio::test]
async fn local_workspace_starts_empty_and_prevents_sample_or_simulated_card() {
    let p = fila_api::init_workspace("sqlite::memory:", false)
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_org")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(n, 0);
    sqlx::query("INSERT INTO account(uid,email,name,password_hash,created,root,factor) VALUES('pilot','pilot@example.invalid','Piloto','',0,1,'fixture')").execute(&p).await.unwrap();
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
    use sha2::{Digest, Sha256};
    let hash = B64.encode(Sha256::digest("pilot"));
    sqlx::query("INSERT INTO access_session(digest,sid,uid,device,created,seen) VALUES ($1,'pilot','pilot','test',$2,$2)").bind(hash).bind(fila_api::auth::now()).execute(&p).await.unwrap();
    let a = app(p);
    let mut new = json!({"org":"piloto","label":"Filà piloto","starts":"2026-09-01","ends":"2027-08-31","sample":true});
    call(&a, "/api/organizations", "pilot", new.clone(), 403).await;
    new["sample"] = json!(false);
    call(&a, "/api/organizations", "pilot", new, 200).await;
    call(&a, "/api/showcase/piloto", "pilot", Value::Null, 403).await;
    call(
        &a,
        "/api/showcase/piloto",
        "pilot",
        json!({"year":seed::current(),"role":"camarero"}),
        403,
    )
    .await;
    let d = call(&a, &url("piloto"), "pilot", Value::Null, 200).await.0;
    assert_eq!(d["rights"]["tpv"], false);
    assert!(d["members"].as_array().unwrap().is_empty());
    assert!(d["items"].as_array().unwrap().is_empty());
}
#[tokio::test]
async fn workspace_type_cannot_be_swapped() {
    let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
    std::fs::create_dir(&root).unwrap();
    let path = root.join("workspace.sqlite");
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let p = fila_api::init_workspace(&url, false).await.unwrap();
    p.close().await;
    assert!(fila_api::init_workspace(&url, true).await.is_err());
    let p = fila_api::init_workspace(&url, false).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_org")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(n, 0);
    p.close().await;
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
#[path = "access/privacy.rs"]
mod privacy;

#[tokio::test]
async fn demo_views_require_existing_administration_and_leave_memberships_unchanged() {
    let pool = init("sqlite::memory:").await.unwrap();
    common::fixture(&pool, "owner", "admin", None).await;
    common::fixture(&pool, "bar", "camarero", None).await;
    common::fixture(&pool, "linked", "socio", Some(1)).await;
    sqlx::query("INSERT INTO membership(org,uid,roles) VALUES('alba','owner','admin')")
        .execute(&pool)
        .await
        .unwrap();
    let a = app(pool.clone());
    let endpoint = "/api/showcase/lluna";
    let view =
        |role: &str, member: i64| json!({"year":seed::current(),"role":role,"member":member});
    call(&a, endpoint, "bar", Value::Null, 403).await;
    call(&a, endpoint, "bar", view("admin", 0), 403).await;
    call(&a, endpoint, "owner", view("root", 0), 422).await;
    call(&a, endpoint, "owner", view("socio", 1), 422).await;
    let choices = call(&a, endpoint, "owner", Value::Null, 200).await.0;
    let member = choices["members"][0][0].as_i64().unwrap();
    assert_ne!(member, 1);
    for role in [
        "socio", "camarero", "cajero", "acceso", "cocina", "invitado",
    ] {
        call(
            &a,
            endpoint,
            "owner",
            view(role, if role == "socio" { member } else { 0 }),
            200,
        )
        .await;
        let index = call(&a, "/api/demo", "owner", Value::Null, 200).await.0;
        assert_eq!(index["orgs"].as_array().unwrap().len(), 1);
        let org = &index["orgs"][0];
        assert_eq!(org["rights"]["roles"], json!([role]));
        assert_eq!(org["rights"]["admin"], false);
        assert_eq!(org["rights"]["settings"], false);
        assert_eq!(org["rights"]["catalog"], false);
        call(&a, "/api/team/lluna", "owner", Value::Null, 403).await;
        call(&a, "/api/auth/account", "owner", Value::Null, 403).await;
        call(&a, &url("alba"), "owner", Value::Null, 403).await;
    }
    call(&a, endpoint, "owner", view("admin", 0), 200).await;
    call(&a, "/api/team/lluna", "owner", Value::Null, 200).await;
    let unchanged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM membership WHERE roles='admin' AND uid='owner' AND member_id IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unchanged, 2);
    sqlx::query("UPDATE org_policy SET sample=0 WHERE org='lluna'")
        .execute(&pool)
        .await
        .unwrap();
    call(&a, endpoint, "owner", view("socio", member), 403).await;
    call(&a, "/api/showcase/alba", "owner", view("cajero", 0), 200).await;
    call(&a, "/api/auth/logout", "owner", json!({}), 200).await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_view")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
