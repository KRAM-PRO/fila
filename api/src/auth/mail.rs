//! Transactional mail is separate from campaign preferences and the general relay.
//! No links, numeric codes or provider secrets are stored in the campaign queue.
use super::*;
use crate::write::ensure;
use messages::direct::address;
use rand::Rng;
use std::{collections::BTreeMap, time::Duration};

struct Mailer {
    origin: String,
    key: String,
    from: String,
}
impl Mailer {
    fn config(org: Option<&str>) -> Option<Self> {
        let origin = std::env::var("FILA_PUBLIC_ORIGIN").ok()?;
        let url = url::Url::parse(&origin).ok()?;
        let key = std::env::var("FILA_ACCESS_RESEND_KEY").ok()?;
        let from = if let Some(o) = org {
            let senders = std::env::var("FILA_INVITATION_SENDERS").ok()?;
            serde_json::from_str::<BTreeMap<String, String>>(&senders)
                .ok()?
                .remove(o)?
        } else {
            std::env::var("FILA_ACCESS_FROM").ok()?
        };
        (url.scheme() == "https"
            && url.domain().is_some()
            && url.origin().ascii_serialization() == origin
            && address(&from)
            && key.starts_with("re_")
            && key.len() > 8
            && key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')))
        .then_some(Self { origin, key, from })
    }
    async fn send(&self, id: &str, to: &str, subject: &str, text: &str) -> Result<String> {
        ensure(address(to), "Revisa el correo de destino.")?;
        let unavailable = || {
            Problem(
                StatusCode::BAD_GATEWAY,
                "No se pudo confirmar la aceptación del mensaje. Revisa el proveedor de correo.",
            )
        };
        let client = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|_| unavailable())?;
        let response = client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.key)
            .header("User-Agent", "Fila-Acceso/1.0")
            .header("Idempotency-Key", id)
            .json(&json!({"from":self.from,"to":[to],"subject":subject,"text":text}))
            .send()
            .await
            .map_err(|_| unavailable())?;
        if !response.status().is_success() {
            return Err(unavailable());
        }
        let result: Value = response.json().await.map_err(|_| unavailable())?;
        result["id"]
            .as_str()
            .and_then(|v| Uuid::parse_str(v).ok())
            .map(|v| v.to_string())
            .ok_or_else(unavailable)
    }
}
pub(super) fn enabled() -> bool {
    Mailer::config(None).is_some()
}
pub(super) fn invites(org: &str) -> bool {
    Mailer::config(Some(org)).is_some()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Invitation {
    invitation: String,
}
pub(super) async fn invitation(
    State(db): State<AnyPool>,
    h: HeaderMap,
    Path(org): Path<String>,
    Json(i): Json<Invitation>,
) -> Output {
    let actor = user(&db, &h).await?;
    require(actor.terminal.is_empty())?;
    let mailer = Mailer::config(Some(&org)).ok_or_else(denied)?;
    let (id, recipient, reference): (String, String, String) = {
        let mut c = db.acquire().await?;
        require(local(&mut c).await? && team::scope(&mut c, &actor, &org).await?.admin)?;
        sqlx::query_as("SELECT id,email,provider_ref FROM invitation WHERE digest=$1 AND org=$2 AND issuer=$3 AND expires>$4")
            .bind(digest(&i.invitation)).bind(&org).bind(&actor.uid).bind(now()).fetch_optional(&mut *c).await?
            .ok_or(invalid("Invitación revocada, caducada o creada por otra persona."))?
    };
    if !reference.is_empty() {
        return Ok(Json(json!({"accepted":true})));
    }
    limit(&db, &format!("invite-mail:{}", actor.uid), 30).await?;
    limit(&db, &format!("invite-destination:{recipient}"), 3).await?;
    let body = format!(
        "Has recibido una invitación personal para unirte a la cábila {org} en Filà.\n\nAbre el enlace y utiliza esta misma dirección de correo:\n{}/#invite={}\n\nLa invitación caduca 48 horas después de su creación. No compartas el enlace. Si no reconoces la invitación, ignora el mensaje.",
        mailer.origin, i.invitation
    );
    let response = mailer
        .send(
            &format!("fila-invite/{id}"),
            &recipient,
            "Invitación personal a Filà",
            &body,
        )
        .await?;
    let mut tx = db.begin().await?;
    let applied = sqlx::query(
        "UPDATE invitation SET provider_ref=$1 WHERE id=$2 AND org=$3 AND provider_ref=''",
    )
    .bind(response)
    .bind(&id)
    .bind(&org)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if applied == 1 {
        audit(
            &mut tx,
            &actor.uid,
            &org,
            "Invitación aceptada por el proveedor de correo",
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"accepted":true})))
}

const LOGIN: &str = "mail_login";
const ENROL: &str = "mail_enable";
const EXPIRED: &str = "El código o enlace no es válido, ha caducado o ya se ha utilizado.";

pub(super) async fn purge(c: &mut AnyConnection, uid: &str) -> Result<()> {
    sqlx::query("DELETE FROM auth_flow WHERE owner=$1 AND kind IN ('mail_login','mail_enable')")
        .bind(uid)
        .execute(c)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Access {
    Request {
        email: String,
    },
    Enrol {
        current: String,
    },
    Disable {
        current: String,
        #[serde(default)]
        code: String,
    },
    Confirm {
        email: String,
        ticket: String,
        proof: String,
        #[serde(default)]
        code: String,
    },
    Activate {
        ticket: String,
        proof: String,
        #[serde(default)]
        code: String,
    },
}

#[derive(Serialize, Deserialize)]
struct Challenge {
    numeric: String,
    link: String,
    sid: String,
    scope: String,
    attempts: u8,
}
fn tag(ticket: &str, proof: &str) -> String {
    digest(&format!("fila/access/{ticket}/{proof}"))
}
fn secret_matches(value: &str, expected: &str) -> bool {
    value.len() == expected.len() && openssl::memcmp::eq(value.as_bytes(), expected.as_bytes())
}
impl Challenge {
    fn matches(&self, ticket: &str, proof: &str) -> bool {
        if proof.len() == 8 && proof.bytes().all(|v| v.is_ascii_digit()) {
            secret_matches(&tag(ticket, proof), &self.numeric)
        } else {
            proof.len() == 43
                && self.sid.is_empty()
                && secret_matches(&tag(ticket, proof), &self.link)
        }
    }
}

#[derive(FromRow)]
struct Account {
    uid: String,
    email: String,
    password_hash: String,
    factor: String,
    mail_access: i64,
}
impl Account {
    fn fingerprint(&self, origin: &str) -> String {
        digest(
            &json!([
                self.uid,
                self.email,
                self.password_hash,
                self.factor,
                self.mail_access,
                origin
            ])
            .to_string(),
        )
    }
}

async fn prepare(
    db: &AnyPool,
    mailer: &Mailer,
    ticket: &str,
    target: &Account,
    sid: &str,
) -> Result<String> {
    let numeric = format!("{:08}", OsRng.gen_range(0..100_000_000u32));
    let link = token();
    let login = sid.is_empty();
    let challenge = Challenge {
        numeric: tag(ticket, &numeric),
        link: if login {
            tag(ticket, &link)
        } else {
            String::new()
        },
        scope: target.fingerprint(&mailer.origin),
        sid: sid.into(),
        attempts: 0,
    };
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM auth_flow WHERE expires<=$1")
        .bind(now())
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO auth_flow(digest,kind,owner,state,expires) VALUES($1,$2,$3,$4,$5)")
        .bind(digest(ticket))
        .bind(if login { LOGIN } else { ENROL })
        .bind(&target.uid)
        .bind(serde_json::to_string(&challenge).map_err(fail)?)
        .bind(now() + 600)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let intro = if login {
        format!(
            "Accede a Filà en {}.\n\nAbre este enlace y confirma tu correo:\n{}/#acceso={ticket}.{link}\n\nO escribe este código en la pantalla donde lo pediste:",
            mailer.origin, mailer.origin
        )
    } else {
        format!(
            "Para activar el acceso por correo en {}, escribe este código en Mi cuenta:",
            mailer.origin
        )
    };
    Ok(format!(
        "{intro}\n\n{numeric}\n\nCaduca en 10 minutos y solo se puede utilizar una vez. No lo compartas con nadie. Si no lo has solicitado, ignora el mensaje."
    ))
}

async fn dispatch(
    db: &AnyPool,
    mailer: &Mailer,
    ticket: &str,
    target: &Account,
    sid: &str,
) -> Result<()> {
    let text = prepare(db, mailer, ticket, target, sid).await?;
    let title = if sid.is_empty() {
        "Tu acceso a Filà"
    } else {
        "Confirma el acceso por correo en Filà"
    };
    mailer
        .send(
            &format!("fila-access/{}", Uuid::new_v4()),
            &target.email,
            title,
            &text,
        )
        .await?;
    Ok(())
}

pub(super) async fn anonymous(db: &AnyPool, h: &HeaderMap) -> Result<()> {
    match session(db, h, true).await {
        Ok(_) => Err(invalid(
            "Cierra la sesión actual antes de entrar con otro método.",
        )),
        Err(Problem(StatusCode::UNAUTHORIZED, _)) => Ok(()),
        Err(e) => Err(e),
    }
}

async fn lookup(db: &AnyPool, mail: &str) -> Result<Option<Account>> {
    Ok(sqlx::query_as(
        "SELECT uid,email,password_hash,factor,mail_access FROM account WHERE email=$1",
    )
    .bind(mail)
    .fetch_optional(db)
    .await?)
}

async fn send_login(db: AnyPool, mailer: Mailer, ticket: String, address: String) -> Result<()> {
    let Some(target) = lookup(&db, &address).await?.filter(|a| a.mail_access == 1) else {
        return Ok(());
    };
    dispatch(&db, &mailer, &ticket, &target, "").await
}

pub(super) async fn access(
    State(db): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Access>,
) -> Result<Response> {
    require(local(&mut *db.acquire().await?).await?)?;
    if let Access::Disable { current, code } = input {
        let u = user(&db, &h).await?;
        require(u.terminal.is_empty())?;
        accounts::confirm(&db, &u, current).await?;
        limit(&db, &format!("mail-off:{}", u.uid), 6).await?;
        let mut tx = db.begin().await?;
        let factor: String = sqlx::query_scalar(
            "UPDATE account SET mail_access=0 WHERE uid=$1 AND mail_access=1 RETURNING factor",
        )
        .bind(&u.uid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(denied)?;
        accounts::factor_in(&mut tx, &vault, &u.uid, &factor, code.trim()).await?;
        purge(&mut tx, &u.uid).await?;
        sqlx::query("DELETE FROM access_session WHERE uid=$1 AND via_mail=1 AND sid<>$2")
            .bind(&u.uid)
            .bind(&u.sid)
            .execute(&mut *tx)
            .await?;
        audit(&mut tx, &u.uid, "", "Acceso por correo desactivado").await?;
        tx.commit().await?;
        return Ok(Json(json!({"ok":true})).into_response());
    }
    let mailer = Mailer::config(None).ok_or_else(denied)?;
    let (address, ticket, proof, code, actor) = match input {
        Access::Request { email: raw } => {
            anonymous(&db, &h).await?;
            let mail = email(&raw)?;
            ensure(address(&mail), "Escribe una dirección de correo válida.")?;
            limit(&db, "mail:requests", 150).await?;
            limit(&db, &format!("mail-request:{mail}"), 3).await?;
            let ticket = token();
            // Decouple the lookup and delivery from the public response.
            // Unregistered and disabled accounts get the same response shape.
            let key = ticket.clone();
            tokio::spawn(async move {
                if send_login(db, mailer, key, mail).await.is_err() {
                    eprintln!("No se ha podido confirmar un aviso de acceso por correo.");
                }
            });
            return Ok(Json(json!({"ticket":ticket})).into_response());
        }
        Access::Enrol { current } => {
            let u = user(&db, &h).await?;
            require(u.terminal.is_empty())?;
            limit(&db, &format!("mail-enrol:{}", u.uid), 3).await?;
            let target = lookup(&db, &u.email).await?.ok_or_else(denied)?;
            require(target.uid == u.uid && target.mail_access == 0)?;
            ensure(
                address(&target.email),
                "Este correo no admite el envío directo.",
            )?;
            verify(current, target.password_hash.clone()).await?;
            let ticket = token();
            dispatch(&db, &mailer, &ticket, &target, &u.sid).await?;
            return Ok(Json(json!({"ticket":ticket})).into_response());
        }
        Access::Confirm {
            email: raw,
            ticket,
            proof,
            code,
        } => {
            anonymous(&db, &h).await?;
            (email(&raw)?, ticket, proof, code, None)
        }
        Access::Activate {
            ticket,
            proof,
            code,
        } => {
            let u = user(&db, &h).await?;
            require(u.terminal.is_empty())?;
            (u.email.clone(), ticket, proof, code, Some(u))
        }
        Access::Disable { .. } => return Err(denied()),
    };
    let grant = Claim {
        address,
        ticket,
        proof,
        code,
        actor,
    };
    redeem(&db, &vault, &h, &mailer.origin, grant).await
}

struct Claim {
    address: String,
    ticket: String,
    proof: String,
    code: String,
    actor: Option<User>,
}

async fn redeem(
    db: &AnyPool,
    vault: &Vault,
    h: &HeaderMap,
    origin: &str,
    grant: Claim,
) -> Result<Response> {
    let Claim {
        address,
        ticket,
        proof,
        code,
        actor,
    } = grant;
    let login = actor.is_none();
    ensure(
        ticket.len() == 43 && proof.len() <= 64 && code.len() <= 64,
        EXPIRED,
    )?;
    let selector = digest(&ticket);
    let intent = if login { LOGIN } else { ENROL };
    let mut tx = db.begin().await?;
    // Always acquire the account row before the challenge. This serializes
    // sibling requests and credential changes on PostgreSQL as well as SQLite.
    let target: Account = sqlx::query_as(
        "UPDATE account SET mail_access=mail_access WHERE email=$1 AND mail_access=$2
         AND uid=(SELECT owner FROM auth_flow WHERE digest=$3 AND kind=$4 AND expires>$5)
         RETURNING uid,email,password_hash,factor,mail_access",
    )
    .bind(&address)
    .bind(i64::from(login))
    .bind(&selector)
    .bind(intent)
    .bind(now())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(invalid(EXPIRED))?;
    let encoded: String = sqlx::query_scalar(
        "SELECT state FROM auth_flow WHERE digest=$1 AND owner=$2 AND kind=$3 AND expires>$4",
    )
    .bind(&selector)
    .bind(&target.uid)
    .bind(intent)
    .bind(now())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(invalid(EXPIRED))?;
    let mut state: Challenge = serde_json::from_str(&encoded).map_err(fail)?;
    ensure(
        state.scope == target.fingerprint(origin) && state.attempts < 5,
        EXPIRED,
    )?;
    if let Some(u) = &actor {
        require(u.uid == target.uid && u.sid == state.sid)?;
        let live:i64=sqlx::query_scalar("SELECT COUNT(*) FROM access_session WHERE sid=$1 AND uid=$2 AND locked=0 AND terminal=''")
            .bind(&u.sid).bind(&target.uid).fetch_one(&mut *tx).await?;
        require(live == 1)?;
    } else {
        require(state.sid.is_empty())?;
    }
    let check = if !state.matches(&ticket, proof.trim()) {
        Err(invalid(EXPIRED))
    } else if !target.factor.is_empty() && code.trim().is_empty() {
        tx.commit().await?;
        return Ok(Json(json!({"factor":true})).into_response());
    } else {
        accounts::factor_in(&mut tx, vault, &target.uid, &target.factor, code.trim()).await
    };
    if let Err(e) = check {
        if e.0.is_server_error() {
            return Err(e);
        }
        state.attempts += 1;
        if state.attempts >= 5 {
            sqlx::query("DELETE FROM auth_flow WHERE digest=$1")
                .bind(&selector)
                .execute(&mut *tx)
                .await?;
            audit(
                &mut tx,
                &target.uid,
                "",
                "Acceso por correo · intentos agotados",
            )
            .await?;
        } else {
            sqlx::query("UPDATE auth_flow SET state=$1 WHERE digest=$2")
                .bind(serde_json::to_string(&state).map_err(fail)?)
                .bind(&selector)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        return Err(e);
    }
    let claimed = sqlx::query("DELETE FROM auth_flow WHERE digest=$1 AND expires>$2")
        .bind(&selector)
        .bind(now())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    ensure(claimed == 1, EXPIRED)?;
    purge(&mut tx, &target.uid).await?;
    let response = if login {
        let key = issue_in(&mut tx, h, &target.uid, "", "Acceso por correo", "mail").await?;
        with_cookie(&key, 43200, json!({"ok":true}))
    } else {
        sqlx::query("UPDATE account SET mail_access=1 WHERE uid=$1")
            .bind(&target.uid)
            .execute(&mut *tx)
            .await?;
        audit(&mut tx, &target.uid, "", "Acceso por correo activado").await?;
        Json(json!({"ok":true})).into_response()
    };
    tx.commit().await?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ADDRESS: &str = "socia@fila.example";
    async fn fixture() -> (AnyPool, Vault, Mailer) {
        let db = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        sqlx::query("INSERT INTO account(uid,email,name,password_hash,created,mail_access) VALUES('socia',$1,'Socia','-',1,1)")
            .bind(ADDRESS).execute(&db).await.unwrap();
        (
            db,
            Vault::temporary(),
            Mailer {
                origin: "https://fila.example".into(),
                key: String::new(),
                from: "acceso@fila.example".into(),
            },
        )
    }
    async fn challenge(db: &AnyPool, mailer: &Mailer) -> (String, String, String) {
        let t = token();
        let account = lookup(db, ADDRESS).await.unwrap().unwrap();
        let text = prepare(db, mailer, &t, &account, "").await.unwrap();
        let digits = text
            .lines()
            .find(|line| line.len() == 8 && line.bytes().all(|n| n.is_ascii_digit()))
            .unwrap();
        let link = text
            .lines()
            .find(|line| line.contains("/#acceso="))
            .unwrap()
            .rsplit_once('.')
            .unwrap()
            .1;
        (t, digits.into(), link.into())
    }
    fn claim(ticket: &str, proof: &str) -> Claim {
        Claim {
            address: ADDRESS.into(),
            ticket: ticket.into(),
            proof: proof.into(),
            code: String::new(),
            actor: None,
        }
    }

    #[tokio::test]
    async fn one_winner_across_both_proofs() {
        let (db, v, m) = fixture().await;
        let (t, d, l) = challenge(&db, &m).await;
        let h = HeaderMap::new();
        let (a, b) = tokio::join!(
            redeem(&db, &v, &h, &m.origin, claim(&t, &l)),
            redeem(&db, &v, &h, &m.origin, claim(&t, &d))
        );
        assert_ne!(a.is_ok(), b.is_ok());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM access_session WHERE via_mail=1")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }
    #[tokio::test]
    async fn factor_required_and_consumed_together_with_email() {
        let (db, v, m) = fixture().await;
        sqlx::query("UPDATE account SET factor='enabled'")
            .execute(&db)
            .await
            .unwrap();
        let recovery = token();
        sqlx::query("INSERT INTO recovery_code VALUES ('socia',$1)")
            .bind(digest(&recovery))
            .execute(&db)
            .await
            .unwrap();
        let (t, d, l) = challenge(&db, &m).await;
        let h = HeaderMap::new();
        let waiting = redeem(&db, &v, &h, &m.origin, claim(&t, &d)).await.unwrap();
        assert!(!waiting.headers().contains_key(header::SET_COOKIE));
        let mut grant = claim(&t, &l);
        grant.code = recovery;
        let response = redeem(&db, &v, &h, &m.origin, grant).await.unwrap();
        assert!(response.headers().contains_key(header::SET_COOKIE));
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM recovery_code")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 0);
        assert!(redeem(&db, &v, &h, &m.origin, claim(&t, &d)).await.is_err());
    }
    #[tokio::test]
    async fn rejects_expired_credentials_and_budget_exhaustion() {
        let (db, v, m) = fixture().await;
        let (t, d, l) = challenge(&db, &m).await;
        let h = HeaderMap::new();
        for _ in 0..5 {
            assert!(
                redeem(&db, &v, &h, &m.origin, claim(&t, "bad"))
                    .await
                    .is_err()
            );
        }
        for proof in [&l, &d] {
            assert!(
                redeem(&db, &v, &h, &m.origin, claim(&t, proof))
                    .await
                    .is_err()
            );
        }
        let (t, d, _) = challenge(&db, &m).await;
        sqlx::query("UPDATE auth_flow SET expires=0")
            .execute(&db)
            .await
            .unwrap();
        assert!(redeem(&db, &v, &h, &m.origin, claim(&t, &d)).await.is_err());
        let (t, _, l) = challenge(&db, &m).await;
        sqlx::query("UPDATE account SET password_hash='rotated'")
            .execute(&db)
            .await
            .unwrap();
        assert!(redeem(&db, &v, &h, &m.origin, claim(&t, &l)).await.is_err());
    }
}
