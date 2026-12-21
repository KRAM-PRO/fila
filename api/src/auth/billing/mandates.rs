//! Document exchange for recurrent Core mandates. A verified delivery does
//! not validate a signature. Only manual review activates a debit mandate.
use super::*;
use base64::engine::general_purpose::STANDARD;
use keys::confirmation::{self, Proof};

const STALE: &str = "La solicitud ya no está disponible. Actualiza la pantalla.";
const OWNER: &str = "Se necesita un titular adulto activo con una cuenta de socio vinculada.";

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Request {
        household: i64,
        account: String,
        reference: String,
        pdf: String,
    },
    Download {
        reference: String,
        signed: bool,
    },
    Deliver {
        reference: String,
        holder: String,
        iban: String,
        signed: String,
        pdf: String,
        accepted: bool,
        proof: Option<Proof>,
    },
    Activate {
        reference: String,
        iban: String,
        fingerprint: String,
        reviewed: bool,
    },
    Close {
        reference: String,
    },
}

#[derive(FromRow)]
struct Request {
    reference: String,
    household: i64,
    owner_uid: String,
    account: String,
    status: String,
    yr: i64,
    original_hash: String,
    document_hash: String,
    details: String,
}

// A member may never inherit someone else's signed file when a seat changes.
async fn owner(l: &mut Ledger<'_>, h: i64) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT m.uid FROM membership m JOIN roster r ON r.org=m.org AND r.id=m.member_id
      WHERE m.org=$1 AND r.yr=$2 AND r.id=$3 AND r.enabled=1 AND r.id=r.household AND r.minor=0
      AND (','||m.roles||',' LIKE '%,socio,%' OR ','||m.roles||',' LIKE '%,admin,%')",
    )
    .bind(l.org)
    .bind(l.yr)
    .bind(h)
    .fetch_optional(&mut *l.c)
    .await?)
}

#[derive(FromRow, Serialize)]
struct Summary {
    reference: String,
    household: i64,
    status: String,
    yr: i64,
    mine: i64,
    account: String,
    signed: String,
    ending: String,
    created: i64,
    delivered: i64,
    reviewed: i64,
}

pub(super) async fn overview(l: &mut Ledger<'_>, r: &team::Rights, uid: &str) -> Result<Value> {
    if (!r.admin && r.member == 0) || club::active(l.c, l.org).await? != l.yr {
        return Ok(Value::Null);
    }
    let mine = if r.member > 0 && owner(l, r.member).await?.as_deref() == Some(uid) {
        r.member
    } else {
        0
    };
    if !r.admin && mine == 0 {
        return Ok(Value::Null);
    }
    let eligible: Vec<i64> = if r.admin {
        sqlx::query_scalar("SELECT r.id FROM roster r JOIN membership m ON r.org=m.org AND r.id=m.member_id
          WHERE r.org=$1 AND r.yr=$2 AND r.id=r.household AND r.enabled=1 AND r.minor=0
          AND (','||m.roles||',' LIKE '%,socio,%' OR ','||m.roles||',' LIKE '%,admin,%')
          AND NOT EXISTS(SELECT 1 FROM mandate_request q WHERE q.org=r.org AND q.household=r.id AND q.status IN ('requested','submitted'))
          ORDER BY r.id")
        .bind(l.org).bind(l.yr).fetch_all(&mut *l.c).await?
    } else {
        vec![]
    };
    let entries:Vec<Summary>=sqlx::query_as(
        "SELECT q.reference,q.household,q.yr,q.created,q.delivered,q.reviewed,q.signed,q.ending,
         CASE WHEN m.revoked=1 THEN 'revoked' ELSE q.status END AS status,
         CAST(CASE WHEN q.owner_uid=$2 AND q.household=$3 THEN 1 ELSE 0 END AS BIGINT) AS mine,
         CASE WHEN $4=1 THEN q.account ELSE '' END AS account
         FROM mandate_request q LEFT JOIN mandate m ON m.org=q.org AND m.reference=q.reference
         WHERE q.org=$1 AND q.status<>'closed' AND ($4=1 OR (q.owner_uid=$2 AND q.household=$3))
         ORDER BY CASE q.status WHEN 'submitted' THEN 0 WHEN 'requested' THEN 1 ELSE 2 END,q.created DESC,q.reference")
        .bind(l.org).bind(uid).bind(mine).bind(i64::from(r.admin)).fetch_all(&mut *l.c).await?;
    Ok(json!({"eligible":eligible,"entries":entries}))
}

pub(super) async fn available(l: &mut Ledger<'_>, h: i64, reference: &str) -> Result<()> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mandate_request WHERE org=$1 AND
        (reference=$2 OR (household=$3 AND status IN ('requested','submitted')))",
    )
    .bind(l.org)
    .bind(reference)
    .bind(h)
    .fetch_one(&mut *l.c)
    .await?;
    ensure(
        count == 0,
        "Referencia reservada o solicitud pendiente de esta familia. Revisa los mandatos.",
    )
}

// Close pending exchanges on season rollover or unlinking. The approved
// recurrent mandates keep their separate, explicit revocation lifecycle.
pub(crate) async fn retire(c: &mut AnyConnection, org: &str, uid: &str) -> Result<()> {
    close(c, org, uid, "", "automatic").await?;
    Ok(())
}
async fn close(
    c: &mut AnyConnection,
    org: &str,
    owner: &str,
    reference: &str,
    by: &str,
) -> Result<u64> {
    let affected=sqlx::query("UPDATE mandate_request SET status='closed',original='',original_hash='',document='',
        details='',document_hash='',ending='',signed='',reviewed=$4,reviewer=$5
        WHERE org=$1 AND ($2='' OR owner_uid=$2) AND ($3='' OR reference=$3) AND status IN ('requested','submitted')")
        .bind(org).bind(owner).bind(reference).bind(now()).bind(by).execute(&mut *c).await?.rows_affected();
    if affected > 0 {
        sqlx::query(
            "DELETE FROM mandate_challenge WHERE org=$1 AND reference IN
            (SELECT reference FROM mandate_request WHERE org=$1 AND status='closed')",
        )
        .bind(org)
        .execute(c)
        .await?;
    }
    Ok(affected)
}
fn document(pdf: &str) -> Result<(Vec<u8>, String)> {
    ensure(pdf.len() <= 700_000, "El archivo supera 512 KiB.")?;
    let bytes = STANDARD
        .decode(pdf)
        .map_err(|_| invalid("Adjunta un PDF."))?;
    ensure(
        bytes.len() <= 524288
            && bytes.starts_with(b"%PDF-")
            && bytes.trim_ascii_end().ends_with(b"%%EOF"),
        "Adjunta un PDF de hasta 512 KiB.",
    )?;
    let fingerprint = format!("{:x}", Sha256::digest(&bytes));
    Ok((bytes, fingerprint))
}

impl Request {
    async fn get(l: &mut Ledger<'_>, reference: &str) -> Result<Self> {
        sqlx::query_as("SELECT reference,household,owner_uid,account,status,yr,original_hash,document_hash,details
          FROM mandate_request WHERE org=$1 AND reference=$2 AND status<>'closed'")
          .bind(l.org).bind(reference).fetch_optional(&mut *l.c).await?.ok_or_else(denied)
    }
    async fn mine(&self, l: &mut Ledger<'_>, uid: &str) -> Result<bool> {
        Ok(self.owner_uid == uid && owner(l, self.household).await?.as_deref() == Some(uid))
    }
    fn details(&self, vault: &Vault) -> Result<Mandate> {
        let m: Mandate = serde_json::from_slice(&vault.open(&self.details)?).map_err(fail)?;
        require(
            m.household == self.household
                && m.reference == self.reference
                && m.evidence == format!("PDF SHA-256 {}", self.document_hash),
        )?;
        Ok(m)
    }
    async fn download(&self, l: &mut Ledger<'_>, vault: &Vault, signed: bool) -> Result<Value> {
        let query = if signed {
            ensure(
                matches!(self.status.as_str(), "submitted" | "active"),
                STALE,
            )?;
            "SELECT document FROM mandate_request WHERE org=$1 AND reference=$2"
        } else {
            "SELECT original FROM mandate_request WHERE org=$1 AND reference=$2"
        };
        let raw: String = sqlx::query_scalar(query)
            .bind(l.org)
            .bind(&self.reference)
            .fetch_one(&mut *l.c)
            .await?;
        let file = vault.open(&raw)?;
        let hash = if signed {
            &self.document_hash
        } else {
            &self.original_hash
        };
        require(format!("{:x}", Sha256::digest(&file)) == *hash)?;
        let holder = if signed {
            self.details(vault)?.holder
        } else {
            String::new()
        };
        Ok(json!({"pdf":STANDARD.encode(file),"fingerprint":hash,"holder":holder}))
    }
}

pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((org, yr)): Path<(String, i64)>,
    Json(input): Json<ops::Command<Action>>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    if matches!(&input.change, Action::Deliver { .. }) {
        limit(&pool, &format!("mandate-key:{}", u.uid), 24).await?;
    }
    let mut tx = pool.begin().await?;
    let read = matches!(
        &input.change,
        Action::Download { .. } | Action::Deliver { proof: None, .. }
    );
    let r = if read {
        sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
            .bind(&org)
            .execute(&mut *tx)
            .await?;
        ensure(
            club::active(&mut tx, &org).await? == yr,
            "Selecciona la temporada activa.",
        )?;
        team::scope(&mut tx, &u, &org).await?
    } else {
        ops::lock(&mut tx, &org, yr, &u, input.revision).await?
    };
    require(sqlx::query("UPDATE access_session SET seen=seen WHERE sid=$1 AND uid=$2 AND locked=0 AND terminal=''
        AND NOT EXISTS(SELECT 1 FROM demo_view v WHERE v.sid=$1)")
        .bind(&u.sid).bind(&u.uid).execute(&mut *tx).await?.rows_affected()==1)?;
    let mut l = Ledger {
        c: &mut tx,
        org: &org,
        yr,
    };
    let mut result = json!({"ok":true});
    let msg = match input.change {
        Action::Request {
            household,
            account,
            reference,
            pdf,
        } => {
            require(r.admin && r.debit)?;
            let reference = mandate_reference(&reference)?;
            let uid = owner(&mut l, household).await?.ok_or(invalid(OWNER))?;
            available(&mut l, household, &reference).await?;
            let (bytes, hash) = document(&pdf)?;
            let n = sqlx::query(
                "INSERT INTO mandate_request(org,reference,yr,household,owner_uid,account,
                creator,created,status,original,original_hash)
                SELECT $1,$2,$3,$4,$5,$6,$7,$8,'requested',$9,$10
                WHERE EXISTS(SELECT 1 FROM bank_account WHERE org=$1 AND id=$6)
                AND NOT EXISTS(SELECT 1 FROM mandate WHERE org=$1 AND reference=$2)
                ON CONFLICT DO NOTHING",
            )
            .bind(&org)
            .bind(&reference)
            .bind(yr)
            .bind(household)
            .bind(uid)
            .bind(account)
            .bind(&u.uid)
            .bind(now())
            .bind(vault.seal(&bytes)?)
            .bind(hash)
            .execute(&mut *l.c)
            .await?
            .rows_affected();
            ensure(
                n == 1,
                "Revisa la cuenta de cobro y utiliza una referencia nueva.",
            )?;
            format!("Mandato solicitado · #{household}")
        }
        Action::Download { reference, signed } => {
            let q = Request::get(&mut l, &reference).await?;
            require(r.admin || q.mine(&mut l, &u.uid).await?)?;
            result = q.download(&mut l, &vault, signed).await?;
            let kind = if signed { "firmado" } else { "modelo" };
            format!("Descarga de mandato · {kind} · #{}", q.household)
        }
        Action::Close { reference } => {
            let q = Request::get(&mut l, &reference).await?;
            require(r.admin || q.mine(&mut l, &u.uid).await?)?;
            ensure(
                !reference.is_empty()
                    && q.yr == yr
                    && close(l.c, &org, "", &reference, &u.uid).await? == 1,
                STALE,
            )?;
            format!("Solicitud de mandato cerrada · #{}", q.household)
        }
        Action::Deliver {
            reference,
            holder,
            iban,
            signed,
            pdf,
            accepted,
            proof,
        } => {
            let q = Request::get(&mut l, &reference).await?;
            require(r.debit && q.mine(&mut l, &u.uid).await?)?;
            ensure(q.yr == yr && q.status == "requested", STALE)?;
            ensure(
                accepted && date(&signed)? <= today(),
                "Confirma la entrega y revisa la fecha de firma.",
            )?;
            valid_holder(&holder)?;
            let (bytes, hash) = document(&pdf)?;
            ensure(
                hash != q.original_hash,
                "El archivo coincide con el modelo inicial. Adjunta el PDF firmado.",
            )?;
            let m = Mandate {
                household: q.household,
                holder: holder.trim().into(),
                iban: account(&iban, false)?,
                reference: reference.clone(),
                signed,
                evidence: format!("PDF SHA-256 {hash}"),
            };
            let ticket = proof
                .as_ref()
                .map(|p| p.ticket.clone())
                .unwrap_or_else(token);
            let binding = digest(&ops::encode(&(
                "mandate-delivery-v1",
                &org,
                yr,
                &u.uid,
                &u.sid,
                &q.account,
                &q.original_hash,
                &m,
                accepted,
                &ticket,
            ))?);
            if let Some(proof) = proof {
                ensure(
                    ticket.len() == 43 && proof.credential.to_string().len() <= 32768,
                    STALE,
                )?;
                let sealed:String=sqlx::query_scalar("DELETE FROM mandate_challenge
                    WHERE org=$1 AND reference=$2 AND uid=$3 AND sid=$4 AND ticket_hash=$5 AND expires>$6 RETURNING sealed")
                    .bind(&org).bind(&reference).bind(&u.uid).bind(&u.sid).bind(digest(&ticket)).bind(now())
                    .fetch_optional(&mut *l.c).await?.ok_or(invalid(STALE))?;
                confirmation::finish(l.c, &vault, &u.uid, binding, &sealed, proof.credential)
                    .await?;
                let details = vault.seal(&serde_json::to_vec(&m).map_err(fail)?)?;
                let n=sqlx::query("UPDATE mandate_request SET status='submitted',delivered=$3,
                    document=$4,document_hash=$5,details=$6,ending=$7,signed=$8 WHERE org=$1 AND reference=$2 AND status='requested'")
                    .bind(&org).bind(&reference).bind(now()).bind(vault.seal(&bytes)?).bind(hash)
                    .bind(details).bind(&m.iban[m.iban.len()-4..]).bind(m.signed).execute(&mut *l.c).await?.rows_affected();
                ensure(n == 1, STALE)?;
                sqlx::query("DELETE FROM mandate_challenge WHERE org=$1 AND reference=$2")
                    .bind(&org)
                    .bind(reference)
                    .execute(&mut *l.c)
                    .await?;
                format!("Mandato entregado con llave de acceso · #{}", q.household)
            } else {
                let (options, sealed) = confirmation::start(l.c, &vault, &u.uid, binding).await?;
                sqlx::query("INSERT INTO mandate_challenge(org,reference,uid,sid,ticket_hash,sealed,expires)
                    VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(org,reference,uid,sid) DO UPDATE SET
                    ticket_hash=excluded.ticket_hash,sealed=excluded.sealed,expires=excluded.expires")
                    .bind(&org).bind(&reference).bind(&u.uid).bind(&u.sid).bind(digest(&ticket)).bind(sealed)
                    .bind(now()+180).execute(&mut *l.c).await?;
                tx.commit().await?;
                return Ok(Json(json!({"options":options,"ticket":ticket})));
            }
        }
        Action::Activate {
            reference,
            iban,
            fingerprint,
            reviewed,
        } => {
            require(r.admin && r.debit)?;
            let q = Request::get(&mut l, &reference).await?;
            ensure(
                q.status == "submitted" && q.yr == yr && fingerprint == q.document_hash && reviewed,
                "Descarga y revisa el documento firmado antes de activar el mandato.",
            )?;
            ensure(q.mine(&mut l, &q.owner_uid).await?, OWNER)?;
            let m = q.details(&vault)?;
            ensure(
                account(&iban, false)? == m.iban,
                "El IBAN no coincide con el entregado por el titular.",
            )?;
            check_batch(l.c, &org, q.household).await?;
            l.mandate(&vault, m).await?;
            let n = sqlx::query(
                "UPDATE mandate_request SET status='active',reviewer=$3,reviewed=$4
                  WHERE org=$1 AND reference=$2 AND status='submitted'",
            )
            .bind(&org)
            .bind(reference)
            .bind(&u.uid)
            .bind(now())
            .execute(&mut *l.c)
            .await?
            .rows_affected();
            ensure(n == 1, STALE)?;
            format!("Mandato revisado y activado · #{}", q.household)
        }
    };
    audit(&mut tx, &u.uid, &org, &msg).await?;
    tx.commit().await?;
    Ok(Json(result))
}
