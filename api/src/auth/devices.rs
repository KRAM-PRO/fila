//! Server-side queue for local Rust agents. No delivery via a web session.
use super::*;
use crate::{peripheral::DeviceConfig, write::ensure};
mod render;
#[cfg(test)]
mod tests;

pub(super) const TTL: i64 = 180;
const MAX_DEVICES: i64 = 32;

pub(super) fn available() -> bool {
    std::env::var("FILA_EQUIPOS").as_deref() == Ok("1")
        && std::env::var("FILA_PUBLIC_ORIGIN").is_ok_and(|s| s.starts_with("https://"))
}

#[derive(FromRow, Serialize)]
struct Device {
    id: String,
    label: String,
    kind: String,
    site: String,
    zone: String,
    width: i64,
    automatic: i64,
    seen: i64,
}
impl Device {
    fn visible(&self, r: &team::Rights) -> bool {
        let duty = |role| r.at(role, &self.site, None);
        r.admin
            || match self.kind.as_str() {
                "private" => r.cash && duty("cajero"),
                "kitchen" => (r.kitchen && duty("cocina")) || (r.bar && duty("camarero")),
                _ => (r.cash && duty("cajero")) || (r.bar && duty("camarero")),
            }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Register {
        label: String,
        kind: String,
        width: u16,
        site: String,
        zone: String,
        automatic: bool,
    },
    Revoke {
        device: String,
    },
    Queue {
        device: String,
        request: String,
        document: String,
        reference: String,
    },
    Cancel {
        device: String,
        request: String,
    },
}

fn check_role(r: &team::Rights) -> Result<()> {
    require(r.admin || r.cash || r.kitchen || r.bar)
}

// Order all output decisions against season changes, revocations and refunds.
// A printer heartbeat must never invalidate a user's open order form.
async fn lock(c: &mut AnyConnection, o: &str, y: i64) -> Result<()> {
    let n=sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1 AND paused=0 AND EXISTS (SELECT 1 FROM club WHERE org=$1 AND active=$2)")
        .bind(o).bind(y).execute(&mut *c).await?.rows_affected();
    require(n == 1 && local(c).await? && club::active(c, o).await? == y)
}

pub(crate) async fn list(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
) -> Output {
    require(available())?;
    let u = user(&pool, &h).await?;
    let mut c = pool.begin().await?;
    let r = team::scope(&mut c, &u, &o).await?;
    check_role(&r)?;
    require(local(&mut c).await? && club::active(&mut c, &o).await? == y)?;
    let mut devices = sqlx::query_as::<_, Device>(
        "SELECT * FROM print_device WHERE org=$1 AND yr=$2 AND revoked=0 ORDER BY label,id",
    )
    .bind(&o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?;
    devices.retain(|d| d.visible(&r));
    #[derive(Serialize, FromRow)]
    struct Recent {
        device: String,
        id: String,
        document: String,
        number: i64,
        created: i64,
        changed: i64,
        state: String,
        automatic: i64,
    }
    let mut jobs=sqlx::query_as::<_,Recent>("SELECT j.device,j.id,j.document,COALESCE(t.number,0) AS number,j.created,j.changed,j.state,CAST(CASE WHEN j.actor='' THEN 1 ELSE 0 END AS BIGINT) AS automatic
        FROM print_job j LEFT JOIN sale_ticket t ON j.document='sale' AND t.org=j.org AND t.yr=j.yr AND t.id=j.subject
        WHERE j.org=$1 AND j.yr=$2 AND ($3=1 OR j.actor=$4 OR j.actor='') ORDER BY j.created DESC,j.id DESC LIMIT 60")
        .bind(&o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(&mut *c).await?;
    let stamp = now();
    jobs.retain(|v| devices.iter().any(|d| d.id == v.device));
    for v in &mut jobs {
        if v.state == "pending" && v.created <= stamp - TTL {
            v.state = "expired".into();
        }
        if v.state == "taken" && v.changed <= stamp - 60 {
            v.state = "uncertain".into();
        }
    }
    c.commit().await?;
    Ok(Json(json!({"devices":devices,"jobs":jobs,"now":stamp})))
}

pub(crate) async fn change(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(action): Json<Action>,
) -> Output {
    require(available())?;
    let u = user(&pool, &h).await?;
    let mut c = pool.begin().await?;
    lock(&mut c, &o, y).await?;
    let r = team::scope(&mut c, &u, &o).await?;
    check_role(&r)?;
    let mut data = json!({"ok":true});
    let stamp = now();
    let msg = match action {
        Action::Register {
            label,
            kind,
            width,
            site,
            zone,
            automatic,
        } => {
            require(r.admin)?;
            let label = name(&label)?;
            ensure(
                !label.chars().any(char::is_control)
                    && matches!(kind.as_str(), "ticket" | "kitchen" | "private" | "display")
                    && matches!(width, 58 | 80)
                    && !(automatic && kind == "private"),
                "Revisa nombre, uso y ancho del equipo.",
            )?;
            let stock = inventory::Stock::load(&mut c, &o, y).await?;
            ensure(
                stock.sites.contains_key(&site),
                "Elige una barra disponible.",
            )?;
            ensure(
                if kind == "kitchen" {
                    !zone.is_empty()
                        && zone.len() <= 60
                        && stock.skus.values().any(|sku| sku.zone == zone)
                } else {
                    zone.is_empty()
                },
                "Selecciona la zona asignada a los productos de cocina.",
            )?;
            let count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM print_device WHERE org=$1 AND yr=$2 AND revoked=0",
            )
            .bind(&o)
            .bind(y)
            .fetch_one(&mut *c)
            .await?;
            ensure(
                count < MAX_DEVICES,
                "La temporada ya tiene 32 equipos activos.",
            )?;
            let repeated:i64=sqlx::query_scalar("SELECT COUNT(*) FROM print_device WHERE org=$1 AND yr=$2 AND revoked=0 AND label=$3")
                .bind(&o).bind(y).bind(&label).fetch_one(&mut *c).await?;
            ensure(
                repeated == 0,
                "Usa un nombre distinto para identificar la salida.",
            )?;
            let key = token();
            let id = ops::id();
            sqlx::query("INSERT INTO print_device(org,yr,id,label,kind,site,zone,width,automatic,fingerprint,created) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
                .bind(&o).bind(y).bind(&id).bind(&label).bind(&kind).bind(site).bind(zone).bind(i64::from(width))
                .bind(i64::from(automatic)).bind(digest(&key)).bind(stamp).execute(&mut *c).await?;
            data["config"] = json!(DeviceConfig {
                origin: std::env::var("FILA_PUBLIC_ORIGIN").map_err(fail)?,
                device: id.clone(),
                kind,
                width,
                key
            });
            format!("Alta de equipo · {label} · {id}")
        }
        Action::Revoke { device } => {
            require(r.admin)?;
            let n = sqlx::query(
                "UPDATE print_device SET revoked=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND revoked=0",
            )
            .bind(&o)
            .bind(y)
            .bind(&device)
            .bind(stamp)
            .execute(&mut *c)
            .await?
            .rows_affected();
            require(n == 1)?;
            sqlx::query("UPDATE print_job SET state='cancelled',changed=$4 WHERE org=$1 AND yr=$2 AND device=$3 AND state='pending'")
                .bind(&o).bind(y).bind(&device).bind(stamp).execute(&mut *c).await?;
            format!("Baja de equipo · {device}")
        }
        Action::Queue {
            device,
            request,
            document,
            reference,
        } => {
            ensure(
                Uuid::parse_str(&request).is_ok(),
                "Solicitud de impresión no válida.",
            )?;
            let d = active(&mut c, &o, y, &device).await?;
            require(d.visible(&r))?;
            let subject = render::authorize(&mut c, &o, y, &d, &r, &document, &reference).await?;
            let prior:Option<(String,String,String)>=sqlx::query_as("SELECT document,subject,actor FROM print_job WHERE org=$1 AND yr=$2 AND device=$3 AND id=$4")
                .bind(&o).bind(y).bind(&device).bind(&request).fetch_optional(&mut *c).await?;
            if let Some((doc, ref_id, actor)) = prior {
                require(doc == document && ref_id == subject && actor == u.uid)?;
                return Ok(Json(json!({"ok":true,"repeated":true})));
            }
            let recent:i64=sqlx::query_scalar("SELECT COUNT(*) FROM print_job WHERE org=$1 AND yr=$2 AND device=$3 AND document=$4 AND subject=$5 AND state<>'cancelled' AND
                 (created>$6 OR (state='pending' AND created>$7) OR (state='taken' AND changed>$8))")
                .bind(&o).bind(y).bind(&device).bind(&document).bind(&subject)
                .bind(stamp-10).bind(stamp-TTL).bind(stamp-60).fetch_one(&mut *c).await?;
            ensure(
                recent == 0,
                "Ya hay un envío reciente. Consulta la cola antes de volver a imprimir.",
            )?;
            let burst: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM print_job WHERE org=$1 AND yr=$2 AND created>$3 AND actor=$4",
            )
            .bind(&o)
            .bind(y)
            .bind(stamp - 60)
            .bind(&u.uid)
            .fetch_one(&mut *c)
            .await?;
            ensure(burst < 60, "Espera antes de enviar más trabajos.")?;
            sqlx::query("INSERT INTO print_job(org,yr,device,id,document,subject,actor,created,state,changed)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8,'pending',$8)")
                .bind(&o).bind(y).bind(&device).bind(&request).bind(&document).bind(subject).bind(&u.uid).bind(stamp)
                .execute(&mut *c).await?;
            format!("Solicitud de impresión · {device} · {request}")
        }
        Action::Cancel { device, request } => {
            let n=sqlx::query("UPDATE print_job SET state='cancelled',changed=$5 WHERE org=$1 AND yr=$2 AND device=$3 AND id=$4 AND state='pending' AND ($6=1 OR actor=$7)")
                .bind(&o).bind(y).bind(&device).bind(&request).bind(stamp).bind(i64::from(r.admin)).bind(&u.uid)
                .execute(&mut *c).await?.rows_affected();
            ensure(n == 1, "El trabajo ya no está disponible para cancelar.")?;
            format!("Impresión cancelada · {device} · {request}")
        }
    };
    audit(&mut c, &u.uid, &o, &msg).await?;
    c.commit().await?;
    Ok(Json(data))
}

async fn active(c: &mut AnyConnection, o: &str, y: i64, id: &str) -> Result<Device> {
    sqlx::query_as("SELECT * FROM print_device WHERE org=$1 AND yr=$2 AND id=$3 AND revoked=0")
        .bind(o)
        .bind(y)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(denied)
}

// Only create references in the sale transaction. Neither the network nor
// printer readiness is involved in committing a ticket.
pub(super) async fn automatic(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    ticket: &str,
    site: &str,
) -> Result<()> {
    if !available() || !local(c).await? {
        return Ok(());
    }
    let devices:Vec<String>=sqlx::query_scalar("SELECT d.id FROM print_device d JOIN org_policy p ON p.org=d.org AND p.paused=0
        WHERE d.org=$1 AND d.yr=$2 AND d.site=$3 AND d.revoked=0 AND d.automatic=1
        AND ((d.kind IN ('ticket','display') AND (','||p.disabled||',') NOT LIKE '%,bar,%')
            OR (d.kind='kitchen' AND (','||p.disabled||',') NOT LIKE '%,kitchen,%'
            AND EXISTS (SELECT 1 FROM kitchen k WHERE k.org=d.org AND k.yr=d.yr AND k.ticket=$4 AND k.zone=d.zone AND k.status='queued')))")
        .bind(o).bind(y).bind(site).bind(ticket).fetch_all(&mut *c).await?;
    for device in devices {
        sqlx::query(
            "INSERT INTO print_job(org,yr,device,id,document,subject,actor,created,state,changed)
            VALUES($1,$2,$3,$4,'sale',$5,'',$6,'pending',$6)",
        )
        .bind(o)
        .bind(y)
        .bind(device)
        .bind(ops::id())
        .bind(ticket)
        .bind(now())
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Poll {
    Next,
    Finish { id: String, written: bool },
}

pub(crate) async fn agent(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Json(request): Json<Poll>,
) -> Result<Response> {
    require(available() && !h.contains_key(header::COOKIE) && !h.contains_key(header::ORIGIN))?;
    let key = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| s.len() == 43)
        .ok_or_else(denied)?;
    let answer = poll(&pool, &vault, &digest(key), request).await?;
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(answer)).into_response())
}

async fn poll(pool: &AnyPool, vault: &Vault, hash: &str, request: Poll) -> Result<Value> {
    let stamp = now();
    // Fast path: no write transaction while idle except for the heartbeat.
    let (o,y,device,seen,waiting):(String,i64,String,i64,i64)=sqlx::query_as(
        "SELECT d.org,d.yr,d.id,d.seen,CAST(CASE WHEN EXISTS (
            SELECT 1 FROM print_job j WHERE j.org=d.org AND j.yr=d.yr AND j.device=d.id AND j.state='pending' AND j.created>$2
          ) THEN 1 ELSE 0 END AS BIGINT)
         FROM print_device d JOIN club b ON b.org=d.org AND b.active=d.yr
         JOIN org_policy p ON p.org=d.org AND p.paused=0
         WHERE d.fingerprint=$1 AND d.revoked=0 AND EXISTS (SELECT 1 FROM workspace_mode WHERE singleton=1 AND mode='local')")
        .bind(hash).bind(stamp-TTL).fetch_optional(pool).await?.ok_or_else(denied)?;
    if matches!(request, Poll::Next) && waiting == 0 && seen > stamp - 20 {
        return Ok(json!({"device":device,"job":null}));
    }
    let mut c = pool.begin().await?;
    lock(&mut c, &o, y).await?;
    let n=sqlx::query("UPDATE print_device SET seen=$1 WHERE org=$2 AND yr=$3 AND id=$4 AND fingerprint=$5 AND revoked=0")
        .bind(stamp).bind(&o).bind(y).bind(&device).bind(hash).execute(&mut *c).await?.rows_affected();
    require(n == 1)?;
    let mut result = json!({"device":device,"job":null});
    match request {
        Poll::Finish { id, written } => {
            let target = if written { "written" } else { "failed" };
            let n=sqlx::query("UPDATE print_job SET state=$5,changed=$6 WHERE org=$1 AND yr=$2 AND device=$3 AND id=$4 AND state IN ('taken',$5)")
                .bind(&o).bind(y).bind(&device).bind(id).bind(target).bind(stamp).execute(&mut *c).await?.rows_affected();
            require(n == 1)?;
        }
        Poll::Next => {
            let d = active(&mut c, &o, y, &device).await?;
            let next: Option<(String, String, String)> = sqlx::query_as(
                "SELECT j.id,j.document,j.subject FROM print_job j LEFT JOIN sale_ticket t
                ON j.document='sale' AND t.org=j.org AND t.yr=j.yr AND t.id=j.subject
                WHERE j.org=$1 AND j.yr=$2 AND j.device=$3 AND j.state='pending' AND j.created>$4
                ORDER BY j.created,COALESCE(t.number,0),j.id LIMIT 1",
            )
            .bind(&o)
            .bind(y)
            .bind(&device)
            .bind(stamp - TTL)
            .fetch_optional(&mut *c)
            .await?;
            if let Some((id, doc, subject)) = next {
                let payload = render::build(&mut c, &o, y, &d, &doc, &subject, vault).await?;
                let state = if payload.is_some() {
                    "taken"
                } else {
                    "cancelled"
                };
                let n=sqlx::query("UPDATE print_job SET state=$5,changed=$6 WHERE org=$1 AND yr=$2 AND device=$3 AND id=$4 AND state='pending'")
                    .bind(&o).bind(y).bind(&device).bind(&id).bind(state).bind(stamp).execute(&mut *c).await?.rows_affected();
                require(n == 1)?;
                if let Some(job) = payload {
                    result["job"] = json!({"id":id,"data":job});
                }
            }
        }
    }
    // Commit the claim before handing content to the agent. A lost response
    // produces an uncertain result, never an unsolicited second print.
    c.commit().await?;
    Ok(result)
}

// Queued receipts and displays belong to the immutable sale. A correction
// only refreshes automatic slips for the affected preparation station.
pub(super) async fn correction(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    ticket: &str,
    site: &str,
    zone: &str,
) -> Result<()> {
    if !available() || !local(c).await? {
        return Ok(());
    }
    revise(c, o, y, ticket, site, zone).await
}

async fn revise(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    ticket: &str,
    site: &str,
    zone: &str,
) -> Result<()> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT d.id FROM print_device d JOIN org_policy p ON p.org=d.org AND p.paused=0
        WHERE d.org=$1 AND d.yr=$2 AND d.site=$3 AND d.zone=$4 AND d.revoked=0 AND d.automatic=1
        AND d.kind='kitchen' AND (','||p.disabled||',') NOT LIKE '%,kitchen,%'",
    )
    .bind(o)
    .bind(y)
    .bind(site)
    .bind(zone)
    .fetch_all(&mut *c)
    .await?;
    let stamp = now();
    for device in ids {
        // The agent renders the latest snapshot on claim. A taken job, even
        // if not yet confirmed, is never assumed to be safe to overwrite.
        let pending=sqlx::query("UPDATE print_job SET created=$6,changed=$6
            WHERE org=$1 AND yr=$2 AND device=$3 AND document='sale' AND subject=$4 AND state=$5 AND actor=''")
            .bind(o).bind(y).bind(&device).bind(ticket).bind("pending").bind(stamp).execute(&mut *c).await?.rows_affected();
        if pending == 0 {
            sqlx::query("INSERT INTO print_job(org,yr,device,id,document,subject,actor,created,state,changed)
                VALUES($1,$2,$3,$4,'sale',$5,'',$6,'pending',$6)")
                .bind(o).bind(y).bind(device).bind(ops::id()).bind(ticket).bind(stamp).execute(&mut *c).await?;
        }
    }
    Ok(())
}
