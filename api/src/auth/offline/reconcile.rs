use super::*;

// Unlike an edit of settings, a disconnected basket necessarily carries an old
// revision. Serialize on the club row, then price and authorise each sale anew.
pub(super) async fn batch(
    pool: &AnyPool,
    o: &str,
    y: i64,
    u: &User,
    device: &str,
    sales: &[Sale],
) -> Output {
    ensure(
        (1..=25).contains(&sales.len()) && Uuid::parse_str(device).is_ok(),
        "Envía entre 1 y 25 canjes de un mismo dispositivo.",
    )?;
    let mut ids = std::collections::BTreeSet::new();
    ensure(
        sales
            .iter()
            .all(|v| v.device == device && ids.insert(&v.id)),
        "Hay ventas repetidas o de otro terminal en el lote.",
    )?;
    let mut c = pool.begin().await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(o)
        .execute(&mut *c)
        .await?;
    let r = team::scope(&mut c, u, o).await?;
    require(r.bar || r.admin)?;
    let active = club::active(&mut c, o).await? == y;
    let policies: Policies = read(&mut c, o, y, "offline").await?;
    let mut results = vec![];
    let mut changed = false;
    for s in sales {
        let rejected = |msg: &str| json!({"id":s.id,"status":"invalid","message":msg});
        if Uuid::parse_str(&s.id).is_err()
            || s.points <= 0
            || s.cart.is_empty()
            || s.cart.len() > 80
            || s.prices.len() > 80
            || s.meeting.len() > 120
            || s.site.len() > 120
            || (!s.hold.is_empty() && Uuid::parse_str(&s.hold).is_err())
            || s.cart
                .iter()
                .any(|(key, n)| key.len() > 120 || !(1..=999).contains(n))
            || !B64.decode(&s.fingerprint).is_ok_and(|v| v.len() == 32)
        {
            results.push(rejected("Revisa el formato del canje en el terminal."));
            continue;
        }
        let hash = digest(&encode(s)?);
        let prior: Option<(String, String, i64)> = sqlx::query_as(
            "SELECT operator,payload,number FROM offline_sale WHERE org=$1 AND yr=$2 AND id=$3",
        )
        .bind(o)
        .bind(y)
        .bind(&s.id)
        .fetch_optional(&mut *c)
        .await?;
        if let Some((operator, digest, ticket)) = prior {
            results.push(if operator == u.uid && digest == hash {
                json!({"id":s.id,"status":"repeated","ticket":ticket})
            } else {
                rejected("El identificador ya corresponde a otra venta.")
            });
            continue;
        }
        let prior = previous(&mut c, o, y, &s.id).await?;
        if let Some((owner, digest, state)) = &prior {
            if owner != &u.uid || digest != &hash {
                results.push(rejected("La incidencia registrada tiene otros datos."));
                continue;
            }
            if state == "dismissed" {
                results.push(json!({"id":s.id,"status":"dismissed"}));
                continue;
            }
        }
        if !active {
            results.push(rejected("La temporada está cerrada."));
            continue;
        }
        let occupied: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3")
                .bind(o)
                .bind(y)
                .bind(&s.id)
                .fetch_one(&mut *c)
                .await?;
        if occupied > 0 {
            results.push(rejected("El identificador ya corresponde a otra venta."));
            continue;
        }
        // A release, a debit, stock consumption and a ticket form one unit.
        // On a business conflict unwind only this unit before recording it.
        sqlx::query("SAVEPOINT offline_item")
            .execute(&mut *c)
            .await?;
        let result = settle(&mut c, o, y, u, &r, &policies, s).await;
        match result {
            Ok(info) => {
                posted(&mut c, o, y, u, s, &info).await?;
                results.push(json!({"id":s.id,"status":"confirmed","ticket":info["ticket"]}));
                audit(
                    &mut c,
                    &u.uid,
                    o,
                    &format!("Canje sincronizado · {} · ticket {}", s.id, info["ticket"]),
                )
                .await?;
            }
            Err(Problem(status, issue))
                if matches!(
                    status,
                    StatusCode::FORBIDDEN
                        | StatusCode::UNPROCESSABLE_ENTITY
                        | StatusCode::NOT_FOUND
                        | StatusCode::CONFLICT
                ) =>
            {
                sqlx::query("ROLLBACK TO SAVEPOINT offline_item")
                    .execute(&mut *c)
                    .await?;
                let stamp = now();
                sqlx::query("INSERT INTO offline_review(org,yr,id,operator,device,site,meeting,hold_id,payload,basket,points,submitted,updated,issue)
                    VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$12,$13)
                    ON CONFLICT(org,yr,id) DO UPDATE SET updated=excluded.updated,attempts=offline_review.attempts+1,issue=excluded.issue")
                    .bind(o).bind(y).bind(&s.id).bind(&u.uid).bind(device).bind(&s.site).bind(&s.meeting)
                    .bind(&s.hold).bind(&hash).bind(encode(&s.cart)?).bind(s.points).bind(stamp).bind(issue)
                    .execute(&mut *c).await?;
                if prior.is_none() {
                    audit(
                        &mut c,
                        &u.uid,
                        o,
                        &format!("Incidencia de terminal · {} · {issue}", s.id),
                    )
                    .await?;
                }
                results.push(json!({"id":s.id,"status":"conflict","message":issue}));
            }
            Err(e) => return Err(e),
        }
        sqlx::query("RELEASE SAVEPOINT offline_item")
            .execute(&mut *c)
            .await?;
        changed = true;
    }
    if changed {
        sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
            .bind(o)
            .execute(&mut *c)
            .await?;
    }
    c.commit().await?;
    Ok(Json(json!({"ok":true,"results":results})))
}
async fn previous(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    key: &str,
) -> Result<Option<(String, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT operator,payload,state FROM offline_review WHERE org=$1 AND yr=$2 AND id=$3",
    )
    .bind(o)
    .bind(y)
    .bind(key)
    .fetch_optional(c)
    .await?)
}

pub(super) async fn check_review(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    s: &Sale,
) -> Result<()> {
    if let Some((owner, hash, state)) = previous(c, o, y, &s.id).await? {
        require(owner == u.uid)?;
        ensure(
            hash == digest(&encode(s)?) && state != "dismissed",
            "La incidencia se cerró sin venta o contiene otros datos.",
        )?;
    }
    Ok(())
}
pub(super) async fn posted(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    s: &Sale,
    info: &Value,
) -> Result<()> {
    sqlx::query("UPDATE offline_review SET updated=$4,state='posted',reviewer=$5,number=$6 WHERE org=$1 AND yr=$2 AND id=$3 AND state='pending'")
        .bind(o).bind(y).bind(&s.id).bind(now()).bind(&u.uid).bind(info["ticket"].as_i64().ok_or_else(denied)?)
        .execute(c).await?;
    Ok(())
}
pub(super) async fn dismiss(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    key: &str,
    note: &str,
    release_hold: bool,
) -> Result<()> {
    let note = note.trim();
    ensure(
        (4..=240).contains(&note.chars().count()) && !note.chars().any(char::is_control),
        "Escribe un motivo de 4 a 240 caracteres.",
    )?;
    let (owner,device,site,event,reservation):(String,String,String,String,String)=sqlx::query_as(
        "SELECT operator,device,site,meeting,hold_id FROM offline_review WHERE org=$1 AND yr=$2 AND id=$3 AND state='pending'")
        .bind(o).bind(y).bind(key).fetch_optional(&mut *c).await?.ok_or(invalid("La incidencia ya no está pendiente."))?;
    if release_hold {
        let h = hold(c, o, y, &reservation).await?;
        ensure(
            h.operator == owner && h.device == device && h.site == site && h.meeting == event,
            "La reserva no coincide con esta venta.",
        )?;
        let other:i64=sqlx::query_scalar("SELECT COUNT(*) FROM offline_review WHERE org=$1 AND yr=$2 AND hold_id=$3 AND operator=$4 AND state='pending' AND id<>$5")
            .bind(o).bind(y).bind(&reservation).bind(&owner).bind(key).fetch_one(&mut *c).await?;
        ensure(
            other == 0,
            "Hay otra incidencia pendiente para esta reserva.",
        )?;
        release(c, o, y, &h, "").await?;
        audit(
            c,
            &u.uid,
            o,
            &format!("Liberación de reserva por incidencia · {reservation}"),
        )
        .await?;
    }
    let n=sqlx::query("UPDATE offline_review SET state='dismissed',reason=$4,reviewer=$5,updated=$6 WHERE org=$1 AND yr=$2 AND id=$3 AND state='pending'")
        .bind(o).bind(y).bind(key).bind(note).bind(&u.uid).bind(now()).execute(c).await?.rows_affected();
    ensure(n == 1, "La incidencia ya no está pendiente.")
}

#[derive(FromRow, Serialize)]
struct Review {
    id: String,
    operator: String,
    device: String,
    site: String,
    meeting: String,
    hold_id: String,
    basket: String,
    points: i64,
    submitted: i64,
    updated: i64,
    attempts: i64,
    issue: String,
    state: String,
    reason: String,
    number: i64,
}
pub(super) async fn reviews(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    admin: bool,
) -> Result<Value> {
    let list=sqlx::query_as::<_,Review>(
        "SELECT id,operator,device,site,meeting,hold_id,basket,points,submitted,updated,attempts,issue,state,reason,number
         FROM offline_review WHERE org=$1 AND yr=$2 AND ($3=1 OR operator=$4)
         ORDER BY CASE WHEN state='pending' THEN 0 ELSE 1 END,updated DESC,id LIMIT 200")
         .bind(o).bind(y).bind(i64::from(admin)).bind(&u.uid).fetch_all(c).await?;
    let mut rows = vec![];
    for item in list {
        let mut row = json!(item);
        row["basket"] = decode(&item.basket)?;
        rows.push(row);
    }
    Ok(json!(rows))
}
