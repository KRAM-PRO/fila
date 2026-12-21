//! Confirm one named declaration in an existing personal session. This uses
//! WebAuthn for user verification, not as a portable document signature.
use super::*;
use webauthn_rs::prelude::{Passkey, PasskeyAuthentication};

const INVALID: &str = "La autorización ha cambiado o ha caducado. Vuelve a revisar la declaración.";
const FAILED: &str = "No se pudo confirmar con la llave. Vuelve a revisar la declaración.";
const TTL: i64 = 180;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    ticket: String,
    credential: Value,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    binding: String,
    state: PasskeyAuthentication,
    keys: Vec<(String, String)>,
}

// The user reviews exactly this snapshot. Neither the text nor the child's
// name is accepted from a client at confirmation time.
pub(super) async fn statement(
    c: &mut AnyConnection,
    org: &str,
    f: &Field,
    name: &str,
    subject: i64,
    dependants: &[(i64, String)],
) -> Result<Value> {
    let (year, label): (i64, String) = sqlx::query_as(
        "SELECT b.active,o.label FROM club b JOIN demo_org o ON b.org=o.org WHERE b.org=$1",
    )
    .bind(org)
    .fetch_one(c)
    .await?;
    let child = dependants
        .iter()
        .find(|(id, _)| *id == subject)
        .map(|(_, n)| n);
    require((f.kind == "guardian" && child.is_some()) || (f.kind == "consent" && subject == 0))?;
    Ok(json!({
        "org":org,"organization":label,"season":year,"field_id":f.id,"field":f.label,
        "kind":f.kind,"declaration":f.declaration,"subject":subject,"child":child,
        "name":name,"days":f.days,"audience":f.audience,"accepted":true,
        "method": if f.require_key==1 {"passkey"} else {"name"}
    }))
}

pub(super) struct Context<'a> {
    pub org: &'a str,
    pub user: &'a User,
    pub member: i64,
    pub field: &'a str,
    pub subject: i64,
    pub statement: &'a Value,
}
impl Context<'_> {
    async fn binding(&self, c: &mut AnyConnection, ticket: &str) -> Result<String> {
        let old: Option<String> = sqlx::query_scalar(
            "SELECT id FROM privacy_record WHERE org=$1 AND uid=$2 AND field_id=$3 AND subject=$4",
        )
        .bind(self.org)
        .bind(&self.user.uid)
        .bind(self.field)
        .bind(self.subject)
        .fetch_optional(c)
        .await?;
        Ok(digest(
            &serde_json::to_string(&(
                "privacy-v1",
                self.org,
                &self.user.uid,
                &self.user.sid,
                self.member,
                self.field,
                self.subject,
                self.statement,
                old,
                ticket,
            ))
            .map_err(fail)?,
        ))
    }

    pub(super) async fn prepare(&self, c: &mut AnyConnection, vault: &Vault) -> Result<Value> {
        let entries: Vec<(String, String)> =
            sqlx::query_as("SELECT id,value FROM passkey WHERE uid=$1 ORDER BY id")
                .bind(&self.user.uid)
                .fetch_all(&mut *c)
                .await?;
        ensure(
            !entries.is_empty(),
            "Añade una llave de acceso en Mi cuenta para firmar esta declaración.",
        )?;
        let keys = entries
            .iter()
            .map(|(_, s)| serde_json::from_str::<Passkey>(s).map_err(fail))
            .collect::<Result<Vec<_>>>()?;
        let (options, state) = keys::relying_party()?
            .start_passkey_authentication(&keys)
            .map_err(fail)?;
        let ticket = token();
        let pending = Pending {
            binding: self.binding(c, &ticket).await?,
            keys: entries
                .into_iter()
                .map(|(id, stored)| (id, digest(&stored)))
                .collect(),
            state,
        };
        let sealed = vault.seal(&serde_json::to_vec(&pending).map_err(fail)?)?;
        let expires = now() + TTL;
        sqlx::query(
            "INSERT INTO privacy_approval(org,uid,sid,field_id,ticket_hash,sealed,expires)
            VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(org,uid,sid,field_id) DO UPDATE SET
            ticket_hash=excluded.ticket_hash,sealed=excluded.sealed,expires=excluded.expires",
        )
        .bind(self.org)
        .bind(&self.user.uid)
        .bind(&self.user.sid)
        .bind(self.field)
        .bind(digest(&ticket))
        .bind(sealed)
        .bind(expires)
        .execute(c)
        .await?;
        Ok(json!({"options":options,"ticket":ticket,"statement":self.statement,"expires":expires}))
    }

    pub(super) async fn confirm(
        &self,
        c: &mut AnyConnection,
        vault: &Vault,
        proof: Proof,
    ) -> Result<()> {
        ensure(
            proof.ticket.len() == 43 && proof.credential.to_string().len() <= 32768,
            INVALID,
        )?;
        let sealed: String = sqlx::query_scalar(
            "DELETE FROM privacy_approval WHERE org=$1 AND uid=$2 AND sid=$3 AND field_id=$4
             AND ticket_hash=$5 AND expires>$6 RETURNING sealed",
        )
        .bind(self.org)
        .bind(&self.user.uid)
        .bind(&self.user.sid)
        .bind(self.field)
        .bind(digest(&proof.ticket))
        .bind(now())
        .fetch_optional(&mut *c)
        .await?
        .ok_or(invalid(INVALID))?;
        let pending: Pending = serde_json::from_slice(&vault.open(&sealed)?).map_err(fail)?;
        ensure(
            pending.binding == self.binding(c, &proof.ticket).await?,
            INVALID,
        )?;
        let result = keys::relying_party()?
            .finish_passkey_authentication(
                &serde_json::from_value(proof.credential).map_err(|_| invalid(FAILED))?,
                &pending.state,
            )
            .map_err(|_| invalid(FAILED))?;
        ensure(result.user_verified(), FAILED)?;
        let id = B64.encode(result.cred_id());
        let stored: String = sqlx::query_scalar("SELECT value FROM passkey WHERE uid=$1 AND id=$2")
            .bind(&self.user.uid)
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
            .bind(&self.user.uid)
            .bind(&id)
            .bind(&stored)
            .execute(c)
            .await?;
        ensure(write.rows_affected() == 1, INVALID)
    }
}
