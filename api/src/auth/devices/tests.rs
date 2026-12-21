use super::*;

async fn setup(kind: &str) -> (AnyPool, Vault, i64) {
    let pool = crate::init("sqlite::memory:").await.unwrap();
    let y = crate::seed::current();
    sqlx::query("UPDATE workspace_mode SET mode='local'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO print_device(org,yr,id,label,kind,site,zone,width,automatic,fingerprint,created) VALUES('lluna',$1,'d','Caja',$2,'main','Plancha',58,0,'key',$3)")
        .bind(y).bind(kind).bind(now()).execute(&pool).await.unwrap();
    (pool, Vault::temporary(), y)
}
async fn queue(pool: &AnyPool, y: i64, document: &str, age: i64) {
    sqlx::query(
        "INSERT INTO print_job VALUES('lluna',$1,'d','job',$2,'ref','staff',$3,'pending',$3)",
    )
    .bind(y)
    .bind(document)
    .bind(now() - age)
    .execute(pool)
    .await
    .unwrap();
}
async fn visitor(pool: &AnyPool, y: i64, key: &Vault) -> String {
    let pass = format!("G-{}", token());
    sqlx::query("INSERT INTO visitor(org,yr,id,fingerprint,secret,contact,balance,created) VALUES('lluna',$1,'ref',$2,$3,'',60,$4)")
        .bind(y).bind(digest(&pass)).bind(key.seal(pass.as_bytes()).unwrap()).bind(now()).execute(pool).await.unwrap();
    pass
}
#[tokio::test]
async fn qr_only_once_and_idempotent_receipt() {
    let (p, v, y) = setup("private").await;
    let pass = visitor(&p, y, &v).await;
    queue(&p, y, "visitor", 0).await;
    assert!(poll(&p, &v, "other", Poll::Next).await.is_err());
    let first = poll(&p, &v, "key", Poll::Next).await.unwrap();
    assert_eq!(first["job"]["data"]["qr"], pass);
    assert!(poll(&p, &v, "key", Poll::Next).await.unwrap()["job"].is_null());
    for _ in 0..2 {
        poll(
            &p,
            &v,
            "key",
            Poll::Finish {
                id: "job".into(),
                written: true,
            },
        )
        .await
        .unwrap();
    }
    assert!(
        poll(
            &p,
            &v,
            "key",
            Poll::Finish {
                id: "job".into(),
                written: false
            }
        )
        .await
        .is_err()
    );
    sqlx::query("UPDATE print_device SET revoked=1")
        .execute(&p)
        .await
        .unwrap();
    assert!(poll(&p, &v, "key", Poll::Next).await.is_err());
}
#[tokio::test]
async fn blocked_wallet_expired_and_wrong_kind_never_print() {
    for (kind, age, blocked) in [
        ("private", 0, 1_i64),
        ("ticket", 0, 0),
        ("private", TTL + 1, 0),
    ] {
        let (p, v, y) = setup(kind).await;
        visitor(&p, y, &v).await;
        sqlx::query("UPDATE visitor SET blocked=$1")
            .bind(blocked)
            .execute(&p)
            .await
            .unwrap();
        queue(&p, y, "visitor", age).await;
        assert!(poll(&p, &v, "key", Poll::Next).await.unwrap()["job"].is_null());
    }
}
#[tokio::test]
async fn kitchen_limits_lines_to_zone_without_totals() {
    let (p, v, y) = setup("kitchen").await;
    let detail = json!([{"label":"Arroz","zone":"Plancha","allergens":"Apio","quantity":2,"cents":0,"points":12},
                      {"label":"Agua","zone":"Barra","allergens":"","quantity":1,"cents":250,"points":0}]);
    sqlx::query("INSERT INTO sale_ticket(org,yr,id,number,member,operator,site,till,meeting,instant,channel,place,detail,note,points,cents,method,payload) VALUES('lluna',$1,'ref',55,0,'u','main','','',$2,'bar','Mesa 4',$3,'',12,250,'Efectivo','')")
        .bind(y).bind(now()).bind(detail.to_string()).execute(&p).await.unwrap();
    sqlx::query("INSERT INTO kitchen(org,yr,ticket,zone,status,changed,changes) VALUES('lluna',$1,'ref','Plancha','queued',$2,'[]')")
        .bind(y).bind(now()).execute(&p).await.unwrap();
    queue(&p, y, "sale", 0).await;
    let lines = poll(&p, &v, "key", Poll::Next).await.unwrap()["job"]["data"]["lines"].to_string();
    assert!(lines.contains("Arroz") && lines.contains("Apio"));
    assert!(!lines.contains("Agua") && !lines.contains("EUR"));
}

#[tokio::test]
async fn only_the_updated_station_gets_a_replacement_and_pending_versions_coalesce() {
    let (p, v, y) = setup("kitchen").await;
    sqlx::query("UPDATE print_device SET automatic=1")
        .execute(&p)
        .await
        .unwrap();
    let detail = json!([{"sku":"rice","label":"Arroz","zone":"Plancha","allergens":"Apio","quantity":1,"cents":200,"points":0}]);
    sqlx::query("INSERT INTO sale_ticket(org,yr,id,number,member,operator,site,till,meeting,instant,channel,place,detail,note,points,cents,method,payload) VALUES('lluna',$1,'ref',55,0,'u','main','','',$2,'bar','Mesa 4',$3,'',0,200,'Efectivo','')")
        .bind(y).bind(now()).bind(detail.to_string()).execute(&p).await.unwrap();
    sqlx::query("INSERT INTO kitchen(org,yr,ticket,zone,status,changed,changes,prep_items,edit_no) VALUES('lluna',$1,'ref','Plancha','working',$2,'[]',$3,2)")
        .bind(y).bind(now()).bind(json!({"rice":"Muy hecho"}).to_string()).execute(&p).await.unwrap();
    let mut c = p.acquire().await.unwrap();
    revise(&mut c, "lluna", y, "ref", "main", "Frío")
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM print_job")
            .fetch_one(&mut *c)
            .await
            .unwrap(),
        0
    );
    for _ in 0..2 {
        revise(&mut c, "lluna", y, "ref", "main", "Plancha")
            .await
            .unwrap();
    }
    drop(c);
    let next = poll(&p, &v, "key", Poll::Next).await.unwrap();
    let lines = next["job"]["data"]["lines"].to_string();
    assert!(lines.contains("CAMBIO v2") && lines.contains("Muy hecho") && lines.contains("Apio"));
    assert!(!lines.contains("EUR"));
    assert!(poll(&p, &v, "key", Poll::Next).await.unwrap()["job"].is_null());
    let mut c = p.acquire().await.unwrap();
    revise(&mut c, "lluna", y, "ref", "main", "Plancha")
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM print_job")
            .fetch_one(&mut *c)
            .await
            .unwrap(),
        2
    );
}
