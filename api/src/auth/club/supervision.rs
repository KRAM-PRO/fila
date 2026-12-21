use super::*;

// Policy persists across seasons. Each grant, however, covers one roster and
// the two exact accounts present at approval time.
async fn minimum(c: &mut AnyConnection, org: &str) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("SELECT minimum FROM minor_policy WHERE org=$1")
            .bind(org)
            .fetch_optional(c)
            .await?,
    )
}

pub(in crate::auth) async fn validate_link(
    c: &mut AnyConnection,
    org: &str,
    member: Option<i64>,
    roles: &str,
    grants: &str,
) -> Result<()> {
    let Some(member) = member else { return Ok(()) };
    let row: Option<(i64, i64)> = sqlx::query_as(
        "SELECT d.minor,COALESCE(r.enabled,0) FROM demo_member d JOIN club b ON b.org=d.org
         LEFT JOIN roster r ON r.org=d.org AND r.yr=b.active AND r.id=d.id
         WHERE d.org=$1 AND d.id=$2",
    )
    .bind(org)
    .bind(member)
    .fetch_optional(&mut *c)
    .await?;
    if let Some((1, enabled)) = row {
        ensure(
            enabled == 1 && roles == "socio" && grants.is_empty(),
            "La ficha de un menor debe estar activa y tener solo el rol de socio sin permisos adicionales.",
        )?;
        ensure(
            minimum(c, org).await?.is_some_and(|age| age < 18),
            "Activa las cuentas supervisadas en Equipo y roles antes de vincular a un menor.",
        )?;
    }
    Ok(())
}

pub(super) async fn overview(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    r: &team::Rights,
    u: &User,
) -> Result<Value> {
    if !u.terminal.is_empty() || !u.preview_role.is_empty() || (!r.admin && r.member == 0) {
        return Ok(Value::Null);
    }
    let minimum = minimum(c, org).await?;
    let mut out = json!({"minimum":minimum});
    if r.admin {
        let linked:Vec<i64>=sqlx::query_scalar("SELECT m.member_id FROM membership m JOIN demo_member d ON m.org=d.org AND d.id=m.member_id WHERE m.org=$1 AND d.minor=1 ORDER BY m.member_id")
            .bind(org).fetch_all(&mut *c).await?;
        out["linked"] = json!(linked);
        out["waiting"] = json!(
            sqlx::query_scalar::<_, i64>(
                "SELECT member_id FROM minor_hold WHERE org=$1 ORDER BY member_id"
            )
            .bind(org)
            .fetch_all(&mut *c)
            .await?
        );
    }
    if r.member > 0 {
        let rows:Vec<(i64,String,i64)>=sqlx::query_as(
            "SELECT r.id,COALESCE(a.email,''),COALESCE(k.approved,0) FROM roster h
             JOIN roster r ON r.org=h.org AND r.yr=h.yr AND r.household=h.id AND r.enabled=1 AND r.minor=1
             LEFT JOIN membership m ON m.org=r.org AND m.member_id=r.id
             LEFT JOIN account a ON a.uid=m.uid
             LEFT JOIN minor_approval k ON k.org=r.org AND k.yr=r.yr AND k.member=r.id AND k.uid=m.uid AND k.guardian=$4
             WHERE h.org=$1 AND h.yr=$2 AND h.id=$3 AND h.household=h.id AND h.enabled=1 AND h.minor=0 ORDER BY r.id")
            .bind(org).bind(yr).bind(r.member).bind(&u.uid).fetch_all(&mut *c).await?;
        // Never send the child's private email address to the household view.
        out["family"] = json!(
            rows.into_iter()
                .map(|(id, mail, approved)| {
                    let hint = mail
                        .chars()
                        .next()
                        .map(|ch| format!("{ch}•••"))
                        .unwrap_or_default();
                    json!({"member":id,"hint":hint,"approved":approved})
                })
                .collect::<Vec<_>>()
        );
    }
    Ok(out)
}

async fn rotate(c: &mut AnyConnection, org: &str, member: i64) -> Result<()> {
    sqlx::query("DELETE FROM rotating WHERE org=$1 AND member=$2")
        .bind(org)
        .bind(member)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE demo_member SET pass=$3 WHERE org=$1 AND id=$2")
        .bind(org)
        .bind(member)
        .bind(token())
        .execute(c)
        .await?;
    Ok(())
}

// The caller holds the organisation lock. Retire a single grant, both sides
// of an account reassignment, or the whole roster on season/policy change.
pub(in crate::auth) async fn retire(
    c: &mut AnyConnection,
    org: &str,
    uid: &str,
    member: i64,
) -> Result<usize> {
    let revoked:Vec<i64>=sqlx::query_scalar(
        "DELETE FROM minor_approval WHERE org=$1 AND ($2='' OR uid=$2 OR guardian=$2) AND ($3=0 OR member=$3)
         RETURNING member")
        .bind(org).bind(uid).bind(member).fetch_all(&mut *c).await?;
    for &id in &revoked {
        rotate(c, org, id).await?;
    }
    Ok(revoked.len())
}

pub(super) async fn configure(c: &mut AnyConnection, org: &str, age: i64) -> Result<String> {
    let prior = minimum(c, org).await?;
    ensure(
        (1..=18).contains(&age) && prior != Some(age),
        "Elige un cambio en el acceso de menores.",
    )?;
    let linked:Vec<(i64,String,String)>=sqlx::query_as(
        "SELECT d.id,m.roles,m.grants FROM membership m JOIN demo_member d ON d.org=m.org AND d.id=m.member_id
         WHERE m.org=$1 AND d.minor=1")
        .bind(org).fetch_all(&mut *c).await?;
    ensure(
        linked
            .iter()
            .all(|(_, roles, grants)| roles == "socio" && grants.is_empty()),
        "Retira las vinculaciones de menores con funciones de equipo antes de continuar.",
    )?;
    if prior.is_none() {
        for (id, _, _) in &linked {
            rotate(c, org, *id).await?
        }
    }
    let retired = retire(c, org, "", 0).await?;
    sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id IN (SELECT id FROM demo_member WHERE org=$1 AND minor=1)")
        .bind(org).execute(&mut *c).await?;
    sqlx::query("INSERT INTO minor_policy(org,minimum) VALUES($1,$2) ON CONFLICT(org) DO UPDATE SET minimum=excluded.minimum")
        .bind(org).bind(age).execute(c).await?;
    let policy = if age == 18 {
        "solo titular".into()
    } else {
        format!("desde {age} años")
    };
    Ok(format!(
        "Acceso de menores · {policy} · autorizaciones retiradas {retired}"
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Consent {
    member: i64,
    minimum: i64,
    email: String,
    years: i64,
    confirm: bool,
}

async fn child(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    holder: i64,
    member: i64,
) -> Result<(String, String)> {
    sqlx::query_as(
        "SELECT a.uid,a.email FROM roster h JOIN roster r ON r.org=h.org AND r.yr=h.yr AND r.household=h.id
         JOIN membership m ON m.org=r.org AND m.member_id=r.id AND m.roles='socio' AND m.grants=''
         JOIN account a ON a.uid=m.uid
         WHERE h.org=$1 AND h.yr=$2 AND h.id=$3 AND h.id=h.household AND h.minor=0 AND h.enabled=1
         AND r.id=$4 AND r.minor=1 AND r.enabled=1")
        .bind(org).bind(yr).bind(holder).bind(member).fetch_optional(c).await?.ok_or_else(denied)
}

pub(super) async fn approve(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    holder: i64,
    guardian: &str,
    input: Consent,
) -> Result<String> {
    let (uid, mail) = child(c, org, yr, holder, input.member).await?;
    ensure(
        minimum(c, org).await? == Some(input.minimum)
            && input.confirm
            && (input.minimum..18).contains(&input.years),
        "Comprueba la edad mínima y confirma la autorización para esta temporada.",
    )?;
    ensure(
        mail == email(&input.email)?,
        "El correo no coincide con la cuenta vinculada.",
    )?;
    let n=sqlx::query("INSERT INTO minor_approval(org,yr,member,uid,guardian,minimum,approved) VALUES($1,$2,$3,$4,$5,$6,$7)
            ON CONFLICT DO NOTHING")
        .bind(org).bind(yr).bind(input.member).bind(uid).bind(guardian).bind(input.minimum).bind(now()).execute(c).await?.rows_affected();
    ensure(n == 1, "La cuenta ya está autorizada.")?;
    Ok(format!(
        "Cuenta supervisada · ficha #{} · temporada {yr} · mínimo {} años",
        input.member, input.minimum
    ))
}

pub(super) async fn withdraw(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    holder: i64,
    guardian: &str,
    member: i64,
) -> Result<String> {
    child(c, org, yr, holder, member).await?;
    ensure(
        retire(c, org, guardian, member).await? == 1,
        "No hay una autorización vigente para retirar.",
    )?;
    Ok(format!(
        "Autorización retirada y QR renovado · ficha #{member} · temporada {yr}"
    ))
}
