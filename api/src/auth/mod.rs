use crate::{Output, Problem};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Extension, Json, Router,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, aead::Aead};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AnyConnection, AnyPool, FromRow};
use std::path::Path as FilePath;
use time::OffsetDateTime;
use tokio::sync::Semaphore;
use totp_rs::{Algorithm, Secret, TOTP};
use uuid::Uuid;

mod accounts;
pub mod billing;
pub mod club;
pub mod devices;
pub mod finance;
mod identity;
pub mod inventory;
mod keys;
pub mod languages;
mod mail;
pub mod messages;
pub mod offline;
pub mod ops;
pub mod platform;
pub mod pos;
pub mod privacy;
pub mod shifts;
mod showcase;
pub mod team;
pub mod visitors;
pub mod wallet;
pub type Result<T> = std::result::Result<T, Problem>;
pub(crate) async fn local(c: &mut AnyConnection) -> Result<bool> {
    Ok(
        sqlx::query_scalar::<_, String>("SELECT mode FROM workspace_mode WHERE singleton=1")
            .fetch_one(c)
            .await?
            == "local",
    )
}
pub fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}
pub fn denied() -> Problem {
    Problem(
        StatusCode::FORBIDDEN,
        "No tienes permiso para esta operación.",
    )
}
pub fn out() -> Problem {
    Problem(
        StatusCode::UNAUTHORIZED,
        "La sesión no está activa. Vuelve a entrar.",
    )
}
fn invalid(message: &'static str) -> Problem {
    Problem(StatusCode::UNPROCESSABLE_ENTITY, message)
}
fn bad_login() -> Problem {
    invalid("No se ha podido validar el acceso. Comprueba los datos e inténtalo de nuevo.")
}
fn fail<T>(_: T) -> Problem {
    Problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "No se ha podido procesar el acceso.",
    )
}
pub(crate) fn digest(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}
fn token() -> String {
    let mut b = [0; 32];
    OsRng.fill_bytes(&mut b);
    B64.encode(b)
}
fn email(v: &str) -> Result<String> {
    let v = v.trim().to_ascii_lowercase();
    if v.len() > 240
        || v.contains(':')
        || v.contains(char::is_whitespace)
        || !v
            .split_once('@')
            .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'))
    {
        return Err(invalid("Escribe un correo válido."));
    }
    Ok(v)
}
fn name(v: &str) -> Result<String> {
    if !(2..=90).contains(&v.trim().chars().count()) {
        return Err(invalid("Escribe un nombre de entre 2 y 90 caracteres."));
    }
    Ok(v.trim().to_owned())
}
pub fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(denied()) }
}
pub fn routes() -> Router<AnyPool> {
    Router::new()
        .route(
            "/api/platform",
            get(platform::dashboard).post(platform::change),
        )
        .route("/api/platform/wallet", post(platform::wallet_access))
        .route("/api/platform/backup", post(platform::backup::operate))
        .route("/api/platform/support/{org}", post(platform::support))
        .route("/api/sync/{org}", post(platform::acknowledge))
        .route("/api/auth/status", get(accounts::status))
        .route(
            "/api/showcase/{org}",
            get(showcase::list).post(showcase::switch),
        )
        .route("/api/auth/start", post(accounts::start))
        .route("/api/auth/register", post(accounts::register))
        .route("/api/auth/login", post(accounts::login))
        .route("/api/auth/mail", post(mail::access))
        .route("/api/auth/identity", post(identity::access))
        .route("/api/invitations/{org}/send", post(mail::invitation))
        .route("/api/auth/logout", post(accounts::logout))
        .route(
            "/api/auth/account",
            get(accounts::account).post(accounts::change),
        )
        .route("/api/auth/pin", post(accounts::unlock))
        .route("/api/auth/key", post(keys::passkey))
        .route("/api/menu/{org}", post(team::menu))
        .route("/api/team/{org}", get(team::list).post(team::change))
        .route("/api/organizations", post(team::create))
        .route("/api/invitations", post(team::accept))
        .route("/api/apply/preview", post(club::preview))
        .route("/api/apply", post(club::apply))
        .route("/api/check/{org}", post(team::check))
        .layer(axum::extract::DefaultBodyLimit::max(32 * 1024))
}
pub async fn guard(req: Request, next: Next) -> Response {
    let runtime = req.extensions().get::<platform::Runtime>().cloned();
    let h = req.headers();
    if req.method() != "GET" && req.method() != "HEAD" {
        let source = h.get("origin").and_then(|v| v.to_str().ok());
        let allowed = if let Ok(public) = std::env::var("FILA_PUBLIC_ORIGIN") {
            (public.starts_with("https://") && source == Some(public.as_str()))
                || (req.uri().path() == "/api/relay"
                    && source.is_none()
                    && !h.contains_key("origin"))
        } else {
            source.is_some_and(|s| {
                s.starts_with("https://") && std::env::var("FILA_LAN_ORIGIN").is_ok_and(|v| s == v)
            }) || matches!(
                source,
                None | Some("http://127.0.0.1:3275" | "http://localhost:3275")
            )
        };
        if !h.get("x-fila-client").is_some_and(|v| v == "web")
            || !allowed
            || h.get("sec-fetch-site").is_some_and(|v| v == "cross-site")
        {
            return denied().into_response();
        }
    }
    let mut r = next.run(req).await;
    if let Some(runtime) = runtime {
        runtime.record(r.status())
    }
    r.headers_mut().insert(
        "x-fila-origin",
        header::HeaderValue::from_static("KSI-FILA-C62D-47E3"),
    );
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    r
}

#[derive(Clone)]
pub struct Vault([u8; 32]);
impl Vault {
    pub fn temporary() -> Self {
        let mut k = [0; 32];
        OsRng.fill_bytes(&mut k);
        Self(k)
    }
    pub fn local(path: &FilePath) -> std::io::Result<Self> {
        use std::{fs, io::Write};
        if !path.exists() {
            let new = Self::temporary();
            let mut opts = fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(path)?;
            f.write_all(&new.0)?;
            f.sync_all()?;
        }
        let bytes = fs::read(path)?;
        Ok(Self(bytes.try_into().map_err(|_| {
            std::io::Error::other("Clave local de Filà no válida")
        })?))
    }
    fn seal(&self, s: &[u8]) -> Result<String> {
        let mut iv = [0; 12];
        OsRng.fill_bytes(&mut iv);
        let cipher = ChaCha20Poly1305::new((&self.0).into());
        let ciphertext = cipher.encrypt(Nonce::from_slice(&iv), s).map_err(fail)?;
        Ok(B64.encode([iv.as_slice(), ciphertext.as_slice()].concat()))
    }
    fn open(&self, encoded: &str) -> Result<Vec<u8>> {
        let raw = B64.decode(encoded).map_err(fail)?;
        if raw.len() < 28 {
            return Err(fail(()));
        }
        ChaCha20Poly1305::new((&self.0).into())
            .decrypt(Nonce::from_slice(&raw[..12]), &raw[12..])
            .map_err(fail)
    }
}
static PASSWORD_SLOTS: Semaphore = Semaphore::const_new(3);
async fn hash(value: String) -> Result<String> {
    let permit = PASSWORD_SLOTS.acquire().await.map_err(fail)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        Argon2::default()
            .hash_password(value.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|h| h.to_string())
            .map_err(fail)
    })
    .await
    .map_err(fail)?
}
async fn new_password(s: String) -> Result<String> {
    if s.chars().count() < 12 || s.len() > 256 {
        return Err(invalid(
            "Utiliza al menos 12 caracteres y un máximo de 256 bytes.",
        ));
    }
    hash(s).await
}
async fn verify(value: String, encoded: String) -> Result<()> {
    if value.len() > 256 {
        return Err(bad_login());
    }
    let permit = PASSWORD_SLOTS.acquire().await.map_err(fail)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let h = PasswordHash::new(&encoded).map_err(|_| bad_login())?;
        Argon2::default()
            .verify_password(value.as_bytes(), &h)
            .map_err(|_| bad_login())
    })
    .await
    .map_err(fail)?
}
pub(crate) async fn limit(db: &AnyPool, tag: &str, max: i64) -> Result<()> {
    let t = now();
    let tries:i64=sqlx::query_scalar("INSERT INTO auth_limit (tag,first_try,attempts) VALUES ($1,$2,1) ON CONFLICT(tag) DO UPDATE SET attempts=CASE WHEN auth_limit.first_try<$3 THEN 1 ELSE auth_limit.attempts+1 END, first_try=CASE WHEN auth_limit.first_try<$3 THEN $2 ELSE auth_limit.first_try END RETURNING attempts").bind(digest(tag)).bind(t).bind(t-300).fetch_one(db).await?;
    if tries > max {
        return Err(Problem(
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiados intentos. Espera cinco minutos.",
        ));
    }
    Ok(())
}
async fn clear(db: &AnyPool, tag: &str) -> Result<()> {
    sqlx::query("DELETE FROM auth_limit WHERE tag=$1")
        .bind(digest(tag))
        .execute(db)
        .await?;
    Ok(())
}
async fn begin(db: &AnyPool, kind: &str, owner: &str, state: &str) -> Result<String> {
    let key = token();
    sqlx::query("DELETE FROM auth_flow WHERE expires<=$1")
        .bind(now())
        .execute(db)
        .await?;
    sqlx::query("INSERT INTO auth_flow VALUES ($1,$2,$3,$4,$5)")
        .bind(digest(&key))
        .bind(kind)
        .bind(owner)
        .bind(state)
        .bind(now() + 600)
        .execute(db)
        .await?;
    Ok(key)
}
async fn consume(db: &AnyPool, kind: &str, key: &str) -> Result<(String, String)> {
    sqlx::query_as(
        "DELETE FROM auth_flow WHERE digest=$1 AND kind=$2 AND expires>$3 RETURNING owner,state",
    )
    .bind(digest(key))
    .bind(kind)
    .bind(now())
    .fetch_optional(db)
    .await?
    .ok_or(invalid("La solicitud ha caducado o ya se utilizó."))
}
pub async fn audit(db: &mut AnyConnection, uid: &str, org: &str, action: &str) -> Result<()> {
    sqlx::query("INSERT INTO access_event VALUES ($1,$2,$3,$4)")
        .bind(uid)
        .bind(org)
        .bind(action)
        .bind(now())
        .execute(db)
        .await?;
    Ok(())
}
fn cookie(h: &HeaderMap) -> String {
    h.get(header::COOKIE)
        .and_then(|s| s.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find_map(|s| s.trim().strip_prefix("fila_session="))
        })
        .map(digest)
        .unwrap_or_default()
}
#[derive(FromRow, Clone)]
pub struct User {
    pub uid: String,
    pub name: String,
    pub email: String,
    pub root: i64,
    pub sid: String,
    pub terminal: String,
    pub locked: i64,
    pub preview_org: String,
    pub preview_role: String,
    pub preview_member: i64,
}
async fn session(db: &AnyPool, h: &HeaderMap, allow_locked: bool) -> Result<User> {
    let t = now();
    let user=sqlx::query_as::<_,User>("SELECT a.uid,a.name,a.email,CASE WHEN v.sid IS NULL THEN coalesce(a.root,0) ELSE 0 END AS root,
        s.sid,s.terminal,s.locked,COALESCE(v.org,'') AS preview_org,COALESCE(v.role,'') AS preview_role,COALESCE(v.member,0) AS preview_member
        FROM access_session s JOIN account a ON a.uid=s.uid LEFT JOIN demo_view v ON v.sid=s.sid AND s.terminal='' AND EXISTS(
          SELECT 1 FROM membership m JOIN org_policy p ON p.org=m.org JOIN club b ON b.org=m.org
          JOIN workspace_mode w ON w.singleton=1 AND w.mode='demo'
          WHERE m.uid=s.uid AND m.org=v.org AND b.active=v.yr AND p.sample=1 AND p.paused=0 AND (','||m.roles||',') LIKE '%,admin,%')
        WHERE s.digest=$1 AND s.seen>$2 AND s.created>$3").bind(cookie(h)).bind(t-1800).bind(t-43200).fetch_optional(db).await?.ok_or_else(out)?;
    if user.locked != 0 && !allow_locked {
        return Err(out());
    }
    if !allow_locked {
        sqlx::query("UPDATE access_session SET seen=$1 WHERE sid=$2")
            .bind(t)
            .bind(&user.sid)
            .execute(db)
            .await?;
    }
    Ok(user)
}
pub async fn user(db: &AnyPool, h: &HeaderMap) -> Result<User> {
    session(db, h, false).await
}
fn with_cookie(value: &str, age: u32, body: Value) -> Response {
    (
        [(
            header::SET_COOKIE,
            format!(
                "fila_session={value}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{}",
                if std::env::var_os("FILA_PUBLIC_ORIGIN").is_some() {
                    "; Secure"
                } else {
                    ""
                }
            ),
        )],
        Json(body),
    )
        .into_response()
}
async fn issue(
    db: &AnyPool,
    h: &HeaderMap,
    uid: &str,
    terminal: &str,
    method: &str,
    body: Value,
) -> Result<Response> {
    let mut tx = db.begin().await?;
    let key = issue_in(&mut tx, h, uid, terminal, method, "").await?;
    tx.commit().await?;
    Ok(with_cookie(&key, 43200, body))
}
async fn issue_in(
    tx: &mut AnyConnection,
    h: &HeaderMap,
    uid: &str,
    terminal: &str,
    method: &str,
    source: &str,
) -> Result<String> {
    let key = token();
    let device = h
        .get("user-agent")
        .and_then(|s| s.to_str().ok())
        .unwrap_or("Cliente local")
        .chars()
        .take(185)
        .collect::<String>();
    sqlx::query("DELETE FROM access_session WHERE digest=$1 OR seen<=$2 OR created<=$3")
        .bind(cookie(h))
        .bind(now() - 1800)
        .bind(now() - 43200)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO access_session(digest,sid,uid,device,created,seen,terminal,via_mail,identity_provider) VALUES ($1,$2,$3,$4,$5,$5,$6,$7,$8)").bind(digest(&key)).bind(Uuid::new_v4().to_string()).bind(uid).bind(device).bind(now()).bind(terminal).bind(i64::from(source=="mail")).bind(if source=="mail"{""}else{source}).execute(&mut *tx).await?;
    audit(tx, uid, terminal, method).await?;
    Ok(key)
}
