use super::*;
use crate::write::ensure;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command<T> {
    pub revision: i64,
    pub change: T,
}

pub async fn lock(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    u: &User,
    revision: i64,
) -> Result<team::Rights> {
    let rev: i64 = sqlx::query_scalar(
        "UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 RETURNING data_rev",
    )
    .bind(org)
    .fetch_one(&mut *c)
    .await?;
    let r = team::scope(c, u, org).await?;
    ensure(
        club::active(c, org).await? == yr,
        "Selecciona la temporada activa.",
    )?;
    if rev - 1 != revision {
        return Err(Problem(
            StatusCode::CONFLICT,
            "Se han producido cambios. Actualiza la pantalla antes de continuar.",
        ));
    }
    Ok(r)
}
pub fn encode(v: &impl Serialize) -> Result<String> {
    serde_json::to_string(v).map_err(fail)
}
pub fn decode<T: serde::de::DeserializeOwned>(v: &str) -> Result<T> {
    serde_json::from_str(v).map_err(fail)
}
pub fn id() -> String {
    Uuid::new_v4().to_string()
}
pub fn deadline(day: &str) -> Result<i64> {
    if day.is_empty() {
        return Ok(0);
    }
    Ok(crate::write::date(day)?
        .midnight()
        .assume_utc()
        .unix_timestamp()
        + 86400)
}
pub async fn read<T: serde::de::DeserializeOwned + Default>(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    module: &str,
) -> Result<T> {
    let data: Option<String> =
        sqlx::query_scalar("SELECT body FROM season_document WHERE org=$1 AND yr=$2 AND module=$3")
            .bind(o)
            .bind(y)
            .bind(module)
            .fetch_optional(c)
            .await?;
    data.map(|s| decode(&s))
        .transpose()
        .map(Option::unwrap_or_default)
}
pub async fn save(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    module: &str,
    body: &impl Serialize,
) -> Result<()> {
    sqlx::query("INSERT INTO season_document VALUES($1,$2,$3,$4) ON CONFLICT(org,yr,module) DO UPDATE SET body=excluded.body").bind(o).bind(y).bind(module).bind(encode(body)?).execute(c).await?;
    Ok(())
}
