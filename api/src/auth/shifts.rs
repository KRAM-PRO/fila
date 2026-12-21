use super::{ops::*, *};
use crate::write::ensure;
use time::UtcOffset;

#[derive(FromRow, Serialize, Default)]
struct Duty {
    id: String,
    duty_role: String,
    begins: i64,
    ends: i64,
    site: String,
    meeting: String,
    assignee: String,
    candidate: String,
    offered: i64,
    cancelled: i64,
    started: i64,
    stopped: i64,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Create {
        role: String,
        begins: i64,
        ends: i64,
        site: String,
        meeting: String,
        uid: String,
    },
    Availability {
        begins: i64,
        ends: i64,
        available: bool,
    },
    RemoveAvailability {
        id: String,
    },
    Limit {
        role: String,
        uid: String,
        limited: bool,
    },
    Apply {
        id: String,
    },
    Withdraw {
        id: String,
    },
    Offer {
        id: String,
    },
    Approve {
        id: String,
    },
    Reject {
        id: String,
    },
    Cancel {
        id: String,
    },
    Clock {
        id: String,
        enter: bool,
    },
}
fn valid(role: &str) -> Result<()> {
    ensure(
        matches!(role, "cajero" | "camarero" | "cocina" | "acceso"),
        "Función desconocida.",
    )
}
pub(super) struct Coverage {
    pub only: Vec<String>,
    pub active: Vec<(String, String, String)>,
}
impl Coverage {
    pub fn permits(&self, role: &str, site: &str, meeting: Option<&str>) -> bool {
        self.active.iter().any(|(r, s, m)| {
            r == role
                && (s.is_empty() || s == site)
                && (m.is_empty() || meeting.is_none_or(|v| m == v))
        })
    }
}
pub(super) async fn coverage(c: &mut AnyConnection, o: &str, uid: &str) -> Result<Coverage> {
    let only = sqlx::query_scalar("SELECT duty_role FROM duty_only WHERE org=$1 AND uid=$2")
        .bind(o)
        .bind(uid)
        .fetch_all(&mut *c)
        .await?;
    let active=sqlx::query_as("SELECT duty_role,site,meeting FROM duty d JOIN club b ON b.org=d.org AND b.active=d.yr WHERE d.org=$1 AND d.assignee=$2 AND d.begins<=$3 AND d.ends>$3 AND d.cancelled=0 AND d.stopped=0 AND NOT EXISTS(SELECT 1 FROM membership m JOIN roster r ON r.org=m.org AND r.id=m.member_id WHERE m.org=d.org AND m.uid=d.assignee AND r.yr=d.yr AND (r.minor=1 OR r.enabled=0)) AND (d.meeting='' OR EXISTS(SELECT 1 FROM meeting t WHERE t.org=d.org AND t.yr=d.yr AND t.id=d.meeting AND t.cancelled=0))").bind(o).bind(uid).bind(now()).fetch_all(&mut *c).await?;
    Ok(Coverage { only, active })
}
async fn eligible(c: &mut AnyConnection, o: &str, uid: &str) -> Result<()> {
    let found:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership m WHERE m.org=$1 AND m.uid=$2 AND m.roles<>'invitado' AND NOT EXISTS(SELECT 1 FROM roster r JOIN club b ON b.org=r.org AND b.active=r.yr WHERE r.org=m.org AND r.id=m.member_id AND (r.minor=1 OR r.enabled=0))").bind(o).bind(uid).fetch_one(c).await?;
    require(found == 1)
}
fn local(v: i64) -> Result<String> {
    let ts =
        OffsetDateTime::from_unix_timestamp(v).map_err(|_| invalid("Fecha fuera de rango."))?;
    let offset = UtcOffset::local_offset_at(ts).map_err(fail)?;
    ts.checked_to_offset(offset)
        .ok_or(invalid("Fecha no válida."))?
        .format(time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]"
        ))
        .map_err(fail)
}
async fn period(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    a: i64,
    b: i64,
    meeting: &str,
) -> Result<()> {
    ensure(
        a > 0 && b > a && (60..=86400).contains(&(b - a)),
        "El intervalo debe durar entre un minuto y 24 horas.",
    )?;
    let begin = local(a)?;
    let end = local(b)?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM calendar WHERE org=$1 AND yr=$2 AND begins<=$3 AND finishes>=$4",
    )
    .bind(o)
    .bind(y)
    .bind(&begin[..10])
    .bind(&end[..10])
    .fetch_one(&mut *c)
    .await?;
    ensure(count == 1, "Horario fuera de la temporada.")?;
    if !meeting.is_empty() {
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND begins<=$4 AND finishes>=$5").bind(o).bind(y).bind(meeting).bind(begin).bind(end).fetch_one(c).await?;
        ensure(n == 1, "Horario fuera del evento.")?
    }
    Ok(())
}
async fn free(c: &mut AnyConnection, o: &str, y: i64, uid: &str, d: &Duty) -> Result<()> {
    eligible(c, o, uid).await?;
    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM duty WHERE org=$1 AND yr=$2 AND assignee=$3 AND cancelled=0 AND begins<$4 AND ends>$5 AND id<>$6").bind(o).bind(y).bind(uid).bind(d.ends).bind(d.begins).bind(&d.id).fetch_one(&mut *c).await?;
    let blocked:i64=sqlx::query_scalar("SELECT COUNT(*) FROM availability WHERE org=$1 AND yr=$2 AND uid=$3 AND available=0 AND begins<$4 AND ends>$5").bind(o).bind(y).bind(uid).bind(d.ends).bind(d.begins).fetch_one(c).await?;
    ensure(
        n == 0 && blocked == 0,
        "Hay otro turno o un periodo no disponible en ese horario.",
    )
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty())?;
    let mut c = pool.begin().await?;
    let r = ops::lock(&mut c, &o, y, &u, input.revision).await?;
    eligible(&mut c, &o, &u.uid).await?;
    let stamp = now();
    let mut result = json!({"ok":true});
    let msg = match input.change {
        Change::Limit { role, uid, limited } => {
            require(r.admin)?;
            valid(&role)?;
            eligible(&mut c, &o, &uid).await?;
            let sql = if limited {
                "INSERT INTO duty_only VALUES($1,$2,$3) ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM duty_only WHERE org=$1 AND uid=$2 AND duty_role=$3"
            };
            sqlx::query(sql)
                .bind(&o)
                .bind(&uid)
                .bind(&role)
                .execute(&mut *c)
                .await?;
            format!("Solo en turno · {uid} · {role} · {limited}")
        }
        Change::Create {
            role,
            begins,
            ends,
            site,
            meeting,
            uid,
        } => {
            require(r.admin)?;
            valid(&role)?;
            period(&mut c, &o, y, begins, ends, &meeting).await?;
            ensure(ends > stamp, "El turno ya ha terminado.")?;
            if !site.is_empty() {
                require(
                    role != "acceso"
                        && inventory::Stock::load(&mut c, &o, y)
                            .await?
                            .sites
                            .contains_key(&site),
                )?
            }
            let key = id();
            if !uid.is_empty() {
                free(
                    &mut c,
                    &o,
                    y,
                    &uid,
                    &Duty {
                        begins,
                        ends,
                        ..Duty::default()
                    },
                )
                .await?
            }
            sqlx::query("INSERT INTO duty(org,yr,id,duty_role,begins,ends,site,meeting,assignee) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(&o).bind(y).bind(&key).bind(&role).bind(begins).bind(ends).bind(site).bind(meeting).bind(&uid).execute(&mut *c).await?;
            result["id"] = json!(key);
            format!("Turno · {role} · {uid} · {key}")
        }
        Change::Availability {
            begins,
            ends,
            available,
        } => {
            period(&mut c, &o, y, begins, ends, "").await?;
            let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM availability WHERE org=$1 AND yr=$2 AND uid=$3 AND begins<$4 AND ends>$5").bind(&o).bind(y).bind(&u.uid).bind(ends).bind(begins).fetch_one(&mut *c).await?;
            ensure(n == 0, "Ya has indicado disponibilidad para esas horas.")?;
            if !available {
                free(
                    &mut c,
                    &o,
                    y,
                    &u.uid,
                    &Duty {
                        begins,
                        ends,
                        ..Duty::default()
                    },
                )
                .await?
            }
            sqlx::query("INSERT INTO availability VALUES($1,$2,$3,$4,$5,$6,$7)")
                .bind(&o)
                .bind(y)
                .bind(id())
                .bind(&u.uid)
                .bind(begins)
                .bind(ends)
                .bind(i64::from(available))
                .execute(&mut *c)
                .await?;
            "Disponibilidad horaria".into()
        }
        Change::RemoveAvailability { id } => {
            let n =
                sqlx::query("DELETE FROM availability WHERE org=$1 AND yr=$2 AND uid=$3 AND id=$4")
                    .bind(&o)
                    .bind(y)
                    .bind(&u.uid)
                    .bind(id)
                    .execute(&mut *c)
                    .await?
                    .rows_affected();
            require(n == 1)?;
            "Retirada de disponibilidad".into()
        }
        other => {
            let key = match &other {
                Change::Apply { id }
                | Change::Withdraw { id }
                | Change::Offer { id }
                | Change::Approve { id }
                | Change::Reject { id }
                | Change::Cancel { id }
                | Change::Clock { id, .. } => id,
                _ => unreachable!(),
            };
            let mut d: Duty = sqlx::query_as(
                "SELECT * FROM duty WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
            )
            .bind(&o)
            .bind(y)
            .bind(key)
            .fetch_one(&mut *c)
            .await?;
            let mine = d.assignee == u.uid;
            if !matches!(other, Change::Clock { enter: false, .. }) {
                ensure(
                    d.started == 0 && d.ends > stamp,
                    "El turno ha comenzado a ficharse o ya ha terminado.",
                )?;
            }
            let action = match other {
                Change::Apply { .. } => {
                    require(
                        !mine
                            && (d.assignee.is_empty() || d.offered == 1)
                            && d.candidate.is_empty(),
                    )?;
                    free(&mut c, &o, y, &u.uid, &d).await?;
                    d.candidate = u.uid.clone();
                    "Solicitud"
                }
                Change::Withdraw { .. } => {
                    require(d.candidate == u.uid)?;
                    d.candidate.clear();
                    "Retirada"
                }
                Change::Offer { .. } => {
                    require(mine)?;
                    d.offered = 1 - d.offered;
                    d.candidate.clear();
                    "Cambio de turno"
                }
                Change::Approve { .. } => {
                    require(r.admin && !d.candidate.is_empty())?;
                    free(&mut c, &o, y, &d.candidate, &d).await?;
                    d.assignee = std::mem::take(&mut d.candidate);
                    d.offered = 0;
                    "Aprobación"
                }
                Change::Reject { .. } => {
                    require(r.admin && !d.candidate.is_empty())?;
                    d.candidate.clear();
                    "Denegación"
                }
                Change::Cancel { .. } => {
                    require(r.admin)?;
                    d.cancelled = stamp;
                    "Cancelación"
                }
                Change::Clock { enter: true, .. } => {
                    require(mine && stamp >= d.begins && stamp < d.ends)?;
                    d.started = stamp;
                    d.offered = 0;
                    d.candidate.clear();
                    "Fichaje de entrada"
                }
                Change::Clock { enter: false, .. } => {
                    require((mine || r.admin) && d.started > 0 && d.stopped == 0)?;
                    d.stopped = stamp;
                    "Fichaje de salida"
                }
                _ => unreachable!(),
            };
            sqlx::query("UPDATE duty SET assignee=$2,candidate=$3,offered=$4,cancelled=$5,started=$6,stopped=$7 WHERE id=$1").bind(&d.id).bind(&d.assignee).bind(&d.candidate).bind(d.offered).bind(d.cancelled).bind(d.started).bind(d.stopped).execute(&mut *c).await?;
            format!("{action} · {} · {}", d.duty_role, d.id)
        }
    };
    audit(&mut c, &u.uid, &o, &msg).await?;
    c.commit().await?;
    Ok(Json(result))
}

pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
) -> Result<Value> {
    if !u.terminal.is_empty() || r.roles == ["invitado"] {
        return Ok(Value::Null);
    }
    let may: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND (minor=1 OR enabled=0)",
    )
    .bind(o)
    .bind(y)
    .bind(r.member)
    .fetch_one(&mut *c)
    .await?;
    if may > 0 {
        return Ok(Value::Null);
    }
    let mut duties: Vec<Duty> =
        sqlx::query_as("SELECT * FROM duty WHERE org=$1 AND yr=$2 ORDER BY begins,id")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    if !r.admin {
        duties.retain(|d| {
            d.assignee == u.uid
                || d.candidate == u.uid
                || d.cancelled == 0 && (d.offered == 1 || d.assignee.is_empty()) && d.ends > now()
        });
        for d in &mut duties {
            for uid in [&mut d.assignee, &mut d.candidate] {
                if !uid.is_empty() && *uid != u.uid {
                    *uid = "other".into()
                }
            }
        }
    }
    let availability:Vec<(String,String,i64,i64,i64)>=sqlx::query_as("SELECT id,uid,begins,ends,available FROM availability WHERE org=$1 AND yr=$2 AND ($3=1 OR uid=$4) ORDER BY begins").bind(o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(&mut *c).await?;
    let people:Vec<(String,String)>=sqlx::query_as("SELECT a.uid,a.name FROM account a JOIN membership m ON m.uid=a.uid WHERE m.org=$1 AND ($2=1 OR a.uid=$3) AND m.roles<>'invitado' AND NOT EXISTS(SELECT 1 FROM roster s WHERE s.org=m.org AND s.yr=$4 AND s.id=m.member_id AND (s.minor=1 OR s.enabled=0)) ORDER BY a.name").bind(o).bind(i64::from(r.admin)).bind(&u.uid).bind(y).fetch_all(&mut *c).await?;
    let limits: Vec<(String, String)> =
        sqlx::query_as("SELECT uid,duty_role FROM duty_only WHERE org=$1 AND ($2=1 OR uid=$3)")
            .bind(o)
            .bind(i64::from(r.admin))
            .bind(&u.uid)
            .fetch_all(&mut *c)
            .await?;
    let events: Vec<(String, String)> =
        sqlx::query_as("SELECT id,title FROM meeting WHERE org=$1 AND yr=$2 AND cancelled=0")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    let sites = inventory::Stock::load(c, o, y).await?.sites;
    Ok(
        json!({"duties":duties,"people":people,"limits":limits,"availability":availability,"events":events,"sites":sites,"me":u.uid,"stamp":now()}),
    )
}
