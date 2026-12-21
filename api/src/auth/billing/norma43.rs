use super::*;
use std::collections::BTreeMap;

pub(super) enum Source {
    Manual(bool),
    Inbox(bool),
}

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
fn parse(text: &str, expected: Option<&str>) -> Result<Vec<Movement>> {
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
                let fingerprint = digest(&line[2..20]);
                ensure(
                    expected.is_none_or(|value| value == fingerprint),
                    "El extracto contiene otra cuenta. Descarga el fichero de la cuenta seleccionada o elige la importación multicuenta.",
                )?;
                current = Some(Account {
                    fingerprint,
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
fn references(note: &str) -> Vec<&str> {
    note.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
        .filter(|v| {
            v.starts_with("DEMO-") || v.starts_with("FILA-") || v.len() == 16 && v.starts_with('F')
        })
        .collect()
}
fn concept_text(vault: &Vault, raw: &str) -> Result<String> {
    String::from_utf8(vault.open(raw)?).map_err(fail)
}
impl Ledger<'_> {
    pub async fn reconcile(
        &mut self,
        vault: &Vault,
        line: &str,
        reference: &str,
        reason: &str,
    ) -> Result<()> {
        let (amount, account, concept): (i64, String, String) = sqlx::query_as(
            "SELECT cents,account,concept FROM bank_line WHERE org=$1 AND yr=$2 AND id=$3 AND ref=''",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(line)
        .fetch_one(&mut *self.c)
        .await?;
        let note = concept_text(vault, &concept)?;
        let ids = references(&note);
        ensure(
            ids.is_empty() || ids == [reference],
            "El concepto identifica una remesa u otro recibo. Revisa las referencias.",
        )?;
        let r = self.receipt(reference).await?;
        self.allocate(line, &account, amount, &r, reason).await?;
        self.finish_line(line, reference).await
    }
    pub(super) async fn finish_line(&mut self, line: &str, label: &str) -> Result<()> {
        let n =
            sqlx::query("UPDATE bank_line SET ref=$3 WHERE org=$1 AND id=$2 AND yr=$4 AND ref=''")
                .bind(self.org)
                .bind(line)
                .bind(label)
                .bind(self.yr)
                .execute(&mut *self.c)
                .await?
                .rows_affected();
        ensure(n == 1, "El movimiento ya está vinculado.")
    }
    pub(super) async fn allocate(
        &mut self,
        line: &str,
        account: &str,
        amount: i64,
        r: &Receipt,
        reason: &str,
    ) -> Result<()> {
        let reference = &r.reference;
        ensure(
            amount.abs() == r.cents
                && r.method != "Efectivo"
                && r.provider != gateway::debit::CHANNEL,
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
        let n = sqlx::query(
            "INSERT INTO bank_allocation VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        )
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
                self.bank_confirmation(r, reason).await?;
            }
        } else if matches!(r.status.as_str(), "cancelled" | "returned") {
            let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM bank_incident WHERE org=$1 AND yr=$2 AND ref=$3 AND account=$4")
                .bind(self.org).bind(self.yr).bind(reference).bind(account).fetch_one(&mut *self.c).await?;
            ensure(
                n == 1,
                "La devolución no tiene un aviso XML vinculado a esta cuenta.",
            )?;
        } else {
            ensure(
                matches!(r.status.as_str(), "confirmed" | "sent" | "waiting"),
                "Solo se puede devolver un cobro confirmado o enviado.",
            )?;
            self.reject(r, reason).await?;
        }
        Ok(())
    }
    pub(super) async fn grouped(
        &mut self,
        vault: &Vault,
        line: &str,
        batch: &str,
        reason: &str,
    ) -> Result<usize> {
        let (amount,account,booked,concept):(i64,String,String,String)=sqlx::query_as("SELECT cents,account,booked,concept FROM bank_line WHERE org=$1 AND yr=$2 AND id=$3 AND ref='' AND origin='N43'")
            .bind(self.org).bind(self.yr).bind(line).fetch_one(&mut *self.c).await?;
        let note = concept_text(vault, &concept)?;
        let ids = references(&note);
        ensure(
            ids == [batch] && amount > 0,
            "El concepto debe identificar una única remesa.",
        )?;
        let others: Vec<String> = sqlx::query_scalar("SELECT concept FROM bank_line WHERE org=$1 AND yr=$2 AND account=$3 AND booked=$4 AND cents=$5 AND id<>$6 AND origin='N43'")
            .bind(self.org).bind(self.yr).bind(&account).bind(&booked).bind(amount).bind(line).fetch_all(&mut *self.c).await?;
        for other in others {
            ensure(
                !references(&concept_text(vault, &other)?).contains(&batch),
                "Hay varios apuntes con esta referencia de remesa. Revisa el extracto antes de conciliar.",
            )?;
        }
        let qty:i64=sqlx::query_scalar("SELECT quantity FROM debit_batch WHERE org=$1 AND yr=$2 AND id=$3 AND account=$4 AND charge_date=$5 AND amount=$6 AND sent>0")
            .bind(self.org).bind(self.yr).bind(batch).bind(&account).bind(&booked).bind(amount).fetch_optional(&mut *self.c).await?.ok_or(invalid("Comprueba la fecha, la cuenta y el total de la remesa enviada."))?;
        let rows: Vec<Receipt> = sqlx::query_as(
            "SELECT * FROM receipt WHERE org=$1 AND yr=$2 AND batch=$3 ORDER BY ref",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(batch)
        .fetch_all(&mut *self.c)
        .await?;
        ensure(
            rows.len() as i64 == qty
                && rows.iter().map(|r| r.cents).sum::<i64>() == amount
                && rows.iter().all(|r| {
                    r.method == "Domiciliación"
                        && matches!(r.status.as_str(), "confirmed" | "sent" | "waiting")
                }),
            "Hay recibos anulados o diferencias en la remesa.",
        )?;
        for r in &rows {
            self.allocate(line, &account, r.cents, r, reason).await?;
        }
        self.finish_line(line, batch).await?;
        Ok(rows.len())
    }
    pub(super) async fn import(
        &mut self,
        vault: &Vault,
        raw: &str,
        source: Source,
        selected: Option<&str>,
    ) -> Result<Value> {
        let expected = match selected {
            Some(id) => Some(
                sqlx::query_scalar::<_, String>(
                    "SELECT fingerprint FROM bank_account WHERE org=$1 AND id=$2",
                )
                .bind(self.org)
                .bind(id)
                .fetch_optional(&mut *self.c)
                .await?
                .ok_or(invalid(
                    "La cuenta seleccionada no pertenece a esta cábila.",
                ))?,
            ),
            None => None,
        };
        let rows = parse(raw, expected.as_deref())?;
        let automated = matches!(source, Source::Inbox(_));
        let auto = matches!(source, Source::Manual(true) | Source::Inbox(true));
        let mut mentions: BTreeMap<String, usize> = BTreeMap::new();
        if automated {
            let account = selected.ok_or_else(denied)?;
            let (start, end): (String, String) =
                sqlx::query_as("SELECT begins,finishes FROM calendar WHERE org=$1 AND yr=$2")
                    .bind(self.org)
                    .bind(self.yr)
                    .fetch_one(&mut *self.c)
                    .await?;
            let today = OffsetDateTime::now_local()
                .map_err(fail)?
                .date()
                .to_string();
            ensure(
                rows.iter()
                    .all(|v| v.date >= start && v.date <= end && v.date <= today),
                "Hay apuntes futuros o fuera de la temporada. Revisa el periodo del extracto.",
            )?;
            if auto {
                // Count all references before the first insert. Repeated or
                // conflicting concepts should never be matched by file order.
                for row in &rows {
                    for key in references(&row.note) {
                        *mentions.entry(key.into()).or_default() += 1;
                    }
                }
                let previous:Vec<String>=sqlx::query_scalar("SELECT concept FROM bank_line WHERE org=$1 AND yr=$2 AND account=$3 AND ref=''")
                    .bind(self.org).bind(self.yr).bind(account).fetch_all(&mut *self.c).await?;
                for note in previous {
                    for key in references(&concept_text(vault, &note)?) {
                        if let Some(n) = mentions.get_mut(key) {
                            *n += 1;
                        }
                    }
                }
            }
        }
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
            let foreign:i64=sqlx::query_scalar("SELECT COUNT(*) FROM bank_line WHERE org=$1 AND account=$2 AND booked=$3 AND cents=$4 AND origin<>'N43'")
                .bind(self.org).bind(account).bind(&row.date).bind(row.cents).fetch_one(&mut *self.c).await?;
            if foreign > 0 {
                let refs = references(&row.note);
                if let [id] = refs.as_slice() {
                    let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM bank_line l
                        WHERE l.org=$1 AND l.yr=$2 AND l.account=$3 AND l.booked=$4 AND l.cents=$5 AND l.origin<>'N43' AND
                        (l.ref=$6 OR EXISTS (SELECT 1 FROM debit_batch b WHERE b.org=l.org AND b.yr=l.yr AND b.id=$6 AND b.amount=l.cents AND b.account=l.account AND b.charge_date=l.booked AND b.sent>0 AND
                        b.quantity=(SELECT COUNT(*) FROM bank_allocation a JOIN receipt r ON r.org=a.org AND r.yr=a.yr AND r.ref=a.ref WHERE a.org=l.org AND a.yr=l.yr AND a.line_id=l.id AND r.batch=b.id)))")
                        .bind(self.org).bind(self.yr).bind(account).bind(&row.date).bind(row.cents).bind(id).fetch_one(&mut *self.c).await?;
                    if n == 1 {
                        continue;
                    }
                }
                ensure(
                    foreign == 0,
                    "Posible duplicado de un extracto XML. Revisa los movimientos del mismo día e importe.",
                )?;
            }
            let n=sqlx::query("INSERT INTO bank_line(org,yr,id,account,booked,cents,concept) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(self.org).bind(self.yr).bind(&row.identity).bind(account).bind(&row.date).bind(row.cents).bind(vault.seal(row.note.as_bytes())?).execute(&mut *self.c).await?.rows_affected();
            if n == 0 {
                let prior: String =
                    sqlx::query_scalar("SELECT concept FROM bank_line WHERE org=$1 AND id=$2")
                        .bind(self.org)
                        .bind(&row.identity)
                        .fetch_one(&mut *self.c)
                        .await?;
                ensure(
                    concept_text(vault, &prior)? == row.note,
                    "El concepto ha cambiado en un apunte ya importado. Comprueba el extracto.",
                )?;
                continue;
            }
            added += 1;
            if auto {
                let refs = references(&row.note);
                if let [id] = refs.as_slice() {
                    if automated {
                        if row.cents <= 0 || mentions.get(*id) != Some(&1) {
                            continue;
                        }
                        // Only an exact positive line for a submitted debit
                        // on its scheduled day may change a receipt unattended.
                        let sent:i64=sqlx::query_scalar("SELECT COUNT(*) FROM receipt r JOIN debit_batch b ON b.org=r.org AND b.yr=r.yr AND b.id=r.batch
                          JOIN debit_submission s ON s.org=b.org AND s.yr=b.yr AND s.batch=b.id AND s.account=b.account
                          WHERE r.org=$1 AND r.yr=$2 AND r.ref=$3 AND b.account=$4 AND b.charge_date=$5 AND b.sent>0
                          AND r.status IN ('sent','confirmed','waiting') AND r.cents=$6 AND r.method='Domiciliación' AND r.provider<>'stripe_live_sepa'")
                          .bind(self.org).bind(self.yr).bind(id).bind(account).bind(&row.date).bind(row.cents).fetch_one(&mut *self.c).await?;
                        if sent != 1 {
                            continue;
                        }
                    }
                    let valid:i64=sqlx::query_scalar("SELECT count(*) FROM receipt r WHERE r.org=$1 AND r.yr=$2 AND r.ref=$3 AND r.cents=$4 AND r.method='Domiciliación' AND r.provider<>'stripe_live_sepa' AND
              (r.status IN ('confirmed','sent','waiting') OR (r.status='pending' AND $5=1) OR ($5=-1 AND r.status IN ('returned','cancelled') AND EXISTS (SELECT 1 FROM bank_incident i WHERE i.org=r.org AND i.yr=r.yr AND i.ref=r.ref AND i.account=$6)))
              AND (r.batch='' OR EXISTS (SELECT 1 FROM debit_batch b WHERE b.org=r.org AND b.yr=r.yr AND b.id=r.batch AND b.account=$6))
              AND NOT EXISTS (SELECT 1 FROM bank_allocation m WHERE m.org=r.org AND m.yr=r.yr AND m.ref=r.ref AND m.direction=$5)").bind(self.org).bind(self.yr).bind(id).bind(row.cents.abs()).bind(row.cents.signum()).bind(account).fetch_one(&mut *self.c).await?;
                    if valid == 1 {
                        self.reconcile(
                            vault,
                            &row.identity,
                            id,
                            if automated {
                                "Recepción Norma 43 · abono individual de remesa presentada"
                            } else {
                                "Norma 43 · referencia e importe exactos"
                            },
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
