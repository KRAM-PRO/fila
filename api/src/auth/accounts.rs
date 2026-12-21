use super::*;

pub(super) fn otp(bytes: Vec<u8>, email: &str) -> Result<TOTP> {
    TOTP::new(
        Algorithm::SHA1,
        6,
        0,
        30,
        bytes,
        Some("Filà".to_owned()),
        email.to_owned(),
    )
    .map_err(fail)
}
fn step(secret: Vec<u8>, code: &str) -> Result<i64> {
    let t = now() / 30;
    let otp = otp(secret, "fila")?;
    [t, t - 1, t + 1]
        .into_iter()
        .find(|x| otp.check(code, (*x * 30) as u64))
        .ok_or_else(|| invalid("Código de verificación no válido."))
}
pub(super) async fn factor(
    db: &AnyPool,
    k: &Vault,
    uid: &str,
    value: &str,
    code: &str,
) -> Result<()> {
    factor_in(&mut *db.acquire().await?, k, uid, value, code).await
}
pub(super) async fn factor_in(
    db: &mut AnyConnection,
    k: &Vault,
    uid: &str,
    value: &str,
    code: &str,
) -> Result<()> {
    if value.is_empty() {
        return Ok(());
    }
    if code.len() > 6 {
        let n = sqlx::query("DELETE FROM recovery_code WHERE uid=$1 AND digest=$2")
            .bind(uid)
            .bind(digest(code))
            .execute(db)
            .await?
            .rows_affected();
        if n == 1 {
            return Ok(());
        } else {
            return Err(bad_login());
        }
    }
    let t = step(k.open(value)?, code)?;
    let n =
        sqlx::query("UPDATE account SET last_code=$1 WHERE uid=$2 AND last_code<$1 AND factor=$3")
            .bind(t)
            .bind(uid)
            .bind(value)
            .execute(db)
            .await?
            .rows_affected();
    if n == 0 {
        return Err(invalid("Espera al siguiente código del autenticador."));
    }
    Ok(())
}
async fn recovery(conn: &mut AnyConnection, uid: &str) -> Result<Vec<String>> {
    sqlx::query("DELETE FROM recovery_code WHERE uid=$1")
        .bind(uid)
        .execute(&mut *conn)
        .await?;
    let mut codes = vec![];
    for _ in 0..6 {
        let s = token()[..18].to_owned();
        sqlx::query("INSERT INTO recovery_code VALUES ($1,$2)")
            .bind(uid)
            .bind(digest(&s))
            .execute(&mut *conn)
            .await?;
        codes.push(s);
    }
    Ok(codes)
}
fn local_origin(h: &HeaderMap) -> bool {
    if std::env::var_os("FILA_PUBLIC_ORIGIN").is_some() {
        return false;
    }
    !h.contains_key("origin")
        || h.get("origin")
            .is_some_and(|s| s == "http://localhost:3275" || s == "http://127.0.0.1:3275")
}
async fn first(db: &AnyPool) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM account")
        .fetch_one(db)
        .await?
        == 0)
}
pub(super) async fn status(State(db): State<AnyPool>, h: HeaderMap) -> Output {
    let active = session(&db, &h, true).await.ok();
    // Notify open screens when the operator or the assigned rights change.
    // Polling this endpoint must never renew an inactive session.
    let revision = if let Some(u) = active.as_ref().filter(|u| u.locked == 0) {
        let grants = sqlx::query_as::<_, (String, String, i64, String, i64,i64,i64)>(
            "SELECT m.org,m.roles||':'||m.menu_locale||':'||m.language_code||
             CASE WHEN EXISTS(SELECT 1 FROM minor_hold h WHERE h.org=m.org AND h.uid=m.uid) THEN ':hold' ELSE '' END,coalesce(m.member_id,0),m.grants,p.version,c.active,coalesce(r.enabled,0) FROM membership m
             JOIN org_policy p ON p.org=m.org JOIN club c ON c.org=m.org
             LEFT JOIN roster r ON r.org=m.org AND r.yr=c.active AND m.member_id=r.id
             WHERE m.uid=$1 AND ($2='' OR m.org=$2) ORDER BY m.org",
        )
        .bind(&u.uid)
        .bind(&u.terminal)
        .fetch_all(&db)
        .await?;
        Some(digest(
            &serde_json::to_string(&(
                &u.sid,
                &u.preview_org,
                &u.preview_role,
                u.preview_member,
                grants,
            ))
            .map_err(fail)?,
        ))
    } else {
        None
    };
    let production = local(&mut *db.acquire().await?).await?;
    Ok(Json(json!({
        "mail":production && mail::enabled(),
        "providers":identity::providers(production),
        "first":first(&db).await?,
        "local":production,
        "active":revision.is_some(),
        "locked":active.as_ref().is_some_and(|u|u.locked!=0),
        "platformSession":active.as_ref().filter(|u|u.root==1&&u.locked==0).map(|u|digest(&u.sid)),
        "revision":revision
    })))
}
#[derive(Deserialize)]
pub(super) struct Setup {
    email: String,
}
pub(super) async fn start(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Setup>,
) -> Output {
    let email = email(&input.email)?;
    let (kind, owner) = if first(&db).await? {
        require(local_origin(&h))?;
        ("setup", email.clone())
    } else {
        let u = user(&db, &h).await?;
        require(u.email == email && u.terminal.is_empty() && u.preview_role.is_empty())?;
        ("enable", u.uid)
    };
    limit(&db, &format!("setup:{owner}"), 8).await?;
    let secret = Secret::generate_secret();
    let bytes = secret.to_bytes().map_err(fail)?;
    let ticket = begin(&db, kind, &owner, &k.seal(&bytes)?).await?;
    Ok(Json(
        json!({"ticket":ticket,"uri":otp(bytes,&email)?.get_url(),"secret":secret.to_encoded().to_string()}),
    ))
}
#[derive(Deserialize)]
pub(super) struct Register {
    email: String,
    name: String,
    password: String,
    #[serde(default)]
    ticket: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    invitation: String,
}
pub(super) async fn register(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(i): Json<Register>,
) -> Result<Response> {
    let mail = email(&i.email)?;
    let name = name(&i.name)?;
    limit(&db, &format!("signup:{mail}"), 10).await?;
    let first = first(&db).await?;
    let uid = Uuid::new_v4().to_string();
    let hash = new_password(i.password).await?;
    let mut codes = vec![];
    let (secret, t) = if first {
        require(local_origin(&h))?;
        let (a, secret): (String, String) = sqlx::query_as(
            "SELECT owner,state FROM auth_flow WHERE kind='setup' AND digest=$1 AND expires>$2",
        )
        .bind(digest(&i.ticket))
        .bind(now())
        .fetch_optional(&db)
        .await?
        .ok_or(invalid("La configuración ha caducado. Vuelve a empezar."))?;
        require(a == mail)?;
        let t = step(k.open(&secret)?, &i.code)?;
        (secret, t)
    } else {
        require(!i.invitation.is_empty())?;
        (String::new(), -1)
    };
    let mut tx = db.begin().await?;
    let n=sqlx::query("INSERT INTO account(uid,email,name,password_hash,root,factor,last_code,created) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING").bind(&uid).bind(&mail).bind(name).bind(hash).bind(if first{Some(1i64)}else{None}).bind(secret).bind(t).bind(now()).execute(&mut *tx).await?.rows_affected();
    if n == 0 {
        return Err(invalid(
            "Cuenta ya registrada. Inicia sesión para continuar.",
        ));
    }
    if first {
        sqlx::query("DELETE FROM auth_flow WHERE kind='setup'")
            .execute(&mut *tx)
            .await?;
        codes = recovery(&mut tx, &uid).await?;
        sqlx::query("INSERT INTO membership(org,uid,roles) SELECT org,$1,'admin' FROM demo_org")
            .bind(&uid)
            .execute(&mut *tx)
            .await?;
    } else {
        team::redeem(&mut tx, &uid, &mail, &i.invitation).await?;
    }
    tx.commit().await?;
    issue(&db, &h, &uid, "", "Alta de cuenta", json!({"codes":codes})).await
}
#[derive(Deserialize)]
pub(super) struct Login {
    email: String,
    password: String,
    #[serde(default)]
    code: String,
}
pub(super) async fn login(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(i): Json<Login>,
) -> Result<Response> {
    let mail = email(&i.email)?;
    let tag = format!("login:{mail}");
    limit(&db, &tag, 8).await?;
    let record: Option<(String, String, String)> =
        sqlx::query_as("SELECT uid,password_hash,factor FROM account WHERE email=$1")
            .bind(&mail)
            .fetch_optional(&db)
            .await?;
    let Some((uid, pwd, secret)) = record else {
        let _ = hash(token()).await?;
        return Err(bad_login());
    };
    if verify(i.password, pwd).await.is_err() {
        audit(
            &mut *db.acquire().await?,
            &uid,
            "",
            "Intento de acceso fallido",
        )
        .await?;
        return Err(bad_login());
    }
    if !secret.is_empty() && i.code.is_empty() {
        return Ok(Json(json!({"factor":true})).into_response());
    }
    factor(&db, &k, &uid, &secret, i.code.trim()).await?;
    clear(&db, &tag).await?;
    issue(
        &db,
        &h,
        &uid,
        "",
        "Acceso con contraseña",
        json!({"ok":true}),
    )
    .await
}
pub(super) async fn logout(State(db): State<AnyPool>, h: HeaderMap) -> Result<Response> {
    let row: Option<String> =
        sqlx::query_scalar("DELETE FROM access_session WHERE digest=$1 RETURNING uid")
            .bind(cookie(&h))
            .fetch_optional(&db)
            .await?;
    if let Some(uid) = row {
        audit(&mut *db.acquire().await?, &uid, "", "Cierre de sesión").await?;
    }
    Ok(with_cookie("", 0, json!({"ok":true})))
}
pub(super) async fn account(State(db): State<AnyPool>, h: HeaderMap) -> Output {
    let u = user(&db, &h).await?;
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    let (mfa,pin,mail_active):(i64,i64,i64)=sqlx::query_as("SELECT CAST(length(factor) AS BIGINT),CAST(length(pin_hash) AS BIGINT),mail_access FROM account WHERE uid=$1").bind(&u.uid).fetch_one(&db).await?;
    let production = local(&mut *db.acquire().await?).await?;
    let mail_ready = production && mail::enabled();
    let linked: Vec<(String, i64)> = sqlx::query_as(
        "SELECT provider,created FROM linked_identity WHERE uid=$1 ORDER BY provider",
    )
    .bind(&u.uid)
    .fetch_all(&db)
    .await?;
    let sessions=sqlx::query_as::<_,(String,String,i64,i64,i64,String)>("SELECT sid,device,created,seen,via_mail,identity_provider FROM access_session WHERE uid=$1 AND seen>$2 AND created>$3 ORDER BY seen DESC").bind(&u.uid).bind(now()-1800).bind(now()-43200).fetch_all(&db).await?.into_iter().map(|(sid,device,created,seen,via_mail,provider)|json!({"provider":provider,"mail":via_mail==1,"current":sid==u.sid,"sid":sid,"device":device,"created":created,"seen":seen})).collect::<Vec<_>>();
    let events = sqlx::query_as::<_, (String, i64, String)>(
        "SELECT action,instant,org FROM access_event WHERE uid=$1 ORDER BY instant DESC LIMIT 15",
    )
    .bind(&u.uid)
    .fetch_all(&db)
    .await?;
    let keys = sqlx::query_as::<_, (String, i64)>("SELECT id,created FROM passkey WHERE uid=$1")
        .bind(&u.uid)
        .fetch_all(&db)
        .await?;
    Ok(Json(
        json!({"providers":identity::providers(production),"linked":linked,"mail_ready":mail_ready,"mail_active":mail_active==1,"mfa":mfa>0,"pin":pin>0,"sessions":sessions,"events":events,"passkeys":keys}),
    ))
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Change {
    Recovery {
        current: String,
        code: String,
    },
    Password {
        current: String,
        password: String,
    },
    Pin {
        current: String,
        pin: String,
    },
    Revoke {
        sid: String,
    },
    Lock {
        org: String,
    },
    Enable {
        ticket: String,
        code: String,
        current: String,
    },
    RemoveKey {
        id: String,
    },
}
pub(super) async fn confirm(db: &AnyPool, u: &User, password: String) -> Result<()> {
    let tag = format!("confirm:{}", u.uid);
    limit(db, &tag, 7).await?;
    let encoded: String = sqlx::query_scalar("SELECT password_hash FROM account WHERE uid=$1")
        .bind(&u.uid)
        .fetch_one(db)
        .await?;
    verify(password, encoded).await?;
    clear(db, &tag).await
}
pub(super) async fn change(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(v): Json<Change>,
) -> Output {
    let u = user(&db, &h).await?;
    require(
        u.preview_role.is_empty() && (u.terminal.is_empty() || matches!(v, Change::Lock { .. })),
    )?;
    let mut codes = vec![];
    let msg = match v {
        Change::Recovery { current, code } => {
            confirm(&db, &u, current).await?;
            let tag = format!("recovery:{}", u.uid);
            limit(&db, &tag, 6).await?;
            let value: String = sqlx::query_scalar("SELECT factor FROM account WHERE uid=$1")
                .bind(&u.uid)
                .fetch_one(&db)
                .await?;
            require(!value.is_empty())?;
            factor(&db, &k, &u.uid, &value, code.trim()).await?;
            let mut tx = db.begin().await?;
            codes = recovery(&mut tx, &u.uid).await?;
            audit(&mut tx, &u.uid, "", "Renovación de códigos de recuperación").await?;
            tx.commit().await?;
            return Ok(Json(json!({"codes":codes})));
        }
        Change::Password { current, password } => {
            confirm(&db, &u, current).await?;
            let p = new_password(password).await?;
            let mut tx = db.begin().await?;
            sqlx::query("UPDATE account SET password_hash=$1 WHERE uid=$2")
                .bind(p)
                .bind(&u.uid)
                .execute(&mut *tx)
                .await?;
            mail::purge(&mut tx, &u.uid).await?;
            sqlx::query("DELETE FROM access_session WHERE uid=$1 AND sid<>$2")
                .bind(&u.uid)
                .bind(&u.sid)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            "Cambio de contraseña"
        }
        Change::Pin { current, pin } => {
            confirm(&db, &u, current).await?;
            if pin.len() != 6 || !pin.bytes().all(|c| c.is_ascii_digit()) {
                return Err(invalid("El PIN debe tener seis dígitos."));
            }
            let eligible:i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM membership WHERE uid=$1 AND
                 ((',' || roles || ',') LIKE '%,cajero,%' OR (',' || roles || ',') LIKE '%,camarero,%' OR EXISTS(SELECT 1 FROM duty d WHERE d.org=membership.org AND d.assignee=membership.uid AND d.duty_role IN ('cajero','camarero') AND d.cancelled=0 AND d.ends>$2))",
            ).bind(&u.uid).bind(now()).fetch_one(&db).await?;
            require(u.root == 0 && eligible > 0)?;
            let p = hash(pin).await?;
            let mut tx = db.begin().await?;
            sqlx::query("UPDATE account SET pin_hash=$1 WHERE uid=$2")
                .bind(p)
                .bind(&u.uid)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM access_session WHERE uid=$1 AND terminal<>''")
                .bind(&u.uid)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            "Cambio de PIN"
        }
        Change::Lock { org } => {
            let rights = team::scope(&mut *db.acquire().await?, &u, &org).await?;
            require(rights.bar || rights.cash)?;
            sqlx::query("UPDATE access_session SET locked=1,terminal=$1 WHERE sid=$2")
                .bind(&org)
                .bind(&u.sid)
                .execute(&db)
                .await?;
            "Bloqueo de terminal"
        }
        Change::Revoke { sid } => {
            require(sid != u.sid)?;
            sqlx::query("DELETE FROM access_session WHERE uid=$1 AND sid=$2")
                .bind(&u.uid)
                .bind(sid)
                .execute(&db)
                .await?;
            "Cierre remoto de sesión"
        }
        Change::RemoveKey { id } => {
            sqlx::query("DELETE FROM passkey WHERE uid=$1 AND id=$2")
                .bind(&u.uid)
                .bind(id)
                .execute(&db)
                .await?;
            "Llave de acceso eliminada"
        }
        Change::Enable {
            ticket,
            code,
            current,
        } => {
            confirm(&db, &u, current).await?;
            let (owner, secret) = consume(&db, "enable", &ticket).await?;
            require(u.uid == owner)?;
            let t = step(k.open(&secret)?, &code)?;
            let mut tx = db.begin().await?;
            let n =
                sqlx::query("UPDATE account SET factor=$1,last_code=$2 WHERE uid=$3 AND factor=''")
                    .bind(secret)
                    .bind(t)
                    .bind(&u.uid)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected();
            require(n == 1)?;
            codes = recovery(&mut tx, &u.uid).await?;
            mail::purge(&mut tx, &u.uid).await?;
            sqlx::query("DELETE FROM access_session WHERE uid=$1 AND sid<>$2")
                .bind(&u.uid)
                .bind(&u.sid)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            "Segundo factor activado"
        }
    };
    audit(&mut *db.acquire().await?, &u.uid, "", msg).await?;
    Ok(Json(json!({"codes":codes})))
}
#[derive(Deserialize)]
pub(super) struct Pin {
    email: String,
    pin: String,
}
pub(super) async fn unlock(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Json(i): Json<Pin>,
) -> Result<Response> {
    let operator = session(&db, &h, true).await?;
    require(operator.locked == 1 && !operator.terminal.is_empty())?;
    let mail = email(&i.email)?;
    let tag = format!("pin:{mail}");
    limit(&db, &tag, 5).await?;
    let (uid, pin): (String, String) = sqlx::query_as(
        "SELECT uid,pin_hash FROM account WHERE email=$1 AND pin_hash<>'' AND root IS NULL",
    )
    .bind(mail)
    .fetch_optional(&db)
    .await?
    .ok_or_else(bad_login)?;
    verify(i.pin, pin).await?;
    let target = User {
        uid: uid.clone(),
        root: 0,
        ..operator
    };
    let rights = team::scope(&mut *db.acquire().await?, &target, &target.terminal).await?;
    require(rights.cash || rights.bar)?;
    let n = sqlx::query("DELETE FROM access_session WHERE sid=$1 AND locked=1")
        .bind(&target.sid)
        .execute(&db)
        .await?
        .rows_affected();
    require(n == 1)?;
    clear(&db, &tag).await?;
    issue(
        &db,
        &h,
        &uid,
        &target.terminal,
        "Turno con PIN",
        json!({"ok":true}),
    )
    .await
}
