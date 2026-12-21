use super::*;
pub(super) mod confirmation;
use webauthn_rs::prelude::{Passkey, Url, WebauthnBuilder};
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Key {
    Enrol {
        password: String,
    },
    Save {
        ticket: String,
        credential: Value,
    },
    Start {
        email: String,
    },
    Finish {
        ticket: String,
        credential: Value,
        #[serde(default)]
        code: String,
    },
}
async fn load(db: &AnyPool, uid: &str) -> Result<Vec<Passkey>> {
    sqlx::query_scalar::<_, String>("SELECT value FROM passkey WHERE uid=$1")
        .bind(uid)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|s| serde_json::from_str(&s).map_err(fail))
        .collect()
}
pub(super) fn relying_party() -> Result<webauthn_rs::prelude::Webauthn> {
    let public =
        std::env::var("FILA_PUBLIC_ORIGIN").unwrap_or_else(|_| "http://localhost:3275".into());
    let origin = Url::parse(&public).map_err(fail)?;
    require(
        origin.origin().ascii_serialization() == public
            && (origin.scheme() == "https" || public == "http://localhost:3275"),
    )?;
    let auth = WebauthnBuilder::new(origin.host_str().ok_or_else(denied)?, &origin)
        .map_err(fail)?
        .rp_name("Filà")
        .build()
        .map_err(fail)?;
    Ok(auth)
}
pub(super) async fn passkey(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Key>,
) -> Result<Response> {
    let auth = relying_party()?;
    match input {
        Key::Enrol { password } => {
            let u = user(&db, &h).await?;
            require(u.terminal.is_empty() && u.preview_role.is_empty())?;
            accounts::confirm(&db, &u, password).await?;
            let excluded = load(&db, &u.uid)
                .await?
                .into_iter()
                .map(|p| p.cred_id().clone())
                .collect();
            let (options, state) = auth
                .start_passkey_registration(
                    Uuid::parse_str(&u.uid).map_err(fail)?,
                    &u.email,
                    &u.name,
                    Some(excluded),
                )
                .map_err(fail)?;
            let ticket = begin(
                &db,
                "create-key",
                &u.sid,
                &serde_json::to_string(&state).map_err(fail)?,
            )
            .await?;
            Ok(Json(json!({"options":options,"ticket":ticket})).into_response())
        }
        Key::Save { ticket, credential } => {
            let u = user(&db, &h).await?;
            require(u.terminal.is_empty() && u.preview_role.is_empty())?;
            let (sid, state) = consume(&db, "create-key", &ticket).await?;
            require(sid == u.sid)?;
            let pass = auth
                .finish_passkey_registration(
                    &serde_json::from_value(credential).map_err(|_| bad_login())?,
                    &serde_json::from_str(&state).map_err(fail)?,
                )
                .map_err(|_| bad_login())?;
            sqlx::query("INSERT INTO passkey VALUES ($1,$2,$3,$4)")
                .bind(B64.encode(pass.cred_id()))
                .bind(&u.uid)
                .bind(serde_json::to_string(&pass).map_err(fail)?)
                .bind(now())
                .execute(&db)
                .await?;
            audit(
                &mut *db.acquire().await?,
                &u.uid,
                "",
                "Llave de acceso registrada",
            )
            .await?;
            Ok(Json(json!({"ok":true})).into_response())
        }
        Key::Start { email: mail } => {
            let mail = email(&mail)?;
            limit(&db, &format!("key:{mail}"), 10).await?;
            let (uid, secret): (String, String) =
                sqlx::query_as("SELECT uid,factor FROM account WHERE email=$1")
                    .bind(&mail)
                    .fetch_optional(&db)
                    .await?
                    .ok_or_else(bad_login)?;
            let (options, state) = auth
                .start_passkey_authentication(&load(&db, &uid).await?)
                .map_err(|_| bad_login())?;
            let ticket = begin(
                &db,
                "use-key",
                &uid,
                &serde_json::to_string(&state).map_err(fail)?,
            )
            .await?;
            Ok(
                Json(json!({"options":options,"ticket":ticket,"factor":!secret.is_empty()}))
                    .into_response(),
            )
        }
        Key::Finish {
            ticket,
            credential,
            code,
        } => {
            let (uid, state) = consume(&db, "use-key", &ticket).await?;
            let result = auth
                .finish_passkey_authentication(
                    &serde_json::from_value(credential).map_err(|_| bad_login())?,
                    &serde_json::from_str(&state).map_err(fail)?,
                )
                .map_err(|_| bad_login())?;
            let id = B64.encode(result.cred_id());
            let (stored,factor):(String,String)=sqlx::query_as("SELECT p.value,a.factor FROM passkey p JOIN account a ON a.uid=p.uid WHERE p.uid=$1 AND p.id=$2").bind(&uid).bind(&id).fetch_optional(&db).await?.ok_or_else(bad_login)?;
            accounts::factor(&db, &k, &uid, &factor, &code).await?;
            let mut pass: Passkey = serde_json::from_str(&stored).map_err(fail)?;
            pass.update_credential(&result);
            let written =
                sqlx::query("UPDATE passkey SET value=$1 WHERE id=$2 AND uid=$3 AND value=$4")
                    .bind(serde_json::to_string(&pass).map_err(fail)?)
                    .bind(id)
                    .bind(&uid)
                    .bind(stored)
                    .execute(&db)
                    .await?;
            require(written.rows_affected() == 1)?;
            issue(&db, &h, &uid, "", "Acceso con llave", json!({"ok":true})).await
        }
    }
}
