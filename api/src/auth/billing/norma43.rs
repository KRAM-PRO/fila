use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
struct Account {
    fingerprint: String,
    opening: i64,
    debits: i64,
    credits: i64,
    debit_sum: i64,
    credit_sum: i64,
    from: String,
    until: String,
    extra: usize,
}
pub(super) struct Movement {
    account: String,
    date: String,
    cents: i64,
    note: String,
    identity: String,
}
fn number(s: &str) -> Result<i64> {
    ensure(
        s.bytes().all(|v| v.is_ascii_digit()),
        "Campo numérico incorrecto en el extracto.",
    )?;
    s.parse()
        .map_err(|_| invalid("Número no válido en el extracto."))
}
fn signed(sign: &str, amount: &str) -> Result<i64> {
    let v = number(amount)?;
    match sign {
        "1" => Ok(-v),
        "2" => Ok(v),
        _ => Err(invalid("Signo contable desconocido.")),
    }
}
fn iso(s: &str) -> Result<String> {
    number(s)?;
    let v = format!("20{}-{}-{}", &s[..2], &s[2..4], &s[4..]);
    date(&v)?;
    Ok(v)
}
// Positions are characters of the single-byte AEB interchange, not UTF-8 bytes.
pub(super) fn parse(text: &str) -> Result<Vec<Movement>> {
    ensure(
        !text.is_empty() && text.len() <= 1024 * 1024,
        "El fichero debe ocupar entre 1 byte y 1 MB.",
    )?;
    let mut current: Option<Account> = None;
    let mut result: Vec<Movement> = Vec::new();
    let mut end = false;
    let mut seq = BTreeMap::new();
    let mut last = "";
    for (idx, row) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let orig: Vec<char> = row.chars().collect();
        ensure(
            !end && orig.len() == 80 && !row.chars().any(|c| c.is_control() || c == '\u{fffd}'),
            "Cada registro debe tener 80 posiciones y el 88 debe ser el último.",
        )?;
        let ascii: String = orig
            .iter()
            .map(|ch| if ch.is_ascii() { *ch } else { '?' })
            .collect();
        let line = ascii.as_str();
        let kind = &line[..2];
        let section = || invalid("Estructura incorrecta en el Cuaderno 43.");
        match kind {
            "11" => {
                ensure(
                    current.is_none()
                        && &line[47..50] == "978"
                        && matches!(&line[50..51], "1" | "2" | "3"),
                    "Cabecera no válida. Solo se admiten cuentas en euros.",
                )?;
                number(&line[2..20])?;
                let from = iso(&line[20..26])?;
                let until = iso(&line[26..32])?;
                ensure(from <= until, "El periodo del extracto no es válido.")?;
                current = Some(Account {
                    fingerprint: digest(&line[2..20]),
                    from,
                    until,
                    opening: signed(&line[32..33], &line[33..47])?,
                    ..Default::default()
                });
            }
            "22" => {
                let a = current.as_mut().ok_or_else(section)?;
                let booked = iso(&line[10..16])?;
                iso(&line[16..22])?;
                let cents = signed(&line[27..28], &line[28..42])?;
                ensure(
                    cents != 0 && booked >= a.from && booked <= a.until,
                    "Movimiento sin importe o fuera del periodo.",
                )?;
                if cents < 0 {
                    a.debits += 1;
                    a.debit_sum -= cents
                } else {
                    a.credits += 1;
                    a.credit_sum += cents
                }
                a.extra = 0;
                let base = digest(&format!(
                    "{}|{}",
                    a.fingerprint,
                    orig[6..].iter().collect::<String>()
                ));
                let index = seq.entry(base.clone()).or_insert(0);
                *index += 1;
                result.push(Movement {
                    account: a.fingerprint.clone(),
                    date: booked,
                    cents,
                    note: format!(
                        "{} {}",
                        orig[52..64].iter().collect::<String>().trim(),
                        orig[64..80].iter().collect::<String>().trim()
                    )
                    .trim()
                    .to_owned(),
                    identity: digest(&format!("{base}/{index}")),
                });
            }
            "23" => {
                let a = current.as_mut().ok_or_else(section)?;
                a.extra += 1;
                ensure(
                    matches!(last, "22" | "23")
                        && a.extra <= 5
                        && number(&line[2..4])? == a.extra as i64,
                    "Concepto complementario fuera de secuencia.",
                )?;
                let note = &mut result.last_mut().ok_or_else(section)?.note;
                for chunk in orig[4..].chunks(38) {
                    note.push(' ');
                    note.push_str(chunk.iter().collect::<String>().trim())
                }
            }
            "24" => {
                ensure(
                    matches!(last, "22" | "23") && &line[2..4] == "01",
                    "Equivalencia de divisa fuera de secuencia.",
                )?;
                number(&line[4..7])?;
                number(&line[7..21])?;
            }
            "33" => {
                let a = current.take().ok_or_else(section)?;
                ensure(
                    a.fingerprint == digest(&line[2..20])
                        && &line[73..76] == "978"
                        && a.debits == number(&line[20..25])?
                        && a.debit_sum == number(&line[25..39])?
                        && a.credits == number(&line[39..44])?
                        && a.credit_sum == number(&line[44..58])?
                        && a.opening + a.credit_sum - a.debit_sum
                            == signed(&line[58..59], &line[59..73])?,
                    "No cuadran la cuenta, los movimientos o el saldo final.",
                )?;
            }
            "88" => {
                ensure(
                    last == "33"
                        && current.is_none()
                        && &line[2..20] == "999999999999999999"
                        && number(&line[20..26])? == idx as i64,
                    "El cierre no coincide con el número de registros.",
                )?;
                end = true;
            }
            _ => return Err(section()),
        }
        last = match kind {
            "11" => "11",
            "22" => "22",
            "23" => "23",
            "24" => "24",
            "33" => "33",
            _ => "88",
        };
    }
    ensure(
        end && !result.is_empty() && result.len() <= 3000,
        "Extracto incompleto, vacío o con más de 3000 movimientos.",
    )?;
    Ok(result)
}
impl Ledger<'_> {
    pub async fn reconcile(&mut self, line: &str, reference: &str, reason: &str) -> Result<()> {
        let (amount, account): (i64, String) = sqlx::query_as(
            "SELECT cents,account FROM bank_line WHERE org=$1 AND yr=$2 AND id=$3 AND ref=''",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(line)
        .fetch_one(&mut *self.c)
        .await?;
        let r = self.receipt(reference).await?;
        ensure(
            amount.abs() == r.cents && r.method != "Efectivo",
            "Revisa el importe y el método del recibo.",
        )?;
        if !r.batch.is_empty() {
            let id: String = sqlx::query_scalar(
                "SELECT account FROM debit_batch WHERE org=$1 AND yr=$2 AND id=$3",
            )
            .bind(self.org)
            .bind(self.yr)
            .bind(&r.batch)
            .fetch_one(&mut *self.c)
            .await?;
            ensure(id == account, "La remesa pertenece a otra cuenta.")?;
        }
        let n =
            sqlx::query("INSERT INTO match_receipt VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
                .bind(self.org)
                .bind(self.yr)
                .bind(reference)
                .bind(amount.signum())
                .bind(line)
                .execute(&mut *self.c)
                .await?
                .rows_affected();
        ensure(n == 1, "Este recibo o este movimiento ya se conciliaron.")?;
        if amount > 0 {
            ensure(
                !matches!(r.status.as_str(), "cancelled" | "returned" | "prepared"),
                "Este recibo no admite abonos.",
            )?;
            if r.pending() && r.status != "waiting" {
                self.bank_confirmation(&r, reason).await?;
            }
        } else {
            ensure(
                matches!(r.status.as_str(), "confirmed" | "sent" | "waiting"),
                "Solo se puede devolver un cobro confirmado o enviado.",
            )?;
            self.reject(&r, reason).await?;
        }
        sqlx::query("UPDATE bank_line SET ref=$3 WHERE org=$1 AND id=$2")
            .bind(self.org)
            .bind(line)
            .bind(reference)
            .execute(&mut *self.c)
            .await?;
        Ok(())
    }
    pub async fn import(&mut self, vault: &Vault, raw: &str, auto: bool) -> Result<Value> {
        let rows = parse(raw)?;
        let total = rows.len();
        let mut matched = 0;
        let mut added = 0;
        let accounts: BTreeMap<String, String> = sqlx::query_as::<_, (String, String)>(
            "SELECT fingerprint,id FROM bank_account WHERE org=$1",
        )
        .bind(self.org)
        .fetch_all(&mut *self.c)
        .await?
        .into_iter()
        .collect();
        for row in rows {
            let account = accounts.get(&row.account).ok_or(invalid(
                "El extracto contiene una cuenta sin registrar en esta cábila.",
            ))?;
            let n=sqlx::query("INSERT INTO bank_line(org,yr,id,account,booked,cents,concept) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(self.org).bind(self.yr).bind(&row.identity).bind(account).bind(row.date).bind(row.cents).bind(vault.seal(row.note.as_bytes())?).execute(&mut *self.c).await?.rows_affected();
            if n == 0 {
                continue;
            }
            added += 1;
            if auto {
                let refs: Vec<_> = row
                    .note
                    .split(|ch: char| !ch.is_ascii_alphanumeric())
                    .filter(|v| v.len() == 16 && v.starts_with('F'))
                    .collect();
                if let [id] = refs.as_slice() {
                    let valid:i64=sqlx::query_scalar("SELECT count(*) FROM receipt r WHERE r.org=$1 AND r.yr=$2 AND r.ref=$3 AND r.cents=$4 AND r.method='Domiciliación' AND
              (r.status IN ('confirmed','sent','waiting') OR (r.status='pending' AND $5=1))
              AND (r.batch='' OR EXISTS (SELECT 1 FROM debit_batch b WHERE b.org=r.org AND b.yr=r.yr AND b.id=r.batch AND b.account=$6))
              AND NOT EXISTS (SELECT 1 FROM match_receipt m WHERE m.org=r.org AND m.yr=r.yr AND m.ref=r.ref AND m.direction=$5)").bind(self.org).bind(self.yr).bind(id).bind(row.cents.abs()).bind(row.cents.signum()).bind(account).fetch_one(&mut *self.c).await?;
                    if valid == 1 {
                        self.reconcile(
                            &row.identity,
                            id,
                            "Norma 43 · referencia e importe exactos",
                        )
                        .await?;
                        matched += 1;
                    }
                }
            }
        }
        Ok(json!({"added":added,"duplicates":total-added,"matched":matched}))
    }
}
