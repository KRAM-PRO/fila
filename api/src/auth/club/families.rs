use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    pub reference: String,
    pub people: Vec<(String, bool)>,
    pub due: i64,
    pub award: i64,
    #[serde(default)]
    pub contact: String,
}
fn validate(people: &[(String, bool)]) -> Result<()> {
    ensure(
        (1..=12).contains(&people.len()) && !people[0].1,
        "El primer integrante debe ser un responsable adulto. Máximo 12 personas.",
    )?;
    for (n, _) in people {
        ensure(
            !n.trim().is_empty() && n.chars().count() <= 70 && !n.chars().any(char::is_control),
            "Revisa los nombres de los integrantes.",
        )?;
    }
    Ok(())
}
pub(super) async fn unique_contact(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    household: i64,
    value: &str,
) -> Result<String> {
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    let contact = email(value)?;
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND contact=$3 AND id<>$4",
    )
    .bind(org)
    .bind(yr)
    .bind(&contact)
    .bind(household)
    .fetch_one(c)
    .await?;
    ensure(
        n == 0,
        "Este correo ya está asociado a otra familia de la temporada.",
    )?;
    Ok(contact)
}
async fn next(c: &mut AnyConnection, org: &str) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(id),0)+1 FROM demo_member WHERE org=$1")
            .bind(org)
            .fetch_one(c)
            .await?,
    )
}
async fn add(
    c: &mut AnyConnection,
    org: &str,
    id: i64,
    household: i64,
    name: &str,
    minor: bool,
) -> Result<()> {
    sqlx::query("INSERT INTO demo_member VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(org)
        .bind(id)
        .bind(household)
        .bind(name.trim())
        .bind(i64::from(minor))
        .bind(Uuid::new_v4().simple().to_string())
        .execute(c)
        .await?;
    Ok(())
}
async fn snapshot(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    first: i64,
    contact: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO roster(org,yr,id,household,fullname,minor,contact)
      SELECT org,$2,id,household,fullname,minor,CASE WHEN id=household THEN $4 ELSE '' END FROM demo_member WHERE org=$1 AND id>=$3")
        .bind(org).bind(yr).bind(first).bind(contact).execute(c).await?;
    Ok(())
}
pub async fn enrol(c: &mut AnyConnection, org: &str, yr: i64, f: Family) -> Result<()> {
    validate(&f.people)?;
    ensure(
        (1..=100000000).contains(&f.due) && (0..=1000000).contains(&f.award),
        "Revisa el importe y los puntos.",
    )?;
    let contact = unique_contact(c, org, yr, 0, &f.contact).await?;
    let first = next(c, org).await?;
    for (i, (n, minor)) in f.people.iter().enumerate() {
        add(c, org, first + i as i64, first, n, *minor).await?;
    }
    sqlx::query("INSERT INTO demo_fee VALUES ($1,$2,$3,$4,0,$5,0)")
        .bind(org)
        .bind(yr)
        .bind(first)
        .bind(f.due)
        .bind(f.award)
        .execute(&mut *c)
        .await?;
    snapshot(c, org, yr, first, &contact).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Person {
    id: i64,
    fullname: String,
    minor: bool,
    enabled: bool,
}
pub(super) async fn edit(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    household: i64,
    value: String,
    people: Vec<Person>,
) -> Result<()> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM roster WHERE org=$1 AND yr=$2 AND household=$3 ORDER BY id",
    )
    .bind(org)
    .bind(yr)
    .bind(household)
    .fetch_all(&mut *c)
    .await?;
    ensure(
        !ids.is_empty() && ids[0] == household && people.len() >= ids.len() && people.len() <= 12,
        "Revisa los integrantes de la familia.",
    )?;
    validate(
        &people
            .iter()
            .map(|p| (p.fullname.clone(), p.minor))
            .collect::<Vec<_>>(),
    )?;
    ensure(
        people[0].enabled || people.iter().all(|p| !p.enabled),
        "No puedes dar de baja al responsable mientras haya familiares activos.",
    )?;
    if people.len() > ids.len() {
        require(policy(c, org).await?.manual == 1)?;
    }
    let contact = unique_contact(c, org, yr, household, &value).await?;
    sqlx::query(
        "DELETE FROM invitation WHERE org=$1 AND member_id=$3 AND EXISTS
        (SELECT 1 FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND contact<>$4)",
    )
    .bind(org)
    .bind(yr)
    .bind(household)
    .bind(&contact)
    .execute(&mut *c)
    .await?;
    let first = next(c, org).await?;
    for (i, p) in people.iter().enumerate() {
        ensure(
            ids.get(i).copied().unwrap_or(0) == p.id,
            "La ficha no pertenece a esta familia.",
        )?;
        if p.id == 0 {
            ensure(p.enabled, "Los nuevos integrantes deben estar activos.")?;
            add(
                c,
                org,
                first + (i - ids.len()) as i64,
                household,
                &p.fullname,
                p.minor,
            )
            .await?;
        } else {
            let previous: i64 =
                sqlx::query_scalar("SELECT minor FROM roster WHERE org=$1 AND yr=$2 AND id=$3")
                    .bind(org)
                    .bind(yr)
                    .bind(p.id)
                    .fetch_one(&mut *c)
                    .await?;
            if previous != i64::from(p.minor) {
                let attached: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM membership WHERE org=$1 AND member_id=$2",
                )
                .bind(org)
                .bind(p.id)
                .fetch_one(&mut *c)
                .await?;
                ensure(
                    attached == 0,
                    "Retira el acceso de esta ficha en Equipo y roles antes de cambiar su condición de menor.",
                )?;
                sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id=$2")
                    .bind(org)
                    .bind(p.id)
                    .execute(&mut *c)
                    .await?;
            }
            if !p.enabled && previous == 1 {
                supervision::retire(c, org, "", p.id).await?;
            }
            sqlx::query("UPDATE roster SET fullname=$1,minor=$2,enabled=$3,contact=$4 WHERE org=$5 AND yr=$6 AND id=$7")
                .bind(p.fullname.trim()).bind(i64::from(p.minor)).bind(i64::from(p.enabled)).bind(if i==0{&contact}else{""}).bind(org).bind(yr).bind(p.id).execute(&mut *c).await?;
            sqlx::query("UPDATE demo_member SET fullname=$1,minor=$2 WHERE org=$3 AND id=$4")
                .bind(p.fullname.trim())
                .bind(i64::from(p.minor))
                .bind(org)
                .bind(p.id)
                .execute(&mut *c)
                .await?;
            if !p.enabled {
                sqlx::query("DELETE FROM booking WHERE org=$1 AND yr=$2 AND member_id=$3 AND meeting IN (SELECT id FROM meeting WHERE org=$1 AND yr=$2 AND finishes>$4)").bind(org).bind(yr).bind(p.id).bind(stamp()?).execute(&mut *c).await?;
                sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id=$2")
                    .bind(org)
                    .bind(p.id)
                    .execute(&mut *c)
                    .await?;
            }
        }
    }
    snapshot(c, org, yr, first, "").await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestForm {
    code: String,
    email: String,
    people: Vec<(String, bool)>,
}
#[derive(Deserialize)]
pub struct Link {
    code: String,
}
pub async fn preview(State(pool): State<AnyPool>, Json(input): Json<Link>) -> Output {
    let (label,yr):(String,i64)=sqlx::query_as("SELECT o.label,c.active FROM club c JOIN demo_org o ON c.org=o.org JOIN org_policy p ON p.org=c.org WHERE c.join_code=$1 AND p.paused=0")
        .bind(input.code).fetch_optional(&pool).await?.ok_or(invalid("Enlace caducado o solicitudes cerradas."))?;
    Ok(Json(json!({"label":label,"yr":yr})))
}
pub async fn apply(State(pool): State<AnyPool>, Json(input): Json<RequestForm>) -> Output {
    validate(&input.people)?;
    let mail = email(&input.email)?;
    ensure(input.code.len() == 43, "Enlace no válido.")?;
    let org: String = sqlx::query_scalar("SELECT org FROM club WHERE join_code=$1")
        .bind(&input.code)
        .fetch_optional(&pool)
        .await?
        .ok_or(invalid("Enlace caducado o solicitudes cerradas."))?;
    limit(&pool, &format!("join/{org}"), 50).await?;
    let mut tx = pool.begin().await?;
    let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 AND paused=0")
        .bind(&org)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    require(n == 1)?;
    let yr: i64 = sqlx::query_scalar("SELECT active FROM club WHERE org=$1 AND join_code=$2")
        .bind(&org)
        .bind(input.code)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(invalid("Enlace caducado."))?;
    sqlx::query("INSERT INTO admission VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING")
        .bind(&org)
        .bind(yr)
        .bind(Uuid::new_v4().to_string())
        .bind(mail)
        .bind(serde_json::to_string(&input.people).map_err(fail)?)
        .bind(now())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
