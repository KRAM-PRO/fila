use super::*;
use crate::write::ensure;
use base64::engine::general_purpose::STANDARD;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    List,
    Define {
        label: String,
        kind: String,
        audience: String,
        days: i64,
    },
    Retire {
        id: String,
    },
    Save {
        field: String,
        subject: i64,
        value: String,
        accepted: bool,
    },
    Read {
        id: String,
    },
    Withdraw {
        id: String,
    },
    Export,
    Request,
    Cancel,
    Erase {
        id: String,
    },
}
pub async fn purge(pool: &AnyPool) -> std::result::Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM print_job WHERE created<=$1")
        .bind(now() - 7 * 86400)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM privacy_record WHERE expires<=$1")
        .bind(now())
        .execute(pool)
        .await?;
    Ok(())
}
#[derive(Serialize, FromRow)]
struct Field {
    id: String,
    label: String,
    kind: String,
    audience: String,
    days: i64,
    enabled: i64,
}
#[derive(Serialize, FromRow)]
struct Entry {
    id: String,
    field_id: String,
    subject: i64,
    owner: String,
    mine: i64,
    created: i64,
    expires: i64,
}
fn validate_document(s: &str) -> Result<()> {
    ensure(s.len() <= 700_000, "El archivo supera 512 KiB.")?;
    let data = STANDARD.decode(s).map_err(|_| invalid("Adjunta un PDF."))?;
    ensure(
        data.len() <= 524288 && data.starts_with(b"%PDF-"),
        "Adjunta un PDF de hasta 512 KiB.",
    )
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path(o): Path<String>,
    Json(change): Json<Change>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty())?;
    let uid = &u.uid;
    let mut tx = pool.begin().await?;
    let c = &mut *tx;
    // Serialize requests, submissions and explicit erasure within this organisation.
    sqlx::query("UPDATE club SET active=active WHERE org=$1")
        .bind(&o)
        .execute(&mut *c)
        .await?;
    let r = team::scope(c, &u, &o).await?;
    let dependants:Vec<(i64,String)>=sqlx::query_as("SELECT child.id,child.fullname FROM roster parent JOIN club b ON b.org=parent.org AND parent.yr=b.active JOIN roster child ON child.org=b.org AND child.yr=b.active AND child.household=parent.id WHERE b.org=$1 AND parent.id=$2 AND parent.id=parent.household AND parent.minor=0 AND parent.enabled=1 AND child.enabled=1 AND child.minor=1 ORDER BY child.id")
        .bind(&o).bind(r.member).fetch_all(&mut *c).await?;
    let mut details = Value::Null;
    let event = match change {
        Change::List => "",
        Change::Define {
            label,
            kind,
            audience,
            days,
        } => {
            require(r.admin)?;
            ensure(
                (3..=240).contains(&label.trim().chars().count())
                    && !label.chars().any(char::is_control)
                    && matches!(kind.as_str(), "guardian" | "document" | "text" | "consent")
                    && matches!(audience.as_str(), "admin" | "self")
                    && (1..=3650).contains(&days),
                "Revisa el campo, su visibilidad y el plazo.",
            )?;
            let n: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM privacy_field WHERE org=$1 AND enabled=1")
                    .bind(&o)
                    .fetch_one(&mut *c)
                    .await?;
            ensure(n < 30, "Se admiten hasta 30 campos activos.")?;
            sqlx::query("INSERT INTO privacy_field(org,id,label,kind,audience,days) VALUES($1,$2,$3,$4,$5,$6)")
                .bind(&o).bind(Uuid::new_v4().simple().to_string()).bind(label.trim()).bind(kind).bind(audience).bind(days).execute(&mut *c).await?;
            "Privacidad · campo creado"
        }
        Change::Retire { id } => {
            require(r.admin)?;
            require(
                sqlx::query(
                    "UPDATE privacy_field SET enabled=0 WHERE org=$1 AND id=$2 AND enabled=1",
                )
                .bind(&o)
                .bind(id)
                .execute(&mut *c)
                .await?
                .rows_affected()
                    == 1,
            )?;
            "Privacidad · campo retirado"
        }
        Change::Save {
            field,
            subject,
            value,
            accepted,
        } => {
            let f: Field =
                sqlx::query_as("SELECT * FROM privacy_field WHERE org=$1 AND id=$2 AND enabled=1")
                    .bind(&o)
                    .bind(&field)
                    .fetch_one(&mut *c)
                    .await?;
            let pending: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM privacy_request WHERE org=$1 AND uid=$2")
                    .bind(&o)
                    .bind(uid)
                    .fetch_one(&mut *c)
                    .await?;
            ensure(pending == 0, "Hay una solicitud de supresión pendiente.")?;
            require(if f.kind == "guardian" {
                dependants.iter().any(|(id, _)| *id == subject)
            } else {
                subject == 0
            })?;
            match f.kind.as_str() {
                "document" => validate_document(&value)?,
                "text" => ensure(
                    (1..=500).contains(&value.trim().chars().count()),
                    "Escribe un valor de hasta 500 caracteres.",
                )?,
                _ => ensure(
                    accepted && value.trim() == u.name,
                    "Marca la aceptación y firma con el nombre exacto de tu cuenta.",
                )?,
            }
            let t = now();
            let id = Uuid::new_v4().simple().to_string();
            let bytes:i64=sqlx::query_scalar("SELECT CAST(COALESCE(SUM(LENGTH(sealed)),0) AS BIGINT) FROM privacy_record WHERE org=$1 AND uid=$2 AND NOT(field_id=$3 AND subject=$4) AND expires>$5").bind(&o).bind(uid).bind(&field).bind(subject).bind(t).fetch_one(&mut *c).await?;
            let sealed=vault.seal(&serde_json::to_vec(&json!({"id":id,"field":f.label,"value":value,"subject":subject,"accepted":accepted,"signed_at":t})).map_err(fail)?)?;
            ensure(
                bytes + sealed.len() as i64 <= 8 * 1024 * 1024,
                "Has alcanzado el espacio de documentos de esta cuenta.",
            )?;
            sqlx::query("INSERT INTO privacy_record(org,uid,field_id,subject,id,sealed,created,expires) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(org,uid,field_id,subject) DO UPDATE SET id=excluded.id,sealed=excluded.sealed,created=excluded.created,expires=excluded.expires")
                .bind(&o).bind(uid).bind(field).bind(subject).bind(&id).bind(sealed).bind(t).bind(t+86400*f.days).execute(&mut *c).await?;
            audit(c, uid, &o, &format!("Privacidad · registro {id}")).await?;
            ""
        }
        Change::Read { id } => {
            let sealed:String=sqlx::query_scalar("SELECT e.sealed FROM privacy_record e JOIN privacy_field f ON e.org=f.org AND f.id=e.field_id WHERE e.org=$1 AND e.id=$2 AND (e.uid=$3 OR ($4=1 AND f.audience='admin')) AND e.expires>$5")
                .bind(&o).bind(&id).bind(uid).bind(i64::from(r.admin)).bind(now()).fetch_optional(&mut *c).await?.ok_or_else(denied)?;
            details = serde_json::from_slice(&vault.open(&sealed)?).map_err(fail)?;
            require(details["id"] == id)?;
            audit(c, uid, &o, &format!("Privacidad · consulta {id}")).await?;
            ""
        }
        Change::Withdraw { id } => {
            require(
                sqlx::query("DELETE FROM privacy_record WHERE org=$1 AND uid=$2 AND id=$3")
                    .bind(&o)
                    .bind(uid)
                    .bind(&id)
                    .execute(&mut *c)
                    .await?
                    .rows_affected()
                    == 1,
            )?;
            audit(c, uid, &o, &format!("Privacidad · retirada {id}")).await?;
            ""
        }
        Change::Export => {
            let rows: Vec<(String,String,i64)>=sqlx::query_as("SELECT id,sealed,expires FROM privacy_record WHERE org=$1 AND uid=$2 AND expires>$3")
                .bind(&o).bind(uid).bind(now()).fetch_all(&mut *c).await?;
            let mut values = vec![];
            for (id, s, expires) in rows {
                let mut v: Value = serde_json::from_slice(&vault.open(&s)?).map_err(fail)?;
                require(v["id"] == id)?;
                v["expires"] = json!(expires);
                values.push(v);
            }
            let profile: Vec<(i64, String, i64, String)> = sqlx::query_as(
                "SELECT yr,fullname,minor,contact FROM roster WHERE org=$1 AND id=$2 ORDER BY yr",
            )
            .bind(&o)
            .bind(r.member)
            .fetch_all(&mut *c)
            .await?;
            let moves:Vec<(i64,i64,i64,i64,String)>=sqlx::query_as("SELECT yr,instant,cents,points,method FROM demo_entry WHERE org=$1 AND member_id=$2 ORDER BY instant").bind(&o).bind(r.member).fetch_all(&mut *c).await?;
            let devices:Vec<(String,i64,i64)>=sqlx::query_as("SELECT label,preview,changed FROM push_device WHERE org=$1 AND uid=$2 ORDER BY changed DESC").bind(&o).bind(uid).fetch_all(&mut *c).await?;
            let devices:Vec<_>=devices.into_iter().map(|(label,preview,changed)|json!({"label":label,"preview":preview==1,"changed":changed})).collect();
            details = json!({"org":o,"name":u.name,"email":u.email,"roles":r.roles,"member":r.member,"profile":profile,"movements":moves,"records":values,"web_push":devices});
            "Privacidad · exportación personal"
        }
        Change::Request => {
            sqlx::query("INSERT INTO privacy_request(org,uid,id,created) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING").bind(&o).bind(uid).bind(Uuid::new_v4().simple().to_string()).bind(now()).execute(&mut *c).await?;
            "Privacidad · solicitud de supresión"
        }
        Change::Cancel => {
            require(
                sqlx::query("DELETE FROM privacy_request WHERE org=$1 AND uid=$2")
                    .bind(&o)
                    .bind(uid)
                    .execute(&mut *c)
                    .await?
                    .rows_affected()
                    == 1,
            )?;
            "Privacidad · solicitud cancelada"
        }
        Change::Erase { id } => {
            require(r.admin)?;
            let target: String =
                sqlx::query_scalar("SELECT uid FROM privacy_request WHERE org=$1 AND id=$2")
                    .bind(&o)
                    .bind(&id)
                    .fetch_one(&mut *c)
                    .await?;
            sqlx::query("DELETE FROM privacy_record WHERE org=$1 AND uid=$2")
                .bind(&o)
                .bind(&target)
                .execute(&mut *c)
                .await?;
            sqlx::query("DELETE FROM privacy_request WHERE org=$1 AND id=$2")
                .bind(&o)
                .bind(&id)
                .execute(&mut *c)
                .await?;
            audit(
                c,
                uid,
                &o,
                &format!("Privacidad · suprimidos los campos de la solicitud {id}"),
            )
            .await?;
            ""
        }
    };
    if !event.is_empty() {
        audit(c, uid, &o, event).await?;
    }
    let fields: Vec<Field> =
        sqlx::query_as("SELECT * FROM privacy_field WHERE org=$1 ORDER BY enabled DESC,label")
            .bind(&o)
            .fetch_all(&mut *c)
            .await?;
    let records:Vec<Entry>=sqlx::query_as("SELECT e.id,e.field_id,e.subject,a.name AS owner,CAST(CASE WHEN e.uid=$2 THEN 1 ELSE 0 END AS BIGINT) AS mine,e.created,e.expires FROM privacy_record e JOIN privacy_field f ON e.org=f.org AND f.id=e.field_id JOIN account a ON e.uid=a.uid WHERE e.org=$1 AND (e.uid=$2 OR ($3=1 AND f.audience='admin')) AND e.expires>$4 ORDER BY mine DESC,e.created DESC")
        .bind(&o).bind(uid).bind(i64::from(r.admin)).bind(now()).fetch_all(&mut *c).await?;
    let requests:Vec<(String,String,i64,i64)>=sqlx::query_as("SELECT e.id,a.name,e.created,CAST(CASE WHEN e.uid=$2 THEN 1 ELSE 0 END AS BIGINT) FROM privacy_request e JOIN account a ON e.uid=a.uid WHERE e.org=$1 AND (e.uid=$2 OR $3=1) ORDER BY e.created")
        .bind(&o).bind(uid).bind(i64::from(r.admin)).fetch_all(&mut *c).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"fields":fields,"records":records,"requests":requests,"details":details,"dependants":dependants,"name":u.name}),
    ))
}
