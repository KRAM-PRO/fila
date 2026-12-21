use super::*;
use crate::{
    Fee, Season,
    write::{date, ensure},
};
pub(crate) mod gateway;
pub mod inbox;
mod iso;
mod ledger;
pub(crate) mod mandates;
mod norma43;
mod plans;
mod pricing;
mod redsys;
mod sepa;
pub(crate) use ledger::Attempt;
use ledger::*;
use sepa::*;

pub(crate) struct Ledger<'a> {
    pub c: &'a mut AnyConnection,
    pub org: &'a str,
    pub yr: i64,
}
pub async fn init(c: &mut AnyConnection, org: &str) -> Result<()> {
    sqlx::query("INSERT INTO receipt(org,yr,ref,household,member,cents,method,status,rule,created)
 SELECT e.org,e.yr,e.request_id,r.household,e.member_id,e.cents,e.method,'confirmed','legacy',e.instant
 FROM demo_entry e JOIN roster r ON r.org=e.org AND r.yr=e.yr AND r.id=e.member_id WHERE e.cents>0 AND e.org=$1 AND e.request_id LIKE 'seed-%'
 ON CONFLICT DO NOTHING").bind(org).execute(c).await?;
    Ok(())
}
impl Ledger<'_> {
    pub async fn bank_confirmation(&mut self, r: &Receipt, reason: &str) -> Result<()> {
        ensure(
            matches!(r.status.as_str(), "sent" | "pending"),
            "Este recibo ya se ha procesado.",
        )?;
        if r.rule == "delay" {
            self.status(r, "waiting", reason, now() + 86400 * r.delay_days)
                .await?;
        } else {
            self.confirm(r, reason, &Uuid::new_v4().to_string(), "")
                .await?;
        }
        Ok(())
    }
    pub(crate) async fn overview(
        &mut self,
        fees: &[Fee],
        season: &Season,
        rights: &team::Rights,
        vault: &Vault,
        uid: &str,
    ) -> Result<Value> {
        let admin = rights.admin;
        let documents = mandates::overview(self, rights, uid).await?;
        if fees.is_empty() && !admin {
            return Ok(json!({"quotes":[],"documents":documents}));
        }
        let terms: Vec<Terms> = sqlx::query_as(
            "SELECT * FROM fee_terms WHERE org=$1 AND yr=$2 AND ($3=0 OR household=$3)",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(if !admin && fees.len() == 1 {
            fees[0].household
        } else {
            0
        })
        .fetch_all(&mut *self.c)
        .await?;
        // Include all households with receipts, even if the outstanding sum is zero.
        let recorded:std::collections::BTreeMap<i64,i64>=sqlx::query_as::<_,(i64,i64)>("SELECT household,CAST(SUM(CASE WHEN status IN ('pending','prepared','sent','waiting') THEN cents ELSE 0 END) AS BIGINT) FROM receipt WHERE org=$1 AND yr=$2 GROUP BY household").bind(self.org).bind(self.yr).fetch_all(&mut *self.c).await?.into_iter().collect();
        let mut quotes = vec![];
        for f in fees {
            let t = terms.iter().find(|t| t.household == f.household);
            let n = recorded.get(&f.household).copied().unwrap_or(0);
            let mut item = quote(t.unwrap_or(&Terms::default()), season, f, n, today())?;
            if (admin || (rights.wallet && rights.member == f.household))
                && let Some(t) = t.filter(|t| !t.calculation.is_empty())
            {
                item.calculation = Some(serde_json::from_str(&t.calculation).map_err(fail)?);
                if !recorded.contains_key(&f.household) {
                    item.choices = t.calendars(season, f)?;
                }
            }
            quotes.push(item);
        }
        let rules = self.policy().await?;
        let mut response = json!({"quotes":quotes,"rules":rules,"documents":documents});
        self.checkouts(&mut response, rights, vault, uid).await?;
        if response["production"] == true {
            self.topup_history(&mut response, admin, uid).await?;
        }
        if admin {
            let receipts: Vec<Receipt> = sqlx::query_as(
                "SELECT * FROM receipt WHERE org=$1 AND yr=$2 ORDER BY created DESC,ref",
            )
            .bind(self.org)
            .bind(self.yr)
            .fetch_all(&mut *self.c)
            .await?;
            response["receipts"] = json!(receipts);
            let rates: Vec<(String, String)> =
                sqlx::query_as("SELECT code,definition FROM tariff WHERE org=$1 ORDER BY code")
                    .bind(self.org)
                    .fetch_all(&mut *self.c)
                    .await?;
            response["rates"]=json!(rates.into_iter().map(|(code,s)|json!({"code":code,"rate":serde_json::from_str::<Value>(&s).unwrap_or_default()})).collect::<Vec<_>>());
            // Only the administrator receives the entity code. Full IBANs stay in the vault.
            let rows = sqlx::query_as::<_, (String, String, String, String, String)>(
                "SELECT id,label,ending,booking,secret FROM bank_account WHERE org=$1 ORDER BY label,id",
            )
            .bind(self.org)
            .fetch_all(&mut *self.c)
            .await?;
            let mut codes = json!({});
            let mut accounts = Vec::with_capacity(rows.len());
            for (id, label, ending, booking, encrypted) in rows {
                let info: Creditor =
                    serde_json::from_slice(&vault.open(&encrypted)?).map_err(fail)?;
                if let Some(code) = info
                    .iban
                    .get(4..8)
                    .filter(|v| v.bytes().all(|b| b.is_ascii_digit()))
                {
                    codes[&id] = json!(code);
                }
                accounts.push((id, label, ending, booking));
            }
            response["accounts"] = json!(accounts);
            if response["production"] == true {
                response["inbox"] = inbox::overview(self).await?;
            }
            response["bankCodes"] = codes;
            response["mandates"]=json!(sqlx::query_as::<_,(i64,String,String,String,i64)>("SELECT household,reference,ending,signed,revoked FROM mandate WHERE org=$1 ORDER BY household,revoked").bind(self.org).fetch_all(&mut *self.c).await?);
            let submissions: Vec<(String, String, i64)> = sqlx::query_as(
                "SELECT batch,reference_enc,recorded FROM debit_submission WHERE org=$1 AND yr=$2",
            )
            .bind(self.org)
            .bind(self.yr)
            .fetch_all(&mut *self.c)
            .await?;
            let mut proof = json!({});
            for (id, encrypted, recorded) in submissions {
                let reference = String::from_utf8(vault.open(&encrypted)?).map_err(fail)?;
                proof[id] = json!({"reference":reference,"recorded":recorded});
            }
            response["submissions"] = proof;
            response["batches"]=json!(sqlx::query_as::<_,(String,String,String,i64,i64,i64)>("SELECT id,account,charge_date,amount,quantity,sent FROM debit_batch WHERE org=$1 AND yr=$2 ORDER BY charge_date DESC").bind(self.org).bind(self.yr).fetch_all(&mut *self.c).await?);
            let mut lines=sqlx::query_as::<_,(String,String,String,i64,String,String)>("SELECT id,account,booked,cents,concept,ref FROM bank_line WHERE org=$1 AND yr=$2 ORDER BY booked DESC,id").bind(self.org).bind(self.yr).fetch_all(&mut *self.c).await?;
            for line in &mut lines {
                line.4 = String::from_utf8(vault.open(&line.4)?).map_err(fail)?;
            }
            response["lines"] = json!(lines);
            response["allocations"]=json!(sqlx::query_as::<_,(String,String,i64)>("SELECT line_id,ref,direction FROM bank_allocation WHERE org=$1 AND yr=$2 ORDER BY line_id,ref").bind(self.org).bind(self.yr).fetch_all(&mut *self.c).await?);
            response["incidents"]=json!(sqlx::query_as::<_,(String,String,String,i64)>("SELECT ref,kind,code,instant FROM bank_incident WHERE org=$1 AND yr=$2 ORDER BY instant DESC").bind(self.org).bind(self.yr).fetch_all(&mut *self.c).await?);
        }
        Ok(response)
    }
}
pub async fn settle(pool: &AnyPool) -> Result<()> {
    gateway::entries::expire(pool).await?;
    gateway::sales::expire(pool).await?;
    gateway::topups::expire(pool).await?;
    gateway::debit::expire(pool).await?;
    let ready:Vec<(String,i64,String)>=sqlx::query_as("SELECT r.org,r.yr,r.ref FROM receipt r JOIN org_policy p ON p.org=r.org JOIN club c ON c.org=r.org AND c.active=r.yr WHERE p.paused=0 AND r.status='waiting' AND r.release_at<=$1 AND NOT EXISTS (SELECT 1 FROM payment_order po WHERE po.org=r.org AND po.yr=r.yr AND po.ref=r.ref AND po.status='review') LIMIT 500").bind(now()).fetch_all(pool).await?;
    for (org, yr, id) in ready {
        let mut tx = pool.begin().await?;
        let n = sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 AND paused=0")
            .bind(&org)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if n == 0 {
            continue;
        }
        let mut l = Ledger {
            c: &mut tx,
            org: &org,
            yr,
        };
        let r = l.receipt(&id).await?;
        if r.status == "waiting" && r.release_at <= now() {
            l.confirm(
                &r,
                "Periodo de espera cumplido",
                &Uuid::new_v4().to_string(),
                "",
            )
            .await?;
            audit(&mut tx, "system", &org, &format!("Fin de espera · {id}")).await?;
            tx.commit().await?;
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    revision: i64,
    change: Action,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    TopupAccess {
        version: String,
        members: bool,
        guests: bool,
    },
    CloseTopup {
        order: String,
        reason: String,
    },
    SepaAccess {
        version: String,
        enable: bool,
    },
    LiveTerminal {
        version: String,
        enable: bool,
    },
    Terminal {
        config: Option<gateway::Config>,
    },
    Rules {
        rules: Rules,
    },
    Rate {
        rate: Rate,
    },
    ChoosePlan {
        household: i64,
        plan: i64,
    },
    Estimate {
        household: i64,
        code: String,
        #[serde(default)]
        ages: Vec<(i64, i64)>,
    },
    Assign {
        household: i64,
        code: String,
        #[serde(default)]
        ages: Vec<(i64, i64)>,
        #[serde(default)]
        approval: String,
    },
    Extend {
        household: i64,
        until: String,
        reason: String,
    },
    Confirm {
        reference: String,
        reason: String,
        #[serde(default)]
        force: bool,
    },
    Return {
        #[serde(default)]
        till: Option<String>,
        reference: String,
        reason: String,
    },
    Retry {
        reference: String,
        reason: String,
    },
    Account {
        account: Creditor,
    },
    Mandate {
        mandate: Mandate,
    },
    Revoke {
        reference: String,
    },
    Batch {
        account: String,
        date: String,
        receipts: Vec<String>,
    },
    Send {
        id: String,
        send: bool,
        submission: Option<String>,
    },
    Download {
        id: String,
    },
    Booking {
        account: String,
        booking: String,
    },
    LinkGroup {
        line: String,
        batch: String,
        reason: String,
    },
    BankXml {
        account: String,
        text: String,
        approval: Option<String>,
        reason: Option<String>,
    },
    Inbox {
        account: String,
        mode: String,
        reason: String,
    },
    CheckInbox {
        account: String,
    },
    Statement {
        account: Option<String>,
        text: String,
        auto: bool,
    },
    Link {
        line: String,
        reference: String,
        reason: String,
    },
}
fn note(s: &str) -> Result<&str> {
    ensure(
        (4..=180).contains(&s.trim().len()) && !s.chars().any(char::is_control),
        "Escribe un motivo de 4 a 180 caracteres.",
    )?;
    Ok(s.trim())
}
pub async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((org, yr)): Path<(String, i64)>,
    Json(input): Json<Command>,
) -> Output {
    let u = user(&pool, &h).await?;
    if let Action::CheckInbox { account } = &input.change {
        return inbox::manual(&pool, &vault, &org, yr, &u, account).await;
    }
    if let Action::ChoosePlan { household, plan } = &input.change {
        return plans::select(&pool, &u, &org, yr, input.revision, *household, *plan).await;
    }
    if matches!(&input.change, Action::Estimate { .. }) {
        return pricing::preview(&pool, &u, &org, yr, &input).await;
    }
    let mut tx = pool.begin().await?;
    let rev: i64 = sqlx::query_scalar(
        "UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1 RETURNING data_rev",
    )
    .bind(&org)
    .fetch_one(&mut *tx)
    .await?;
    let r = team::scope(&mut tx, &u, &org).await?;
    require(r.admin)?;
    if rev - 1 != input.revision {
        return Err(Problem(
            StatusCode::CONFLICT,
            "Hay cambios más recientes. Actualiza la pantalla.",
        ));
    }
    ensure(
        club::active(&mut tx, &org).await? == yr
            || matches!(
                input.change,
                Action::Download { .. } | Action::CloseTopup { .. }
            ),
        "Selecciona la temporada activa.",
    )?;
    let mut l = Ledger {
        c: &mut tx,
        org: &org,
        yr,
    };
    let mut result = json!({"ok":true});
    let msg = match input.change {
        Action::TopupAccess {
            version,
            members,
            guests,
        } => {
            l.topup_permissions(&vault, &version, members, guests)
                .await?
        }
        Action::CloseTopup { order, reason } => l.close_topup(&order, note(&reason)?).await?,
        Action::SepaAccess { version, enable } => {
            require(u.terminal.is_empty() && (!enable || (r.debit && r.fee_tpv)))?;
            l.sepa_permissions(&vault, &version, enable).await?
        }
        Action::LiveTerminal { version, enable } => {
            l.live_terminal(&vault, &version, enable).await?
        }
        Action::Terminal { config } => {
            require(!local(l.c).await? && (r.tpv || config.is_none()))?;
            l.configure_terminal(&vault, config).await?
        }
        Action::Rules { rules } => {
            rules.validate()?;
            sqlx::query("INSERT INTO billing_policy VALUES($1,$2) ON CONFLICT(org) DO UPDATE SET settings=excluded.settings").bind(&org).bind(serde_json::to_string(&rules).map_err(fail)?).execute(&mut *l.c).await?;
            "Cambio de reglas de confirmación y devolución".into()
        }
        Action::Rate { rate } => {
            rate.validate()?;
            let code = Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO tariff VALUES($1,$2,$3)")
                .bind(&org)
                .bind(&code)
                .bind(serde_json::to_string(&rate).map_err(fail)?)
                .execute(&mut *l.c)
                .await?;
            result["code"] = json!(code);
            format!("Nuevo tipo de cuota · {}", rate.title)
        }
        Action::ChoosePlan { .. } | Action::Estimate { .. } => return Err(denied()),
        Action::Assign {
            household,
            code,
            ages,
            approval,
        } => {
            l.assign(household, &code, &ages, &approval, input.revision)
                .await?;
            format!("Cambio de tipo de cuota · #{household}")
        }
        Action::Extend {
            household,
            until,
            reason,
        } => {
            let reason = note(&reason)?;
            let close:String=sqlx::query_scalar("SELECT coalesce(nullif(t.extension,''),nullif(t.closes,''),s.ends) FROM demo_fee f JOIN demo_season s ON s.org=f.org AND s.yr=f.yr LEFT JOIN fee_terms t ON t.org=f.org AND t.yr=f.yr AND t.household=f.household WHERE f.org=$1 AND f.yr=$2 AND f.household=$3").bind(&org).bind(yr).bind(household).fetch_one(&mut *l.c).await?;
            ensure(
                date(&until)? > date(&close)? && date(&until)? >= today(),
                "La prórroga debe ampliar el plazo vigente.",
            )?;
            sqlx::query("INSERT INTO fee_terms(org,yr,household,extension,reason) VALUES($1,$2,$3,$4,$5) ON CONFLICT(org,yr,household) DO UPDATE SET extension=excluded.extension,reason=excluded.reason").bind(&org).bind(yr).bind(household).bind(&until).bind(reason).execute(&mut *l.c).await?;
            format!("Prórroga #{household} hasta {until} · {reason}")
        }
        Action::Confirm {
            reference,
            reason,
            force,
        } => {
            let reason = note(&reason)?;
            let receipt = l.receipt(&reference).await?;
            if receipt.provider == gateway::debit::CHANNEL {
                gateway::debit::require_paid(&mut l, &receipt).await?;
            }
            if force {
                l.confirm(&receipt, reason, &Uuid::new_v4().to_string(), "")
                    .await?;
            } else {
                l.bank_confirmation(&receipt, reason).await?;
            }
            format!(
                "{} · {reference} · {reason}",
                if force {
                    "Excepción manual"
                } else {
                    "Confirmación"
                }
            )
        }
        Action::Return {
            reference,
            reason,
            till,
        } => {
            let reason = note(&reason)?;
            let receipt = l.receipt(&reference).await?;
            if receipt.method == "Efectivo" {
                pos::cash::Desk::new(&org, yr, &u, &r)
                    .refund(l.c, till.as_deref(), pos::cash::Source::Fee(&reference))
                    .await?;
            } else {
                ensure(till.is_none(), "Solo el efectivo se asigna a una caja.")?;
            }
            l.cancel_checkout(&receipt).await?;
            l.reject(&receipt, reason).await?;
            format!("Devolución o anulación · {reference} · {reason}")
        }
        Action::Retry { reference, reason } => {
            let reason = note(&reason)?;
            let receipt = l.receipt(&reference).await?;
            require(r.debit && r.cash)?;
            ensure(
                matches!(receipt.status.as_str(), "returned" | "cancelled")
                    && receipt.method == "Domiciliación"
                    && receipt.provider != gateway::debit::CHANNEL,
                "Solo se pueden reintentar recibos devueltos o anulados.",
            )?;
            let s = sqlx::query_as::<_, Season>("SELECT * FROM demo_season WHERE org=$1 AND yr=$2")
                .bind(&org)
                .bind(yr)
                .fetch_one(&mut *l.c)
                .await?;
            let key = Uuid::new_v4().to_string();
            result = l
                .charge(
                    Attempt {
                        key: &key,
                        member: receipt.member,
                        cents: receipt.cents,
                        method: &receipt.method,
                        channel: None,
                        payload: "",
                    },
                    &s,
                )
                .await?;
            format!("Reintento de {reference} · {reason}")
        }
        Action::Account { account } => {
            l.add_account(&vault, account).await?;
            "Alta de cuenta de cobro".into()
        }
        Action::Mandate { mandate } => {
            require(r.debit)?;
            let h = mandate.household;
            check_batch(l.c, &org, h).await?;
            mandates::available(&mut l, h, &mandate.reference.trim().to_ascii_uppercase()).await?;
            l.mandate(&vault, mandate).await?;
            format!("Mandato registrado · #{h}")
        }
        Action::Revoke { reference } => {
            let h:i64=sqlx::query_scalar("UPDATE mandate SET revoked=1 WHERE org=$1 AND reference=$2 AND revoked=0 RETURNING household").bind(&org).bind(reference).fetch_one(&mut *l.c).await?;
            check_batch(l.c, &org, h).await?;
            format!("Revocación de mandato · #{h}")
        }
        Action::Batch {
            account,
            date,
            receipts,
        } => {
            require(r.debit)?;
            result = l.build(&vault, &account, &date, receipts).await?;
            format!("Remesa SEPA preparada · {}", result["id"])
        }
        Action::Send {
            id,
            send,
            submission,
        } => {
            require(!send || r.debit)?;
            let production = local(l.c).await?;
            let message = if !send {
                "Remesa anulada"
            } else if production {
                ensure(
                    id.starts_with("FILA-"),
                    "Anula esta remesa de muestra y vuelve a prepararla.",
                )?;
                let proof = note(submission.as_deref().unwrap_or_default())?;
                let sealed = vault.seal(proof.as_bytes())?;
                let mark = digest(&format!("{org}:{yr}:{}", proof.to_uppercase()));
                let inserted=sqlx::query("INSERT INTO debit_submission(org,yr,batch,account,actor,recorded,reference_enc,reference_hash)
                    SELECT org,yr,id,account,$4,$5,$6,$7 FROM debit_batch
                    WHERE org=$1 AND yr=$2 AND id=$3 AND sent=0 ON CONFLICT DO NOTHING")
                    .bind(&org).bind(yr).bind(&id).bind(&u.uid).bind(now()).bind(sealed).bind(mark)
                    .execute(&mut *l.c).await?.rows_affected();
                ensure(
                    inserted == 1,
                    "El justificante ya está registrado o la remesa no está preparada.",
                )?;
                "Presentación bancaria registrada"
            } else {
                "Envío simulado"
            };
            l.batch(&id, send, message).await?;
            format!("{message} · {id}")
        }
        Action::Download { id } => {
            let xml: String = sqlx::query_scalar(
                "SELECT xml FROM debit_batch WHERE org=$1 AND yr=$2 AND id=$3 AND sent>=0",
            )
            .bind(&org)
            .bind(yr)
            .bind(&id)
            .fetch_one(&mut *l.c)
            .await?;
            result = json!({"id":id,"xml":String::from_utf8(vault.open(&xml)?).map_err(fail)?});
            format!("Exportación XML · {id}")
        }
        Action::Booking { account, booking } => {
            ensure(
                matches!(booking.as_str(), "single" | "group" | "contract"),
                "Tipo de apunte no disponible.",
            )?;
            let n = sqlx::query("UPDATE bank_account SET booking=$1 WHERE org=$2 AND id=$3")
                .bind(&booking)
                .bind(&org)
                .bind(&account)
                .execute(&mut *l.c)
                .await?
                .rows_affected();
            ensure(n == 1, "Cuenta no encontrada.")?;
            format!("Tipo de apunte SEPA · {account} · {booking}")
        }
        Action::LinkGroup {
            line,
            batch,
            reason,
        } => {
            let reason = note(&reason)?;
            let n = l.grouped(&vault, &line, &batch, reason).await?;
            format!("Norma 43 · remesa {batch} · {n} recibos · {reason}")
        }
        Action::BankXml {
            account,
            text,
            approval,
            reason,
        } => {
            let preview = approval.is_none();
            let reason = if preview {
                "Vista previa"
            } else {
                note(reason.as_deref().unwrap_or_default())?
            };
            result = l
                .import_xml(&vault, &u.uid, &account, &text, reason)
                .await?;
            let binding = digest(&json!([u.sid, org, yr, rev, account, result]).to_string());
            let n = result["rows"].as_array().map_or(0, Vec::len);
            if preview {
                if n > 0 {
                    result["approval"] = json!(
                        vault.seal(&serde_json::to_vec(&(binding, now() + 600)).map_err(fail)?)?
                    );
                }
                // Validate on the same ledger as a real import. Neither the
                // revision, receipts, nor account balances survive preview.
                tx.rollback().await?;
                return Ok(Json(result));
            }
            let raw = vault
                .open(approval.as_deref().unwrap_or_default())
                .map_err(|_| denied())?;
            let (expected, expires): (String, i64) =
                serde_json::from_slice(&raw).map_err(|_| denied())?;
            require(n > 0 && expected == binding && expires > now())?;
            format!(
                "Informe bancario · {} · {n} recibos · {reason}",
                result["format"]
            )
        }
        Action::Inbox {
            account,
            mode,
            reason,
        } => {
            let reason = note(&reason)?;
            require(mode != "credits" || r.debit)?;
            inbox::configure(&mut l, &u, &account, &mode).await?;
            format!("Recepción Norma 43 · {account} · {mode} · {reason}")
        }
        Action::CheckInbox { .. } => unreachable!(),
        Action::Statement {
            text,
            auto,
            account,
        } => {
            result = l
                .import(
                    &vault,
                    &text,
                    norma43::Source::Manual(auto),
                    account.as_deref(),
                )
                .await?;
            format!(
                "Norma 43 · {} nuevos · {} conciliados",
                result["added"], result["matched"]
            )
        }
        Action::Link {
            line,
            reference,
            reason,
        } => {
            let reason = note(&reason)?;
            l.reconcile(&vault, &line, &reference, reason).await?;
            format!("Conciliación manual · {reference} · {reason}")
        }
    };
    audit(&mut tx, &u.uid, &org, &msg).await?;
    tx.commit().await?;
    Ok(Json(result))
}
async fn check_batch(c: &mut AnyConnection, org: &str, h: i64) -> Result<()> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM receipt WHERE org=$1 AND household=$2 AND status='prepared'",
    )
    .bind(org)
    .bind(h)
    .fetch_one(c)
    .await?;
    ensure(n == 0, "Anula primero la remesa en preparación.")
}

// Use exactly the calendar displayed at checkout. Reservations already
// covering the next instalment count here until they fail or are cancelled.
pub(super) async fn reminder_dates(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    only: i64,
    day: time::Date,
) -> Result<std::collections::BTreeMap<i64, (time::Date, i64)>> {
    let season: Season = sqlx::query_as("SELECT * FROM demo_season WHERE org=$1 AND yr=$2")
        .bind(org)
        .bind(yr)
        .fetch_one(&mut *c)
        .await?;
    let terms: Vec<Terms> =
        sqlx::query_as("SELECT * FROM fee_terms WHERE org=$1 AND yr=$2 AND ($3=0 OR household=$3)")
            .bind(org)
            .bind(yr)
            .bind(only)
            .fetch_all(&mut *c)
            .await?;
    let terms = terms
        .into_iter()
        .map(|t| (t.household, t))
        .collect::<std::collections::BTreeMap<_, _>>();
    let pending=sqlx::query_as::<_,(i64,i64)>("SELECT household, CAST(SUM(cents) AS BIGINT) FROM receipt WHERE org=$1 AND yr=$2 AND ($3=0 OR household=$3)
        AND status IN ('pending','prepared','sent','waiting') GROUP BY household")
        .bind(org).bind(yr).bind(only).fetch_all(&mut *c).await?.into_iter().collect::<std::collections::BTreeMap<_,_>>();
    let fees: Vec<Fee> = sqlx::query_as(
        "SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 AND ($3=0 OR household=$3) AND paid<due",
    )
    .bind(org)
    .bind(yr)
    .bind(only)
    .fetch_all(c)
    .await?;
    let default = Terms::default();
    let mut result = std::collections::BTreeMap::new();
    for f in fees {
        let t = terms.get(&f.household).unwrap_or(&default);
        if day
            < date(if t.opens.is_empty() {
                &season.starts
            } else {
                &t.opens
            })?
        {
            continue;
        }
        let reserved = pending.get(&f.household).copied().unwrap_or_default();
        if f.paid + reserved >= f.due {
            continue;
        }
        let q = quote(t, &season, &f, reserved, day)?;
        let mut covered = f.paid + reserved;
        let due = q
            .schedule
            .iter()
            .find_map(|(when, amount)| {
                covered -= amount;
                (covered < 0).then_some(when)
            })
            .unwrap_or(&q.due_date);
        let grace = if due == &q.due_date { t.grace } else { 0 };
        result.insert(f.household, (date(due)?, grace));
    }
    Ok(result)
}
