//! User verification for a single action. Callers store only the encrypted
//! state, limit its lifetime and bind it to a ticket, user, session and payload.
use super::*;
use crate::write::ensure;
use webauthn_rs::prelude::PasskeyAuthentication;
const INVALID: &str = "La autorización ha cambiado o ha caducado. Vuelve a revisar los datos.";
const FAILED: &str = "No se pudo confirmar con la llave. Vuelve a revisar los datos.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    pub ticket: String,
    pub credential: Value,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    binding: String,
    state: PasskeyAuthentication,
    keys: Vec<(String, String)>,
}

pub(crate) async fn start(
    c: &mut AnyConnection,
    vault: &Vault,
    uid: &str,
    binding: String,
) -> Result<(Value, String)> {
    let entries: Vec<(String, String)> =
        sqlx::query_as("SELECT id,value FROM passkey WHERE uid=$1 ORDER BY id")
            .bind(uid)
            .fetch_all(&mut *c)
            .await?;
    ensure(
        !entries.is_empty(),
        "Añade una llave de acceso en Mi cuenta para continuar.",
    )?;
    let keys = entries
        .iter()
        .map(|(_, s)| serde_json::from_str::<Passkey>(s).map_err(fail))
        .collect::<Result<Vec<_>>>()?;
    let (options, state) = keys::relying_party()?
        .start_passkey_authentication(&keys)
        .map_err(fail)?;

    let pending = Pending {
        binding,
        keys: entries
            .into_iter()
            .map(|(id, stored)| (id, digest(&stored)))
            .collect(),
        state,
    };
    let sealed = vault.seal(&serde_json::to_vec(&pending).map_err(fail)?)?;
    Ok((serde_json::to_value(options).map_err(fail)?, sealed))
}
pub(crate) async fn finish(
    c: &mut AnyConnection,
    vault: &Vault,
    uid: &str,
    binding: String,
    sealed: &str,
    credential: Value,
) -> Result<()> {
    let pending: Pending = serde_json::from_slice(&vault.open(sealed)?).map_err(fail)?;
    ensure(pending.binding == binding, INVALID)?;
    let result = keys::relying_party()?
        .finish_passkey_authentication(
            &serde_json::from_value(credential).map_err(|_| invalid(FAILED))?,
            &pending.state,
        )
        .map_err(|_| invalid(FAILED))?;
    ensure(result.user_verified(), FAILED)?;
    let id = B64.encode(result.cred_id());
    let stored: String = sqlx::query_scalar("SELECT value FROM passkey WHERE uid=$1 AND id=$2")
        .bind(uid)
        .bind(&id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or(invalid(INVALID))?;
    // A removed, replaced or concurrently updated key invalidates this prompt.
    ensure(
        pending.keys.contains(&(id.clone(), digest(&stored))),
        INVALID,
    )?;
    let mut pass: Passkey = serde_json::from_str(&stored).map_err(fail)?;
    pass.update_credential(&result);
    let write = sqlx::query("UPDATE passkey SET value=$1 WHERE uid=$2 AND id=$3 AND value=$4")
        .bind(serde_json::to_string(&pass).map_err(fail)?)
        .bind(uid)
        .bind(&id)
        .bind(&stored)
        .execute(c)
        .await?;
    ensure(write.rows_affected() == 1, INVALID)
}
