//! A demo session can narrow an existing administrator's rights for one
//! sample club. Account identity, assignments and other sessions never change.
use super::*;
use crate::write::ensure;

pub(super) async fn allowed(c: &mut AnyConnection, u: &User, o: &str) -> Result<bool> {
    if !u.terminal.is_empty()
        || (!u.preview_org.is_empty() && u.preview_org != o)
        || std::env::var_os("FILA_PUBLIC_ORIGIN").is_some()
    {
        return Ok(false);
    }
    let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership m JOIN org_policy p ON p.org=m.org
        JOIN workspace_mode w ON w.singleton=1 AND w.mode='demo'
        WHERE m.org=$1 AND m.uid=$2 AND p.sample=1 AND p.paused=0 AND (','||m.roles||',') LIKE '%,admin,%'")
        .bind(o).bind(&u.uid).fetch_one(c).await?;
    Ok(count == 1)
}
async fn options(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    uid: &str,
) -> Result<Vec<(i64, String, i64, i64)>> {
    Ok(sqlx::query_as("SELECT r.id,r.fullname,f.due-f.paid,
        (SELECT COUNT(*) FROM roster b WHERE b.org=r.org AND b.yr=r.yr AND b.household=r.id AND b.enabled=1)
        FROM roster r JOIN demo_fee f ON f.org=r.org AND f.yr=r.yr AND f.household=r.household
        WHERE r.org=$1 AND r.yr=$2 AND r.id=r.household AND r.enabled=1 AND r.minor=0
        AND NOT EXISTS(SELECT 1 FROM roster b JOIN membership m ON m.org=b.org AND m.member_id=b.id WHERE b.org=r.org
        AND b.yr=r.yr AND b.household=r.household AND m.uid<>$3)
        ORDER BY CASE WHEN f.paid=f.due AND f.balance>0 THEN 0 ELSE 1 END,r.id")
        .bind(o).bind(y).bind(uid).fetch_all(c).await?)
}
pub(super) async fn list(State(db): State<AnyPool>, h: HeaderMap, Path(o): Path<String>) -> Output {
    let u = user(&db, &h).await?;
    let mut c = db.acquire().await?;
    require(allowed(&mut c, &u, &o).await?)?;
    let y = club::active(&mut c, &o).await?;
    Ok(Json(
        json!({"year":y,"members":options(&mut c,&o,y,&u.uid).await?}),
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Switch {
    role: String,
    #[serde(default)]
    member: i64,
    year: i64,
}
pub(super) async fn switch(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(o): Path<String>,
    Json(v): Json<Switch>,
) -> Output {
    let u = user(&db, &h).await?;
    require(u.terminal.is_empty())?;
    let mut c = db.begin().await?;
    let locked = sqlx::query(
        "UPDATE access_session SET seen=seen WHERE sid=$1 AND uid=$2 AND locked=0 AND terminal=''",
    )
    .bind(&u.sid)
    .bind(&u.uid)
    .execute(&mut *c)
    .await?
    .rows_affected();
    require(locked == 1 && allowed(&mut c, &u, &o).await?)?;
    ensure(
        team::ROLES.contains(&v.role.as_str()) && club::active(&mut c, &o).await? == v.year,
        "Revisa el rol y la temporada de la demostración.",
    )?;
    if v.role == "socio" {
        ensure(
            options(&mut c, &o, v.year, &u.uid)
                .await?
                .iter()
                .any(|a| a.0 == v.member),
            "Selecciona un titular activo de la lista de ejemplo.",
        )?;
    } else {
        require(v.member == 0)?;
    }
    sqlx::query("DELETE FROM demo_view WHERE sid=$1")
        .bind(&u.sid)
        .execute(&mut *c)
        .await?;
    if v.role != "admin" {
        sqlx::query("INSERT INTO demo_view(sid,org,yr,role,member) VALUES($1,$2,$3,$4,$5)")
            .bind(&u.sid)
            .bind(&o)
            .bind(v.year)
            .bind(&v.role)
            .bind(v.member)
            .execute(&mut *c)
            .await?;
    }
    let name = if v.member > 0 {
        format!("socio #{}", v.member)
    } else {
        v.role
    };
    audit(
        &mut c,
        &u.uid,
        &o,
        &format!("Vista de demostración · {name}"),
    )
    .await?;
    c.commit().await?;
    Ok(Json(json!({"ok":true})))
}
