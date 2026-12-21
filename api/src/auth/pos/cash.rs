use super::*;

// All mutations run inside the source transaction, after locking org_policy.
// Cash is received on collection, even for receipts awaiting approval.
pub(crate) struct Desk<'a> {
    org: &'a str,
    yr: i64,
    uid: &'a str,
    rights: &'a team::Rights,
}

pub(crate) enum Source<'a> {
    Fee(&'a str),
    Member(&'a str, &'a str),
    Guest(&'a str),
    Entry(&'a str, &'a str),
}

impl Source<'_> {
    fn parts(&self) -> (&str, &str, Option<&str>) {
        match self {
            Self::Fee(k) => ("fee", k, None),
            Self::Member(k, m) => ("member", k, Some(*m).filter(|s| !s.is_empty())),
            Self::Guest(k) => ("guest", k, None),
            Self::Entry(k, m) => ("entry", k, Some(m)),
        }
    }
}

impl<'a> Desk<'a> {
    pub(crate) fn new(org: &'a str, yr: i64, user: &'a User, rights: &'a team::Rights) -> Self {
        Self {
            org,
            yr,
            uid: &user.uid,
            rights,
        }
    }

    fn allowed(&self, t: &Till, meeting: Option<&str>) -> bool {
        t.closed == 0
            && self.rights.cash
            && (self.rights.admin || t.operator == self.uid)
            && self.rights.at("cajero", &t.site, meeting)
    }

    pub(crate) async fn collect(
        &self,
        c: &mut AnyConnection,
        method: &str,
        till: Option<&str>,
        source: Source<'_>,
        cents: i64,
    ) -> Result<()> {
        if method != "Efectivo" {
            return ensure(till.is_none(), "Solo el efectivo se asigna a una caja.");
        }
        let config: Config = read(c, self.org, self.yr, "pos").await?;
        if !config.integrated {
            return ensure(
                till.is_none(),
                "Ha cambiado la configuración de caja. Actualiza la pantalla.",
            );
        }
        ensure(cents > 0, "Importe de caja no válido.")?;
        self.record(c, till, source, cents).await
    }

    pub(crate) async fn refund(
        &self,
        c: &mut AnyConnection,
        till: Option<&str>,
        source: Source<'_>,
    ) -> Result<()> {
        require(self.rights.admin)?;
        let (kind, key, _) = source.parts();
        let amount: Option<i64> = sqlx::query_scalar(
            "SELECT cents FROM till_cash WHERE org=$1 AND yr=$2 AND kind=$3 AND source=$4 AND reversal=0")
            .bind(self.org).bind(self.yr).bind(kind).bind(key).fetch_optional(&mut *c).await?;
        // Never retroactively move legacy receipts through a drawer.
        match amount {
            None => ensure(till.is_none(), "El cobro original quedó fuera de caja."),
            Some(cents) => self.record(c, till, source, -cents).await,
        }
    }

    async fn record(
        &self,
        c: &mut AnyConnection,
        till: Option<&str>,
        source: Source<'_>,
        cents: i64,
    ) -> Result<()> {
        let (kind, key, meeting) = source.parts();
        let id = till.ok_or(invalid("Selecciona una caja abierta para el efectivo."))?;
        let drawer: Till =
            sqlx::query_as("SELECT * FROM till WHERE org=$1 AND yr=$2 AND id=$3 AND closed=0")
                .bind(self.org)
                .bind(self.yr)
                .bind(id)
                .fetch_optional(&mut *c)
                .await?
                .ok_or(invalid(
                    "La caja ya no está disponible. Actualiza la pantalla.",
                ))?;
        require(self.allowed(&drawer, meeting))?;
        let written = sqlx::query(
            "INSERT INTO till_cash(org,yr,till,kind,source,instant,operator,cents,reversal)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(id)
        .bind(kind)
        .bind(key)
        .bind(now())
        .bind(self.uid)
        .bind(cents)
        .bind(i64::from(cents < 0))
        .execute(&mut *c)
        .await?
        .rows_affected();
        ensure(written == 1, "Esta operación ya se ha anotado en caja.")
    }

    // A correction must follow the original payment's drawer policy even
    // when the club has changed its settings since the disbursement.
    pub(crate) async fn expense(
        &self,
        c: &mut AnyConnection,
        till: Option<&str>,
        cents: i64,
        was_integrated: Option<bool>,
    ) -> Result<()> {
        require(self.rights.admin)?;
        let integrated = match was_integrated {
            Some(v) => v,
            None => {
                read::<Config>(c, self.org, self.yr, "pos")
                    .await?
                    .integrated
            }
        };
        if !integrated {
            return ensure(till.is_none(), "El pago se registra fuera de caja.");
        }
        let key = till.ok_or(invalid("Selecciona una caja abierta para el efectivo."))?;
        let drawer: Till =
            sqlx::query_as("SELECT * FROM till WHERE org=$1 AND yr=$2 AND id=$3 AND closed=0")
                .bind(self.org)
                .bind(self.yr)
                .bind(key)
                .fetch_optional(&mut *c)
                .await?
                .ok_or(invalid(
                    "La caja ya no está disponible. Actualiza la pantalla.",
                ))?;
        require(self.allowed(&drawer, None))?;
        if cents > 0 {
            ensure(
                expected(c, self.org, self.yr, &drawer).await? >= cents,
                "No hay suficiente efectivo previsto en la caja.",
            )?;
        }
        Ok(())
    }

    pub(super) async fn overview(
        &self,
        c: &mut AnyConnection,
        tills: &mut [Till],
    ) -> Result<Value> {
        let mut totals = totals(c, self.org, self.yr, "").await?;
        for t in tills {
            t.available = self.allowed(t, None);
            t.breakdown = totals.remove(&t.id).unwrap_or_default();
            if t.closed == 0 {
                t.expected = t.float_cents + t.breakdown.values().sum::<i64>();
            }
        }
        if !self.rights.admin {
            return Ok(Value::Null);
        }
        // Only administrators can reverse these documents. Never expose references
        // or the people behind transactions to other users of a shared till.
        let linked:Vec<(String,String)> = sqlx::query_as(
            "SELECT a.kind,a.source FROM till_cash a WHERE a.org=$1 AND a.yr=$2 AND a.kind IN ('fee','entry') AND a.reversal=0
             AND NOT EXISTS (SELECT 1 FROM till_cash b WHERE b.org=a.org AND b.yr=a.yr AND b.kind=a.kind AND b.source=a.source AND b.reversal=1)")
            .bind(self.org).bind(self.yr).fetch_all(c).await?;
        let mut result = Map::<String, Vec<String>>::new();
        for (kind, key) in linked {
            result.entry(kind).or_default().push(key);
        }
        Ok(json!(result))
    }
}

pub(super) async fn expected(c: &mut AnyConnection, o: &str, y: i64, drawer: &Till) -> Result<i64> {
    let amounts = totals(c, o, y, &drawer.id).await?;
    Ok(drawer.float_cents
        + amounts
            .get(&drawer.id)
            .into_iter()
            .flat_map(|m| m.values())
            .sum::<i64>())
}

async fn totals(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    id: &str,
) -> Result<Map<String, Map<String, i64>>> {
    // Signed components. Voided bar tickets are excluded. A refund may be paid
    // out of a different opening, even if the original has already closed.
    let rows: Vec<(String,String,i64)> = sqlx::query_as(
        "SELECT till, kind, CAST(SUM(cents) AS BIGINT) FROM (
            SELECT till,'bar' AS kind,cents FROM sale_ticket
                WHERE org=$1 AND yr=$2 AND ($3='' OR till=$3) AND till<>'' AND method='Efectivo' AND voided=0
            UNION ALL
            SELECT till, CASE WHEN reversal=1 THEN 'refund' ELSE kind END AS kind,cents FROM till_cash
                WHERE org=$1 AND yr=$2 AND ($3='' OR till=$3)
            UNION ALL
            SELECT till,'expense' AS kind,-cents FROM expense_payment
                WHERE org=$1 AND yr=$2 AND till IS NOT NULL AND ($3='' OR till=$3)
        ) AS movements GROUP BY till,kind")
        .bind(o).bind(y).bind(id).fetch_all(c).await?;
    let mut totals = Map::<String, Map<String, i64>>::new();
    for (till, kind, cents) in rows {
        totals.entry(till).or_default().insert(kind, cents);
    }
    Ok(totals)
}
