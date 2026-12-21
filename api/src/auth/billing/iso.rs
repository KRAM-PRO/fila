//! Inbound ISO 20022 reports. Only reconciled receipts affect the local ledger.
//! Parsing an XML file does not authenticate its sender.
use super::*;
use sepa_reader::{AccountRef, CashEntry, EntryStatus, OriginalMessageType, PaymentStatus};
use std::collections::BTreeSet;

const NS: &str = "urn:iso:std:iso:20022:tech:xsd:";
const BAD: &str = "El XML no corresponde a un informe bancario admitido.";
const MISMATCH: &str =
    "La cuenta, la remesa, el mandato o el importe no coinciden con los del recibo.";
const LIMIT: &str = "Se admiten hasta 500 operaciones por archivo XML.";
const REVIEW: &str =
    "Hay referencias incompletas, repetidas o contradictorias. Revisa el informe con el banco.";

#[derive(Default)]
struct Item {
    reference: String,
    cents: i64,
    mandate: Option<String>,
    debtor: Option<String>,
    batch: Option<String>,
    code: String,
}
struct Booking {
    booked: String,
    id: String,
    total: i64,
    items: Vec<Item>,
}
#[derive(Default)]
struct File {
    format: String,
    kind: &'static str,
    entries: Vec<Booking>,
    skipped: usize,
}
fn known(s: &str) -> bool {
    s.len() == 16 && s.starts_with('F') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}
fn reason(s: &str) -> Result<String> {
    ensure(
        s.len() == 4 && s.bytes().all(|c| c.is_ascii_alphanumeric()),
        "Código bancario no reconocido.",
    )?;
    Ok(s.to_owned())
}
fn inspect(xml: &str) -> Result<String> {
    ensure(
        (1..=1048576).contains(&xml.len()),
        "Selecciona un XML de hasta 1 MiB.",
    )?;
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 50000,
            allow_dtd: false,
        },
    )
    .map_err(|_| invalid(BAD))?;
    let root = doc.root_element();
    let namespace = root
        .tag_name()
        .namespace()
        .and_then(|v| v.strip_prefix(NS))
        .ok_or_else(|| invalid(BAD))?;
    ensure(
        root.tag_name().name() == "Document"
            && root.children().filter(|n| n.is_element()).count() == 1,
        BAD,
    )?;
    for node in root.descendants().filter(|n| n.is_element()) {
        ensure(
            node.tag_name().namespace() == root.tag_name().namespace()
                && node.ancestors().take(33).count() <= 32,
            BAD,
        )?;
        let mut names = BTreeSet::new();
        for child in node.children().filter(|n| n.is_element()) {
            let field = child.tag_name().name();
            if matches!(
                field,
                "Amt"
                    | "Cd"
                    | "Dt"
                    | "DtTm"
                    | "OrgnlPmtInfId"
                    | "Btch"
                    | "NbOfTxs"
                    | "PmtInfId"
                    | "AmtDtls"
                    | "RtrInf"
                    | "TxAmt"
                    | "Ccy"
                    | "InstdAmt"
                    | "TxSts"
                    | "EndToEndId"
                    | "OrgnlEndToEndId"
                    | "OrgnlMsgId"
                    | "OrgnlMsgNmId"
                    | "MsgId"
                    | "CdtDbtInd"
                    | "Sts"
                    | "IBAN"
                    | "MndtId"
                    | "Acct"
                    | "BookgDt"
                    | "AcctSvcrRef"
                    | "Refs"
                    | "OrgnlGrpInfAndSts"
                    | "OrgnlTxRef"
                    | "GrpHdr"
                    | "OrgnlCtrlSum"
                    | "OrgnlNbOfTxs"
            ) {
                ensure(names.insert(field), REVIEW)?;
            }
        }
        ensure(
            node.tag_name().name() != "RvslInd" || matches!(node.text(), Some("false" | "0")),
            "Revisa los retrocesos con el banco antes de conciliar.",
        )?;
    }
    Ok(namespace.to_owned())
}
impl File {
    fn parse(xml: &str, creditor: &Creditor) -> Result<Self> {
        let mut file = Self {
            format: inspect(xml)?,
            ..Self::default()
        };
        match file.format.as_str() {
            "pain.002.001.10" => file.notices(xml, creditor)?,
            "camt.053.001.08" | "camt.053.001.02" | "camt.053.001.06" => {
                let d = sepa_reader::parse_camt053(xml).map_err(|_| invalid(BAD))?;
                ensure(d.financial_diagnostics().is_empty(), REVIEW)?;
                for v in d.statements {
                    file.bookings(v.account, v.entries, creditor)?;
                }
            }
            "camt.054.001.08" | "camt.054.001.02" => {
                let d = sepa_reader::parse_camt054(xml).map_err(|_| invalid(BAD))?;
                ensure(d.financial_diagnostics().is_empty(), REVIEW)?;
                for v in d.notifications {
                    file.bookings(v.account, v.entries, creditor)?;
                }
            }
            _ => {
                return Err(invalid(
                    "Usa pain.002.001.10 o un extracto o aviso camt.053 o camt.054 compatible.",
                ));
            }
        }
        let mut unique = BTreeSet::new();
        let mut lines = BTreeSet::new();
        for row in &file.entries {
            ensure(lines.insert(&row.id), REVIEW)?;
            for item in &row.items {
                ensure(
                    known(&item.reference) && unique.insert(&item.reference),
                    REVIEW,
                )?;
            }
        }
        ensure(unique.len() <= 500 && file.skipped <= 3000, LIMIT)?;
        ensure(
            !unique.is_empty() || file.skipped > 0,
            "El informe no contiene operaciones.",
        )?;
        Ok(file)
    }
    fn notices(&mut self, xml: &str, creditor: &Creditor) -> Result<()> {
        let d = sepa_reader::parse_pain002(xml).map_err(|_| invalid(BAD))?;
        ensure(d.financial_diagnostics().is_empty(), REVIEW)?;
        let returned = d.msg_id.starts_with("DA");
        let mut booked = String::new();
        if returned {
            booked = d
                .original_msg_id
                .get(..10)
                .ok_or_else(|| invalid(BAD))?
                .to_owned();
            date(&booked)?;
            self.kind = "return";
        } else {
            ensure(
                d.original_msg_type == Some(OriginalMessageType::DirectDebit),
                BAD,
            )?;
            self.kind = "reject";
        }
        let mut count = 0_i64;
        let mut total = 0_i64;
        for info in d.payment_info_statuses {
            if !returned && !info.transactions.is_empty() {
                ensure(
                    info.original_payment_info_id.as_deref() == Some(d.original_msg_id.as_str()),
                    MISMATCH,
                )?;
            }
            if info.transactions.is_empty() {
                self.skipped += 1;
            }
            for t in info.transactions {
                if !(t.status == Some(PaymentStatus::Rjct) || returned && t.status.is_none()) {
                    self.skipped += 1;
                    continue;
                }
                if let Some(acct) = t.original_creditor_iban {
                    ensure(acct.as_str() == creditor.iban, MISMATCH)?;
                }
                if let Some(id) = t.original_creditor_id {
                    ensure(id == creditor.identifier, MISMATCH)?;
                }
                let cents = t.original_amount_ct.ok_or_else(|| invalid(REVIEW))?;
                ensure(
                    cents > 0 && t.original_currency.as_deref() == Some("EUR"),
                    MISMATCH,
                )?;
                let reference = t.refs.end_to_end_id.ok_or_else(|| invalid(REVIEW))?;
                ensure(
                    t.reason_codes.len() == 1,
                    "Revisa los motivos de rechazo o devolución del informe.",
                )?;
                let item = Item {
                    reference: reference.clone(),
                    cents,
                    code: reason(t.reason_codes[0].as_code())?,
                    mandate: t.refs.mandate_id,
                    debtor: t.original_debtor_iban.map(|v| digest(v.as_str())),
                    batch: (!returned).then(|| d.original_msg_id.clone()),
                };
                count += 1;
                total = total.checked_add(cents).ok_or_else(|| invalid(BAD))?;
                self.entries.push(Booking {
                    id: reference,
                    booked: booked.clone(),
                    total: -cents,
                    items: vec![item],
                });
            }
        }
        if returned {
            ensure(
                d.original_number_of_transactions == Some(count as u64)
                    && d.original_control_sum_ct == Some(total)
                    && self.skipped == 0,
                "No cuadran el número de devoluciones o el importe declarado en el informe DA.",
            )?;
        }
        ensure(
            count > 0 || self.skipped > 0,
            "El aviso es de grupo. Revisa la remesa antes de cambiar recibos individuales.",
        )?;
        Ok(())
    }
    fn bookings(
        &mut self,
        account: AccountRef,
        entries: Vec<CashEntry>,
        creditor: &Creditor,
    ) -> Result<()> {
        ensure(
            account.iban.is_some_and(|v| v.as_str() == creditor.iban)
                && account.currency.as_deref().is_none_or(|v| v == "EUR"),
            MISMATCH,
        )?;
        self.kind = "statement";
        for e in entries {
            if e.status != EntryStatus::Booked
                || !e
                    .details
                    .iter()
                    .any(|d| d.refs.end_to_end_id.as_deref().is_some_and(known))
            {
                self.skipped += 1;
                continue;
            }
            let total = e.signed_ct().ok_or_else(|| invalid(BAD))?;
            ensure(
                total != 0
                    && e.amount.currency.as_deref() == Some("EUR")
                    && e.charges.is_none()
                    && e.details.len() <= 500,
                "Se requiere un movimiento contable en euros sin gastos agregados.",
            )?;
            let booked = e
                .booking_date_raw
                .as_deref()
                .and_then(|v| v.get(..10))
                .ok_or_else(|| invalid(BAD))?
                .to_owned();
            date(&booked)?;
            let id = e
                .account_servicer_ref
                .filter(|s| !s.trim().is_empty() && s.len() <= 70 && s != "NOTPROVIDED")
                .ok_or_else(|| invalid("Falta la referencia bancaria del apunte."))?;
            let mut items = Vec::new();
            let multiple = e.details.len() > 1;
            if let Some(count) = e.batch.as_ref().and_then(|b| b.transaction_count) {
                ensure(count == e.details.len() as u64, REVIEW)?;
            }
            let mut sum = 0_i64;
            for detail in e.details {
                let reference = detail
                    .refs
                    .end_to_end_id
                    .clone()
                    .ok_or_else(|| invalid(REVIEW))?;
                let batch_ids: BTreeSet<_> = [
                    e.batch.as_ref().and_then(|b| b.message_id.as_deref()),
                    e.batch.as_ref().and_then(|b| b.payment_info_id.as_deref()),
                    detail.refs.message_id.as_deref(),
                    detail.refs.payment_info_id.as_deref(),
                ]
                .into_iter()
                .flatten()
                .collect();
                ensure(
                    batch_ids.len() <= 1
                        && detail
                            .creditor_id
                            .as_ref()
                            .is_none_or(|v| v == &creditor.identifier),
                    MISMATCH,
                )?;
                let amount = if !multiple
                    && detail.amount.amount_raw.is_none()
                    && detail.amount.direction.is_none()
                {
                    total
                } else {
                    ensure(detail.amount.currency.as_deref() == Some("EUR"), MISMATCH)?;
                    detail.signed_ct().ok_or_else(|| invalid(REVIEW))?
                };
                ensure(
                    detail.charges.is_none()
                        && amount.signum() == total.signum()
                        && (amount < 0 || detail.return_reason.is_none()),
                    REVIEW,
                )?;
                sum = sum.checked_add(amount).ok_or_else(|| invalid(BAD))?;
                items.push(Item {
                    reference,
                    cents: amount.checked_abs().ok_or_else(|| invalid(BAD))?,
                    mandate: detail.refs.mandate_id,
                    debtor: detail.counterparty_iban.map(|v| digest(v.as_str())),
                    batch: batch_ids.first().map(|s| s.to_string()),
                    code: detail
                        .return_reason
                        .map(|v| reason(v.as_code()))
                        .transpose()?
                        .unwrap_or_default(),
                });
            }
            ensure(
                sum == total,
                "El desglose del apunte no coincide con su importe total.",
            )?;
            self.entries.push(Booking {
                id,
                booked,
                total,
                items,
            });
        }
        Ok(())
    }
}

impl Ledger<'_> {
    async fn checked_item(&mut self, account: &str, item: &Item) -> Result<Receipt> {
        let r = self.receipt(&item.reference).await?;
        ensure(
            !r.batch.is_empty()
                && r.method == "Domiciliación"
                && r.provider != gateway::debit::CHANNEL
                && r.cents == item.cents
                && item.batch.as_ref().is_none_or(|b| *b == r.batch),
            MISMATCH,
        )?;
        let (mandate,debtor):(String,String)=sqlx::query_as(
            "SELECT COALESCE(s.mandate_ref,''),COALESCE(s.debtor_digest,'') FROM debit_batch b LEFT JOIN debit_snapshot s ON s.org=b.org AND s.yr=b.yr AND s.batch=b.id AND s.ref=$5 WHERE b.org=$1 AND b.yr=$2 AND b.id=$3 AND b.account=$4 AND b.sent>0")
            .bind(self.org).bind(self.yr).bind(&r.batch).bind(account).bind(&r.reference).fetch_optional(&mut *self.c).await?.ok_or_else(||invalid(MISMATCH))?;
        ensure(
            item.mandate
                .as_ref()
                .is_none_or(|v| !mandate.is_empty() && *v == mandate)
                && item
                    .debtor
                    .as_ref()
                    .is_none_or(|v| !debtor.is_empty() && *v == debtor),
            MISMATCH,
        )?;
        Ok(r)
    }
    pub(super) async fn import_xml(
        &mut self,
        vault: &Vault,
        uid: &str,
        account: &str,
        text: &str,
        reason: &str,
    ) -> Result<Value> {
        let secret: String =
            sqlx::query_scalar("SELECT secret FROM bank_account WHERE org=$1 AND id=$2")
                .bind(self.org)
                .bind(account)
                .fetch_one(&mut *self.c)
                .await?;
        let creditor: Creditor = serde_json::from_slice(&vault.open(&secret)?).map_err(fail)?;
        let file = File::parse(text, &creditor)?;
        let mut rows = Vec::new();
        let fingerprint = digest(text);
        let mut duplicates = 0;
        for entry in &file.entries {
            if file.kind != "statement" {
                let item = &entry.items[0];
                let r = self.checked_item(account, item).await?;
                let count=sqlx::query("INSERT INTO bank_incident(org,yr,ref,account,report_digest,kind,code,uid,instant) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING")
                    .bind(self.org).bind(self.yr).bind(&r.reference).bind(account).bind(&fingerprint).bind(file.kind).bind(&item.code).bind(uid).bind(now()).execute(&mut *self.c).await?.rows_affected();
                if count == 0 {
                    let stored: (String, String) = sqlx::query_as(
                        "SELECT kind,code FROM bank_incident WHERE org=$1 AND yr=$2 AND ref=$3",
                    )
                    .bind(self.org)
                    .bind(self.yr)
                    .bind(&r.reference)
                    .fetch_one(&mut *self.c)
                    .await?;
                    ensure(
                        stored.0 == file.kind && stored.1 == item.code,
                        "El banco comunicó antes un motivo distinto para este recibo.",
                    )?;
                    duplicates += 1;
                    continue;
                }
                let already = matches!(r.status.as_str(), "cancelled" | "returned");
                if !already {
                    self.reject(&r, &format!("{} · {} · {reason}", file.format, item.code))
                        .await?;
                }
                rows.push(json!({"reference":r.reference,"household":r.household,"amount":entry.total,"code":item.code,"date":entry.booked,"effect":if already{"noted"}else if r.status=="confirmed"{"return"}else{"cancel"}}));
                continue;
            }
            let mut matched = Vec::new();
            let id = digest(&format!("camt|{account}|{}", entry.id));
            let mut prior = BTreeSet::new();
            for item in &entry.items {
                let r = self.checked_item(account, item).await?;
                let existing:Option<(String,String,i64,String,String)>=sqlx::query_as("SELECT l.id,l.booked,l.cents,l.account,l.origin FROM bank_allocation a JOIN bank_line l ON l.org=a.org AND l.id=a.line_id WHERE a.org=$1 AND a.yr=$2 AND a.ref=$3 AND a.direction=$4")
                    .bind(self.org).bind(self.yr).bind(&r.reference).bind(entry.total.signum()).fetch_optional(&mut *self.c).await?;
                if let Some((other, date, total, acct, origin)) = existing {
                    ensure(
                        acct == account
                            && date == entry.booked
                            && total == entry.total
                            && (origin == "N43" || other == id),
                        REVIEW,
                    )?;
                    prior.insert(other);
                } else {
                    matched.push(r);
                }
            }
            if !prior.is_empty() {
                ensure(prior.len() == 1 && matched.is_empty(), REVIEW)?;
                duplicates += entry.items.len();
                continue;
            }
            let possible:i64=sqlx::query_scalar("SELECT COUNT(*) FROM bank_line WHERE org=$1 AND account=$2 AND booked=$3 AND cents=$4 AND origin='N43' AND ref=''")
                .bind(self.org).bind(account).bind(&entry.booked).bind(entry.total).fetch_one(&mut *self.c).await?;
            ensure(
                possible == 0,
                "Hay un apunte Norma 43 pendiente con esta cuenta, fecha e importe. Revísalo primero.",
            )?;
            let label = if matched.len() == 1 {
                matched[0].reference.clone()
            } else {
                format!("{} recibos", matched.len())
            };
            let text = format!(
                "{} · {}",
                file.format,
                matched
                    .iter()
                    .map(|r| r.reference.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ")
            );
            let inserted=sqlx::query("INSERT INTO bank_line(org,yr,id,account,booked,cents,concept,origin) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
                .bind(self.org).bind(self.yr).bind(&id).bind(account).bind(&entry.booked).bind(entry.total).bind(vault.seal(text.as_bytes())?).bind(&file.format).execute(&mut *self.c).await?.rows_affected();
            ensure(
                inserted == 1,
                "La referencia bancaria del apunte ya existe con otro desglose.",
            )?;
            for (r, item) in matched.iter().zip(&entry.items) {
                let amount = r.cents * entry.total.signum();
                let effect = if amount < 0 {
                    ensure(
                        !item.code.is_empty(),
                        "El cargo no trae un motivo de devolución. Revisa el movimiento manualmente.",
                    )?;
                    if matches!(r.status.as_str(), "returned" | "cancelled") {
                        "noted"
                    } else if r.status == "confirmed" {
                        "return"
                    } else {
                        "cancel"
                    }
                } else if matches!(r.status.as_str(), "confirmed" | "waiting") {
                    "link"
                } else if r.rule == "delay" {
                    "wait"
                } else {
                    "confirm"
                };
                self.allocate(
                    &id,
                    account,
                    amount,
                    r,
                    &format!("{} · {} · {reason}", file.format, item.code),
                )
                .await?;
                rows.push(json!({"reference":r.reference,"household":r.household,"amount":amount,"code":item.code,"date":entry.booked,"effect":effect}));
            }
            self.finish_line(&id, &label).await?;
        }
        Ok(
            json!({"format":file.format,"rows":rows,"duplicates":duplicates,"skipped":file.skipped,"fingerprint":fingerprint}),
        )
    }
}
