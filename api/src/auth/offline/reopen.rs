use super::*;
use time::{PrimitiveDateTime, UtcOffset};

// A short-lived, read-only view for one browser. It never grants authority to
// charge points. All original checks run at the server when a sale arrives.
const MAX_SECONDS: i64 = 4 * 3600;

fn cutoff(local: OffsetDateTime, end: &str) -> Result<i64> {
    let limit = PrimitiveDateTime::parse(end, club::calendar::FORMAT)
        .map_err(|_| invalid("Fin de evento o temporada no válido."))?;
    let now = local.unix_timestamp();
    let mut until =
        (limit.assume_offset(local.offset()).unix_timestamp() + 60).min(now + MAX_SECONDS);
    // Do not carry a local calendar across a clock change with the old offset.
    let at = OffsetDateTime::from_unix_timestamp(until).map_err(fail)?;
    if UtcOffset::local_offset_at(at).map_err(fail)? != local.offset() {
        let mut start = now;
        while until - start > 1 {
            let mid = start + (until - start) / 2;
            let at = OffsetDateTime::from_unix_timestamp(mid).map_err(fail)?;
            if UtcOffset::local_offset_at(at).map_err(fail)? == local.offset() {
                start = mid
            } else {
                until = mid
            }
        }
    }
    Ok(until)
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn prepare(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    r: &team::Rights,
    p: &Rule,
    device: &str,
    site: &str,
    meeting: &str,
) -> Result<Value> {
    let local = OffsetDateTime::now_local().map_err(fail)?;
    let issued = local.unix_timestamp();
    let stamp = local.format(club::calendar::FORMAT).map_err(fail)?;
    let day = &stamp[..10];
    let last: String = sqlx::query_scalar(
        "SELECT finishes FROM calendar WHERE org=$1 AND yr=$2 AND begins<=$3 AND finishes>=$3",
    )
    .bind(o)
    .bind(y)
    .bind(day)
    .fetch_optional(&mut *c)
    .await?
    .ok_or(invalid("La fecha está fuera de la temporada."))?;
    let mut expires = cutoff(local, &format!("{last}T23:59"))?;
    let mut title = String::new();
    if !meeting.is_empty() {
        let (name,end):(String,String)=sqlx::query_as("SELECT title,finishes FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND begins<=$4 AND finishes>=$4")
            .bind(o).bind(y).bind(meeting).bind(&stamp).fetch_optional(&mut *c).await?.ok_or(invalid("El evento no está activo."))?;
        title = name;
        expires = expires.min(cutoff(local, &end)?);
    }
    if !r.permanent("camarero") {
        let end:i64=sqlx::query_scalar("SELECT ends FROM duty WHERE org=$1 AND yr=$2 AND assignee=$3 AND begins<=$4 AND ends>$4 AND duty_role='camarero' AND (site='' OR site=$5) AND (meeting='' OR meeting=$6) AND cancelled=0 AND stopped=0 ORDER BY ends LIMIT 1")
            .bind(o).bind(y).bind(&u.uid).bind(issued).bind(site).bind(meeting).fetch_optional(&mut *c).await?.ok_or_else(denied)?;
        expires = expires.min(end);
    }
    ensure(expires > issued, "El turno ha terminado.")?;
    let cfg: pos::Config = read(c, o, y, "pos").await?;
    ensure(
        cfg.points_enabled(site, meeting),
        "Medio de cobro desactivado.",
    )?;
    let inventory = inventory::Stock::load(c, o, y).await?;
    let bar = inventory
        .sites
        .get(site)
        .ok_or(invalid("Ubicación desconocida."))?;
    let label: String = sqlx::query_scalar("SELECT label FROM demo_org WHERE org=$1")
        .bind(o)
        .fetch_one(&mut *c)
        .await?;
    let list: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,cost FROM demo_item WHERE org=$1 AND yr=$2 ORDER BY label,id")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    let mut items = Vec::new();
    for (key, cost) in list {
        let Some(s) = inventory.skus.get(&key) else {
            continue;
        };
        if key.starts_with("mat-") || inventory.alcohol(&key) {
            continue;
        }
        items.push(json!({"id":key,"label":s.label,"category":s.category,"allergens":s.allergens,"cost":cost,"stock":inventory.stock(site,&key)}));
    }
    ensure(
        !items.is_empty(),
        "No hay artículos disponibles sin alcohol.",
    )?;
    let mut holds: Vec<Hold> = if p.mode == "reserve" {
        sqlx::query_as("SELECT * FROM offline_hold WHERE org=$1 AND yr=$2 AND operator=$3 AND device=$4 AND site=$5 AND meeting=$6 AND settled=0 ORDER BY created,id")
            .bind(o).bind(y).bind(&u.uid).bind(device).bind(site).bind(meeting).fetch_all(&mut *c).await?
    } else {
        vec![]
    };
    let used:i64=sqlx::query_scalar("SELECT CAST(COALESCE(SUM(points),0) AS BIGINT) FROM offline_sale WHERE org=$1 AND yr=$2 AND operator=$3 AND meeting=$4 AND instant>=$5 AND hold_id=''")
        .bind(o).bind(y).bind(&u.uid).bind(meeting).bind(issued-86400).fetch_one(&mut *c).await?;
    let nonce = id();
    // Never ship the unsalted redemption proof or the person's identifier in
    // this view, even for an exclusive reservation.
    let passes = eligible(c, o, y).await?;
    let tokens: Map<_, _> = passes
        .into_iter()
        .map(|pass| {
            (
                digest(&pass),
                digest(&format!("fila-eligible:{nonce}:{pass}")),
            )
        })
        .collect();
    holds.retain_mut(|h| {
        if let Some(token) = tokens.get(&h.fingerprint) {
            h.fingerprint = token.clone();
            true
        } else {
            false
        }
    });
    let mut valid: Vec<_> = if p.mode == "reserve" {
        ensure(
            !holds.is_empty(),
            "Reserva saldo para esta barra antes de preparar la reapertura.",
        )?;
        holds.iter().map(|h| h.fingerprint.clone()).collect()
    } else {
        tokens.into_values().collect()
    };
    valid.sort_unstable();
    valid.dedup();
    ensure(
        !valid.is_empty(),
        "No hay carnets autorizados sin conexión.",
    )?;
    Ok(
        json!({"version":1,"org":o,"yr":y,"label":label,"device":device,"me":u.uid,"meeting":meeting,"title":title,"site":site,"bar":bar,"issued":issued,"expires":expires,"items":items,"rule":p,"used":used,"holds":holds,"eligibility":{"nonce":nonce,"valid":valid}}),
    )
}
