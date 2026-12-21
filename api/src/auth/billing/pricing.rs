use super::*;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub from: i64,
    pub to: i64,
    pub cents: i64,
    pub bonus: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Group {
    label: String,
    count: i64,
    cents: i64,
    bonus: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Calculation {
    base: i64,
    base_award: i64,
    lines: Vec<Group>,
    discount: i64,
    discount_bp: i64,
    reduction: i64,
    pub due: i64,
    pub award: i64,
}

impl Rate {
    pub(super) fn validate_bands(&self) -> Result<()> {
        ensure(
            self.bands.len() <= 24 && (0..=10000).contains(&self.discount_bp),
            "Usa hasta 24 tramos y un descuento entre el 0 y el 100 %.",
        )?;
        for (i, b) in self.bands.iter().enumerate() {
            ensure(
                (0..=130).contains(&b.from)
                    && (b.from..=130).contains(&b.to)
                    && (0..=100000000).contains(&b.cents)
                    && (0..=1000000).contains(&b.bonus),
                "Revisa las edades, el suplemento y los puntos del tramo.",
            )?;
            ensure(
                self.bands[..i]
                    .iter()
                    .all(|other| other.to < b.from || other.from > b.to),
                "Los tramos de edad se solapan. Ambos extremos están incluidos.",
            )?;
        }
        Ok(())
    }

    fn calculate(&self, people: &[(i64, i64)], ages: &[(i64, i64)]) -> Result<Calculation> {
        self.validate()?;
        ensure(
            (self.min..=self.max).contains(&(people.len() as i64)),
            "La cantidad de integrantes activos no encaja en este tipo de cuota.",
        )?;
        let mut provided: BTreeMap<i64, i64> = ages.iter().copied().collect();
        ensure(
            ages.len() == provided.len() && ages.len() <= people.len(),
            "Revisa los integrantes y evita repetir edades para la misma ficha.",
        )?;
        let mut lines: Vec<Group> = vec![];
        let mut subtotal = self.base;
        let mut award = self.award;
        for &(id, minor) in people {
            let child = minor == 1;
            let affected = self
                .bands
                .iter()
                .any(|b| if child { b.from < 18 } else { b.to >= 18 });
            let band = if affected {
                let age = provided.remove(&id).ok_or(invalid(
                    "Indica la edad de cada integrante afectado por los tramos.",
                ))?;
                ensure(
                    (0..=130).contains(&age) && (age < 18) == child,
                    "La edad no coincide con la condición de mayor o menor de la ficha. Revisa los datos de la familia.",
                )?;
                self.bands.iter().find(|b| (b.from..=b.to).contains(&age))
            } else {
                None
            };
            let (label, cents, bonus) = match band {
                Some(b) => (format!("{}–{} años", b.from, b.to), b.cents, b.bonus),
                None if child => ("Menores".into(), self.minor, 0),
                None => ("Adultos".into(), self.adult, 0),
            };
            subtotal += cents;
            award += bonus;
            if let Some(line) = lines.iter_mut().find(|g| g.label == label) {
                line.count += 1;
            } else {
                lines.push(Group {
                    label,
                    count: 1,
                    cents,
                    bonus,
                });
            }
        }
        ensure(
            provided.is_empty(),
            "Se han indicado edades de fichas ajenas o sin tramo aplicable.",
        )?;
        let net = subtotal - self.discount;
        ensure(net > 0, "El descuento fijo agota el importe de la cuota.")?;
        // One rounding step for the whole family, in integer cents.
        let reduction = (net * self.discount_bp + 5000) / 10000;
        let due = net - reduction;
        ensure(
            (self
                .plans
                .iter()
                .copied()
                .max()
                .unwrap_or(0)
                .max(self.plan)
                .max(1)..=100000000)
                .contains(&due)
                && award <= 1000000,
            "El importe no admite esos plazos o el total de euros o puntos supera el límite.",
        )?;
        Ok(Calculation {
            base: self.base,
            base_award: self.award,
            lines,
            discount: self.discount,
            discount_bp: self.discount_bp,
            reduction,
            due,
            award,
        })
    }
}

pub(super) struct Estimate {
    pub rate: Rate,
    pub calculation: Calculation,
    pub approval: String,
}

impl Ledger<'_> {
    pub(super) async fn estimate(
        &mut self,
        household: i64,
        code: &str,
        ages: &[(i64, i64)],
        revision: i64,
    ) -> Result<Estimate> {
        let definition: String =
            sqlx::query_scalar("SELECT definition FROM tariff WHERE org=$1 AND code=$2")
                .bind(self.org)
                .bind(code)
                .fetch_one(&mut *self.c)
                .await?;
        let rate: Rate = serde_json::from_str(&definition).map_err(fail)?;
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM receipt WHERE org=$1 AND yr=$2 AND household=$3",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(household)
        .fetch_one(&mut *self.c)
        .await?;
        ensure(
            count == 0 && self.fee(household).await?.paid == 0,
            "Solo puedes cambiar el tipo antes del primer cobro.",
        )?;
        let people:Vec<(i64,i64)>=sqlx::query_as(
            "SELECT id,minor FROM roster WHERE org=$1 AND yr=$2 AND household=$3 AND enabled=1 ORDER BY id")
            .bind(self.org).bind(self.yr).bind(household).fetch_all(&mut *self.c).await?;
        ensure(
            people.first() == Some(&(household, 0)),
            "La familia necesita un responsable adulto activo.",
        )?;
        let calculation = rate.calculate(&people, ages)?;
        let approval = digest(
            &serde_json::to_string(&(self.org, self.yr, household, code, revision, &calculation))
                .map_err(fail)?,
        );
        Ok(Estimate {
            rate,
            calculation,
            approval,
        })
    }
}

pub(super) async fn preview(
    pool: &AnyPool,
    u: &User,
    org: &str,
    yr: i64,
    input: &Command,
) -> Output {
    let Action::Estimate {
        household,
        code,
        ages,
    } = &input.change
    else {
        return Err(denied());
    };
    let mut tx = pool.begin().await?;
    let rights = team::scope(&mut tx, u, org).await?;
    require(rights.admin && club::active(&mut tx, org).await? == yr)?;
    let revision: i64 = sqlx::query_scalar("SELECT data_rev FROM org_policy WHERE org=$1")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    ensure(
        revision == input.revision,
        "Hay cambios más recientes. Actualiza la pantalla.",
    )?;
    let mut l = Ledger {
        c: &mut tx,
        org,
        yr,
    };
    let estimate = l.estimate(*household, code, ages, revision).await?;
    Ok(Json(
        json!({"calculation":estimate.calculation,"approval":estimate.approval}),
    ))
}
