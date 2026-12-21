//! The server operator provisions the merchant. A club admin can activate or
//! retire it, but cannot supply a gateway URL, signing key or account via HTTP.
use super::*;
use std::io::Read;

pub(super) const REDSYS: &str = "redsys-live";
pub(super) const STRIPE: &str = "stripe-live";
const UNAVAILABLE: &str =
    "El comercio de cuotas no está disponible. Revisa la configuración privada del servidor.";
const LIMIT: u64 = 8192;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Provision {
    org: String,
    config: Config,
}

fn private(metadata: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o077 == 0
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        false
    }
}

fn read(org: &str) -> Option<Config> {
    let dir = std::path::PathBuf::from(std::env::var_os("FILA_TPV_CUOTAS_DIR")?);
    if !dir.is_absolute()
        || org.is_empty()
        || org.len() > 100
        || !org
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_'))
    {
        return None;
    }
    let folder = dir.symlink_metadata().ok()?;
    if !folder.is_dir() || !private(&folder) {
        return None;
    }
    let path = dir.join(format!("{org}.json"));
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > LIMIT || !private(&meta) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !private(&meta) {
        return None;
    }
    let mut raw = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut raw).ok()?;
    if raw.len() as u64 > LIMIT {
        return None;
    }
    let p: Provision = serde_json::from_slice(&raw).ok()?;
    let c = p.config;
    if p.org != org
        || !c.live()
        || c.validate().is_err()
        || std::env::var("FILA_PUBLIC_ORIGIN").ok().as_deref() != Some(c.origin.as_str())
    {
        return None;
    }
    Some(c)
}

async fn provision(org: &str) -> Option<Config> {
    let org = org.to_owned();
    tokio::task::spawn_blocking(move || read(&org))
        .await
        .ok()
        .flatten()
}

pub(super) async fn require_current(org: &str, c: &Config) -> Result<()> {
    if c.live() {
        ensure(provision(org).await.as_ref() == Some(c), UNAVAILABLE)?;
    }
    Ok(())
}

pub(crate) async fn active(c: &mut AnyConnection, org: &str) -> Result<bool> {
    let Some(config) = provision(org).await else {
        return Ok(false);
    };
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payment_terminal WHERE org=$1 AND id=$2 AND adapter=$3 AND enabled=1",
    )
    .bind(org)
    .bind(config.endpoint)
    .bind(config.adapter)
    .fetch_one(c)
    .await?;
    Ok(n == 1)
}

pub(super) async fn preview(org: &str) -> Value {
    let Some(c) = provision(org).await else {
        return Value::Null;
    };
    json!({"id":c.endpoint,"adapter":c.adapter,"bizum":c.bizum,"topups":c.topups,"orders":c.orders,"entries":c.entries,"sepa":c.sepa,"origin":c.origin,"fuc":c.fuc,"terminal":c.terminal})
}

impl Ledger<'_> {
    pub(in crate::auth::billing) async fn live_terminal(
        &mut self,
        vault: &Vault,
        version: &str,
        enable: bool,
    ) -> Result<String> {
        require(local(self.c).await?)?;
        // Never carry a previous approval across disconnects or changes of merchant.
        sqlx::query("DELETE FROM sepa_access WHERE org=$1")
            .bind(self.org)
            .execute(&mut *self.c)
            .await?;
        sqlx::query("DELETE FROM entry_access WHERE org=$1")
            .bind(self.org)
            .execute(&mut *self.c)
            .await?;
        sqlx::query("DELETE FROM sale_access WHERE org=$1")
            .bind(self.org)
            .execute(&mut *self.c)
            .await?;
        sqlx::query("DELETE FROM topup_access WHERE org=$1")
            .bind(self.org)
            .execute(&mut *self.c)
            .await?;
        if enable {
            let config = provision(self.org)
                .await
                .ok_or_else(|| invalid(UNAVAILABLE))?;
            ensure(config.endpoint == version, CHANGED)?;
            let previous: Option<(String, String)> =
                sqlx::query_as("SELECT org,settings FROM payment_terminal WHERE id=$1")
                    .bind(version)
                    .fetch_optional(&mut *self.c)
                    .await?;
            if let Some((org, raw)) = previous {
                ensure(
                    org == self.org && Config::open(vault, &raw)? == config,
                    "Al cambiar de comercio o de clave asigna un identificador nuevo.",
                )?;
                sqlx::query("UPDATE payment_terminal SET enabled=0 WHERE org=$1 AND enabled=1")
                    .bind(self.org)
                    .execute(&mut *self.c)
                    .await?;
                sqlx::query("UPDATE payment_terminal SET enabled=1 WHERE org=$1 AND id=$2")
                    .bind(self.org)
                    .bind(version)
                    .execute(&mut *self.c)
                    .await?;
                Ok(format!(
                    "Reactivación de TPV real de cuotas · {} · {version}",
                    config.adapter
                ))
            } else {
                self.configure_terminal(vault, Some(config)).await
            }
        } else {
            let methods: String =
                sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
                    .bind(self.org)
                    .bind(self.yr)
                    .fetch_one(&mut *self.c)
                    .await?;
            let allowed: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM org_policy WHERE org=$1 AND disabled NOT LIKE '%debit%'",
            )
            .bind(self.org)
            .fetch_one(&mut *self.c)
            .await?;
            ensure(
                methods
                    .split(',')
                    .any(|m| m == "Efectivo" || (m == "Domiciliación" && allowed == 1)),
                "Activa otro método de cuota antes de desconectar el TPV.",
            )?;
            let n=sqlx::query("UPDATE payment_terminal SET enabled=0 WHERE org=$1 AND id=$2 AND enabled=1 AND adapter IN ('redsys-live','stripe-live')")
                .bind(self.org).bind(version).execute(&mut *self.c).await?.rows_affected();
            ensure(n == 1, CHANGED)?;
            Ok(format!("TPV real de cuotas desactivado · {version}"))
        }
    }
}
