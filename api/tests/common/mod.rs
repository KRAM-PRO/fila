#![allow(dead_code)]
use axum::{
    Router,
    extract::Request,
    http::HeaderValue,
    middleware::{Next, from_fn},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use fila_api::{app, auth::now};
use sha2::{Digest, Sha256};
use sqlx::AnyPool;
pub async fn fixture(pool: &AnyPool, id: &str, role: &str, member: Option<i64>) {
    let mail = format!("{id}@example.invalid");
    sqlx::query("INSERT INTO account(uid,email,name,password_hash,created) VALUES($1,$2,$1,'',0)")
        .bind(id)
        .bind(mail)
        .execute(pool)
        .await
        .unwrap();
    let hash = B64.encode(Sha256::digest(id.as_bytes()));
    sqlx::query("INSERT INTO access_session(digest,sid,uid,device,created,seen) VALUES ($1,$2,$2,'test',$3,$3)").bind(hash).bind(id).bind(now()).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO membership(org,uid,roles,member_id) VALUES('lluna',$1,$2,$3)")
        .bind(id)
        .bind(role)
        .bind(member)
        .execute(pool)
        .await
        .unwrap();
}
pub async fn demo() -> Router {
    let db = init("sqlite::memory:").await.unwrap();
    fixture(&db, "operator", "admin", None).await;
    sqlx::query("INSERT INTO membership(org,uid,roles) SELECT org,'operator','admin' FROM demo_org WHERE org<>'lluna'").execute(&db).await.unwrap();
    app(db).layer(from_fn(|mut r: Request, next: Next| async move {
        r.headers_mut()
            .insert("cookie", HeaderValue::from_static("fila_session=operator"));
        r.headers_mut()
            .insert("x-fila-client", HeaderValue::from_static("web"));
        next.run(r).await
    }))
}

pub async fn init(url: &str) -> Result<AnyPool, Box<dyn std::error::Error>> {
    if url == "sqlite::memory:"
        && let Ok(db) = std::env::var("FILA_TEST_DATABASE_URL")
    {
        assert!(db.starts_with("postgres://") || db.starts_with("postgresql://"));
        let schema = format!("fila_test_{}", uuid::Uuid::new_v4().simple());
        let p = sqlx::PgPool::connect(&db).await?;
        sqlx::query(&format!("CREATE SCHEMA {schema}"))
            .execute(&p)
            .await?;
        p.close().await;
        let separator = if db.contains('?') { '&' } else { '?' };
        return fila_api::init(&format!("{db}{separator}options[search_path]={schema}")).await;
    }
    fila_api::init(url).await
}
