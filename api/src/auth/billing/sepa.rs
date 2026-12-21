use super::*;
use std::fmt::Write as _;
use time::macros::format_description;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Creditor {
    pub label: String,
    pub holder: String,
    pub iban: String,
    pub identifier: String,
    #[serde(default)]
    pub booking: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mandate {
    pub household: i64,
    pub holder: String,
    pub iban: String,
    pub reference: String,
    pub signed: String,
    pub evidence: String,
}
fn mod97(value: &str) -> bool {
    if !value.is_ascii() || value.len() < 5 {
        return false;
    }
    let mut rest = 0u32;
    for b in value.bytes().skip(4).chain(value.bytes().take(4)) {
        rest = match b {
            b'0'..=b'9' => (rest * 10 + (b - b'0') as u32) % 97,
            b'A'..=b'Z' => (rest * 100 + (b - b'A') as u32 + 10) % 97,
            _ => return false,
        };
    }
    rest == 1
}
pub(super) fn account(input: &str, local: bool) -> Result<String> {
    let i = input.replace(' ', "").to_ascii_uppercase();
    ensure(
        i.is_ascii()
            && (15..=34).contains(&i.len())
            && i.as_bytes()[..2].iter().all(u8::is_ascii_uppercase)
            && i.as_bytes()[2..4].iter().all(u8::is_ascii_digit)
            && mod97(&i),
        "IBAN no válido. Revisa los dígitos de control.",
    )?;
    if local || i.starts_with("ES") {
        ensure(
            i.starts_with("ES") && i.len() == 24 && i[4..].bytes().all(|v| v.is_ascii_digit()),
            "La cuenta de cobro debe tener un IBAN español válido.",
        )?;
    }
    Ok(i)
}
fn xml(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn money(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}
pub(super) fn valid_holder(s: &str) -> Result<()> {
    ensure(
        (2..=70).contains(&s.trim().chars().count()) && !s.chars().any(char::is_control),
        "El titular debe tener entre 2 y 70 caracteres.",
    )
}
pub(super) fn mandate_reference(input: &str) -> Result<String> {
    let reference = input.trim().to_ascii_uppercase();
    ensure(
        (1..=35).contains(&reference.len())
            && reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b)),
        "Revisa la referencia de mandato recurrente.",
    )?;
    Ok(reference)
}
impl Ledger<'_> {
    pub async fn add_account(&mut self, vault: &Vault, mut creditor: Creditor) -> Result<()> {
        name(&creditor.label)?;
        valid_holder(&creditor.holder)?;
        creditor.iban = account(&creditor.iban, true)?;
        let v = &creditor.iban;
        let key = digest(&format!("{}{}", &v[4..12], &v[14..]));
        creditor.identifier = creditor.identifier.trim().to_ascii_uppercase();
        let id = &creditor.identifier;
        ensure(
            id.len() == 16
                && id.starts_with("ES")
                && id.bytes().all(|c| c.is_ascii_alphanumeric())
                && id[2..4].bytes().all(|v| v.is_ascii_digit())
                && mod97(&format!("{}{}", &id[..4], &id[7..])),
            "Identificador de acreedor español no válido.",
        )?;
        let booking = creditor.booking.as_deref().unwrap_or("single");
        ensure(
            matches!(booking, "single" | "group" | "contract"),
            "Tipo de apunte no disponible.",
        )?;
        let secret = vault.seal(&serde_json::to_vec(&creditor).map_err(fail)?)?;
        let n = sqlx::query(
            "INSERT INTO bank_account(org,id,label,fingerprint,ending,secret,booking) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
        )
        .bind(self.org)
        .bind(Uuid::new_v4().to_string())
        .bind(creditor.label.trim())
        .bind(key)
        .bind(&v[20..])
        .bind(secret)
        .bind(booking)
        .execute(&mut *self.c)
        .await?
        .rows_affected();
        ensure(n == 1, "Esta cuenta ya está registrada.")
    }
    pub async fn mandate(&mut self, vault: &Vault, mut m: Mandate) -> Result<()> {
        self.fee(m.household).await?;
        valid_holder(&m.holder)?;
        m.iban = account(&m.iban, false)?;
        m.reference = mandate_reference(&m.reference)?;
        ensure(
            date(&m.signed)? <= today() && (3..=150).contains(&m.evidence.trim().len()),
            "Revisa la referencia, la firma y el justificante externo del mandato.",
        )?;
        let secret = vault.seal(&serde_json::to_vec(&m).map_err(fail)?)?;
        let n =
            sqlx::query("INSERT INTO mandate VALUES($1,$2,$3,$4,$5,$6,0) ON CONFLICT DO NOTHING")
                .bind(self.org)
                .bind(m.household)
                .bind(&m.reference)
                .bind(m.signed)
                .bind(&m.iban[m.iban.len() - 4..])
                .bind(secret)
                .execute(&mut *self.c)
                .await?
                .rows_affected();
        ensure(n == 1, "La referencia de mandato ya existe.")?;
        sqlx::query("UPDATE mandate SET revoked=1 WHERE org=$1 AND household=$2 AND reference<>$3")
            .bind(self.org)
            .bind(m.household)
            .bind(m.reference)
            .execute(&mut *self.c)
            .await?;
        Ok(())
    }
    pub async fn build(
        &mut self,
        vault: &Vault,
        account: &str,
        charge_date: &str,
        refs: Vec<String>,
    ) -> Result<Value> {
        ensure(
            !refs.is_empty() && refs.len() <= 500 && date(charge_date)? >= today(),
            "Elige entre 1 y 500 recibos y una fecha de cobro válida.",
        )?;
        let (raw, booking): (String, String) =
            sqlx::query_as("SELECT secret,booking FROM bank_account WHERE org=$1 AND id=$2")
                .bind(self.org)
                .bind(account)
                .fetch_one(&mut *self.c)
                .await?;
        let creditor: Creditor = serde_json::from_slice(&vault.open(&raw)?).map_err(fail)?;
        let production = local(self.c).await?;
        let prefix = if production { "FILA" } else { "DEMO" };
        let concept = if production {
            "CUOTA FILA"
        } else {
            "DEMO FILA"
        };
        let id = format!("{prefix}-{}", &Uuid::new_v4().simple().to_string()[..24]);
        let mut total = 0;
        let grouping = match booking.as_str() {
            "group" => "<BtchBookg>true</BtchBookg>",
            "contract" => "",
            _ => "<BtchBookg>false</BtchBookg>",
        };
        let mut snapshots = Vec::new();
        let mut lines = String::new();
        for reference in &refs {
            let r = self.receipt(reference).await?;
            ensure(
                r.method == "Domiciliación"
                    && r.provider != gateway::debit::CHANNEL
                    && r.status == "pending"
                    && r.batch.is_empty(),
                "El recibo no admite una nueva remesa.",
            )?;
            let raw: String = sqlx::query_scalar(
                "SELECT m.secret FROM mandate m LEFT JOIN mandate_request q ON q.org=m.org AND q.reference=m.reference
                 WHERE m.org=$1 AND m.household=$2 AND m.revoked=0
                 AND (q.reference IS NULL OR (q.status='active' AND q.account=$3 AND q.household=m.household))",
            )
            .bind(self.org)
            .bind(r.household)
            .bind(account)
            .fetch_optional(&mut *self.c)
            .await?
            .ok_or(invalid("Falta un mandato activo para la familia en esta cuenta de cobro."))?;
            let m: Mandate = serde_json::from_slice(&vault.open(&raw)?).map_err(fail)?;
            snapshots.push((reference, m.reference.clone(), digest(&m.iban)));
            total += r.cents;
            write!(lines,"<DrctDbtTxInf><PmtId><EndToEndId>{}</EndToEndId></PmtId><InstdAmt Ccy=\"EUR\">{}</InstdAmt><DrctDbtTx><MndtRltdInf><MndtId>{}</MndtId><DtOfSgntr>{}</DtOfSgntr></MndtRltdInf></DrctDbtTx><DbtrAgt><FinInstnId><Othr><Id>NOTPROVIDED</Id></Othr></FinInstnId></DbtrAgt><Dbtr><Nm>{}</Nm></Dbtr><DbtrAcct><Id><IBAN>{}</IBAN></Id></DbtrAcct><RmtInf><Ustrd>{concept} {} {}</Ustrd></RmtInf></DrctDbtTxInf>",
          xml(reference),money(r.cents),xml(&m.reference),m.signed,xml(&m.holder),m.iban,self.yr,xml(reference)).map_err(fail)?;
            sqlx::query(
                "UPDATE receipt SET status='prepared',batch=$4 WHERE org=$1 AND yr=$2 AND ref=$3",
            )
            .bind(self.org)
            .bind(self.yr)
            .bind(reference)
            .bind(&id)
            .execute(&mut *self.c)
            .await?;
        }
        let stamp = OffsetDateTime::now_utc()
            .format(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
            ))
            .map_err(fail)?;
        let holder = xml(&creditor.holder);
        let qty = refs.len() as i64;
        let amount = money(total);
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.008.001.08"><CstmrDrctDbtInitn>
<GrpHdr><MsgId>{id}</MsgId><CreDtTm>{stamp}</CreDtTm><NbOfTxs>{qty}</NbOfTxs><CtrlSum>{amount}</CtrlSum><InitgPty><Nm>{holder}</Nm></InitgPty></GrpHdr>
<PmtInf><PmtInfId>{id}</PmtInfId><PmtMtd>DD</PmtMtd>{grouping}<NbOfTxs>{qty}</NbOfTxs><CtrlSum>{amount}</CtrlSum>
<PmtTpInf><SvcLvl><Cd>SEPA</Cd></SvcLvl><LclInstrm><Cd>CORE</Cd></LclInstrm><SeqTp>RCUR</SeqTp></PmtTpInf>
<ReqdColltnDt>{charge_date}</ReqdColltnDt><Cdtr><Nm>{holder}</Nm></Cdtr><CdtrAcct><Id><IBAN>{}</IBAN></Id></CdtrAcct>
<CdtrAgt><FinInstnId><Othr><Id>NOTPROVIDED</Id></Othr></FinInstnId></CdtrAgt><ChrgBr>SLEV</ChrgBr>
<CdtrSchmeId><Id><PrvtId><Othr><Id>{}</Id><SchmeNm><Prtry>SEPA</Prtry></SchmeNm></Othr></PrvtId></Id></CdtrSchmeId>
{lines}</PmtInf></CstmrDrctDbtInitn></Document>"#,
            creditor.iban, creditor.identifier
        );
        sqlx::query("INSERT INTO debit_batch VALUES($1,$2,$3,$4,$5,$6,$7,0,$8)")
            .bind(self.org)
            .bind(self.yr)
            .bind(&id)
            .bind(account)
            .bind(charge_date)
            .bind(total)
            .bind(qty)
            .bind(vault.seal(document.as_bytes())?)
            .execute(&mut *self.c)
            .await?;
        for (reference, mandate, debtor) in snapshots {
            sqlx::query("INSERT INTO debit_snapshot VALUES($1,$2,$3,$4,$5,$6)")
                .bind(self.org)
                .bind(self.yr)
                .bind(reference)
                .bind(&id)
                .bind(mandate)
                .bind(debtor)
                .execute(&mut *self.c)
                .await?;
        }
        Ok(json!({"id":id,"xml":document}))
    }
    pub async fn batch(&mut self, id: &str, send: bool, reason: &str) -> Result<()> {
        let rows: Vec<Receipt> = sqlx::query_as(
            "SELECT * FROM receipt WHERE org=$1 AND yr=$2 AND batch=$3 AND status='prepared'",
        )
        .bind(self.org)
        .bind(self.yr)
        .bind(id)
        .fetch_all(&mut *self.c)
        .await?;
        ensure(!rows.is_empty(), "La remesa ya se ha procesado.")?;
        if send {
            let updated=sqlx::query(
                "UPDATE debit_batch SET sent=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND sent=0 AND quantity=$5 AND amount=$6",
            )
            .bind(self.org)
            .bind(self.yr)
            .bind(id)
            .bind(now()).bind(rows.len() as i64).bind(rows.iter().map(|r|r.cents).sum::<i64>())
            .execute(&mut *self.c)
            .await?.rows_affected();
            ensure(
                updated == 1,
                "Los recibos disponibles no coinciden con la remesa preparada.",
            )?;
            for mut r in rows {
                self.status(&r, "sent", reason, 0).await?;
                if r.rule == "sent" {
                    r.status = "sent".into();
                    self.confirm(&r, reason, &Uuid::new_v4().to_string(), "")
                        .await?;
                }
            }
        } else {
            sqlx::query("UPDATE receipt SET batch='',status='pending' WHERE org=$1 AND yr=$2 AND batch=$3 AND status='prepared'").bind(self.org).bind(self.yr).bind(id).execute(&mut *self.c).await?;
            sqlx::query(
                "UPDATE debit_batch SET sent=-1 WHERE org=$1 AND yr=$2 AND id=$3 AND sent=0",
            )
            .bind(self.org)
            .bind(self.yr)
            .bind(id)
            .execute(&mut *self.c)
            .await?;
        }
        Ok(())
    }
}
