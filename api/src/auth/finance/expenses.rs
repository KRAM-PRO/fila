//! Expense claims and signed cash movements share the journal transaction.
//! Approval creates a liability. Only an explicit payment settles it.
use super::*;
use base64::engine::general_purpose::STANDARD;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    mime: String,
    base64: String,
}
impl Proof {
    fn seal(self, vault: &Vault) -> Result<(String, String)> {
        let bytes = STANDARD
            .decode(self.base64)
            .map_err(|_| invalid("Justificante no válido."))?;
        ensure(
            bytes.len() <= 1_400_000
                && match self.mime.as_str() {
                    "application/pdf" => bytes.starts_with(b"%PDF-"),
                    "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                    "image/jpeg" => bytes.starts_with(&[255, 216, 255]),
                    _ => false,
                },
            "Adjunta un PDF, PNG o JPEG de hasta 1,4 MB.",
        )?;
        Ok((self.mime, vault.seal(&bytes)?))
    }
}
impl Plan {
    fn payable_account(&mut self) -> Result<String> {
        if self.payable.is_empty() {
            // The club may already have its own 410 account in its chart.
            let key = std::iter::once("410".to_string())
                .chain((1..=9999999).map(|i| format!("410{i}")))
                .find(|key| !self.accounts.contains_key(key))
                .ok_or(invalid("Falta una cuenta de reembolsos pendientes."))?;
            self.accounts
                .insert(key.clone(), "Reembolsos por pagar".into());
            self.payable = key;
        }
        Ok(self.payable.clone())
    }
}
#[derive(FromRow)]
struct Claim {
    id: String,
    actor: String,
    label: String,
    status: String,
    submitted: i64,
    reviewer: String,
    reviewed: i64,
    decision: String,
    withdrawn: i64,
    reversed: String,
    legacy: i64,
    cents: i64,
    paid: i64,
    credit: String,
    mime: String,
}
impl Claim {
    fn state(&self) -> &'static str {
        if self.withdrawn == 1 {
            "withdrawn"
        } else if !self.reversed.is_empty() {
            "reversed"
        } else if self.status == "requested" {
            "requested"
        } else if self.status == "rejected" {
            "rejected"
        } else if self.paid == self.cents {
            "paid"
        } else if self.paid > 0 {
            "partial"
        } else {
            "approved"
        }
    }
}
pub(super) struct Context<'a> {
    pub org: &'a str,
    pub year: i64,
    pub user: &'a User,
    pub rights: &'a team::Rights,
    pub vault: &'a Vault,
}
impl Context<'_> {
    async fn get(&self, c: &mut AnyConnection, id: &str) -> Result<Claim> {
        sqlx::query_as("SELECT * FROM expense_progress WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(self.org)
            .bind(self.year)
            .bind(id)
            .fetch_optional(c)
            .await?
            .ok_or(invalid("Solicitud no disponible."))
    }

    pub(super) async fn request(
        &self,
        c: &mut AnyConnection,
        label: &str,
        cents: i64,
        proof: Option<Proof>,
    ) -> Result<String> {
        amount(cents)?;
        let (mime, content) = proof
            .map(|p| p.seal(self.vault))
            .transpose()?
            .unwrap_or_default();
        let key = id();
        insert(
            c,
            self.org,
            self.year,
            self.user,
            &Entry {
                id: key.clone(),
                debit: "6291".into(),
                credit: "572".into(),
                label: note(label)?,
                cents,
                status: "requested".into(),
                source: "claim".into(),
                ..Entry::default()
            },
        )
        .await?;
        sqlx::query("INSERT INTO expense_claim(org,yr,id,submitted,mime,evidence) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(self.org).bind(self.year).bind(&key).bind(now()).bind(mime).bind(content).execute(c).await?;
        Ok(key)
    }

    pub(super) async fn review(
        &self,
        c: &mut AnyConnection,
        plan: &mut Plan,
        id: &str,
        approve: bool,
        reason: &str,
    ) -> Result<()> {
        require(self.rights.admin)?;
        let claim = self.get(c, id).await?;
        ensure(
            claim.state() == "requested" && claim.actor != self.user.uid,
            "El reembolso debe estar pendiente y revisarlo otra persona.",
        )?;
        let reason = if approve && reason.trim().is_empty() {
            String::new()
        } else {
            note(reason)?
        };
        let credit = if approve {
            plan.payable_account()?
        } else {
            claim.credit
        };
        let n=sqlx::query("UPDATE journal SET reviewer=$4,reviewed=$5,status=$6,credit=$7,instant=$5,source='claim'
            WHERE org=$1 AND yr=$2 AND id=$3 AND status='requested' AND actor<>$4")
            .bind(self.org).bind(self.year).bind(id).bind(&self.user.uid).bind(now())
            .bind(if approve{"posted"}else{"rejected"}).bind(credit).execute(&mut *c).await?.rows_affected();
        ensure(n == 1, "La solicitud ya se ha revisado.")?;
        sqlx::query("UPDATE expense_claim SET decision=$4 WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(self.org)
            .bind(self.year)
            .bind(id)
            .bind(reason)
            .execute(c)
            .await?;
        Ok(())
    }

    pub(super) async fn withdraw(&self, c: &mut AnyConnection, id: &str) -> Result<()> {
        let n=sqlx::query("UPDATE journal SET status='rejected',reviewed=$5 WHERE org=$1 AND yr=$2 AND id=$3 AND actor=$4 AND status='requested'")
            .bind(self.org).bind(self.year).bind(id).bind(&self.user.uid).bind(now()).execute(&mut *c).await?.rows_affected();
        ensure(
            n == 1,
            "Solo puedes retirar una solicitud propia pendiente.",
        )?;
        sqlx::query("UPDATE expense_claim SET withdrawn=1 WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(self.org)
            .bind(self.year)
            .bind(id)
            .execute(c)
            .await?;
        Ok(())
    }

    pub(super) async fn can_reverse(&self, c: &mut AnyConnection, orig: &Entry) -> Result<()> {
        let claim: Option<Claim> =
            sqlx::query_as("SELECT * FROM expense_progress WHERE org=$1 AND yr=$2 AND id=$3")
                .bind(self.org)
                .bind(self.year)
                .bind(&orig.id)
                .fetch_optional(c)
                .await?;
        if let Some(claim) = claim {
            require(self.rights.admin && self.user.uid != claim.actor)?;
            ensure(
                claim.legacy == 1 || claim.paid == 0,
                "Rectifica los pagos de la solicitud antes de anular su aprobación.",
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn pay(
        &self,
        c: &mut AnyConnection,
        key: &str,
        cents: i64,
        method: &str,
        reference: &str,
        till: Option<&str>,
    ) -> Result<String> {
        require(self.rights.admin)?;
        let claim = self.get(c, key).await?;
        require(self.user.uid != claim.actor)?;
        amount(cents)?;
        ensure(
            matches!(claim.state(), "approved" | "partial") && cents <= claim.cents - claim.paid,
            "El reembolso debe estar aprobado y el pago no puede superar el importe pendiente.",
        )?;
        let reference = reference.trim();
        ensure(
            (1..=100).contains(&reference.chars().count())
                && !reference.chars().any(char::is_control),
            "Indica la referencia del pago.",
        )?;
        ensure(
            matches!(method, "cash" | "bank") && (till.is_none() || method == "cash"),
            "Revisa el medio de pago.",
        )?;
        if method == "cash" {
            pos::cash::Desk::new(self.org, self.year, self.user, self.rights)
                .expense(c, till, cents, None)
                .await?;
        }
        let entry = Entry {
            id: id(),
            label: format!("Pago de reembolso · {}", claim.label),
            debit: claim.credit,
            credit: if method == "cash" { "570" } else { "572" }.into(),
            status: "posted".into(),
            source: "payout".into(),
            cents,
            ..Entry::default()
        };
        self.record(c, key, entry, method, till, reference).await
    }

    pub(super) async fn undo(
        &self,
        c: &mut AnyConnection,
        key: &str,
        reason: &str,
        till: Option<&str>,
    ) -> Result<String> {
        require(self.rights.admin)?;
        let (claim_id, method, drawer, cents): (String, String, String, i64) = sqlx::query_as(
            "SELECT p.claim,p.method,COALESCE(p.till,''),p.cents FROM expense_payment p
            WHERE p.org=$1 AND p.yr=$2 AND p.id=$3 AND p.cents>0
            AND NOT EXISTS (SELECT 1 FROM journal j WHERE j.reversal=p.id)",
        )
        .bind(self.org)
        .bind(self.year)
        .bind(key)
        .fetch_optional(&mut *c)
        .await?
        .ok_or(invalid("El pago ya está rectificado o no se encuentra."))?;
        let claim = self.get(c, &claim_id).await?;
        require(self.user.uid != claim.actor)?;
        ensure(
            matches!(claim.state(), "partial" | "paid") && claim.paid >= cents,
            "Revisa el saldo del reembolso.",
        )?;
        let reason = note(reason)?;
        if method == "cash" {
            pos::cash::Desk::new(self.org, self.year, self.user, self.rights)
                .expense(c, till, -cents, Some(!drawer.is_empty()))
                .await?;
        } else {
            ensure(till.is_none(), "El pago se hizo por banco.")?;
        }
        let entry = Entry {
            id: id(),
            label: format!("Rectificación de pago · {reason}"),
            debit: if method == "cash" { "570" } else { "572" }.into(),
            credit: claim.credit,
            status: "posted".into(),
            source: "payout".into(),
            reversal: key.into(),
            cents,
            ..Entry::default()
        };
        self.record(c, &claim_id, entry, &method, till, &reason)
            .await
    }

    async fn record(
        &self,
        c: &mut AnyConnection,
        claim: &str,
        e: Entry,
        method: &str,
        till: Option<&str>,
        memo: &str,
    ) -> Result<String> {
        let (signed, fingerprint) = if e.reversal.is_empty() {
            (e.cents, digest(&memo.to_uppercase()))
        } else {
            (-e.cents, String::new())
        };
        insert(c, self.org, self.year, self.user, &e).await?;
        let n = sqlx::query(
            "INSERT INTO expense_payment(org,yr,claim,id,method,till,cents,fingerprint,memo)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING",
        )
        .bind(self.org)
        .bind(self.year)
        .bind(claim)
        .bind(&e.id)
        .bind(method)
        .bind(till)
        .bind(signed)
        .bind(fingerprint)
        .bind(self.vault.seal(memo.as_bytes())?)
        .execute(c)
        .await?
        .rows_affected();
        ensure(
            n == 1,
            "Ya se ha registrado esa referencia de pago en la temporada.",
        )?;
        Ok(e.id)
    }
}

pub(crate) async fn settled(c: &mut AnyConnection, o: &str, y: i64) -> Result<()> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM expense_progress WHERE org=$1 AND yr=$2 AND
            (status='requested' OR (status='posted' AND reversed='' AND paid<>cents))",
    )
    .bind(o)
    .bind(y)
    .fetch_one(c)
    .await?;
    ensure(
        n == 0,
        "Quedan reembolsos por revisar o pagar en Tesorería.",
    )
}

#[derive(FromRow)]
struct Payment {
    id: String,
    claim: String,
    instant: i64,
    actor: String,
    method: String,
    till: String,
    cents: i64,
    memo: String,
    reversal: String,
    reversed: String,
}
pub(super) async fn list(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    admin: bool,
    vault: &Vault,
) -> Result<Vec<Value>> {
    let rows: Vec<Claim> = sqlx::query_as(
        "SELECT * FROM expense_progress WHERE org=$1 AND yr=$2 AND ($3=1 OR actor=$4)
         ORDER BY submitted DESC,id",
    )
    .bind(o)
    .bind(y)
    .bind(i64::from(admin))
    .bind(&u.uid)
    .fetch_all(&mut *c)
    .await?;
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let payments: Vec<Payment> = sqlx::query_as(
        "SELECT p.id,p.claim,j.instant,j.actor,p.method,COALESCE(p.till,'') AS till,
          p.cents,p.memo,j.reversal,COALESCE(r.id,'') AS reversed FROM expense_payment p
          JOIN journal j ON j.org=p.org AND j.yr=p.yr AND j.id=p.id
          JOIN journal a ON a.org=p.org AND a.yr=p.yr AND a.id=p.claim
          LEFT JOIN journal r ON r.org=p.org AND r.yr=p.yr AND r.reversal=p.id
          WHERE p.org=$1 AND p.yr=$2 AND ($3=1 OR a.actor=$4)
          ORDER BY j.instant DESC,p.cents,p.id",
    )
    .bind(o)
    .bind(y)
    .bind(i64::from(admin))
    .bind(&u.uid)
    .fetch_all(c)
    .await?;
    let mut by_claim: Map<String, Vec<Value>> = Map::new();
    for p in payments {
        let mut item = json!({"id":p.id,"method":p.method,"instant":p.instant,"cents":p.cents,"reversal":p.reversal,"reversed":p.reversed});
        if admin {
            item["memo"] = json!(String::from_utf8(vault.open(&p.memo)?).map_err(fail)?);
            item["actor"] = json!(p.actor);
            item["till"] = json!(p.till);
        }
        by_claim.entry(p.claim).or_default().push(item);
    }
    Ok(rows
        .into_iter()
        .map(|a| {
            let state = a.state();
            let pending = if matches!(state, "approved" | "partial") {
                a.cents - a.paid
            } else {
                0
            };
            let mut value = json!({"id":a.id,"label":a.label,"cents":a.cents,"instant":a.submitted,
          "status":state,"reviewed":a.reviewed,"decision":a.decision,"own":a.actor==u.uid,
          "paid":a.paid,"pending":pending,"legacy":a.legacy==1,"mime":a.mime,
          "payments":by_claim.remove(&a.id).unwrap_or_default()});
            if admin {
                value["actor"] = json!(a.actor);
                value["reviewer"] = json!(a.reviewer);
            }
            value
        })
        .collect())
}

pub(crate) async fn document(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y, key)): Path<(String, i64, String)>,
    Json(_): Json<Value>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty())?;
    let mut tx = pool.begin().await?;
    let r = team::scope(&mut tx, &u, &o).await?;
    if !r.admin {
        require(r.wallet && r.member > 0)?;
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND minor=0 AND enabled=1")
            .bind(&o).bind(y).bind(r.member).fetch_one(&mut *tx).await?;
        require(n == 1)?;
    }
    let (mime,raw):(String,String)=sqlx::query_as(
        "SELECT x.mime,x.evidence FROM expense_claim x JOIN journal j ON j.org=x.org AND j.yr=x.yr AND j.id=x.id
          WHERE x.org=$1 AND x.yr=$2 AND x.id=$3 AND x.mime<>'' AND ($4=1 OR j.actor=$5)")
        .bind(&o).bind(y).bind(&key).bind(i64::from(r.admin)).bind(&u.uid)
        .fetch_optional(&mut *tx).await?.ok_or_else(denied)?;
    let bytes = vault.open(&raw)?;
    audit(
        &mut tx,
        &u.uid,
        &o,
        &format!("Consulta de justificante de reembolso · {key}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"mime":mime,"data":STANDARD.encode(bytes)})))
}
