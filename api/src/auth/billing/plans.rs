use super::*;
use time::Duration;

#[derive(Serialize)]
pub struct Choice {
    plan: i64,
    schedule: Vec<(String, i64)>,
}

impl Rate {
    pub(super) fn allowed_plans(&self) -> Result<Vec<i64>> {
        ensure(
            self.plans.len() <= 25 && self.plans.iter().all(|n| (0..=24).contains(n)),
            "Las alternativas deben ser aportaciones libres, pago único o hasta 24 plazos.",
        )?;
        let mut choices = self.plans.clone();
        choices.push(self.plan);
        choices.sort_unstable();
        choices.dedup();
        if choices.len() == 1 {
            choices.clear();
        }
        Ok(choices)
    }
}

impl Terms {
    fn open_for_selection(&self) -> Result<bool> {
        if self.plan_options == "[]" {
            return Ok(false);
        }
        let end = if self.extension.is_empty() {
            &self.closes
        } else {
            &self.extension
        };
        Ok(today() <= date(end)?.saturating_add(Duration::days(self.grace)))
    }
    fn choices(&self) -> Result<Vec<i64>> {
        let plans: Vec<i64> = serde_json::from_str(&self.plan_options).map_err(fail)?;
        ensure(
            plans.iter().all(|n| (0..=24).contains(n)),
            "Revisa las alternativas de pago de la cuota.",
        )?;
        Ok(plans)
    }

    pub(super) fn calendars(&self, season: &Season, fee: &Fee) -> Result<Vec<Choice>> {
        if !self.open_for_selection()? || fee.paid != 0 {
            return Ok(Vec::new());
        }
        let mut options = vec![];
        for plan in self.choices()? {
            let alternative = Terms {
                plan,
                ..self.clone()
            };
            let schedule = quote(&alternative, season, fee, 0, today())?.schedule;
            options.push(Choice { plan, schedule });
        }
        Ok(options)
    }
}

pub(super) async fn select(
    pool: &AnyPool,
    user: &User,
    org: &str,
    yr: i64,
    revision: i64,
    household: i64,
    plan: i64,
) -> Output {
    require(user.terminal.is_empty())?;
    let mut tx = pool.begin().await?;
    let rights = ops::lock(&mut tx, org, yr, user, revision).await?;
    require(rights.admin || (rights.wallet && rights.member == household && household > 0))?;
    let active:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND household=$3 AND id=$3 AND enabled=1 AND minor=0")
        .bind(org).bind(yr).bind(household).fetch_one(&mut *tx).await?;
    require(active == 1)?;
    let mut ledger = Ledger {
        c: &mut tx,
        org,
        yr,
    };
    let terms = ledger.terms(household).await?;
    let fee = ledger.fee(household).await?;
    ensure(
        terms.open_for_selection()? && terms.choices()?.contains(&plan) && plan != terms.plan,
        "Elige otro de los planes ofrecidos antes de que venza la cuota.",
    )?;
    ensure(
        fee.paid == 0 && fee.due >= plan.max(1),
        "La cuota ya tiene pagos o no admite esos plazos.",
    )?;
    let n = sqlx::query(
        "UPDATE fee_terms SET plan=$4 WHERE org=$1 AND yr=$2 AND household=$3 AND plan=$5
         AND NOT EXISTS(SELECT 1 FROM receipt WHERE org=$1 AND yr=$2 AND household=$3)",
    )
    .bind(org)
    .bind(yr)
    .bind(household)
    .bind(plan)
    .bind(terms.plan)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    ensure(
        n == 1,
        "El primer recibo fija el calendario de pago, aunque esté pendiente de confirmación.",
    )?;
    let label = |v| match v {
        0 => "aportaciones libres".to_owned(),
        1 => "pago único".to_owned(),
        _ => format!("{v} plazos"),
    };
    audit(
        &mut tx,
        &user.uid,
        org,
        &format!(
            "Cuota #{household} · temporada {yr} · de {} a {}",
            label(terms.plan),
            label(plan)
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true,"plan":plan})))
}
