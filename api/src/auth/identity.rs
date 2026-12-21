//! Explicit account links. No account is created or selected by the email
//! address returned by the identity provider.
use super::*;
use crate::write::ensure;
use jsonwebtoken::{Algorithm as Alg, DecodingKey, EncodingKey, Header, Validation};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Provider {
    Google,
    Apple,
}
impl Provider {
    fn id(self) -> &'static str {
        match self {
            Self::Apple => "apple",
            Self::Google => "google",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Apple => "Apple",
            Self::Google => "Google",
        }
    }
    fn endpoint(self) -> &'static str {
        match self {
            Self::Apple => "https://appleid.apple.com/auth/authorize",
            Self::Google => "https://accounts.google.com/o/oauth2/v2/auth",
        }
    }
    fn exchange(self) -> &'static str {
        match self {
            Self::Apple => "https://appleid.apple.com/auth/token",
            Self::Google => "https://oauth2.googleapis.com/token",
        }
    }
    fn keys(self) -> &'static str {
        match self {
            Self::Apple => "https://appleid.apple.com/auth/keys",
            Self::Google => "https://www.googleapis.com/oauth2/v3/certs",
        }
    }
    fn issuers(self) -> &'static [&'static str] {
        match self {
            Self::Apple => &["https://appleid.apple.com"],
            Self::Google => &["https://accounts.google.com", "accounts.google.com"],
        }
    }
}

struct Config {
    provider: Provider,
    client: String,
    redirect: String,
}
fn setting(suffix: &str) -> Option<String> {
    std::env::var(format!("FILA_SIGNIN_{suffix}"))
        .ok()
        .filter(|s| !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control))
}
fn identifier(raw: &str) -> bool {
    raw.len() <= 255
        && !raw.is_empty()
        && raw
            .bytes()
            .all(|n| n.is_ascii_alphanumeric() || b"-_.".contains(&n))
}
fn key_path() -> Option<std::path::PathBuf> {
    let p = std::path::PathBuf::from(setting("APPLE_KEY_FILE")?);
    let meta = std::fs::symlink_metadata(&p).ok()?;
    if !p.is_absolute() || !meta.is_file() || meta.len() > 4096 || meta.len() == 0 {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o037 != 0 {
            return None;
        }
    }
    Some(p)
}
fn unavailable() -> Problem {
    invalid("No se pudo completar el acceso externo. Vuelve a empezar o utiliza tu contraseña.")
}
impl Config {
    fn get(provider: Provider) -> Option<Self> {
        let origin = std::env::var("FILA_PUBLIC_ORIGIN").ok()?;
        let url = url::Url::parse(&origin).ok()?;
        if url.scheme() != "https"
            || url.domain().is_none()
            || url.origin().ascii_serialization() != origin
        {
            return None;
        }
        let client = match provider {
            Provider::Google => {
                setting("GOOGLE_SECRET")?;
                let client = setting("GOOGLE_CLIENT")?;
                client.strip_suffix(".apps.googleusercontent.com")?;
                client
            }
            Provider::Apple => {
                key_path()?;
                for name in ["APPLE_TEAM", "APPLE_KEY_ID"] {
                    let value = setting(name)?;
                    if value.len() != 10 || !value.bytes().all(|c| c.is_ascii_alphanumeric()) {
                        return None;
                    }
                }
                setting("APPLE_CLIENT")?
            }
        };
        identifier(&client).then(|| Self {
            provider,
            client,
            redirect: format!("{origin}/acceso/{}", provider.id()),
        })
    }
    fn secret(&self) -> Result<String> {
        if self.provider == Provider::Google {
            return setting("GOOGLE_SECRET").ok_or_else(unavailable);
        }
        let mut header = Header::new(Alg::ES256);
        header.kid = Some(setting("APPLE_KEY_ID").ok_or_else(unavailable)?);
        let team = setting("APPLE_TEAM").ok_or_else(unavailable)?;
        let key = std::fs::read(key_path().ok_or_else(unavailable)?).map_err(|_| unavailable())?;
        let signing = EncodingKey::from_ec_pem(&key).map_err(|_| unavailable())?;
        let stamp = now();
        jsonwebtoken::encode(&header,&json!({"iss":team,"sub":self.client,"aud":"https://appleid.apple.com","iat":stamp,"exp":stamp+300}),&signing).map_err(|_|unavailable())
    }
    fn authorization(&self, state: &str, flow: &Flow) -> Result<String> {
        let mut u = url::Url::parse(self.provider.endpoint()).map_err(fail)?;
        u.query_pairs_mut()
            .append_pair("client_id", &self.client)
            .append_pair("redirect_uri", &self.redirect)
            .append_pair("response_type", "code")
            .append_pair("state", state)
            .append_pair("nonce", &flow.nonce);
        match self.provider {
            Provider::Google => {
                u.query_pairs_mut()
                    .append_pair("scope", "openid")
                    .append_pair("code_challenge", &digest(&flow.verifier))
                    .append_pair("code_challenge_method", "S256")
                    .append_pair("prompt", "select_account");
            }
            // Apple allows query responses when no profile scopes are requested.
            Provider::Apple => {
                u.query_pairs_mut().append_pair("response_mode", "query");
            }
        }
        Ok(u.to_string())
    }
}

pub(super) fn providers(production: bool) -> Vec<&'static str> {
    [Provider::Google, Provider::Apple]
        .into_iter()
        .filter(|p| production && Config::get(*p).is_some())
        .map(Provider::id)
        .collect()
}

#[derive(Deserialize)]
struct Identity {
    sub: String,
    aud: String,
    nonce: String,
    iat: i64,
    exp: i64,
    azp: Option<String>,
}
#[derive(Deserialize)]
struct PublicKey {
    kid: String,
    kty: String,
    #[serde(rename = "use")]
    purpose: Option<String>,
    alg: Option<String>,
    n: Option<String>,
    e: Option<String>,
}
#[derive(Deserialize)]
struct KeySet {
    keys: Vec<PublicKey>,
}
#[derive(Deserialize)]
struct Tokens {
    id_token: String,
}

async fn json_body<T: serde::de::DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T> {
    let mut response = request.send().await.map_err(|_| unavailable())?;
    if !response.status().is_success() {
        return Err(unavailable());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
        if bytes.len() + chunk.len() > 128 * 1024 {
            return Err(unavailable());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| unavailable())
}

fn subject(cfg: &Config, flow: &Flow, token: &str, keys: KeySet) -> Result<String> {
    let header = jsonwebtoken::decode_header(token).map_err(|_| unavailable())?;
    if header.alg != Alg::RS256
        || header.crit.is_some()
        || header.jku.is_some()
        || header.jwk.is_some()
        || header.x5u.is_some()
    {
        return Err(unavailable());
    }
    let kid = header
        .kid
        .filter(|id| identifier(id))
        .ok_or_else(unavailable)?;
    let jwk = keys
        .keys
        .into_iter()
        .find(|k| {
            k.kid == kid
                && k.kty == "RSA"
                && k.alg.as_deref().is_none_or(|a| a == "RS256")
                && k.purpose.as_deref().is_none_or(|s| s == "sig")
        })
        .ok_or_else(unavailable)?;
    let public = DecodingKey::from_rsa_components(
        &jwk.n.ok_or_else(unavailable)?,
        &jwk.e.ok_or_else(unavailable)?,
    )
    .map_err(|_| unavailable())?;
    let mut rules = Validation::new(Alg::RS256);
    rules.leeway = 0;
    rules.validate_nbf = true;
    rules.set_required_spec_claims(&["sub", "aud", "iss", "exp"]);
    rules.set_audience(&[&cfg.client]);
    rules.set_issuer(cfg.provider.issuers());
    let c = jsonwebtoken::decode::<Identity>(token, &public, &rules)
        .map_err(|_| unavailable())?
        .claims;
    let stamp = now();
    if c.aud != cfg.client
        || c.azp.is_some_and(|v| v != cfg.client)
        || c.nonce != flow.nonce
        || c.iat < flow.created - 60
        || c.iat > stamp + 60
        || c.exp <= stamp
        || c.exp <= c.iat
        || c.sub.is_empty()
        || c.sub.len() > 255
        || c.sub.chars().any(char::is_control)
    {
        return Err(unavailable());
    }
    Ok(digest(
        &json!([cfg.provider, cfg.client, c.sub]).to_string(),
    ))
}

async fn exchange(cfg: &Config, flow: &Flow, code: &str) -> Result<String> {
    ensure(
        !code.is_empty() && code.len() <= 4096 && !code.chars().any(char::is_control),
        "Código de proveedor no válido.",
    )?;
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| unavailable())?;
    let secret = cfg.secret()?;
    let mut fields = vec![
        ("client_id", cfg.client.as_str()),
        ("client_secret", secret.as_str()),
        ("code", code),
        ("grant_type", "authorization_code"),
        ("redirect_uri", cfg.redirect.as_str()),
    ];
    if cfg.provider == Provider::Google {
        fields.push(("code_verifier", flow.verifier.as_str()));
    }
    let tokens: Tokens = json_body(client.post(cfg.provider.exchange()).form(&fields)).await?;
    // Only the provider's fixed public key URL is used. Do not retain tokens.
    let keys: KeySet = json_body(client.get(cfg.provider.keys())).await?;
    subject(cfg, flow, &tokens.id_token, keys)
}

#[derive(Serialize, Deserialize)]
struct Flow {
    provider: Provider,
    client: String,
    redirect: String,
    browser: String,
    nonce: String,
    verifier: String,
    sid: String,
    created: i64,
    password: String,
}

#[derive(Serialize, Deserialize)]
struct Approved {
    provider: Provider,
    client: String,
    redirect: String,
    subject: String,
    binding: String,
    sid: String,
    snapshot: String,
    created: i64,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Start {
        provider: Provider,
        link: bool,
        #[serde(default)]
        current: String,
    },
    Return {
        provider: Provider,
        state: String,
        browser: String,
        code: String,
    },
    Complete {
        ticket: String,
        #[serde(default)]
        code: String,
    },
    Remove {
        provider: Provider,
        current: String,
        #[serde(default)]
        code: String,
    },
}
const FLOW: &str = "provider_flow";
const CONFIRM: &str = "provider_confirm";

fn seal<T: Serialize>(v: &Vault, body: &T) -> Result<String> {
    v.seal(&serde_json::to_vec(body).map_err(fail)?)
}
fn open<T: serde::de::DeserializeOwned>(v: &Vault, body: &str) -> Result<T> {
    serde_json::from_slice(&v.open(body)?).map_err(fail)
}
fn snapshot(password: &str, factor: &str) -> String {
    digest(&json!([password, factor]).to_string())
}
async fn context(db: &AnyPool, h: &HeaderMap, uid: &str, sid: &str) -> Result<()> {
    if sid.is_empty() {
        return mail::anonymous(db, h).await;
    }
    let u = user(db, h).await?;
    require(u.terminal.is_empty() && u.uid == uid && u.sid == sid)
}
async fn start(
    db: &AnyPool,
    h: &HeaderMap,
    k: &Vault,
    provider: Provider,
    link: bool,
    current: String,
) -> Result<Response> {
    let cfg = Config::get(provider).ok_or_else(unavailable)?;
    let (uid, sid, password) = if link {
        let u = user(db, h).await?;
        require(u.terminal.is_empty())?;
        let (p, f): (String, String) =
            sqlx::query_as("SELECT password_hash,factor FROM account WHERE uid=$1")
                .bind(&u.uid)
                .fetch_one(db)
                .await?;
        accounts::confirm(db, &u, current).await?;
        (u.uid, u.sid, snapshot(&p, &f))
    } else {
        mail::anonymous(db, h).await?;
        limit(db, "identity-start", 300).await?;
        (String::new(), String::new(), String::new())
    };
    let browser = token();
    let flow = Flow {
        provider,
        client: cfg.client.clone(),
        redirect: cfg.redirect.clone(),
        browser: digest(&browser),
        nonce: token(),
        verifier: token(),
        sid,
        created: now(),
        password,
    };
    let state = begin(db, FLOW, &uid, &seal(k, &flow)?).await?;
    let url = cfg.authorization(&state, &flow)?;
    Ok(Json(json!({"url":url,"browser":browser,"state":state})).into_response())
}
async fn exchange_code(
    db: &AnyPool,
    h: &HeaderMap,
    k: &Vault,
    provider: Provider,
    state: String,
    browser: String,
    code: String,
) -> Result<Response> {
    ensure(
        state.len() == 43 && browser.len() == 43,
        "Autorización incompleta. Vuelve a empezar.",
    )?;
    let (owner, data) = consume(db, FLOW, &state).await?;
    let flow: Flow = open(k, &data)?;
    let cfg = Config::get(provider).ok_or_else(unavailable)?;
    require(
        flow.provider == provider
            && flow.client == cfg.client
            && flow.redirect == cfg.redirect
            && flow.browser == digest(&browser),
    )?;
    context(db, h, &owner, &flow.sid).await?;
    let subject = exchange(&cfg, &flow, &code).await?;
    let linking = !flow.sid.is_empty();
    let existing: Option<(String, String)> =
        sqlx::query_as("SELECT uid,id FROM linked_identity WHERE provider=$1 AND subject=$2")
            .bind(provider.id())
            .bind(&subject)
            .fetch_optional(db)
            .await?;
    let (uid, binding) = if linking {
        ensure(
            existing.is_none(),
            "Esta identidad ya está vinculada. Revisa Mi cuenta.",
        )?;
        (owner, Uuid::new_v4().to_string())
    } else {
        existing.ok_or(invalid("Esta identidad aún no está vinculada. Entra por otro método y vincúlala desde Mi cuenta."))?
    };
    let (password, factor): (String, String) =
        sqlx::query_as("SELECT password_hash,factor FROM account WHERE uid=$1")
            .bind(&uid)
            .fetch_one(db)
            .await?;
    let snapshot = snapshot(&password, &factor);
    if linking {
        require(snapshot == flow.password)?;
    }
    let approval = Approved {
        provider,
        client: cfg.client,
        redirect: cfg.redirect,
        subject,
        binding,
        sid: flow.sid,
        snapshot,
        created: now(),
    };
    let ticket = begin(db, CONFIRM, &uid, &seal(k, &approval)?).await?;
    Ok(Json(json!({"ticket":ticket,"link":linking,"factor":!factor.is_empty()})).into_response())
}

async fn complete(
    db: &AnyPool,
    h: &HeaderMap,
    k: &Vault,
    ticket: String,
    code: String,
) -> Result<Response> {
    let (uid, data) = consume(db, CONFIRM, &ticket).await?;
    let a: Approved = open(k, &data)?;
    let cfg = Config::get(a.provider).ok_or_else(unavailable)?;
    require(
        a.client == cfg.client
            && a.redirect == cfg.redirect
            && (0..300).contains(&(now() - a.created)),
    )?;
    context(db, h, &uid, &a.sid).await?;
    if !code.is_empty() {
        limit(db, &format!("provider-factor:{uid}"), 8).await?;
    }
    let mut tx = db.begin().await?;
    let (p, f): (String, String) = sqlx::query_as(
        "UPDATE account SET mail_access=mail_access WHERE uid=$1 RETURNING password_hash,factor",
    )
    .bind(&uid)
    .fetch_one(&mut *tx)
    .await?;
    require(a.snapshot == snapshot(&p, &f))?;
    accounts::factor_in(&mut tx, k, &uid, &f, code.trim()).await?;
    let provider = a.provider.id();
    let response = if a.sid.is_empty() {
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM linked_identity WHERE id=$1 AND uid=$2 AND provider=$3 AND subject=$4")
            .bind(&a.binding).bind(&uid).bind(provider).bind(&a.subject).fetch_one(&mut *tx).await?;
        require(n == 1)?;
        let key = issue_in(
            &mut tx,
            h,
            &uid,
            "",
            &format!("Acceso con {}", a.provider.label()),
            provider,
        )
        .await?;
        with_cookie(&key, 43200, json!({"ok":true}))
    } else {
        let active:i64=sqlx::query_scalar("SELECT COUNT(*) FROM access_session WHERE uid=$1 AND sid=$2 AND locked=0 AND terminal=''")
            .bind(&uid).bind(&a.sid).fetch_one(&mut *tx).await?;
        require(active == 1)?;
        let n=sqlx::query("INSERT INTO linked_identity(uid,provider,subject,id,created) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
            .bind(&uid).bind(provider).bind(&a.subject).bind(&a.binding).bind(now()).execute(&mut *tx).await?.rows_affected();
        ensure(n == 1, "Ya existe una vinculación para este proveedor.")?;
        audit(
            &mut tx,
            &uid,
            "",
            &format!("Identidad de {} vinculada", a.provider.label()),
        )
        .await?;
        Json(json!({"ok":true})).into_response()
    };
    tx.commit().await?;
    Ok(response)
}
async fn remove(
    db: &AnyPool,
    h: &HeaderMap,
    k: &Vault,
    provider: Provider,
    current: String,
    code: String,
) -> Result<Response> {
    let u = user(db, h).await?;
    require(u.terminal.is_empty())?;
    accounts::confirm(db, &u, current).await?;
    limit(db, &format!("unlink:{}", u.uid), 6).await?;
    let mut tx = db.begin().await?;
    let factor: String = sqlx::query_scalar(
        "UPDATE account SET mail_access=mail_access WHERE uid=$1 RETURNING factor",
    )
    .bind(&u.uid)
    .fetch_one(&mut *tx)
    .await?;
    accounts::factor_in(&mut tx, k, &u.uid, &factor, code.trim()).await?;
    let n = sqlx::query("DELETE FROM linked_identity WHERE uid=$1 AND provider=$2")
        .bind(&u.uid)
        .bind(provider.id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    ensure(n == 1, "La identidad ya estaba desvinculada.")?;
    sqlx::query("DELETE FROM access_session WHERE uid=$1 AND sid<>$2 AND identity_provider=$3")
        .bind(&u.uid)
        .bind(&u.sid)
        .bind(provider.id())
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM auth_flow WHERE owner=$1 AND kind IN ('provider_confirm','provider_flow')",
    )
    .bind(&u.uid)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &u.uid,
        "",
        &format!("Identidad de {} desvinculada", provider.label()),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})).into_response())
}
pub(super) async fn access(
    State(db): State<AnyPool>,
    Extension(k): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Action>,
) -> Result<Response> {
    require(local(&mut *db.acquire().await?).await?)?;
    match input {
        Action::Start {
            provider,
            link,
            current,
        } => start(&db, &h, &k, provider, link, current).await,
        Action::Return {
            provider,
            state,
            browser,
            code,
        } => exchange_code(&db, &h, &k, provider, state, browser, code).await,
        Action::Complete { ticket, code } => complete(&db, &h, &k, ticket, code).await,
        Action::Remove {
            provider,
            current,
            code,
        } => remove(&db, &h, &k, provider, current, code).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(provider: Provider) -> (Config, Flow) {
        let cfg = Config {
            provider,
            client: "test.example".into(),
            redirect: format!("https://example.org/acceso/{}", provider.id()),
        };
        let flow = Flow {
            provider,
            client: cfg.client.clone(),
            redirect: cfg.redirect.clone(),
            browser: token(),
            nonce: token(),
            verifier: token(),
            sid: String::new(),
            created: now(),
            password: String::new(),
        };
        (cfg, flow)
    }
    #[test]
    fn authorization_uses_exact_callback_and_only_requested_scopes() {
        for p in [Provider::Apple, Provider::Google] {
            let (cfg, flow) = fixture(p);
            let state = token();
            let url = url::Url::parse(&cfg.authorization(&state, &flow).unwrap()).unwrap();
            let values: std::collections::BTreeMap<_, _> = url.query_pairs().collect();
            assert_eq!(values["state"], state);
            assert_eq!(values["nonce"], flow.nonce);
            assert_eq!(values["redirect_uri"], cfg.redirect);
            assert!(!url.as_str().contains(&flow.browser));
            if p == Provider::Google {
                assert_eq!(values["scope"], "openid");
                assert_eq!(values["code_challenge"], digest(&flow.verifier));
                assert!(!url.as_str().contains(&flow.verifier));
            } else {
                assert_eq!(values["response_mode"], "query");
                assert!(!values.contains_key("scope"));
            }
        }
    }
    #[test]
    fn verified_subject_is_bound_to_client_issuer_and_login_request() {
        let (cfg, flow) = fixture(Provider::Google);
        let rsa = openssl::rsa::Rsa::generate(2048).unwrap();
        let signing = EncodingKey::from_rsa_pem(&rsa.private_key_to_pem().unwrap()).unwrap();
        let keys = || KeySet {
            keys: vec![PublicKey {
                kid: "example".into(),
                kty: "RSA".into(),
                purpose: Some("sig".into()),
                alg: Some("RS256".into()),
                n: Some(B64.encode(rsa.n().to_vec())),
                e: Some(B64.encode(rsa.e().to_vec())),
            }],
        };
        let mut header = Header::new(Alg::RS256);
        header.kid = Some("example".into());
        let claims = json!({"aud":cfg.client,"iss":cfg.provider.issuers()[0],"sub":"synthetic-user","iat":now(),"exp":now()+3600,"nonce":flow.nonce});
        let signed = |body: &Value| jsonwebtoken::encode(&header, body, &signing).unwrap();
        assert!(subject(&cfg, &flow, &signed(&claims), keys()).is_ok());
        for name in ["aud", "iss", "nonce", "azp"] {
            let mut other = claims.clone();
            other[name] = json!("other");
            assert!(subject(&cfg, &flow, &signed(&other), keys()).is_err());
        }
    }
}
