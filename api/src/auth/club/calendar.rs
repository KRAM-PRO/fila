use super::*;
use time::{PrimitiveDateTime, macros::format_description};
pub(crate) const FORMAT: &[time::format_description::BorrowedFormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]");
pub(crate) fn stamp() -> Result<String> {
    OffsetDateTime::now_local()
        .map_err(fail)?
        .format(FORMAT)
        .map_err(fail)
}
#[derive(FromRow, Serialize)]
pub(super) struct Term {
    yr: i64,
    begins: String,
    finishes: String,
    members: i64,
    families: i64,
    paid: i64,
    due: i64,
    consumed: i64,
    posted: i64,
    income: i64,
    expenses: i64,
    events: i64,
}
pub(super) async fn summary(c: &mut AnyConnection, org: &str) -> Result<Vec<Term>> {
    // Only the admin view includes season aggregates. Account families 6 and 7
    // use exactly the signed debit/credit convention of the treasury balance.
    Ok(sqlx::query_as("WITH totals AS (
      SELECT yr,COUNT(*) AS posted,
        CAST(SUM((CASE WHEN credit LIKE '7%' THEN cents ELSE 0 END)
                -(CASE WHEN debit LIKE '7%' THEN cents ELSE 0 END)) AS BIGINT) AS income,
        CAST(SUM((CASE WHEN debit LIKE '6%' THEN cents ELSE 0 END)
                -(CASE WHEN credit LIKE '6%' THEN cents ELSE 0 END)) AS BIGINT) AS expenses
      FROM journal WHERE org=$1 AND status='posted' GROUP BY yr
    )
    SELECT a.yr,a.begins,a.finishes,
      COALESCE(t.posted,0) AS posted,COALESCE(t.income,0) AS income,COALESCE(t.expenses,0) AS expenses,
      (SELECT COUNT(*) FROM roster r WHERE r.org=a.org AND r.yr=a.yr AND r.enabled=1) members,
      (SELECT COUNT(*) FROM demo_fee f WHERE f.org=a.org AND f.yr=a.yr) families,
      CAST(coalesce((SELECT sum(f.paid) FROM demo_fee f WHERE f.org=a.org AND f.yr=a.yr),0) AS BIGINT) paid,
      CAST(coalesce((SELECT sum(f.due) FROM demo_fee f WHERE f.org=a.org AND f.yr=a.yr),0) AS BIGINT) due,
      CAST(COALESCE((SELECT SUM(s.points) FROM sale_ticket s WHERE s.org=a.org AND s.yr=a.yr AND s.voided=0),0)
         + COALESCE((SELECT SUM(-e.points) FROM demo_entry e
          WHERE e.org=a.org AND e.yr=a.yr AND e.points<0 AND e.method='Puntos'
          AND NOT EXISTS (SELECT 1 FROM sale_ticket s WHERE s.org=e.org AND s.yr=e.yr AND s.id=e.request_id)),0)
        AS BIGINT) AS consumed,
      (SELECT COUNT(*) FROM meeting m WHERE m.org=a.org AND m.yr=a.yr AND m.cancelled=0) events
      FROM calendar a LEFT JOIN totals t ON a.yr=t.yr WHERE a.org=$1 ORDER BY a.yr DESC").bind(org).fetch_all(c).await?)
}
pub(super) async fn season(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    begins: String,
    finishes: String,
    create: bool,
) -> Result<()> {
    let y = yr + i64::from(create);
    ensure(
        date(&begins)? <= date(&finishes)? && y <= 9999,
        "Revisa las fechas de la temporada.",
    )?;
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM calendar WHERE org=$1 AND ((yr<$2 AND finishes>=$3) OR (yr>$2 AND begins<=$4))").bind(org).bind(y).bind(&begins).bind(&finishes).fetch_one(&mut *c).await?;
    ensure(
        n == 0,
        "Las fechas se solapan con otra temporada o no siguen su orden.",
    )?;
    if create {
        let n=sqlx::query("INSERT INTO demo_season SELECT org,$2,$3,$4,methods FROM demo_season WHERE org=$1 AND yr=$5 ON CONFLICT DO NOTHING").bind(org).bind(y).bind(&begins).bind(&finishes).bind(yr).execute(&mut *c).await?.rows_affected();
        ensure(n == 1, "Ya existe la siguiente temporada.")?;
        sqlx::query("INSERT INTO calendar VALUES($1,$2,$3,$4)")
            .bind(org)
            .bind(y)
            .bind(begins)
            .bind(finishes)
            .execute(c)
            .await?;
    } else {
        let outside:i64=sqlx::query_scalar("SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND cancelled=0 AND (begins<$3 OR finishes>$4)").bind(org).bind(y).bind(&begins).bind(format!("{finishes}T23:59")).fetch_one(&mut *c).await?;
        ensure(
            outside == 0,
            "Hay eventos que quedarían fuera de la temporada.",
        )?;
        let n = sqlx::query("UPDATE calendar SET begins=$3,finishes=$4 WHERE org=$1 AND yr=$2")
            .bind(org)
            .bind(y)
            .bind(&begins)
            .bind(&finishes)
            .execute(&mut *c)
            .await?
            .rows_affected();
        ensure(n == 1, "Temporada no encontrada.")?;
        if yr > active(c, org).await? {
            sqlx::query("UPDATE demo_season SET starts=$3,ends=$4 WHERE org=$1 AND yr=$2")
                .bind(org)
                .bind(y)
                .bind(begins)
                .bind(finishes)
                .execute(c)
                .await?;
        }
    }
    Ok(())
}
// A zero filter renews all active households when opening a draft.
pub(super) async fn copy_households(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    household: i64,
) -> Result<()> {
    let n = sqlx::query(
        "INSERT INTO demo_fee SELECT f.org,$3,f.household,f.due-coalesce(t.extra,0),0,f.award,0
        FROM demo_fee f JOIN roster r ON r.org=f.org AND r.yr=f.yr AND r.id=f.household LEFT JOIN fee_terms t ON t.org=f.org AND t.yr=f.yr AND t.household=f.household
        WHERE f.org=$1 AND f.yr=$2 AND r.enabled=1 AND ($4=0 OR f.household=$4)
        ON CONFLICT DO NOTHING",
    )
    .bind(org)
    .bind(yr - 1)
    .bind(yr)
    .bind(household)
    .execute(&mut *c)
    .await?
    .rows_affected();
    ensure(household == 0 || n == 1, "Esta familia ya se ha renovado.")?;
    sqlx::query(
        "INSERT INTO roster SELECT org,$3,id,household,fullname,minor,enabled,contact
        FROM roster WHERE org=$1 AND yr=$2 AND enabled=1 AND ($4=0 OR household=$4)",
    )
    .bind(org)
    .bind(yr - 1)
    .bind(yr)
    .bind(household)
    .execute(c)
    .await?;
    Ok(())
}
pub(super) async fn activate(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    renew: bool,
    catalog: bool,
    r: &team::Rights,
) -> Result<()> {
    let old = active(c, org).await?;
    let pending:i64=sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM till WHERE org=$1 AND yr=$2 AND closed=0)+(SELECT COUNT(*) FROM kitchen WHERE org=$1 AND yr=$2 AND status NOT IN ('served','cancelled'))").bind(org).bind(old).fetch_one(&mut *c).await?;
    ensure(
        pending == 0,
        "Cierra las cajas y completa las comandas antes de cambiar de temporada.",
    )?;
    finance::settled(c, org, old).await?;
    let running: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM duty WHERE org=$1 AND yr=$2 AND started>0 AND stopped=0",
    )
    .bind(org)
    .bind(old)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        running == 0,
        "Cierra los fichajes antes de cambiar de temporada.",
    )?;
    let reviews: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM offline_review WHERE org=$1 AND yr=$2 AND state='pending'",
    )
    .bind(org)
    .bind(old)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        reviews == 0,
        "Resuelve las incidencias de terminales antes de cerrar la temporada.",
    )?;
    let reservations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM offline_hold WHERE org=$1 AND yr=$2 AND settled=0",
    )
    .bind(org)
    .bind(old)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        reservations == 0,
        "Libera o liquida las reservas de terminales antes de cerrar.",
    )?;
    let unfinished:i64=sqlx::query_scalar("SELECT COUNT(*) FROM receipt WHERE org=$1 AND yr=$2 AND status IN ('pending','prepared','sent','waiting')").bind(org).bind(old).fetch_one(&mut *c).await?;
    ensure(
        unfinished == 0,
        "Resuelve los recibos pendientes antes del cierre.",
    )?;
    billing::gateway::entries::can_edit(c, org, old, "").await?;
    let sales: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sale_order WHERE org=$1 AND yr=$2 AND status IN ('open','review')",
    )
    .bind(org)
    .bind(old)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        sales == 0,
        "Resuelve los pedidos por TPV abiertos o en revisión antes de cambiar de temporada.",
    )?;
    let topups: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM topup_order WHERE org=$1 AND yr=$2 AND status IN ('open','review')",
    )
    .bind(org)
    .bind(old)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        topups == 0,
        "Resuelve los pedidos de recarga pendientes o en revisión antes del cierre.",
    )?;
    ensure(old + 1 == yr, "Solo se puede abrir la siguiente temporada.")?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admission WHERE org=$1 AND yr=$2")
        .bind(org)
        .bind(old)
        .fetch_one(&mut *c)
        .await?;
    ensure(
        n == 0,
        "Resuelve las solicitudes pendientes antes de cerrar la temporada.",
    )?;
    let methods: String =
        sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
            .bind(org)
            .bind(old)
            .fetch_one(&mut *c)
            .await?;
    ensure(
        methods.split(',').any(|m| r.allows_fee(m)),
        "Activa un método de pago.",
    )?;
    let n = sqlx::query("UPDATE demo_season SET methods=$3 WHERE org=$1 AND yr=$2")
        .bind(org)
        .bind(yr)
        .bind(methods)
        .execute(&mut *c)
        .await?
        .rows_affected();
    ensure(n == 1, "Crea antes la temporada en preparación.")?;
    if renew {
        copy_households(c, org, yr, 0).await?;
    }
    if catalog {
        sqlx::query("INSERT INTO demo_item SELECT org,$3,id,label,category,cost,0 FROM demo_item WHERE org=$1 AND yr=$2").bind(org).bind(old).bind(yr).execute(&mut *c).await?;
        crate::auth::inventory::renew(c, org, old, yr).await?;
    }
    billing::mandates::retire(c, org, "").await?;
    supervision::retire(c, org, "", 0).await?;
    sqlx::query("UPDATE club SET active=$2,join_code=NULL WHERE org=$1")
        .bind(org)
        .bind(yr)
        .execute(&mut *c)
        .await?;
    sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id IS NOT NULL")
        .bind(org)
        .execute(c)
        .await?;
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MeetingInput {
    id: Option<Uuid>,
    title: String,
    place: String,
    begins: String,
    finishes: String,
    capacity: i64,
}
#[derive(FromRow, Serialize)]
struct Meeting {
    id: String,
    title: String,
    place: String,
    begins: String,
    finishes: String,
    capacity: i64,
    cancelled: i64,
    taken: i64,
}
pub(super) async fn events(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    r: &team::Rights,
) -> Result<Vec<Value>> {
    let rows=sqlx::query_as::<_,Meeting>("SELECT m.*,(SELECT COUNT(*) FROM booking b WHERE b.org=m.org AND b.yr=m.yr AND b.meeting=m.id) AS taken FROM meeting m WHERE org=$1 AND yr=$2 ORDER BY begins,title").bind(org).bind(yr).fetch_all(&mut *c).await?;
    let visible:Vec<(String,i64)>=sqlx::query_as("SELECT b.meeting,b.member_id FROM booking b JOIN roster s ON s.org=b.org AND s.yr=b.yr AND s.id=b.member_id WHERE b.org=$1 AND b.yr=$2 AND ($3=1 OR s.id=$4 OR (s.household=$4 AND s.minor=1)) ORDER BY b.member_id").bind(org).bind(yr).bind(i64::from(r.admin)).bind(r.member).fetch_all(c).await?;
    let now = stamp()?;
    Ok(rows
        .into_iter()
        .map(|m| {
            let ids = visible
                .iter()
                .filter(|(event, _)| event == &m.id)
                .map(|(_, id)| *id)
                .collect::<Vec<_>>();
            let mut v = json!(m);
            v["booked"] = json!(ids);
            v["ended"] = json!(m.finishes <= now);
            v
        })
        .collect())
}
pub(super) async fn save_event(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    v: MeetingInput,
) -> Result<()> {
    let (begin, end): (String, String) =
        sqlx::query_as("SELECT begins,finishes FROM calendar WHERE org=$1 AND yr=$2")
            .bind(org)
            .bind(yr)
            .fetch_one(&mut *c)
            .await?;
    ensure(
        [&v.begins, &v.finishes]
            .iter()
            .all(|s| s.len() == 16 && PrimitiveDateTime::parse(s, FORMAT).is_ok())
            && v.begins < v.finishes
            && v.begins >= begin
            && v.finishes <= format!("{end}T23:59"),
        "El evento debe empezar y terminar dentro de la temporada, en orden.",
    )?;
    let title = name(&v.title)?;
    ensure(
        v.place.chars().count() <= 120 && (0..=1000000).contains(&v.capacity),
        "Revisa el lugar y el aforo.",
    )?;
    if let Some(id) = v.id {
        billing::gateway::entries::can_edit(c, org, yr, &id.to_string()).await?;
        visitors::capacity(c, org, yr, &id.to_string(), v.capacity).await?;
        let n=sqlx::query("UPDATE meeting SET title=$4,place=$5,begins=$6,finishes=$7,capacity=$8 WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND ($8=0 OR $8>=(SELECT COUNT(*) FROM booking WHERE org=$1 AND yr=$2 AND meeting=$3))").bind(org).bind(yr).bind(id.to_string()).bind(title).bind(v.place.trim()).bind(v.begins).bind(v.finishes).bind(v.capacity).execute(c).await?.rows_affected();
        ensure(
            n == 1,
            "Evento no disponible o aforo inferior a las reservas.",
        )?;
    } else {
        sqlx::query("INSERT INTO meeting VALUES($1,$2,$3,$4,$5,$6,$7,$8,0)")
            .bind(org)
            .bind(yr)
            .bind(Uuid::new_v4().to_string())
            .bind(title)
            .bind(v.place.trim())
            .bind(v.begins)
            .bind(v.finishes)
            .bind(v.capacity)
            .execute(c)
            .await?;
    }
    Ok(())
}
pub(super) async fn reserve_place(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    r: &team::Rights,
    id: Uuid,
    member: i64,
    going: bool,
) -> Result<()> {
    let id = id.to_string();
    let (household, minor, enabled): (i64, i64, i64) = sqlx::query_as(
        "SELECT household,minor,enabled FROM roster WHERE org=$1 AND yr=$2 AND id=$3",
    )
    .bind(org)
    .bind(yr)
    .bind(member)
    .fetch_one(&mut *c)
    .await?;
    require(
        enabled == 1
            && (r.admin
                || (r.member == member && minor == 0)
                || (r.member == household && minor == 1)),
    )?;
    let capacity:i64=sqlx::query_scalar("SELECT capacity FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND finishes>$4").bind(org).bind(yr).bind(&id).bind(stamp()?).fetch_optional(&mut *c).await?.ok_or(invalid("Evento cancelado o finalizado."))?;
    if going {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM booking WHERE org=$1 AND yr=$2 AND meeting=$3",
        )
        .bind(org)
        .bind(yr)
        .bind(&id)
        .fetch_one(&mut *c)
        .await?;
        ensure(
            capacity == 0 || n < capacity,
            "No quedan plazas para este evento.",
        )?;
        let new = sqlx::query("INSERT INTO booking VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(org)
            .bind(yr)
            .bind(&id)
            .bind(member)
            .execute(c)
            .await?
            .rows_affected();
        ensure(new == 1, "Ya hay una reserva para este socio.")?;
    } else {
        sqlx::query("DELETE FROM booking WHERE org=$1 AND yr=$2 AND meeting=$3 AND member_id=$4")
            .bind(org)
            .bind(yr)
            .bind(&id)
            .bind(member)
            .execute(c)
            .await?;
    }
    Ok(())
}
