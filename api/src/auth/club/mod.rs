use super::*;
use crate::{
    Member,
    write::{date, ensure},
};
pub(crate) mod calendar;
mod families;
pub(in crate::auth) mod supervision;
use calendar::*;
use families::*;
pub use families::{Family, apply, enrol, preview};

// Older databases have no calendar yet. Only seed an organisation once, never
// backfill again after its first activation, even for an intentionally empty year.
pub async fn init(db: &AnyPool) -> Result<()> {
    let mut tx = db.begin().await?;
    let orgs: Vec<(String, i64)> =
        sqlx::query_as("SELECT org,sample FROM org_policy WHERE org NOT IN (SELECT org FROM club)")
            .fetch_all(&mut *tx)
            .await?;
    for (org, sample) in orgs {
        bootstrap(&mut tx, &org, sample == 1).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn bootstrap(c: &mut AnyConnection, org: &str, sample: bool) -> Result<()> {
    let years: Vec<i64> =
        sqlx::query_scalar("SELECT yr FROM demo_season WHERE org=$1 ORDER BY yr DESC")
            .bind(org)
            .fetch_all(&mut *c)
            .await?;
    let current = *years
        .first()
        .ok_or_else(|| invalid("Falta la temporada inicial."))?;
    sqlx::query("INSERT INTO club(org,active) VALUES($1,$2)")
        .bind(org)
        .bind(current)
        .execute(&mut *c)
        .await?;
    sqlx::query(
        "INSERT INTO roster(org,yr,id,household,fullname,minor)
      SELECT m.org,f.yr,m.id,m.household,m.fullname,m.minor FROM demo_member m
      JOIN demo_fee f ON f.org=m.org AND f.household=m.household WHERE m.org=$1",
    )
    .bind(org)
    .execute(&mut *c)
    .await?;
    for yr in years {
        sqlx::query("INSERT INTO calendar VALUES($1,$2,$3,$4)")
            .bind(org)
            .bind(yr)
            .bind(format!("{}-09-01", yr - 1))
            .bind(format!("{yr}-08-31"))
            .execute(&mut *c)
            .await?;
        if sample {
            for (day, start, end, title, place, cap, count) in [
                (
                    "02-21",
                    "12:00",
                    "14:00",
                    "Asamblea general",
                    "Salón de la cábila",
                    0i64,
                    24i64,
                ),
                (
                    "04-23",
                    "13:30",
                    "17:00",
                    "Comida de hermandad",
                    "Patio de la sede",
                    120,
                    72,
                ),
                (
                    "04-25",
                    "18:00",
                    "21:00",
                    "Entrada de comparsas",
                    "Plaza Mayor",
                    160,
                    96,
                ),
            ] {
                let key = Uuid::new_v4().to_string();
                sqlx::query("INSERT INTO meeting VALUES($1,$2,$3,$4,$5,$6,$7,$8,0)")
                    .bind(org)
                    .bind(yr)
                    .bind(&key)
                    .bind(title)
                    .bind(place)
                    .bind(format!("{yr}-{day}T{start}"))
                    .bind(format!("{yr}-{day}T{end}"))
                    .bind(cap)
                    .execute(&mut *c)
                    .await?;
                sqlx::query("INSERT INTO booking SELECT org,yr,$3,id FROM roster WHERE org=$1 AND yr=$2 AND id>3 ORDER BY id LIMIT $4").bind(org).bind(yr).bind(key).bind(count).execute(&mut *c).await?;
            }
        }
    }
    billing::init(c, org).await
}
pub async fn active(c: &mut AnyConnection, org: &str) -> Result<i64> {
    Ok(sqlx::query_scalar("SELECT active FROM club WHERE org=$1")
        .bind(org)
        .fetch_one(c)
        .await?)
}

#[derive(FromRow, Serialize)]
struct Policy {
    manual: i64,
    imports: i64,
    invites: i64,
    code: String,
}
async fn policy(c: &mut AnyConnection, org: &str) -> Result<Policy> {
    Ok(sqlx::query_as(
        "SELECT manual,imports,invites,coalesce(join_code,'') AS code FROM club WHERE org=$1",
    )
    .bind(org)
    .fetch_one(c)
    .await?)
}
pub(crate) async fn read(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    r: &team::Rights,
    members: &[Member],
    u: &User,
) -> Result<Value> {
    let current = active(c, org).await?;
    require((yr <= current || r.admin) && (!r.supervised || yr == current))?;
    let policy = policy(c, org).await?;
    let mut out = json!({"manual":policy.manual==1});
    if yr == current {
        out["supervision"] = supervision::overview(c, org, yr, r, u).await?;
    }
    if r.admin {
        out["policy"] = json!(policy);
        out["calendar"] = json!(calendar::summary(c, org).await?);
        out["contacts"] = json!(
            sqlx::query_as::<_, (i64, String)>(
                "SELECT id,contact FROM roster WHERE org=$1 AND yr=$2 AND contact<>''"
            )
            .bind(org)
            .bind(yr)
            .fetch_all(&mut *c)
            .await?
        );
        if yr == current {
            out["renewable"]=json!(sqlx::query_as::<_,(i64,String,i64,i64)>(
                "SELECT r.id,r.fullname,f.due,
                (SELECT COUNT(*) FROM roster z WHERE z.org=r.org AND z.yr=r.yr AND z.household=r.id AND z.enabled=1)
                FROM roster r JOIN demo_fee f ON f.org=r.org AND f.yr=r.yr AND f.household=r.id
                WHERE r.org=$1 AND r.yr=$2 AND r.id=r.household AND r.enabled=1
                AND NOT EXISTS (SELECT 1 FROM demo_fee n WHERE n.org=r.org AND n.yr=$3 AND n.household=r.id)
                ORDER BY r.fullname").bind(org).bind(yr-1).bind(yr).fetch_all(&mut *c).await?);
            let pending=sqlx::query_as::<_,(String,String,String,i64)>("SELECT id,email,people,created FROM admission WHERE org=$1 AND yr=$2 ORDER BY created").bind(org).bind(yr).fetch_all(&mut *c).await?;
            out["requests"]=json!(pending.into_iter().map(|(id,email,people,created)|json!({"id":id,"email":email,"people":serde_json::from_str::<Value>(&people).unwrap_or_default(),"created":created})).collect::<Vec<_>>());
        }
    }
    if r.admin || r.member > 0 && members.iter().any(|m| m.id == r.member && m.enabled == 1) {
        out["events"] = json!(calendar::events(c, org, yr, r).await?);
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    revision: i64,
    change: Change,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    MinorPolicy {
        minimum: i64,
    },
    ApproveMinor {
        consent: supervision::Consent,
    },
    WithdrawMinor {
        member: i64,
    },
    Channels {
        manual: bool,
        imports: bool,
        invites: bool,
        requests: bool,
        #[serde(default)]
        rotate: bool,
    },
    Renew {
        households: Vec<i64>,
    },
    Import {
        families: Vec<Family>,
    },
    Decide {
        id: Uuid,
        approve: bool,
        due: i64,
        award: i64,
    },
    Family {
        household: i64,
        contact: String,
        people: Vec<Person>,
    },
    Season {
        begins: String,
        finishes: String,
        create: bool,
    },
    Activate {
        renew: bool,
        catalog: bool,
    },
    Event {
        event: MeetingInput,
    },
    Cancel {
        id: Uuid,
    },
    Reserve {
        id: Uuid,
        member: i64,
        going: bool,
    },
}
pub async fn change(
    State(pool): State<AnyPool>,
    Path((org, yr)): Path<(String, i64)>,
    h: HeaderMap,
    Json(input): Json<Command>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut tx = pool.begin().await?;
    let c = &mut *tx;
    let revision: i64 = sqlx::query_scalar(
        "UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 RETURNING data_rev",
    )
    .bind(&org)
    .fetch_one(&mut *c)
    .await?;
    let r = team::scope(c, &u, &org).await?;
    let reserve = matches!(input.change, Change::Reserve { .. });
    let family = matches!(
        input.change,
        Change::ApproveMinor { .. } | Change::WithdrawMinor { .. }
    );
    if family || matches!(input.change, Change::MinorPolicy { .. }) {
        require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    }
    require(r.admin || (reserve || family) && r.member > 0 && u.terminal.is_empty())?;
    if !reserve && revision - 1 != input.revision {
        return Err(Problem(
            StatusCode::CONFLICT,
            "Hay cambios más recientes. Actualiza la pantalla antes de guardar.",
        ));
    }
    let current = active(c, &org).await?;
    let draft = yr == current + 1;
    ensure(
        yr == current
            || draft
                && matches!(
                    input.change,
                    Change::Season { create: false, .. }
                        | Change::Activate { .. }
                        | Change::Event { .. }
                        | Change::Cancel { .. }
                ),
        "Selecciona la temporada activa.",
    )?;
    let msg = match input.change {
        Change::MinorPolicy { minimum } => supervision::configure(c, &org, minimum).await?,
        Change::ApproveMinor { consent } => {
            supervision::approve(c, &org, yr, r.member, &u.uid, consent).await?
        }
        Change::WithdrawMinor { member } => {
            supervision::withdraw(c, &org, yr, r.member, &u.uid, member).await?
        }
        Change::Channels {
            manual,
            imports,
            invites,
            requests,
            rotate,
        } => {
            let new = if requests { Some(token()) } else { None };
            sqlx::query("UPDATE club SET manual=$1,imports=$2,invites=$3,join_code=CASE WHEN $4=1 THEN coalesce(join_code,$5) ELSE $5 END WHERE org=$6")
                .bind(i64::from(manual)).bind(i64::from(imports)).bind(i64::from(invites)).bind(i64::from(requests && !rotate)).bind(new).bind(&org).execute(&mut *c).await?;
            if !invites {
                sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id IS NOT NULL")
                    .bind(&org)
                    .execute(&mut *c)
                    .await?;
            }
            "Configuración de vías de alta".into()
        }
        Change::Renew { households } => {
            require(policy(c, &org).await?.manual == 1)?;
            ensure(
                (1..=500).contains(&households.len()),
                "Selecciona entre 1 y 500 cuotas.",
            )?;
            for &id in &households {
                let contact:String=sqlx::query_scalar("SELECT contact FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND id=household AND enabled=1").bind(&org).bind(yr-1).bind(id).fetch_one(&mut *c).await?;
                unique_contact(c, &org, yr, id, &contact).await?;
                copy_households(c, &org, yr, id).await?;
            }
            format!("Renovación de {} cuotas", households.len())
        }
        Change::Import { families } => {
            require(policy(c, &org).await?.imports == 1)?;
            let n = families.len();
            ensure(
                n > 0 && families.iter().map(|f| f.people.len()).sum::<usize>() <= 500,
                "Importa entre 1 y 500 personas por archivo.",
            )?;
            for f in families {
                let reference = f.reference.trim().to_lowercase();
                ensure(
                    !reference.is_empty() && reference.len() <= 100,
                    "Revisa la referencia de la familia.",
                )?;
                let added = sqlx::query(
                    "INSERT INTO imported_family VALUES($1,$2,$3) ON CONFLICT DO NOTHING",
                )
                .bind(&org)
                .bind(yr)
                .bind(&reference)
                .execute(&mut *c)
                .await?
                .rows_affected();
                ensure(
                    added == 1,
                    "Referencia de familia ya importada en esta temporada. No se ha añadido ninguna fila.",
                )?;
                enrol(c, &org, yr, f).await?;
            }
            format!("Importación de {n} cuotas")
        }
        Change::Decide {
            id,
            approve,
            due,
            award,
        } => {
            let (people, contact): (String, String) = sqlx::query_as(
                "DELETE FROM admission WHERE org=$1 AND yr=$2 AND id=$3 RETURNING people,email",
            )
            .bind(&org)
            .bind(yr)
            .bind(id.to_string())
            .fetch_one(&mut *c)
            .await?;
            if approve {
                enrol(
                    c,
                    &org,
                    yr,
                    Family {
                        people: serde_json::from_str(&people).map_err(fail)?,
                        contact,
                        due,
                        award,
                        reference: String::new(),
                    },
                )
                .await?;
                "Solicitud de alta aprobada".into()
            } else {
                "Solicitud de alta rechazada".into()
            }
        }
        Change::Family {
            household,
            contact,
            people,
        } => {
            edit(c, &org, yr, household, contact, people).await?;
            format!("Actualización de la familia #{household}")
        }
        Change::Season {
            begins,
            finishes,
            create,
        } => {
            season(c, &org, yr, begins, finishes, create).await?;
            if create {
                "Preparación de temporada"
            } else {
                "Cambio de calendario"
            }
            .into()
        }
        Change::Activate { renew, catalog } => {
            activate(c, &org, yr, renew, catalog, &r).await?;
            format!("Apertura de temporada {yr} · renovación {renew} · catálogo {catalog}")
        }
        Change::Event { event } => {
            save_event(c, &org, yr, event).await?;
            "Edición de evento".into()
        }
        Change::Cancel { id } => {
            billing::gateway::entries::can_edit(c, &org, yr, &id.to_string()).await?;
            let active:i64=sqlx::query_scalar("SELECT COUNT(*) FROM event_pass e JOIN entry_order p ON p.pass_id=e.id
                WHERE e.org=$1 AND e.yr=$2 AND e.meeting=$3 AND e.revoked=0
                AND NOT EXISTS(SELECT 1 FROM attendance a WHERE a.org=e.org AND a.yr=e.yr AND a.meeting=e.meeting AND a.subject='E'||e.id)")
                .bind(&org).bind(yr).bind(id.to_string()).fetch_one(&mut *c).await?;
            ensure(
                active == 0,
                "Resuelve las entradas por TPV sin usar antes de cancelar el evento.",
            )?;
            let n = sqlx::query(
                "UPDATE meeting SET cancelled=1 WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
            )
            .bind(&org)
            .bind(yr)
            .bind(id.to_string())
            .execute(&mut *c)
            .await?
            .rows_affected();
            ensure(n == 1, "Evento no disponible.")?;
            "Evento cancelado".into()
        }
        Change::Reserve { id, member, going } => {
            reserve_place(c, &org, yr, &r, id, member, going).await?;
            format!(
                "{} de plaza · socio #{member} · {id}",
                if going { "Reserva" } else { "Liberación" }
            )
        }
    };
    audit(c, &u.uid, &org, &msg).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
