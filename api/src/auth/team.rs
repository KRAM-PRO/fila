use super::club::supervision;
use super::*;
use crate::write::ensure;
use crate::{ORG_SELECT, Org};

pub const ROLES: [&str; 7] = [
    "admin", "socio", "camarero", "cajero", "cocina", "acceso", "invitado",
];
#[derive(Serialize, Clone)]
pub struct Rights {
    #[serde(skip)]
    coverage: std::sync::Arc<shifts::Coverage>,
    #[serde(skip)]
    fixed: Vec<String>,
    pub roles: Vec<String>,
    pub member: i64,
    pub supervised: bool,
    pub admin: bool,
    pub catalog: bool,
    pub settings: bool,
    pub enrol: bool,
    pub cash: bool,
    pub bar: bool,
    pub wallet: bool,
    pub gate: bool,
    pub kitchen: bool,
    pub guest: bool,
    pub tpv: bool,
    pub fee_tpv: bool,
    pub debit: bool,
    pub locale: String,
    pub labels: Value,
}
impl Rights {
    pub(crate) fn permanent(&self, role: &str) -> bool {
        self.fixed.iter().any(|v| v == role)
    }
    pub(crate) fn at(&self, role: &str, site: &str, meeting: Option<&str>) -> bool {
        self.permanent(role) || self.coverage.permits(role, site, meeting)
    }
    // A hosted ticket sale has an event but no physical till. A printer
    // or a cash payment must still satisfy its site-specific checks.
    pub(crate) fn ticket_desk(&self, meeting: &str) -> bool {
        self.cash
            && (self.permanent("cajero")
                || self
                    .coverage
                    .active
                    .iter()
                    .any(|(role, _, m)| role == "cajero" && (m.is_empty() || m == meeting)))
    }
    pub(crate) fn allows_fee(&self, method: &str) -> bool {
        if method == "TPV" {
            self.fee_tpv
        } else {
            self.allows_payment(method)
        }
    }
    pub fn allows_payment(&self, method: &str) -> bool {
        match method {
            "TPV" => self.tpv,
            "Domiciliación" => self.debit,
            _ => true,
        }
    }
}
pub async fn scope(db: &mut AnyConnection, u: &User, org: &str) -> Result<Rights> {
    require(u.terminal.is_empty() || u.terminal == org)?;
    require(u.preview_org.is_empty() || u.preview_org == org)?;
    let pair: Option<(String, i64, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT m.roles,coalesce(m.member_id,0),m.grants,p.disabled,COALESCE(NULLIF(m.language_code,''),NULLIF(m.menu_locale,''),NULLIF(p.language_code,''),p.locale),p.labels,
         (SELECT COUNT(*) FROM minor_approval k WHERE k.org=m.org AND k.uid=m.uid AND k.member=m.member_id)
         FROM membership m JOIN org_policy p ON p.org=m.org
         WHERE m.org=$1 AND m.uid=$2 AND p.paused=0
           AND NOT EXISTS(SELECT 1 FROM minor_hold x WHERE x.org=m.org AND x.uid=m.uid)",
    )
    .bind(org)
    .bind(&u.uid)
    .fetch_optional(&mut *db)
    .await?;
    let (mut roles, mut member, mut grants, disabled, locale, labels, supervised) =
        pair.ok_or_else(denied)?;
    let enabled = |key: &str| !disabled.split(',').any(|k| k == key);
    let coverage = if u.preview_role.is_empty() {
        shifts::coverage(db, org, &u.uid).await?
    } else {
        require(
            showcase::allowed(db, u, org).await? && ROLES[1..].contains(&u.preview_role.as_str()),
        )?;
        roles = u.preview_role.clone();
        grants.clear();
        member = 0;
        if roles == "socio" {
            let free:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster r JOIN club b ON b.org=r.org AND b.active=r.yr
                WHERE r.org=$1 AND r.id=$2 AND r.id=r.household AND r.enabled=1 AND r.minor=0
                AND NOT EXISTS(SELECT 1 FROM roster d JOIN membership m ON m.org=d.org AND m.member_id=d.id
                WHERE d.org=r.org AND d.yr=r.yr AND d.household=r.household AND m.uid<>$3)")
                .bind(org).bind(u.preview_member).bind(&u.uid).fetch_one(&mut *db).await?;
            if free == 1 {
                member = u.preview_member;
            }
        }
        shifts::Coverage {
            only: Vec::new(),
            active: Vec::new(),
        }
    };
    let mut list = roles.split(',').map(str::to_owned).collect::<Vec<_>>();
    let admin = list.iter().any(|v| v == "admin") && u.terminal.is_empty();
    let mut fixed = list.clone();
    if admin {
        fixed.extend(["cajero".into(), "camarero".into(), "acceso".into()]);
    }
    fixed.retain(|v| !coverage.only.contains(v));
    list.retain(|v| !coverage.only.contains(v));
    for (role, _, _) in &coverage.active {
        if !list.contains(role) {
            list.push(role.clone())
        }
    }
    if !u.terminal.is_empty() {
        list.retain(|v| matches!(v.as_str(), "cajero" | "camarero"));
        fixed.retain(|v| matches!(v.as_str(), "cajero" | "camarero"));
        member = 0;
    }
    require(u.terminal.is_empty() || !list.is_empty())?;
    let has = |role: &str| list.iter().any(|r| r == role);
    let duty = |role: &str| has(role) || fixed.iter().any(|v| v == role);
    let allowed =
        |key: &str| admin || (u.terminal.is_empty() && grants.split(',').any(|v| v == key));
    let production = local(db).await?;
    let tpv = !production && enabled("tpv");
    let fee_tpv = if production {
        billing::gateway::live::active(db, org).await?
    } else {
        tpv
    };
    Ok(Rights {
        catalog: allowed("catalog"),
        settings: allowed("settings"),
        enrol: allowed("enrol") && (admin || duty("cajero")),
        member,
        supervised: supervised > 0,
        admin,
        cash: enabled("cash") && duty("cajero"),
        bar: enabled("bar") && duty("camarero"),
        wallet: enabled("wallet") && (admin || has("socio") && member > 0),
        gate: enabled("gate") && duty("acceso"),
        kitchen: enabled("kitchen") && (has("cocina")),
        guest: enabled("guest") && (has("invitado")),
        tpv,
        fee_tpv,
        debit: enabled("debit"),
        locale,
        labels: serde_json::from_str(&labels).map_err(fail)?,
        coverage: std::sync::Arc::new(coverage),
        fixed,
        roles: list,
    })
}
pub async fn index(State(db): State<AnyPool>, h: HeaderMap) -> Output {
    let u = user(&db, &h).await?;
    let mut conn = db.acquire().await?;
    let rows=sqlx::query_as::<_,Org>(&format!("{ORG_SELECT} JOIN membership m ON m.org=o.org WHERE m.uid=$1 AND ($2='' OR m.org=$2) AND NOT EXISTS(SELECT 1 FROM minor_hold x WHERE x.org=m.org AND x.uid=m.uid) ORDER BY CASE o.org WHEN 'lluna' THEN 0 ELSE 1 END,o.label")).bind(&u.uid).bind(&u.terminal).fetch_all(&mut *conn).await?;
    let mut orgs = vec![];
    for o in rows {
        if !u.preview_org.is_empty() && u.preview_org != o.org {
            continue;
        }
        let rights = scope(&mut conn, &u, &o.org).await?;
        let mut years: Vec<i64> =
            sqlx::query_scalar("SELECT yr FROM demo_season WHERE org=$1 AND (yr<=(SELECT active FROM club WHERE org=$1) OR $2=1) ORDER BY yr DESC")
                .bind(&o.org).bind(i64::from(rights.admin))
                .fetch_all(&mut *conn)
                .await?;
        if rights.supervised {
            years = vec![club::active(&mut conn, &o.org).await?];
        }
        let mut row = json!(o);
        if (rights.admin || !u.preview_role.is_empty())
            && showcase::allowed(&mut conn, &u, &o.org).await?
        {
            row["showcase"] = json!({"role":if u.preview_role.is_empty(){"admin"}else{&u.preview_role},"member":u.preview_member});
        }
        row["send_invite"] =
            json!(rights.admin && mail::invites(&o.org) && local(&mut conn).await?);
        row["kit"] = json!(crate::brand::kit::read(&mut conn, &o.org).await?);
        row["languages"] = languages::personal(&mut conn, &o.org, &u.uid, &rights.locale).await?;
        row["rights"] = json!(rights);
        row["years"] = json!(years);
        row["active"] = json!(club::active(&mut conn, &o.org).await?);
        orgs.push(row);
    }
    let paused:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership m JOIN org_policy p ON p.org=m.org WHERE m.uid=$1 AND p.paused=1").bind(&u.uid).fetch_one(&mut *conn).await?;
    let family_pending:i64=sqlx::query_scalar(
        "SELECT COUNT(*) FROM minor_hold h JOIN org_policy p ON h.org=p.org WHERE h.uid=$1 AND p.paused=0 AND ($2='' OR h.org=$2)")
        .bind(&u.uid).bind(&u.terminal).fetch_one(&mut *conn).await?;
    let who = json!({"name":u.name,"email":u.email,"uid":u.uid,"root":u.root==1,"terminal":!u.terminal.is_empty()});
    Ok(Json(
        json!({"local":local(&mut conn).await?,"paused":paused,"family_pending":family_pending,"orgs":orgs,"current":crate::seed::current(),"user":who}),
    ))
}
pub async fn list(State(db): State<AnyPool>, h: HeaderMap, Path(org): Path<String>) -> Output {
    let u = user(&db, &h).await?;
    let mut conn = db.acquire().await?;
    require(scope(&mut conn, &u, &org).await?.admin)?;
    let users=sqlx::query_as::<_,(String,String,String,i64,String,i64,String)>("SELECT a.uid,a.name,a.email,coalesce(a.root,0),m.roles,coalesce(m.member_id,0),m.grants FROM membership m JOIN account a ON m.uid=a.uid WHERE m.org=$1 ORDER BY a.name").bind(&org).fetch_all(&mut *conn).await?.into_iter().map(|(uid,name,email,root,roles,member,grants)|json!({"grants":grants.split_terminator(',').collect::<Vec<_>>(),"uid":uid,"name":name,"email":email,"root":root==1,"roles":roles.split(',').collect::<Vec<_>>(),"member":member})).collect::<Vec<_>>();
    let invites=sqlx::query_as::<_,(String,String,String,i64,String)>("SELECT id,email,roles,expires,grants FROM invitation WHERE org=$1 AND expires>$2 ORDER BY expires DESC").bind(&org).bind(now()).fetch_all(&mut *conn).await?;
    let events=sqlx::query_as::<_,(String,String,i64)>("SELECT a.name,e.action,e.instant FROM access_event e JOIN account a ON a.uid=e.uid WHERE e.org=$1 ORDER BY e.instant DESC LIMIT 25").bind(&org).fetch_all(&mut *conn).await?;
    let support = platform::request(&mut conn, &org).await?;
    Ok(Json(
        json!({"support":support,"users":users,"invites":invites,"events":events}),
    ))
}
#[derive(Deserialize)]
pub struct Assignment {
    #[serde(default)]
    grants: Vec<String>,
    roles: Vec<String>,
    #[serde(default)]
    member: i64,
}
impl Assignment {
    fn values(&self) -> Result<(String, Option<i64>, String)> {
        let mut roles = self.roles.clone();
        roles.sort();
        roles.dedup();
        if roles.is_empty() || !roles.iter().all(|r| ROLES.contains(&r.as_str())) {
            return Err(invalid("Selecciona al menos un rol válido."));
        }
        let linked = roles.iter().any(|r| r == "socio");
        if linked && self.member <= 0 {
            return Err(invalid("Vincula el socio con su ficha."));
        }
        let mut grants = self.grants.clone();
        grants.sort();
        grants.dedup();
        for grant in &grants {
            match grant.as_str() {
                "catalog" | "settings" => (),
                "enrol" if roles.iter().any(|r| r == "cajero") => (),
                _ => return Err(invalid("Permiso adicional no válido para estos roles.")),
            }
        }
        Ok((
            roles.join(","),
            linked.then_some(self.member),
            grants.join(","),
        ))
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Manage {
    Invite {
        email: String,
        assignment: Assignment,
    },
    Update {
        uid: String,
        assignment: Assignment,
    },
    Remove {
        uid: String,
    },
    Cancel {
        id: String,
    },
}
pub async fn change(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(i): Json<Manage>,
) -> Output {
    let u = user(&db, &h).await?;
    let mut tx = db.begin().await?;
    let modified = matches!(i, Manage::Update { .. } | Manage::Remove { .. });
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+$2 WHERE org=$1")
        .bind(&org)
        .bind(i64::from(modified))
        .execute(&mut *tx)
        .await?;
    require(scope(&mut tx, &u, &org).await?.admin)?;
    let mut response = json!({"ok":true});
    if let Manage::Update { uid, .. } | Manage::Remove { uid } = &i {
        require(*uid != u.uid)?;
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM membership m JOIN account a ON a.uid=m.uid WHERE m.org=$1 AND m.uid=$2 AND a.root IS NULL").bind(&org).bind(uid).fetch_one(&mut *tx).await?;
        require(n == 1)?;
        sqlx::query("DELETE FROM invitation WHERE issuer=$1 AND org=$2")
            .bind(uid)
            .bind(&org)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM access_session WHERE uid=$1 AND terminal=$2")
            .bind(uid)
            .bind(&org)
            .execute(&mut *tx)
            .await?;
    }
    let msg = match i {
        Manage::Invite {
            email: mail,
            assignment,
        } => {
            let mail = email(&mail)?;
            let (roles, member, grants) = assignment.values()?;
            supervision::validate_link(&mut tx, &org, member, &roles, &grants).await?;
            let n:i64=sqlx::query_scalar("SELECT count(*) FROM membership m JOIN account a ON a.uid=m.uid WHERE m.org=$1 AND a.email=$2").bind(&org).bind(&mail).fetch_one(&mut *tx).await?;
            if n > 0 {
                return Err(invalid("Esta cuenta ya pertenece a la cábila."));
            }
            if let Some(id) = member {
                let taken: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM membership WHERE org=$1 AND member_id=$2",
                )
                .bind(&org)
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
                if taken != 0 {
                    return Err(invalid("Esta ficha ya está vinculada a una cuenta."));
                }
                let allowed:i64=sqlx::query_scalar("SELECT COUNT(*) FROM club c JOIN roster r ON r.org=c.org AND r.yr=c.active WHERE c.org=$1 AND c.invites=1 AND r.id=$2 AND r.enabled=1").bind(&org).bind(id).fetch_one(&mut *tx).await?;
                if allowed != 1 {
                    return Err(invalid(
                        "Las invitaciones de socio están desactivadas o la ficha no está activa.",
                    ));
                }
            }
            if let Some(id) = member {
                sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id=$2")
                    .bind(&org)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            let key = token();
            sqlx::query("INSERT INTO invitation(digest,id,issuer,org,email,roles,member_id,expires,grants) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(org,email) DO UPDATE SET digest=excluded.digest,id=excluded.id,issuer=excluded.issuer,roles=excluded.roles,member_id=excluded.member_id,expires=excluded.expires,grants=excluded.grants,provider_ref=''")
      .bind(digest(&key)).bind(Uuid::new_v4().to_string()).bind(&u.uid).bind(&org).bind(&mail).bind(&roles).bind(member).bind(now()+172800).bind(&grants).execute(&mut *tx).await.map_err(|_|invalid("La ficha no pertenece a esta cábila."))?;
            response = json!({"invitation":key});
            format!(
                "Invitación para {mail} · {roles}{}",
                if grants.is_empty() {
                    String::new()
                } else {
                    format!(" + {grants}")
                }
            )
        }
        Manage::Update { uid, assignment } => {
            let (roles, member, grants) = assignment.values()?;
            let (before,old_minor):(i64,i64)=sqlx::query_as(
                "SELECT COALESCE(m.member_id,0),COALESCE(d.minor,0) FROM membership m LEFT JOIN demo_member d ON d.org=m.org AND d.id=m.member_id WHERE m.org=$1 AND m.uid=$2")
                .bind(&org).bind(&uid).fetch_one(&mut *tx).await?;
            ensure(
                old_minor == 0 || member == Some(before),
                "Retira el acceso del menor antes de cambiar su vinculación.",
            )?;
            supervision::validate_link(&mut tx, &org, member, &roles, &grants).await?;
            if before != member.unwrap_or(0) {
                billing::mandates::retire(&mut tx, &org, &uid).await?;
                supervision::retire(&mut tx, &org, &uid, 0).await?;
            }
            sqlx::query(
                "UPDATE membership SET roles=$1,member_id=$2,grants=$5 WHERE uid=$3 AND org=$4",
            )
            .bind(&roles)
            .bind(member)
            .bind(&uid)
            .bind(&org)
            .bind(&grants)
            .execute(&mut *tx)
            .await
            .map_err(|_| invalid("La ficha no existe o ya está vinculada."))?;
            // The original request must never follow a reassigned member, even
            // if that numeric ID is linked to the account again later.
            sqlx::query("UPDATE privacy_case SET member=0 WHERE org=$1 AND uid=$2 AND closed=0 AND member<>$3")
                .bind(&org).bind(&uid).bind(member.unwrap_or(0)).execute(&mut *tx).await?;
            format!(
                "Actualización de roles · {uid} · {roles}{}",
                if grants.is_empty() {
                    String::new()
                } else {
                    format!(" + {grants}")
                }
            )
        }
        Manage::Remove { uid } => {
            billing::mandates::retire(&mut tx, &org, &uid).await?;
            supervision::retire(&mut tx, &org, &uid, 0).await?;
            sqlx::query("UPDATE duty SET stopped=CASE WHEN started>0 THEN $3 ELSE 0 END,cancelled=CASE WHEN started=0 THEN $3 ELSE 0 END WHERE org=$1 AND assignee=$2 AND stopped=0 AND cancelled=0 AND (ends>$3 OR started>0)").bind(&org).bind(&uid).bind(now()).execute(&mut *tx).await?;
            sqlx::query("UPDATE duty SET candidate='' WHERE org=$1 AND candidate=$2")
                .bind(&org)
                .bind(&uid)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE privacy_case SET detached=1 WHERE uid=$1 AND org=$2 AND closed=0")
                .bind(&uid)
                .bind(&org)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM membership WHERE uid=$1 AND org=$2")
                .bind(&uid)
                .bind(&org)
                .execute(&mut *tx)
                .await?;
            format!("Baja de la cábila · {uid}")
        }
        Manage::Cancel { id } => {
            sqlx::query("DELETE FROM invitation WHERE id=$1 AND org=$2")
                .bind(id)
                .bind(&org)
                .execute(&mut *tx)
                .await?;
            "Invitación cancelada".to_owned()
        }
    };
    audit(&mut tx, &u.uid, &org, &msg).await?;
    if modified {
        platform::reconcile(&mut tx, &org).await?;
    }
    tx.commit().await?;
    Ok(Json(response))
}
pub(super) async fn redeem(
    conn: &mut AnyConnection,
    uid: &str,
    mail: &str,
    token: &str,
) -> Result<()> {
    // Lock in the same order as team changes before consuming the invitation.
    sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=(SELECT org FROM invitation WHERE digest=$1 AND email=$2)")
        .bind(digest(token)).bind(mail).execute(&mut *conn).await?;
    let (org,roles,member,grants):(String,String,i64,String)=sqlx::query_as("DELETE FROM invitation WHERE digest=$1 AND email=$2 AND expires>$3 AND org IN (SELECT org FROM org_policy WHERE paused=0) RETURNING org,roles,coalesce(member_id,0),grants").bind(digest(token)).bind(mail).bind(now()).fetch_optional(&mut *conn).await?.ok_or(invalid("Invitación caducada, usada o de otro correo."))?;
    supervision::validate_link(conn, &org, (member > 0).then_some(member), &roles, &grants).await?;
    sqlx::query("INSERT INTO membership(org,uid,roles,member_id,grants) VALUES ($1,$2,$3,$4,$5)")
        .bind(&org)
        .bind(uid)
        .bind(roles)
        .bind((member > 0).then_some(member))
        .bind(grants)
        .execute(&mut *conn)
        .await
        .map_err(|_| invalid("La cuenta o la ficha ya está vinculada."))?;
    platform::reconcile(conn, &org).await?;
    audit(conn, uid, &org, "Invitación aceptada").await
}
#[derive(Deserialize)]
pub struct Invitation {
    invitation: String,
}
pub async fn accept(State(db): State<AnyPool>, h: HeaderMap, Json(i): Json<Invitation>) -> Output {
    let u = user(&db, &h).await?;
    require(u.root == 0 && u.terminal.is_empty() && u.preview_role.is_empty())?;
    let mut tx = db.begin().await?;
    redeem(&mut tx, &u.uid, &u.email, &i.invitation).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
#[derive(Deserialize)]
pub struct Organization {
    #[serde(default)]
    sample: bool,
    label: String,
    org: String,
    starts: String,
    ends: String,
}
pub async fn create(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Json(input): Json<Organization>,
) -> Output {
    let u = user(&db, &h).await?;
    require(u.root == 1 && u.terminal.is_empty())?;
    let org = input.org.trim().to_ascii_lowercase();
    if !(3..=40).contains(&org.len())
        || !org
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || org == "icon"
    {
        return Err(invalid("Identificador de cábila no válido."));
    }
    let label = name(&input.label)?;
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    if time::Date::parse(&input.starts, fmt).is_err()
        || time::Date::parse(&input.ends, fmt).is_err()
        || input.starts > input.ends
    {
        return Err(invalid("Fechas no válidas."));
    }
    let mut tx = db.begin().await?;
    let pilot = local(&mut tx).await?;
    require(!pilot || !input.sample)?;
    let n = sqlx::query(
        "INSERT INTO demo_org VALUES ($1,$2,'#126653','bandera') ON CONFLICT DO NOTHING",
    )
    .bind(&org)
    .bind(label)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(invalid("El identificador ya existe."));
    }
    sqlx::query("INSERT INTO org_policy(org,sample,disabled) VALUES($1,$2,$3)")
        .bind(&org)
        .bind(i64::from(input.sample))
        .bind(if pilot { "tpv" } else { "" })
        .execute(&mut *tx)
        .await?;
    if input.sample {
        crate::seed::populate(&mut tx, &org, 0, 45).await?;
        sqlx::query("UPDATE demo_season SET starts=$1,ends=$2 WHERE org=$3 AND yr=$4")
            .bind(input.starts)
            .bind(input.ends)
            .bind(&org)
            .bind(crate::seed::current())
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("INSERT INTO demo_season VALUES ($1,$2,$3,$4,$5)")
            .bind(&org)
            .bind(crate::seed::current())
            .bind(input.starts)
            .bind(input.ends)
            .bind(if pilot {
                "Efectivo,Domiciliación"
            } else {
                "Efectivo,TPV,Domiciliación"
            })
            .execute(&mut *tx)
            .await?;
    }
    club::bootstrap(&mut tx, &org, input.sample).await?;
    sqlx::query("INSERT INTO minor_policy(org,minimum) VALUES($1,18)")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO membership(org,uid,roles) VALUES ($1,$2,'admin')")
        .bind(&org)
        .bind(&u.uid)
        .execute(&mut *tx)
        .await?;
    platform::log(
        &mut tx,
        &u.uid,
        &org,
        if input.sample {
            "Creación de demostración"
        } else {
            "Creación de cábila"
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"org":org})))
}
#[derive(Deserialize)]
pub struct Ticket {
    pass: String,
}
pub async fn check(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(input): Json<Ticket>,
) -> Output {
    let u = user(&db, &h).await?;
    let mut conn = db.acquire().await?;
    let rights = scope(&mut conn, &u, &org).await?;
    require(rights.gate)?;
    let active = club::active(&mut conn, &org).await?;
    let m = wallet::resolve(&mut conn, &org, active, &input.pass).await?;
    let (name,minor,paid):(String,i64,i64)=sqlx::query_as("SELECT m.fullname,m.minor,CAST(CASE WHEN f.paid=f.due THEN 1 ELSE 0 END AS BIGINT) FROM roster m JOIN demo_fee f ON f.org=m.org AND f.household=m.household AND m.yr=f.yr JOIN demo_member d ON d.id=m.id AND d.org=m.org JOIN club c ON c.org=m.org AND c.active=m.yr WHERE m.org=$1 AND d.pass=$2 AND m.enabled=1").bind(org).bind(m.pass).fetch_optional(&mut *conn).await?.ok_or(invalid("Carnet no válido."))?;
    Ok(Json(json!({"name":name,"minor":minor!=0,"paid":paid!=0})))
}

#[derive(Deserialize)]
pub(super) struct MenuLocale {
    locale: String,
}
pub(super) async fn menu(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(body): Json<MenuLocale>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    let mut tx = pool.begin().await?;
    scope(&mut tx, &u, &org).await?;
    sqlx::query("UPDATE org_policy SET version=version WHERE org=$1")
        .bind(&org)
        .execute(&mut *tx)
        .await?;
    let (base, custom) = if body.locale.is_empty() {
        (String::new(), String::new())
    } else {
        languages::split(&mut tx, &org, &body.locale).await?
    };
    sqlx::query("UPDATE membership SET menu_locale=$1,language_code=$4 WHERE org=$2 AND uid=$3")
        .bind(if custom.is_empty() {
            base
        } else {
            String::new()
        })
        .bind(&org)
        .bind(&u.uid)
        .bind(custom)
        .execute(&mut *tx)
        .await?;
    audit(&mut tx, &u.uid, &org, "Idioma personal").await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
