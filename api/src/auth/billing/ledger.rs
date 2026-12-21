use super::*;
use crate::{Fee, Season};
use time::{Date, Duration};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub cash: String,
    pub tpv: String,
    pub debit: String,
    pub delay: i64,
    pub returns: String,
    pub costs: i64,
    pub mixed: bool,
    pub gateway: String,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            cash: "instant".into(),
            tpv: "instant".into(),
            debit: "bank".into(),
            delay: 5,
            returns: "freeze".into(),
            costs: 0,
            mixed: true,
            gateway: "local".into(),
        }
    }
}
impl Rules {
    pub fn validate(&self) -> Result<()> {
        ensure(
            [&self.cash, &self.tpv]
                .iter()
                .all(|v| matches!(v.as_str(), "instant" | "manual"))
                && matches!(self.debit.as_str(), "bank" | "sent" | "delay")
                && (1..=90).contains(&self.delay)
                && matches!(self.returns.as_str(), "freeze" | "reverse" | "debt")
                && (0..=100000).contains(&self.costs)
                && matches!(
                    self.gateway.as_str(),
                    "local" | "stripe" | "redsys" | "bizum"
                ),
            "Revisa las reglas de cobro.",
        )
    }
}
#[derive(Default, Clone, Serialize, FromRow)]
pub struct Terms {
    pub plan_options: String,
    pub household: i64,
    pub title: String,
    pub calculation: String,
    pub plan: i64,
    pub opens: String,
    pub closes: String,
    pub grace: i64,
    pub penalty: i64,
    pub percent: i64,
    pub extension: String,
    pub reason: String,
    pub extra: i64,
    pub charged: i64,
    pub spent: i64,
    pub recovery: String,
}
#[derive(Serialize, FromRow)]
pub struct Receipt {
    pub household: i64,
    pub member: i64,
    pub cents: i64,
    pub method: String,
    pub provider: String,
    #[sqlx(rename = "ref")]
    pub reference: String,
    pub status: String,
    pub created: i64,
    pub batch: String,
    pub reason: String,
    pub rule: String,
    pub delay_days: i64,
    pub release_at: i64,
}
impl Receipt {
    pub fn pending(&self) -> bool {
        matches!(
            self.status.as_str(),
            "pending" | "prepared" | "sent" | "waiting"
        )
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub title: String,
    pub base: i64,
    pub adult: i64,
    pub minor: i64,
    pub discount: i64,
    #[serde(default)]
    pub discount_bp: i64,
    #[serde(default)]
    pub bands: Vec<pricing::Band>,
    #[serde(default)]
    pub plans: Vec<i64>,
    pub award: i64,
    pub min: i64,
    pub max: i64,
    pub plan: i64,
    pub opens: String,
    pub closes: String,
    pub grace: i64,
    pub penalty: i64,
    pub percent: bool,
    #[serde(default = "shared")]
    pub balance_mode: String,
}
fn shared() -> String {
    "shared".into()
}
impl Rate {
    pub fn validate(&self) -> Result<()> {
        name(&self.title)?;
        self.validate_bands()?;
        self.allowed_plans()?;
        ensure(
            (1..=12).contains(&self.min)
                && (self.min..=12).contains(&self.max)
                && matches!(
                    self.balance_mode.as_str(),
                    "shared" | "mixed" | "individual"
                )
                && (0..=24).contains(&self.plan)
                && [
                    self.base,
                    self.adult,
                    self.minor,
                    self.discount,
                    self.penalty,
                ]
                .iter()
                .all(|n| (0..=100000000).contains(n))
                && (!self.percent || self.penalty <= 10000)
                && (0..=1000000).contains(&self.award)
                && (0..=365).contains(&self.grace)
                && date(&self.opens)? <= date(&self.closes)?,
            "Revisa el tipo de cuota, los plazos y las fechas.",
        )
    }
}
pub struct Attempt<'a> {
    pub key: &'a str,
    pub member: i64,
    pub cents: i64,
    pub method: &'a str,
    pub channel: Option<&'a str>,
    pub payload: &'a str,
}
pub fn reference() -> String {
    format!(
        "F{}",
        Uuid::new_v4().simple().to_string()[..15].to_uppercase()
    )
}
pub fn today() -> Date {
    OffsetDateTime::now_utc().date()
}
impl Ledger<'_> {
    pub async fn policy(&mut self) -> Result<Rules> {
        let s: Option<String> =
            sqlx::query_scalar("SELECT settings FROM billing_policy WHERE org=$1")
                .bind(self.org)
                .fetch_optional(&mut *self.c)
                .await?;
        Ok(s.map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(fail)?
            .unwrap_or_default())
    }
    pub async fn fee(&mut self, household: i64) -> Result<Fee> {
        Ok(
            sqlx::query_as("SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 AND household=$3")
                .bind(self.org)
                .bind(self.yr)
                .bind(household)
                .fetch_one(&mut *self.c)
                .await?,
        )
    }
    pub async fn terms(&mut self, h: i64) -> Result<Terms> {
        Ok(
            sqlx::query_as("SELECT * FROM fee_terms WHERE org=$1 AND yr=$2 AND household=$3")
                .bind(self.org)
                .bind(self.yr)
                .bind(h)
                .fetch_optional(&mut *self.c)
                .await?
                .unwrap_or_default(),
        )
    }
    pub async fn receipt(&mut self, id: &str) -> Result<Receipt> {
        Ok(
            sqlx::query_as("SELECT * FROM receipt WHERE org=$1 AND yr=$2 AND ref=$3")
                .bind(self.org)
                .bind(self.yr)
                .bind(id)
                .fetch_one(&mut *self.c)
                .await?,
        )
    }
    pub async fn assign(
        &mut self,
        h: i64,
        code: &str,
        ages: &[(i64, i64)],
        approval: &str,
        revision: i64,
    ) -> Result<()> {
        let estimate = self.estimate(h, code, ages, revision).await?;
        let v = estimate.rate;
        ensure(
            (approval.is_empty() && v.bands.is_empty() && v.discount_bp == 0)
                || approval == estimate.approval,
            "Vuelve a calcular la cuota y confirma el desglose antes de guardarlo.",
        )?;
        let plan_options = serde_json::to_string(&v.allowed_plans()?).map_err(fail)?;
        let due = estimate.calculation.due;
        let award = estimate.calculation.award;
        let calculation = serde_json::to_string(&estimate.calculation).map_err(fail)?;
        sqlx::query("INSERT INTO purse_family VALUES($1,$2,$3,$4,0) ON CONFLICT(org,yr,household) DO UPDATE SET mode=excluded.mode,expires=0").bind(self.org).bind(self.yr).bind(h).bind(&v.balance_mode).execute(&mut *self.c).await?;
        sqlx::query("UPDATE purse_person SET reserved=0 WHERE org=$1 AND yr=$2 AND member IN (SELECT id FROM roster WHERE org=$1 AND yr=$2 AND household=$3)").bind(self.org).bind(self.yr).bind(h).execute(&mut *self.c).await?;
        sqlx::query("UPDATE demo_fee SET due=$4,award=$5 WHERE org=$1 AND yr=$2 AND household=$3")
            .bind(self.org)
            .bind(self.yr)
            .bind(h)
            .bind(due)
            .bind(award)
            .execute(&mut *self.c)
            .await?;
        sqlx::query("INSERT INTO fee_terms(org,yr,household,title,plan,opens,closes,grace,penalty,percent,calculation,plan_options)
    VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) ON CONFLICT(org,yr,household) DO UPDATE SET
    title=excluded.title,calculation=excluded.calculation,plan=excluded.plan,plan_options=excluded.plan_options,opens=excluded.opens,closes=excluded.closes,grace=excluded.grace,penalty=excluded.penalty,percent=excluded.percent,extension='',reason=''")
    .bind(self.org).bind(self.yr).bind(h).bind(v.title).bind(v.plan).bind(v.opens).bind(v.closes).bind(v.grace).bind(v.penalty).bind(i64::from(v.percent)).bind(calculation).bind(plan_options).execute(&mut *self.c).await?;
        Ok(())
    }
    pub async fn charge(&mut self, input: Attempt<'_>, season: &Season) -> Result<Value> {
        let Attempt {
            key,
            member,
            cents,
            method,
            channel,
            payload,
        } = input;
        ensure(
            season.methods.split(',').any(|v| v == method),
            "Método de pago desactivado.",
        )?;
        let h: i64 = sqlx::query_scalar(
            "SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(member)
        .fetch_one(&mut *self.c)
        .await?;
        let mut f = self.fee(h).await?;
        let t = self.terms(h).await?;
        let policy = self.policy().await?;
        let (pending,other):(i64,i64)=sqlx::query_as("SELECT CAST(coalesce(sum(CASE WHEN status<>'confirmed' THEN cents ELSE 0 END),0) AS BIGINT), COUNT(CASE WHEN method<>$4 THEN 1 END) FROM receipt WHERE org=$1 AND yr=$2 AND household=$3 AND status NOT IN ('cancelled','returned')").bind(self.org).bind(self.yr).bind(h).bind(method).fetch_one(&mut *self.c).await?;
        ensure(
            policy.mixed || other == 0,
            "Esta cábila no permite combinar métodos en la misma cuota.",
        )?;
        let quote = quote(&t, season, &f, pending, today())?;
        ensure(
            !quote.blocked,
            "Fuera de plazo. La administración puede autorizar una prórroga.",
        )?;
        ensure(
            cents > 0 && cents <= quote.left,
            "El importe supera la deuda disponible o no es positivo.",
        )?;
        ensure(
            t.plan == 0 || quote.next == cents,
            "El importe no coincide con el siguiente plazo.",
        )?;
        if quote.late > 0 {
            f.due += quote.late;
            sqlx::query("UPDATE demo_fee SET due=$4 WHERE org=$1 AND yr=$2 AND household=$3")
                .bind(self.org)
                .bind(self.yr)
                .bind(h)
                .bind(f.due)
                .execute(&mut *self.c)
                .await?;
            sqlx::query("UPDATE fee_terms SET charged=1,extra=extra+$4 WHERE org=$1 AND yr=$2 AND household=$3").bind(self.org).bind(self.yr).bind(h).bind(quote.late).execute(&mut *self.c).await?;
        }
        let rule = match method {
            "TPV" if channel.is_some() => {
                if policy.tpv == "manual" {
                    "gateway_manual".to_owned()
                } else {
                    "gateway".to_owned()
                }
            }
            "TPV" => policy.tpv,
            "Domiciliación" => policy.debit,
            "Efectivo" => policy.cash,
            _ => return Err(invalid("Método no válido.")),
        };
        let id = reference();
        let provider = if let Some(channel) = channel {
            channel
        } else if method == "TPV" {
            &policy.gateway
        } else {
            "local"
        };
        sqlx::query("INSERT INTO receipt(org,yr,ref,household,member,cents,method,provider,status,rule,delay_days,created)
    VALUES($1,$2,$3,$4,$5,$6,$7,$8,'pending',$9,$10,$11)").bind(self.org).bind(self.yr).bind(&id).bind(h).bind(member).bind(cents).bind(method).bind(provider).bind(&rule).bind(policy.delay).bind(now()).execute(&mut *self.c).await?;
        let r = self.receipt(&id).await?;
        let grant = if rule == "instant" {
            let reason = if local(self.c).await? {
                "Cobro en efectivo registrado en caja"
            } else {
                "Confirmación simulada"
            };
            self.confirm(&r, reason, key, payload).await?
        } else {
            self.entry(&r, key, 0, 0, "Pendiente de confirmación", payload)
                .await?;
            0
        };
        Ok(json!({"ok":true,"reference":id,"pending":rule!="instant","grant":grant}))
    }
    async fn entry(
        &mut self,
        r: &Receipt,
        key: &str,
        cents: i64,
        points: i64,
        detail: &str,
        payload: &str,
    ) -> Result<()> {
        sqlx::query("INSERT INTO demo_entry VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(self.org)
            .bind(self.yr)
            .bind(key)
            .bind(r.member)
            .bind(now())
            .bind(cents)
            .bind(points)
            .bind(&r.method)
            .bind(format!("{detail} · {}", r.reference))
            .bind(payload)
            .execute(&mut *self.c)
            .await?;
        Ok(())
    }
    pub async fn status(&mut self, r: &Receipt, state: &str, reason: &str, at: i64) -> Result<()> {
        let n=sqlx::query("UPDATE receipt SET status=$4,reason=$5,release_at=$6 WHERE org=$1 AND yr=$2 AND ref=$3 AND status=$7").bind(self.org).bind(self.yr).bind(&r.reference).bind(state).bind(reason).bind(at).bind(&r.status).execute(&mut *self.c).await?.rows_affected();
        ensure(n == 1, "El recibo ya se ha procesado.")
    }
    pub async fn confirm(
        &mut self,
        r: &Receipt,
        reason: &str,
        key: &str,
        payload: &str,
    ) -> Result<i64> {
        ensure(
            r.pending() && r.status != "prepared",
            "No se puede confirmar este recibo.",
        )?;
        if r.provider == gateway::debit::CHANNEL {
            gateway::debit::require_confirmable(self, r).await?;
        }
        if r.rule.starts_with("gateway") {
            let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM payment_order WHERE org=$1 AND yr=$2 AND ref=$3 AND status='authorized'")
                .bind(self.org).bind(self.yr).bind(&r.reference).fetch_one(&mut *self.c).await?;
            ensure(count == 1, "Falta la autorización firmada del TPV.")?;
        }
        let f = self.fee(r.household).await?;
        let paid = f.paid + r.cents;
        ensure(paid <= f.due, "El apunte excede la deuda de la cuota.")?;
        let grant = if paid == f.due {
            let t = self.terms(f.household).await?;
            sqlx::query(
                "UPDATE fee_terms SET recovery='',spent=0 WHERE org=$1 AND yr=$2 AND household=$3",
            )
            .bind(self.org)
            .bind(self.yr)
            .bind(f.household)
            .execute(&mut *self.c)
            .await?;
            (f.award - t.spent).max(0)
        } else {
            0
        };
        self.status(r, "confirmed", reason, 0).await?;
        sqlx::query(
            "UPDATE demo_fee SET paid=$4,balance=$5 WHERE org=$1 AND yr=$2 AND household=$3",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(f.household)
        .bind(paid)
        .bind(grant)
        .execute(&mut *self.c)
        .await?;
        self.entry(
            r,
            key,
            r.cents,
            grant,
            if paid == f.due {
                "Cuota completada"
            } else {
                "Pago parcial"
            },
            payload,
        )
        .await?;
        Ok(grant)
    }
    pub async fn reject(&mut self, r: &Receipt, reason: &str) -> Result<()> {
        ensure(
            !matches!(r.status.as_str(), "cancelled" | "returned" | "prepared"),
            "No se puede devolver este recibo.",
        )?;
        let confirmed = r.status == "confirmed";
        let f = self.fee(r.household).await?;
        let p = self.policy().await?;
        let costs = if r.method == "Domiciliación"
            && (confirmed || r.status == "sent" || r.status == "waiting")
        {
            p.costs
        } else {
            0
        };
        if confirmed || costs > 0 {
            let spent = if f.paid == f.due {
                f.award - f.balance
            } else {
                self.terms(f.household).await?.spent
            };
            sqlx::query("INSERT INTO fee_terms(org,yr,household,extra,spent,recovery) VALUES($1,$2,$3,$4,$5,$6)
          ON CONFLICT(org,yr,household) DO UPDATE SET extra=fee_terms.extra+excluded.extra,spent=excluded.spent,recovery=excluded.recovery")
           .bind(self.org).bind(self.yr).bind(r.household).bind(costs).bind(spent).bind(p.returns).execute(&mut *self.c).await?;
            sqlx::query("UPDATE demo_fee SET due=due+$4,paid=paid-$5,balance=0 WHERE org=$1 AND yr=$2 AND household=$3")
        .bind(self.org).bind(self.yr).bind(f.household).bind(costs).bind(if confirmed{r.cents}else{0}).execute(&mut *self.c).await?;
        }
        self.status(
            r,
            if confirmed { "returned" } else { "cancelled" },
            reason,
            0,
        )
        .await?;
        self.entry(
            r,
            &Uuid::new_v4().to_string(),
            if confirmed { -r.cents } else { 0 },
            -f.balance,
            if confirmed {
                "Recibo devuelto"
            } else {
                "Cobro cancelado"
            },
            "",
        )
        .await
    }
}
#[derive(Serialize)]
pub struct Quote {
    pub plan: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<plans::Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculation: Option<pricing::Calculation>,
    pub household: i64,
    pub pending: i64,
    pub left: i64,
    pub next: i64,
    pub late: i64,
    pub blocked: bool,
    pub due_date: String,
    pub schedule: Vec<(String, i64)>,
    pub title: String,
    pub recovery: String,
    pub spent: i64,
}
pub fn quote(t: &Terms, s: &Season, f: &Fee, pending: i64, day: Date) -> Result<Quote> {
    let start = date(if t.opens.is_empty() {
        &s.starts
    } else {
        &t.opens
    })?;
    let end = date(if !t.extension.is_empty() {
        &t.extension
    } else if t.closes.is_empty() {
        &s.ends
    } else {
        &t.closes
    })?;
    let overdue = day > end.saturating_add(Duration::days(t.grace));
    let outstanding = f.due - f.paid - pending;
    let late = if overdue && t.penalty > 0 && t.charged == 0 && outstanding > 0 {
        if t.percent == 1 {
            ((outstanding * t.penalty + 5000) / 10000).max(1)
        } else {
            t.penalty
        }
    } else {
        0
    };
    let left = outstanding + late;
    let mut schedule = vec![];
    let mut next = 0;
    let mut previous = 0;
    for i in 1..=t.plan {
        let cumulative = ((f.due + late) * i) / t.plan;
        let when = start + Duration::days((end - start).whole_days() * i / t.plan);
        schedule.push((when.to_string(), cumulative - previous));
        previous = cumulative;
        if next == 0 && cumulative > f.paid + pending {
            next = cumulative - f.paid - pending
        }
    }
    Ok(Quote {
        plan: t.plan,
        choices: vec![],
        calculation: None,
        household: f.household,
        pending,
        left,
        next,
        late,
        blocked: day < start || overdue && t.penalty == 0,
        due_date: end.to_string(),
        schedule,
        title: t.title.clone(),
        recovery: t.recovery.clone(),
        spent: t.spent,
    })
}
