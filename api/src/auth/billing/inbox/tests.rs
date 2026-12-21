use super::*;
const CODE: &str = "210004180200051332";
const REF: &str = "F000000000000001";

fn document(id: &str, credit: bool) -> folder::Document {
    let d = crate::auth::billing::today().to_string().replace('-', "");
    let day = &d[2..];
    let sign = if credit { 2 } else { 1 };
    let start = if credit { 0 } else { 10000 };
    let end = 10000 - start;
    let lines = [
        format!("11{CODE}{day}{day}2{start:014}9782{:<29}", "FILA"),
        format!("22    0418{day}{day}01123{sign}000000000100000000000001            {id:16}"),
        format!(
            "33{CODE}{:05}{start:014}{:05}{end:014}2{end:014}978    ",
            i64::from(!credit),
            i64::from(credit)
        ),
        format!("88{}000003{}", "9".repeat(18), " ".repeat(54)),
    ];
    assert!(lines.iter().all(|v| v.len() == 80));
    let bytes = lines.join("\r\n").into_bytes();
    folder::Document {
        checksum: format!("{:x}", Sha256::digest(&bytes)),
        bytes,
        stamp: Uuid::new_v4().to_string(),
    }
}

async fn fixture(mode: &str) -> (AnyPool, Vault, Inbox) {
    let pool = crate::init("sqlite::memory:").await.unwrap();
    let key = Vault::temporary();
    let y = crate::seed::current();
    let stamp = now();
    let day = today().to_string();
    let ch = Uuid::new_v4().to_string();
    sqlx::query("UPDATE workspace_mode SET mode='local'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE demo_fee SET paid=0,due=10000,balance=0,award=50 WHERE org='lluna' AND yr=$1 AND household=1").bind(y).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO bank_account(org,id,label,fingerprint,ending,secret) VALUES('lluna','a','Cuenta',$1,'1332','')").bind(digest(CODE)).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO bank_inbox(org,yr,account,channel,mode,actor,changed) VALUES('lluna',$1,'a',$2,$3,'admin',$4)").bind(y).bind(&ch).bind(mode).bind(stamp).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO debit_batch VALUES('lluna',$1,'FILA-A','a',$2,10000,1,$3,'')")
        .bind(y)
        .bind(day)
        .bind(stamp)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO debit_submission VALUES('lluna',$1,'FILA-A','a','admin',$2,'','receipt')",
    )
    .bind(y)
    .bind(stamp)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO receipt(org,yr,ref,household,member,cents,method,status,rule,created,batch) VALUES('lluna',$1,$2,1,1,10000,'Domiciliación','sent','bank',$3,'FILA-A')").bind(y).bind(REF).bind(stamp).execute(&pool).await.unwrap();
    let source = sqlx::query_as("SELECT * FROM bank_inbox WHERE channel=$1")
        .bind(&ch)
        .fetch_one(&pool)
        .await
        .unwrap();
    (pool, key, source)
}
async fn count(pool: &AnyPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}
#[tokio::test]
async fn positive_posted_once_returns_await_review() {
    let (pool, key, feed) = fixture("credits").await;
    let mut credit = document(REF, true);
    receive(&pool, &key, &feed, "system", &credit)
        .await
        .unwrap();
    receive(&pool, &key, &feed, "system", &credit)
        .await
        .unwrap();
    credit.stamp = Uuid::new_v4().to_string();
    receive(&pool, &key, &feed, "system", &credit)
        .await
        .unwrap();
    receive(&pool, &key, &feed, "system", &document(REF, false))
        .await
        .unwrap();
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM bank_delivery").await, 3);
    assert_eq!(
        count(&pool, "SELECT SUM(duplicates) FROM bank_delivery").await,
        1
    );
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM bank_line").await, 2);
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_allocation").await,
        1
    );
    assert_eq!(count(&pool,"SELECT balance FROM demo_fee WHERE org='lluna' AND household=1 ORDER BY yr DESC LIMIT 1").await,50);
}
#[tokio::test]
async fn review_only_has_no_ledger_effect_and_revocation_stops_late_delivery() {
    let (pool, key, feed) = fixture("read").await;
    receive(&pool, &key, &feed, "system", &document(REF, true))
        .await
        .unwrap();
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_allocation").await,
        0
    );
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_line WHERE ref=''").await,
        1
    );
    sqlx::query("UPDATE bank_inbox SET mode='off',channel='new'")
        .execute(&pool)
        .await
        .unwrap();
    receive(&pool, &key, &feed, "system", &document(REF, false))
        .await
        .unwrap();
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM bank_delivery").await, 1);
}
#[tokio::test]
async fn incorrect_account_and_missing_submission_do_not_close_a_receipt() {
    let (pool, key, feed) = fixture("credits").await;
    let mut wrong = document(REF, true);
    wrong.bytes = String::from_utf8(wrong.bytes)
        .unwrap()
        .replace(CODE, "210004180200051339")
        .into_bytes();
    wrong.checksum = format!("{:x}", Sha256::digest(&wrong.bytes));
    receive(&pool, &key, &feed, "system", &wrong).await.unwrap();
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM bank_line").await, 0);
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_delivery WHERE issue<>''").await,
        1
    );
    sqlx::query("DELETE FROM debit_submission")
        .execute(&pool)
        .await
        .unwrap();
    receive(&pool, &key, &feed, "system", &document(REF, true))
        .await
        .unwrap();
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_line WHERE ref=''").await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT COUNT(*) FROM bank_allocation").await,
        0
    );
}
#[test]
fn legacy_encoding_is_explicit() {
    assert_eq!(folder::decode(&[0xF1, 0x80]).unwrap(), "ñ€");
    assert!(folder::decode(&[0x81]).is_err());
}
#[cfg(unix)]
#[test]
fn folder_ignores_partial_files_and_refuses_links() {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    let path = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(Uuid::new_v4().to_string());
    let id = Uuid::new_v4().to_string();
    let dir = path.join(&id);
    fs::create_dir_all(&dir).unwrap();
    for p in [&path, &dir] {
        fs::set_permissions(p, fs::Permissions::from_mode(0o750)).unwrap();
    }
    for file in ["documento.n43", "otro.part"] {
        let p = dir.join(file);
        fs::write(&p, b"abc").unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o640)).unwrap();
    }
    symlink(dir.join("otro.part"), dir.join("enlace.n43")).unwrap();
    let found = folder::scan(&path, &id, &Default::default());
    assert_eq!(found.documents.len(), 1);
    assert!(!found.issue.is_empty());
    let known = [found.documents[0].stamp.clone()].into_iter().collect();
    assert!(folder::scan(&path, &id, &known).documents.is_empty());
    fs::remove_dir_all(&path).unwrap();
}
