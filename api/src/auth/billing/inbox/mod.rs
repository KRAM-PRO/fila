use super::*;
use std::path::{Path, PathBuf};
mod folder;
#[cfg(test)]
mod tests;
fn root() -> Option<PathBuf> {
    if !cfg!(unix) {
        return None;
    }
    let path = PathBuf::from(std::env::var_os("FILA_N43_DIR")?);
    (path.is_absolute() && path.parent().is_some()).then_some(path)
}

#[derive(FromRow, Serialize)]
struct Inbox {
    #[serde(skip)]
    org: String,
    #[serde(skip)]
    yr: i64,
    account: String,
    channel: String,
    mode: String,
    changed: i64,
    checked: i64,
    issue: String,
}
#[derive(FromRow, Serialize)]
struct Delivery {
    account: String,
    checksum: String,
    received: i64,
    mode: String,
    added: i64,
    duplicates: i64,
    matched: i64,
    issue: String,
}
pub(super) async fn overview(l: &mut Ledger<'_>) -> Result<Value> {
    let rows = sqlx::query_as::<_, Inbox>(
        "SELECT * FROM bank_inbox WHERE org=$1 AND yr=$2 ORDER BY account",
    )
    .bind(l.org)
    .bind(l.yr)
    .fetch_all(&mut *l.c)
    .await?;
    let files = sqlx::query_as::<_, Delivery>(
        "SELECT * FROM bank_delivery WHERE org=$1 AND yr=$2 ORDER BY received DESC,stamp LIMIT 100",
    )
    .bind(l.org)
    .bind(l.yr)
    .fetch_all(&mut *l.c)
    .await?;
    Ok(json!({"available":root().is_some(),"channels":rows,"files":files}))
}

pub(super) async fn configure(
    l: &mut Ledger<'_>,
    u: &User,
    account: &str,
    mode: &str,
) -> Result<()> {
    require(local(l.c).await? && u.terminal.is_empty() && u.preview_org.is_empty())?;
    ensure(
        matches!(mode, "off" | "read" | "credits"),
        "Elige una modalidad de recepción.",
    )?;
    ensure(
        mode == "off" || root().is_some(),
        "La recepción de Norma 43 no está habilitada en el servidor.",
    )?;
    let exists: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM bank_account WHERE org=$1 AND id=$2")
            .bind(l.org)
            .bind(account)
            .fetch_one(&mut *l.c)
            .await?;
    ensure(exists == 1, "Cuenta no encontrada.")?;
    let prior: Option<String> =
        sqlx::query_scalar("SELECT mode FROM bank_inbox WHERE org=$1 AND yr=$2 AND account=$3")
            .bind(l.org)
            .bind(l.yr)
            .bind(account)
            .fetch_optional(&mut *l.c)
            .await?;
    ensure(
        prior.as_deref().unwrap_or("off") != mode,
        "La cuenta ya tiene esa modalidad de recepción.",
    )?;
    // Rotate the route on every change. In particular a directory provisioned for
    // read-only imports can never start confirming payments without a new handoff.
    sqlx::query("INSERT INTO bank_inbox(org,yr,account,channel,mode,actor,changed) VALUES($1,$2,$3,$4,$5,$6,$7)
 ON CONFLICT(org,yr,account) DO UPDATE SET mode=excluded.mode,channel=excluded.channel,actor=excluded.actor,changed=excluded.changed,checked=0,issue=''")
   .bind(l.org).bind(l.yr).bind(account).bind(Uuid::new_v4().to_string()).bind(mode).bind(&u.uid).bind(now()).execute(&mut *l.c).await?;
    Ok(())
}

pub(super) async fn manual(
    pool: &AnyPool,
    vault: &Vault,
    org: &str,
    yr: i64,
    u: &User,
    account: &str,
) -> Output {
    let folder = root().ok_or(invalid(
        "La recepción de Norma 43 no está habilitada en el servidor.",
    ))?;
    let source = {
        let mut db = pool.acquire().await?;
        let r = team::scope(&mut db, u, org).await?;
        require(r.admin && u.terminal.is_empty() && local(&mut db).await?)?;
        ensure(
            club::active(&mut db, org).await? == yr,
            "Selecciona la temporada activa.",
        )?;
        sqlx::query_as::<_, Inbox>(
            "SELECT * FROM bank_inbox WHERE org=$1 AND yr=$2 AND account=$3 AND mode<>'off'",
        )
        .bind(org)
        .bind(yr)
        .bind(account)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(invalid("Activa la recepción para esta cuenta."))?
    };
    run(pool, vault, &folder, &source, &u.uid).await?;
    Ok(Json(json!({"ok":true})))
}
pub async fn poll(pool: &AnyPool, vault: &Vault) -> Result<()> {
    let Some(folder) = root() else { return Ok(()) };
    let sources=sqlx::query_as::<_,Inbox>("SELECT i.* FROM bank_inbox i JOIN club b ON b.org=i.org AND b.active=i.yr JOIN org_policy p ON p.org=i.org AND p.paused=0 WHERE i.mode<>'off' ORDER BY i.checked,i.channel")
   .fetch_all(pool).await?;
    let mut error = None;
    for source in sources {
        if let Err(e) = run(pool, vault, &folder, &source, "system").await {
            error = Some(e)
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    Ok(())
}

async fn run(
    pool: &AnyPool,
    vault: &Vault,
    root: &Path,
    source: &Inbox,
    actor: &str,
) -> Result<()> {
    let channel = source.channel.clone();
    let root = root.to_path_buf();
    let known = sqlx::query_scalar::<_, String>(
        "SELECT stamp FROM bank_delivery WHERE org=$1 AND yr=$2 AND account=$3",
    )
    .bind(&source.org)
    .bind(source.yr)
    .bind(&source.account)
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect();
    let files = tokio::task::spawn_blocking(move || folder::scan(&root, &channel, &known))
        .await
        .map_err(fail)?;
    let mut issue = files.issue;
    for doc in files.documents {
        if let Err(Problem(status, detail)) = receive(pool, vault, source, actor, &doc).await {
            issue = if status == StatusCode::UNPROCESSABLE_ENTITY {
                detail
            } else {
                "Recepción interrumpida. Se volverá a intentar."
            };
            break;
        }
    }
    // A heartbeat alone must not invalidate an administrator's open form.
    sqlx::query("UPDATE bank_inbox SET checked=$1,issue=$2 WHERE channel=$3 AND mode<>'off'")
        .bind(now())
        .bind(issue)
        .bind(&source.channel)
        .execute(pool)
        .await?;
    Ok(())
}

async fn receive(
    pool: &AnyPool,
    vault: &Vault,
    i: &Inbox,
    actor: &str,
    doc: &folder::Document,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1 AND paused=0")
        .bind(&i.org)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n != 1 || !local(&mut tx).await? || club::active(&mut tx, &i.org).await? != i.yr {
        return Ok(());
    }
    let disabled:Option<String>=sqlx::query_scalar("SELECT p.disabled FROM bank_inbox i JOIN org_policy p ON p.org=i.org WHERE i.org=$1 AND i.yr=$2 AND i.account=$3 AND i.channel=$4 AND i.mode=$5 AND i.mode<>'off'")
   .bind(&i.org).bind(i.yr).bind(&i.account).bind(&i.channel).bind(&i.mode).fetch_optional(&mut *tx).await?;
    let Some(disabled) = disabled else {
        return Ok(());
    };
    if i.mode == "credits" && disabled.split(',').any(|v| v == "debit") {
        return Err(invalid("Domiciliación desactivada."));
    }
    let seen: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM bank_delivery WHERE org=$1 AND yr=$2 AND account=$3 AND stamp=$4",
    )
    .bind(&i.org)
    .bind(i.yr)
    .bind(&i.account)
    .bind(&doc.stamp)
    .fetch_one(&mut *tx)
    .await?;
    if seen > 0 {
        return Ok(());
    }
    sqlx::query("SAVEPOINT bank_document")
        .execute(&mut *tx)
        .await?;
    let result = async {
        let repeated:Option<i64>=sqlx::query_scalar("SELECT added+duplicates FROM bank_delivery WHERE org=$1 AND yr=$2 AND account=$3 AND checksum=$4 AND issue='' LIMIT 1")
            .bind(&i.org).bind(i.yr).bind(&i.account).bind(&doc.checksum).fetch_optional(&mut *tx).await?;
        if let Some(count)=repeated{
            return Ok(json!({"added":0,"duplicates":count,"matched":0}));
        }
        let raw = folder::decode(&doc.bytes)?;
        Ledger {
            c: &mut tx,
            org: &i.org,
            yr: i.yr,
        }
        .import(
            vault,
            &raw,
            norma43::Source::Inbox(i.mode == "credits"),
            Some(&i.account),
        )
        .await
    }
    .await;
    let (added, duplicates, matched, issue) = match result {
        Ok(v) => (
            v["added"].as_i64().ok_or_else(denied)?,
            v["duplicates"].as_i64().ok_or_else(denied)?,
            v["matched"].as_i64().ok_or_else(denied)?,
            "",
        ),
        Err(Problem(
            StatusCode::UNPROCESSABLE_ENTITY | StatusCode::CONFLICT | StatusCode::NOT_FOUND,
            msg,
        )) => {
            sqlx::query("ROLLBACK TO SAVEPOINT bank_document")
                .execute(&mut *tx)
                .await?;
            (0, 0, 0, msg)
        }
        Err(e) => return Err(e),
    };
    sqlx::query("RELEASE SAVEPOINT bank_document")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO bank_delivery(org,yr,account,stamp,checksum,received,mode,added,duplicates,matched,issue) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
   .bind(&i.org).bind(i.yr).bind(&i.account).bind(&doc.stamp).bind(&doc.checksum).bind(now()).bind(&i.mode).bind(added).bind(duplicates).bind(matched).bind(issue).execute(&mut *tx).await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
        .bind(&i.org)
        .execute(&mut *tx)
        .await?;
    let short = &doc.checksum[..12];
    let status = if issue.is_empty() {
        format!("{added} nuevos · {duplicates} repetidos · {matched} conciliados")
    } else {
        format!("rechazado · {issue}")
    };
    audit(
        &mut tx,
        actor,
        &i.org,
        &format!("Recepción Norma 43 · {} · {short} · {status}", i.account),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
