//! Confirm one named declaration in an existing personal session. This uses
//! WebAuthn for user verification, not as a portable document signature.
use super::*;

const INVALID: &str = "La autorización ha cambiado o ha caducado. Vuelve a revisar la declaración.";
const TTL: i64 = 180;

pub(crate) use keys::confirmation::Proof;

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
        let ticket = token();
        let binding = self.binding(c, &ticket).await?;
        let (options, sealed) =
            keys::confirmation::start(c, vault, &self.user.uid, binding).await?;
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
        let binding = self.binding(c, &proof.ticket).await?;
        keys::confirmation::finish(c, vault, &self.user.uid, binding, &sealed, proof.credential)
            .await
    }
}
