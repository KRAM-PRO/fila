use super::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub mod backup;
pub mod monitor;
mod operations;
mod service_backup;
#[derive(Clone)]
pub struct Runtime {
    pub monitor: monitor::Monitor,
    data: PathBuf,
    started: i64,
    errors: Arc<Mutex<BTreeMap<u16, (u64, i64)>>>,
    writer: Arc<Semaphore>,
}
impl Runtime {
    pub fn new(data: PathBuf) -> Self {
        Self {
            monitor: monitor::Monitor::default(),
            data,
            started: now(),
            errors: Default::default(),
            writer: Arc::new(Semaphore::new(1)),
        }
    }
    pub fn record(&self, status: StatusCode) {
        if (status.is_client_error() || status.is_server_error())
            && let Ok(mut map) = self.errors.lock()
        {
            let row = map.entry(status.as_u16()).or_default();
            row.0 += 1;
            row.1 = now();
        }
    }
}

async fn root(pool: &AnyPool, h: &HeaderMap) -> Result<User> {
    let u = user(pool, h).await?;
    require(u.root == 1 && u.terminal.is_empty())?;
    Ok(u)
}
pub(super) async fn log(c: &mut AnyConnection, uid: &str, org: &str, detail: &str) -> Result<()> {
    sqlx::query("INSERT INTO platform_log(id,actor,org,detail,instant) VALUES($1,$2,$3,$4,$5)")
        .bind(Uuid::new_v4().to_string())
        .bind(uid)
        .bind(org)
        .bind(detail)
        .bind(now())
        .execute(&mut *c)
        .await?;
    audit(c, uid, org, detail).await
}
// Once a local administrator takes over, platform access no longer implies
// membership. Outstanding invitations issued during provisioning are invalid.
async fn handover(c: &mut AnyConnection, org: &str) -> std::result::Result<(), sqlx::Error> {
    let local: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM membership m JOIN account a ON m.uid=a.uid
        WHERE m.org=$1 AND a.root IS NULL AND (','||m.roles||',') LIKE '%,admin,%'",
    )
    .bind(org)
    .fetch_one(&mut *c)
    .await?;
    if local > 0 {
        sqlx::query("DELETE FROM invitation WHERE org=$1 AND issuer IN (SELECT uid FROM account WHERE root=1)")
            .bind(org).execute(&mut *c).await?;
        sqlx::query("UPDATE privacy_case SET detached=1 WHERE org=$1 AND closed=0 AND uid IN (SELECT uid FROM account WHERE root=1)")
            .bind(org).execute(&mut *c).await?;
        sqlx::query(
            "DELETE FROM membership WHERE org=$1 AND uid IN (SELECT uid FROM account WHERE root=1)",
        )
        .bind(org)
        .execute(&mut *c)
        .await?;
    }
    sqlx::query("DELETE FROM support_request WHERE org=$1 AND approved_by IS NOT NULL AND approved_by NOT IN
        (SELECT uid FROM membership WHERE org=$1 AND (','||roles||',') LIKE '%,admin,%')")
        .bind(org).execute(c).await?;
    Ok(())
}
pub(crate) async fn handover_existing(db: &AnyPool) -> std::result::Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let orgs: Vec<String> = sqlx::query_scalar(
        "SELECT org FROM membership WHERE uid IN (SELECT uid FROM account WHERE root=1)",
    )
    .fetch_all(&mut *tx)
    .await?;
    for org in orgs {
        handover(&mut tx, &org).await?;
    }
    tx.commit().await
}
pub(super) async fn reconcile(c: &mut AnyConnection, org: &str) -> Result<()> {
    handover(c, org).await?;
    Ok(())
}

#[derive(Serialize, FromRow)]
pub(crate) struct Support {
    ticket: String,
    reason: String,
    until_at: i64,
    pub(crate) approved: i64,
    pub(crate) operations: i64,
}
pub(crate) async fn request(c: &mut AnyConnection, org: &str) -> Result<Option<Support>> {
    Ok(sqlx::query_as("SELECT ticket,reason,until_at,operations,CAST(CASE WHEN approved_by IS NULL THEN 0 ELSE 1 END AS BIGINT) approved
        FROM support_request WHERE org=$1 AND until_at>$2").bind(org).bind(now()).fetch_optional(c).await?)
}
#[derive(Serialize, FromRow)]
pub(crate) struct Notice {
    id: String,
    title: String,
    body: String,
    expires: i64,
}
pub(crate) async fn notices(c: &mut AnyConnection, org: &str) -> Result<Vec<Notice>> {
    Ok(sqlx::query_as(
        "SELECT id,title,body,expires FROM bulletin WHERE (org IS NULL OR org=$1)
        AND withdrawn=0 AND expires>$2 ORDER BY created DESC,id",
    )
    .bind(org)
    .bind(now())
    .fetch_all(c)
    .await?)
}
// Wallet credentials are only accessible to the web process. Check the
// platform session before it reads any of the issuer files.
pub(super) async fn wallet_access(State(db): State<AnyPool>, h: HeaderMap) -> Output {
    root(&db, &h).await?;
    Ok(Json(json!({"allowed": true})))
}

pub(super) async fn dashboard(
    State(db): State<AnyPool>,
    Extension(runtime): Extension<Runtime>,
    h: HeaderMap,
) -> Output {
    let u = root(&db, &h).await?;
    let mut conn = db.acquire().await?;
    let engine = conn.backend_name().to_owned();
    let rows = sqlx::query_as::<
        _,
        (
            String,
            String,
            String,
            i64,
            i64,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            String,
        ),
    >(
        "SELECT o.org,o.label,o.accent,p.paused,p.sample,p.disabled,COALESCE(NULLIF(p.language_code,''),p.locale),p.labels,p.version,
        CAST(CASE WHEN m.uid IS NULL THEN 0 ELSE 1 END AS BIGINT),COALESCE(e.last_at,0),p.plan_draft
        FROM demo_org o JOIN org_policy p ON p.org=o.org
        LEFT JOIN membership m ON m.uid=$1 AND o.org=m.org
        LEFT JOIN (SELECT org,MAX(instant) last_at FROM access_event GROUP BY org) e ON o.org=e.org
        ORDER BY p.paused,o.label",
    )
    .bind(&u.uid)
    .fetch_all(&mut *conn)
    .await?;
    let mut orgs = vec![];
    for (
        org,
        label,
        accent,
        paused,
        sample,
        disabled,
        locale,
        labels,
        version,
        managed,
        last,
        draft,
    ) in rows
    {
        let support = request(&mut conn, &org).await?;
        let plan: Value = serde_json::from_str(&draft).map_err(fail)?;
        let labels: Value = serde_json::from_str(&labels).map_err(fail)?;
        orgs.push(
            json!({"org":org,"label":label,"accent":accent,"paused":paused==1,"sample":sample==1,
            "disabled":disabled.split_terminator(',').collect::<Vec<_>>(),"locale":locale,
            "languages":languages::options(&mut conn,&org).await?,"plan":plan,"labels":labels,"version":version,"managed":managed==1,"last":last,"support":support}),
        );
    }
    let yr = crate::seed::current();
    let (members,fees,settled,items,sales):(i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT count(*) FROM roster r JOIN club c ON c.org=r.org AND c.active=r.yr WHERE enabled=1),
        (SELECT count(*) FROM demo_fee f JOIN club c ON c.org=f.org AND c.active=f.yr),
        (SELECT count(*) FROM demo_fee f JOIN club c ON c.org=f.org AND c.active=f.yr WHERE paid=due),
        (SELECT count(*) FROM demo_item i JOIN club c ON c.org=i.org AND c.active=i.yr),
        (SELECT count(*) FROM sale_ticket t JOIN club c ON c.org=t.org AND c.active=t.yr WHERE t.voided=0)
        + (SELECT count(*) FROM demo_entry e JOIN club c ON c.org=e.org AND c.active=e.yr WHERE e.points<0 AND e.method='Puntos'
           AND NOT EXISTS(SELECT 1 FROM sale_ticket t WHERE t.org=e.org AND t.yr=e.yr AND t.id=e.request_id))")
        .fetch_one(&mut *conn).await?;
    let events = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT org,detail,instant FROM platform_log ORDER BY instant DESC,id LIMIT 60",
    )
    .fetch_all(&mut *conn)
    .await?;
    let messages=sqlx::query_as::<_,(String,String,String,String,i64)>(
        "SELECT id,coalesce(org,''),title,body,expires FROM bulletin WHERE expires>$1 AND withdrawn=0 ORDER BY created DESC,id")
        .bind(now()).fetch_all(&mut *conn).await?;
    let sync = sqlx::query_as::<_, (String, i64, i64, i64)>(
        "SELECT s.org,COUNT(*),COUNT(CASE WHEN s.data_rev<p.data_rev THEN 1 END),MAX(s.received)
         FROM local_sync s JOIN org_policy p ON p.org=s.org
         JOIN access_session a ON a.sid=s.sid JOIN membership m ON m.uid=a.uid AND m.org=s.org
         WHERE p.paused=0 AND a.locked=0 AND a.seen>$1 AND a.created>$2
         GROUP BY s.org ORDER BY s.org",
    )
    .bind(now() - 1800)
    .bind(now() - 43200)
    .fetch_all(&mut *conn)
    .await?;
    let pilot = local(&mut conn).await?;
    let instance = backup::instance(&mut conn).await?;
    drop(conn);
    let summary = if pilot {
        service_backup::overview(&runtime.data, &engine)
    } else {
        Value::Null
    };
    let supported = engine == "SQLite" && !runtime.data.as_os_str().is_empty();
    let backups = if supported {
        backup::inventory(&runtime, &instance)?
    } else {
        vec![]
    };
    let tasks = runtime.monitor.overview(runtime.started, pilot)?;
    let errors = runtime.errors.lock().map_err(fail)?.clone();
    Ok(Json(
        json!({"local":pilot,"orgs":orgs,"year":yr,"members":members,"fees":fees,"settled":settled,"items":items,"sales":sales,
        "sync":sync,"events":events,"messages":messages,"engine":engine,"started":runtime.started,"errors":errors,"tasks":tasks,
        "serviceBackup":summary,"backups":backups,"backupEnabled":supported,"instance":instance}),
    ))
}

// Stored only in the platform panel. This model cannot activate billing.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlanDraft {
    name: String,
    basis: String,
    threshold: i64,
    cents: i64,
    discount: i64,
    commission: i64,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    State {
        org: String,
        version: i64,
        paused: bool,
        reason: String,
    },
    Configure {
        org: String,
        version: i64,
        locale: String,
        disabled: Vec<String>,
        labels: BTreeMap<String, String>,
        plan: Option<PlanDraft>,
    },
    Publish {
        org: String,
        title: String,
        body: String,
        days: i64,
    },
    Withdraw {
        id: String,
    },
}
fn text(s: &str, min: usize, max: usize) -> Result<&str> {
    let s = s.trim();
    if !(min..=max).contains(&s.chars().count()) || s.contains('\0') {
        return Err(invalid("Revisa la longitud y el contenido del texto."));
    }
    Ok(s)
}
pub(super) fn changed(n: u64) -> Result<()> {
    if n == 1 {
        Ok(())
    } else {
        Err(Problem(
            StatusCode::CONFLICT,
            "Los datos han cambiado. Actualiza el panel e inténtalo de nuevo.",
        ))
    }
}
const FEATURES: [&str; 8] = [
    "cash", "bar", "wallet", "gate", "kitchen", "guest", "tpv", "debit",
];
pub(super) async fn change(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Json(input): Json<Action>,
) -> Output {
    let u = root(&db, &h).await?;
    let mut tx = db.begin().await?;
    let (org, detail) = match input {
        Action::State {
            org,
            version,
            paused,
            reason,
        } => {
            let reason = text(&reason, 4, 180)?;
            changed(sqlx::query("UPDATE org_policy SET paused=$1,version=version+1 WHERE org=$2 AND version=$3 AND paused<>$1")
                .bind(i64::from(paused)).bind(&org).bind(version).execute(&mut *tx).await?.rows_affected())?;
            if paused {
                for sql in [
                    "DELETE FROM access_session WHERE terminal=$1",
                    "DELETE FROM support_request WHERE org=$1",
                    "DELETE FROM invitation WHERE org=$1",
                    "UPDATE club SET join_code=NULL WHERE org=$1",
                ] {
                    sqlx::query(sql).bind(&org).execute(&mut *tx).await?;
                }
            }
            (
                org,
                format!(
                    "{} · {reason}",
                    if paused {
                        "Suspensión"
                    } else {
                        "Reactivación"
                    }
                ),
            )
        }
        Action::Configure {
            org,
            version,
            locale,
            mut disabled,
            labels,
            plan,
        } => {
            let (base, custom) = languages::split(&mut tx, &org, &locale).await?;
            if disabled.iter().any(|k| !FEATURES.contains(&k.as_str())) {
                return Err(invalid("Idioma o módulo no admitido."));
            }
            for (key, value) in &labels {
                if !matches!(
                    key.as_str(),
                    "members"
                        | "wallet"
                        | "bar"
                        | "products"
                        | "team"
                        | "access"
                        | "summary"
                        | "history"
                        | "settings"
                        | "profile"
                        | "platform"
                        | "calendar"
                        | "billing"
                        | "inventory"
                        | "counter"
                        | "kitchen"
                        | "orders"
                        | "visitors"
                        | "shifts"
                        | "finance"
                        | "messages"
                        | "offline"
                ) {
                    return Err(invalid("Etiqueta no válida."));
                }
                text(value, 1, 32)?;
            }
            let production = local(&mut tx).await?;
            if production {
                disabled.push("tpv".into());
            }
            disabled.sort();
            disabled.dedup();
            // Always retain a usable collection method for open seasons.
            if disabled.iter().any(|v| v == "debit" || v == "tpv") {
                let methods: String = sqlx::query_scalar(
                    "SELECT methods FROM demo_season WHERE org=$1 AND yr=(SELECT active FROM club WHERE org=$1)",
                )
                .bind(&org)
                .fetch_one(&mut *tx)
                .await?;
                let fee_terminal = if production {
                    billing::gateway::live::active(&mut tx, &org).await?
                } else {
                    !disabled.iter().any(|v| v == "tpv")
                };
                if !methods.split(',').any(|m| match m {
                    "Efectivo" => true,
                    "TPV" => fee_terminal,
                    "Domiciliación" => !disabled.iter().any(|v| v == "debit"),
                    _ => false,
                }) {
                    return Err(invalid(
                        "Activa otro método de cobro en la cábila antes de desactivar el último.",
                    ));
                }
            }
            if let Some(p) = &plan {
                text(&p.name, 1, 60)?;
                if !matches!(p.basis.as_str(), "event" | "member" | "season")
                    || !(0..=1000000).contains(&p.threshold)
                    || !(0..=100000000).contains(&p.cents)
                    || !(0..=10000).contains(&p.discount)
                    || !(0..=10000).contains(&p.commission)
                {
                    return Err(invalid("Revisa el borrador de plan."));
                }
            }
            let flags = disabled.join(",");
            changed(sqlx::query("UPDATE org_policy SET disabled=$1,locale=$2,language_code=$7,labels=$3,plan_draft=$6,version=version+1 WHERE org=$4 AND version=$5")
                .bind(&flags).bind(&base).bind(serde_json::to_string(&labels).map_err(fail)?)
                .bind(&org).bind(version).bind(serde_json::to_string(&plan).map_err(fail)?).bind(custom).execute(&mut *tx).await?.rows_affected())?;
            sqlx::query("DELETE FROM access_session WHERE terminal=$1")
                .bind(&org)
                .execute(&mut *tx)
                .await?;
            (
                org,
                format!(
                    "Configuración · {locale} · {} módulos desactivados",
                    disabled.len()
                ),
            )
        }
        Action::Publish {
            org,
            title,
            body,
            days,
        } => {
            let title = text(&title, 2, 90)?;
            let body = text(&body, 2, 600)?;
            if !(1..=90).contains(&days) {
                return Err(invalid("La duración debe estar entre 1 y 90 días."));
            }
            if !org.is_empty() {
                sqlx::query("SELECT org FROM org_policy WHERE org=$1")
                    .bind(&org)
                    .fetch_one(&mut *tx)
                    .await?;
            }
            sqlx::query(
                "INSERT INTO bulletin(id,org,title,body,created,expires) VALUES($1,$2,$3,$4,$5,$6)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind((!org.is_empty()).then_some(&org))
            .bind(title)
            .bind(body)
            .bind(now())
            .bind(now() + days * 86400)
            .execute(&mut *tx)
            .await?;
            (org, format!("Comunicado publicado · {title}"))
        }
        Action::Withdraw { id } => {
            let org:String=sqlx::query_scalar("UPDATE bulletin SET withdrawn=1 WHERE id=$1 AND withdrawn=0 RETURNING COALESCE(org,'')")
                .bind(id).fetch_one(&mut *tx).await?;
            (org, "Comunicado retirado".into())
        }
    };
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 OR $1=''")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    log(&mut tx, &u.uid, &org, &detail).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Assistance {
    Request {
        reason: String,
    },
    Approve {
        ticket: String,
        #[serde(default)]
        operations: bool,
    },
    Overview,
    Close {
        ticket: String,
    },
    Inspect {
        ticket: String,
    },
}
pub(super) async fn support(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(action): Json<Assistance>,
) -> Output {
    let u = user(&db, &h).await?;
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    if matches!(&action, Assistance::Inspect { .. } | Assistance::Overview) {
        limit(&db, &format!("operations:{}:{}", u.uid, org), 30).await?;
    }
    let mut tx = db.begin().await?;
    // The policy row serialises approvals and suspensions for this organisation.
    require(
        sqlx::query("UPDATE org_policy SET version=version WHERE org=$1 AND paused=0")
            .bind(&org)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 1,
    )?;
    if u.root == 0 || matches!(&action, Assistance::Overview) {
        require(team::scope(&mut tx, &u, &org).await?.admin)?;
    }
    let mut body = json!({"ok":true});
    let event = match action {
        Assistance::Overview => {
            let yr: i64 = sqlx::query_scalar("SELECT active FROM club WHERE org=$1")
                .bind(&org)
                .fetch_one(&mut *tx)
                .await?;
            let data = operations::snapshot(&mut tx, &org, yr).await?;
            audit(
                &mut tx,
                &u.uid,
                &org,
                "Consulta local del estado de servicios",
            )
            .await?;
            tx.commit().await?;
            return Ok(Json(data));
        }
        Assistance::Request { reason } => {
            require(u.root == 1)?;
            let reason = text(&reason, 6, 180)?;
            let delegated: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM membership WHERE org=$1 AND uid=$2")
                    .bind(&org)
                    .bind(&u.uid)
                    .fetch_one(&mut *tx)
                    .await?;
            require(delegated == 0)?;
            changed(sqlx::query("INSERT INTO support_request(org,ticket,issuer,reason,until_at) VALUES($1,$2,$3,$4,$5)
                ON CONFLICT(org) DO UPDATE SET ticket=excluded.ticket,issuer=excluded.issuer,reason=excluded.reason,
                until_at=excluded.until_at,approved_by=NULL,operations=0 WHERE support_request.until_at<=$6")
                .bind(&org).bind(Uuid::new_v4().to_string()).bind(&u.uid).bind(reason).bind(now()+86400).bind(now())
                .execute(&mut *tx).await?.rows_affected())?;
            format!("Soporte solicitado · {reason}")
        }
        Assistance::Approve { ticket, operations } => {
            require(u.root == 0)?;
            changed(
                sqlx::query(
                    "UPDATE support_request SET approved_by=$1,until_at=$2,operations=$6
                WHERE org=$3 AND ticket=$4 AND approved_by IS NULL AND issuer<>$1 AND until_at>$5",
                )
                .bind(&u.uid)
                .bind(now() + 1800)
                .bind(&org)
                .bind(ticket)
                .bind(now())
                .bind(i64::from(operations))
                .execute(&mut *tx)
                .await?
                .rows_affected(),
            )?;
            if operations {
                "Diagnóstico y estado de servicios autorizados durante 30 minutos"
            } else {
                "Diagnóstico autorizado durante 30 minutos"
            }
            .into()
        }
        Assistance::Close { ticket } => {
            changed(
                sqlx::query("DELETE FROM support_request WHERE org=$1 AND ticket=$2")
                    .bind(&org)
                    .bind(ticket)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected(),
            )?;
            "Solicitud o acceso de soporte cerrado".into()
        }
        Assistance::Inspect { ticket } => {
            require(u.root == 1)?;
            let (share, until): (i64, i64) = sqlx::query_as(
                "SELECT s.operations,s.until_at FROM support_request s
                 JOIN membership m ON s.org=m.org AND s.approved_by=m.uid
                 WHERE s.org=$1 AND s.ticket=$2 AND s.issuer=$3 AND s.until_at>$4
                   AND s.approved_by<>s.issuer AND (','||m.roles||',') LIKE '%,admin,%'",
            )
            .bind(&org)
            .bind(&ticket)
            .bind(&u.uid)
            .bind(now())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(denied)?;
            // Read only operational settings and totals. No identity, QR or itemised data.
            let (yr,starts,ends,methods):(i64,String,String,String)=sqlx::query_as(
                "SELECT yr,starts,ends,methods FROM demo_season WHERE org=$1 AND yr=(SELECT active FROM club WHERE org=$1)")
                .bind(&org).fetch_one(&mut *tx).await?;
            let (empty, pending, accounts): (i64, i64, i64) = sqlx::query_as(
                "SELECT (SELECT COUNT(*) FROM demo_item WHERE org=$1 AND yr=$2 AND stock=0),
                (SELECT COUNT(*) FROM invitation WHERE org=$1 AND expires>$3),
                (SELECT COUNT(*) FROM membership WHERE org=$1)",
            )
            .bind(&org)
            .bind(yr)
            .bind(now())
            .fetch_one(&mut *tx)
            .await?;
            body = json!({"starts":starts,"ends":ends,"methods":methods,"empty":empty,"pending":pending,"accounts":accounts});
            body["until_at"] = json!(until);
            if share == 1 {
                body["operations"] = operations::snapshot(&mut tx, &org, yr).await?;
            }
            require(until > now())?;
            if share == 1 {
                "Consulta de diagnóstico de soporte y estado de servicios"
            } else {
                "Consulta de diagnóstico de soporte"
            }
            .into()
        }
    };
    log(&mut tx, &u.uid, &org, &event).await?;
    tx.commit().await?;
    Ok(Json(body))
}

#[derive(Deserialize)]
pub(super) struct Receipt {
    revision: i64,
}
// Only acknowledge a version already delivered by the local API. An older
// tab cannot roll back a receipt from another tab in the same session.
pub(super) async fn acknowledge(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(r): Json<Receipt>,
) -> Output {
    let u = user(&db, &h).await?;
    let mut tx = db.begin().await?;
    team::scope(&mut tx, &u, &org).await?;
    let latest: i64 = sqlx::query_scalar("SELECT data_rev FROM org_policy WHERE org=$1")
        .bind(&org)
        .fetch_one(&mut *tx)
        .await?;
    if !(1..=latest).contains(&r.revision) {
        return Err(invalid("Versión de datos inválida."));
    }
    sqlx::query(
        "INSERT INTO local_sync(org,sid,data_rev,received) VALUES ($1,$2,$3,$4)
      ON CONFLICT(org,sid) DO UPDATE SET data_rev=excluded.data_rev,received=excluded.received
      WHERE local_sync.data_rev<=excluded.data_rev",
    )
    .bind(org)
    .bind(u.sid)
    .bind(r.revision)
    .bind(now())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
