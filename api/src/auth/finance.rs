use super::{ops::*, *};
mod expenses;
use crate::write::ensure;
pub(crate) use expenses::{document, settled};
use std::collections::BTreeMap as Map;
#[derive(Serialize, Deserialize)]
struct Plan {
    double: bool,
    #[serde(default)]
    payable: String,
    accounts: Map<String, String>,
    budgets: Map<String, i64>,
}
impl Default for Plan {
    fn default() -> Self {
        let accounts = [
            ("100", "Fondo inicial"),
            ("400", "Proveedores"),
            ("570", "Caja"),
            ("572", "Banco"),
            ("600", "Compras"),
            ("629", "Otros gastos"),
            ("6291", "Reembolsos"),
            ("700", "Cuotas"),
            ("701", "Barra"),
            ("702", "Recargas"),
            ("703", "Entradas"),
            ("740", "Subvenciones"),
            ("741", "Patrocinios"),
            ("742", "Donaciones"),
        ]
        .into_iter()
        .map(|(a, b)| (a.into(), b.into()))
        .collect();
        Self {
            double: false,
            payable: String::new(),
            accounts,
            budgets: Map::new(),
        }
    }
}
#[derive(FromRow, Serialize, Default)]
struct Entry {
    id: String,
    instant: i64,
    actor: String,
    label: String,
    debit: String,
    credit: String,
    cents: i64,
    status: String,
    source: String,
    reviewer: String,
    reviewed: i64,
    reversal: String,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Mode {
        double: bool,
    },
    Account {
        code: String,
        label: String,
    },
    Budget {
        code: String,
        cents: i64,
    },
    Post {
        label: String,
        debit: String,
        credit: String,
        cents: i64,
    },
    Request {
        label: String,
        cents: i64,
        proof: Option<expenses::Proof>,
    },
    Withdraw {
        id: String,
    },
    PayClaim {
        id: String,
        cents: i64,
        method: String,
        reference: String,
        till: Option<String>,
    },
    UndoPayment {
        id: String,
        reason: String,
        till: Option<String>,
    },
    Review {
        id: String,
        approve: bool,
        #[serde(default)]
        reason: String,
    },
    Reverse {
        id: String,
        reason: String,
    },
    Sync,
    Close,
    Reopen {
        reason: String,
    },
}
fn note(v: &str) -> Result<String> {
    let s = v.trim();
    ensure(
        (3..=200).contains(&s.chars().count()),
        "Escribe un concepto de 3 a 200 caracteres.",
    )?;
    Ok(s.into())
}
fn amount(v: i64) -> Result<()> {
    ensure((1..=99999999999).contains(&v), "Importe no válido.")
}
async fn insert(c: &mut AnyConnection, o: &str, y: i64, u: &User, e: &Entry) -> Result<()> {
    let key = if e.id.is_empty() { id() } else { e.id.clone() };
    sqlx::query("INSERT INTO journal(org,yr,id,instant,actor,label,debit,credit,cents,status,source,reversal) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)").bind(o).bind(y).bind(key).bind(now()).bind(&u.uid).bind(&e.label).bind(&e.debit).bind(&e.credit).bind(e.cents).bind(&e.status).bind(&e.source).bind(&e.reversal).execute(c).await?;
    Ok(())
}
async fn journal(c: &mut AnyConnection, o: &str, y: i64) -> Result<Vec<Entry>> {
    Ok(
        sqlx::query_as("SELECT * FROM journal WHERE org=$1 AND yr=$2 ORDER BY instant DESC,id")
            .bind(o)
            .bind(y)
            .fetch_all(c)
            .await?,
    )
}
fn balance(entries: &[Entry]) -> Map<String, i64> {
    let mut totals: Map<String, i64> = Map::new();
    for e in entries.iter().filter(|e| e.status == "posted") {
        *totals.entry(e.debit.clone()).or_default() += e.cents;
        *totals.entry(e.credit.clone()).or_default() -= e.cents;
    }
    totals
}
// Compare net source totals with previously posted amounts. Refunds produce inverse postings.
async fn changes(c: &mut AnyConnection, o: &str, y: i64, entries: &[Entry]) -> Result<Vec<Entry>> {
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT bucket,method,CAST(SUM(cents) AS BIGINT) FROM (
 SELECT '700' AS bucket,method,cents FROM receipt WHERE org=$1 AND yr=$2 AND status='confirmed'
 UNION ALL SELECT '701',method,cents FROM sale_ticket WHERE org=$1 AND yr=$2 AND voided=0
 UNION ALL SELECT '702',method,cents FROM point_movement WHERE org=$1 AND yr=$2 AND kind='Recarga'
 UNION ALL SELECT '702',method,cents FROM visitor_move WHERE org=$1 AND yr=$2 AND cents>0
 UNION ALL SELECT '703',method,cents FROM event_pass WHERE org=$1 AND yr=$2 AND revoked=0
 ) AS flows GROUP BY bucket,method",
    )
    .bind(o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?;
    let mut sums: Map<(String, String), i64> = Map::new();
    for (code, method, cents) in rows {
        *sums
            .entry((
                if method == "Efectivo" {
                    "570".into()
                } else {
                    "572".into()
                },
                code,
            ))
            .or_default() += cents;
    }
    for a in inventory::Stock::load(c, o, y)
        .await?
        .orders
        .iter()
        .filter(|v| v.received() > 0)
    {
        *sums.entry(("600".into(), "400".into())).or_default() += a.net_cost();
        *sums.entry(("400".into(), "572".into())).or_default() += a.net_paid();
    }
    for e in entries.iter().filter(|e| !e.source.is_empty()) {
        if let Some((a, b)) = e.source.split_once('/') {
            *sums.entry((a.into(), b.into())).or_default() -=
                if a == e.debit { e.cents } else { -e.cents };
        }
    }
    let plan = Plan::default();
    let mut out = vec![];
    for ((debit, credit), amount) in sums {
        if amount == 0 {
            continue;
        }
        let source = format!("{debit}/{credit}");
        let label = format!(
            "{} · {} / {}",
            if amount > 0 { "Operativa" } else { "Ajuste" },
            plan.accounts[&debit],
            plan.accounts[&credit]
        );
        let (debit, credit) = if amount > 0 {
            (debit, credit)
        } else {
            (credit, debit)
        };
        out.push(Entry {
            debit,
            credit,
            source,
            label,
            cents: amount.abs(),
            status: "posted".into(),
            ..Entry::default()
        });
    }
    Ok(out)
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty())?;
    let mut c = pool.begin().await?;
    let r = ops::lock(&mut c, &o, y, &u, input.revision).await?;
    require(
        r.admin
            || matches!(
                input.change,
                Change::Request { .. } | Change::Withdraw { .. }
            ) && r.wallet
                && r.member > 0,
    )?;
    if !r.admin {
        let allowed:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND minor=0 AND enabled=1").bind(&o).bind(y).bind(r.member).fetch_one(&mut *c).await?;
        require(allowed == 1)?
    }
    let mut plan: Plan = read(&mut c, &o, y, "finance").await?;
    let closed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ledger_close WHERE org=$1 AND yr=$2 AND reopened=0",
    )
    .bind(&o)
    .bind(y)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        (closed == 1) == matches!(input.change, Change::Reopen { .. }),
        "Revisa si el ejercicio está cerrado.",
    )?;
    let ctx = expenses::Context {
        org: &o,
        year: y,
        user: &u,
        rights: &r,
        vault: &vault,
    };
    let mut record = String::new();
    let msg = match input.change {
        Change::Mode { double } => {
            plan.double = double;
            "Modo contable"
        }
        Change::Account { label, code } => {
            ensure(
                (3..=10).contains(&code.len())
                    && code.bytes().all(|v| v.is_ascii_digit())
                    && !plan.accounts.contains_key(&code),
                "Usa un código contable nuevo de 3 a 10 cifras.",
            )?;
            plan.accounts.insert(code, note(&label)?);
            "Alta de cuenta"
        }
        Change::Budget { code, cents } => {
            ensure(
                (0..=99999999999).contains(&cents)
                    && plan.accounts.contains_key(&code)
                    && code.starts_with(['6', '7']),
                "Revisa el presupuesto y la cuenta de ingresos o gastos.",
            )?;
            plan.budgets.insert(code, cents);
            "Presupuesto"
        }
        Change::Post {
            debit,
            credit,
            cents,
            label,
        } => {
            amount(cents)?;
            ensure(
                debit != credit
                    && plan.accounts.contains_key(&debit)
                    && plan.accounts.contains_key(&credit),
                "Revisa las cuentas de debe y haber.",
            )?;
            insert(
                &mut c,
                &o,
                y,
                &u,
                &Entry {
                    debit,
                    credit,
                    cents,
                    label: note(&label)?,
                    status: "posted".into(),
                    ..Entry::default()
                },
            )
            .await?;
            "Asiento manual"
        }
        Change::Request {
            label,
            cents,
            proof,
        } => {
            record = ctx.request(&mut c, &label, cents, proof).await?;
            "Solicitud de reembolso"
        }
        Change::Review {
            id,
            approve,
            reason,
        } => {
            ctx.review(&mut c, &mut plan, &id, approve, &reason).await?;
            record = id;
            if approve {
                "Reembolso aprobado"
            } else {
                "Reembolso rechazado"
            }
        }
        Change::Withdraw { id } => {
            ctx.withdraw(&mut c, &id).await?;
            record = id;
            "Retirada de solicitud de reembolso"
        }
        Change::PayClaim {
            id,
            cents,
            method,
            reference,
            till,
        } => {
            record = ctx
                .pay(&mut c, &id, cents, &method, &reference, till.as_deref())
                .await?;
            "Pago de reembolso"
        }
        Change::UndoPayment { id, reason, till } => {
            record = ctx.undo(&mut c, &id, &reason, till.as_deref()).await?;
            "Rectificación de pago de reembolso"
        }
        Change::Reverse { id, reason } => {
            let orig:Entry=sqlx::query_as("SELECT * FROM journal WHERE org=$1 AND yr=$2 AND id=$3 AND status='posted' AND source IN ('','claim') AND reversal='' AND NOT EXISTS (SELECT 1 FROM journal WHERE reversal=$3)").bind(&o).bind(y).bind(&id).fetch_optional(&mut *c).await?.ok_or(invalid("El asiento no admite otra rectificación."))?;
            ctx.can_reverse(&mut c, &orig).await?;
            record = id.clone();
            insert(
                &mut c,
                &o,
                y,
                &u,
                &Entry {
                    debit: orig.credit,
                    credit: orig.debit,
                    cents: orig.cents,
                    label: format!("Rectificación · {}", note(&reason)?),
                    reversal: id,
                    status: "posted".into(),
                    ..Entry::default()
                },
            )
            .await?;
            "Rectificación de asiento"
        }
        Change::Sync | Change::Close => {
            let mut entries = journal(&mut c, &o, y).await?;
            let delta = changes(&mut c, &o, y, &entries).await?;
            for e in &delta {
                insert(&mut c, &o, y, &u, e).await?
            }
            if matches!(input.change, Change::Close) {
                let opened: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM till WHERE org=$1 AND yr=$2 AND closed=0",
                )
                .bind(&o)
                .bind(y)
                .fetch_one(&mut *c)
                .await?;
                ensure(
                    opened == 0 && entries.iter().all(|e| e.status != "requested"),
                    "Cierra las cajas y revisa los reembolsos pendientes.",
                )?;
                settled(&mut c, &o, y).await?;
                entries = journal(&mut c, &o, y).await?;
                let summary = balance(&entries);
                ensure(summary.values().sum::<i64>() == 0, "El diario no cuadra.")?;
                sqlx::query("INSERT INTO ledger_close(org,yr,id,instant,actor,report) VALUES($1,$2,$3,$4,$5,$6)").bind(&o).bind(y).bind(id()).bind(now()).bind(&u.uid).bind(encode(&json!({"summary":summary,"plan":plan,"entries":entries.iter().map(|e|&e.id).collect::<Vec<_>>()}))?).execute(&mut *c).await?;
                "Cierre del diario"
            } else {
                "Integración de operativa"
            }
        }
        Change::Reopen { reason } => {
            sqlx::query("UPDATE ledger_close SET reopened=$3,reason=$4 WHERE org=$1 AND yr=$2 AND reopened=0").bind(&o).bind(y).bind(now()).bind(note(&reason)?).execute(&mut *c).await?;
            "Reapertura del diario"
        }
    };
    save(&mut c, &o, y, "finance", &plan).await?;
    let message = if record.is_empty() {
        msg.to_owned()
    } else {
        format!("{msg} · {record}")
    };
    audit(&mut c, &u.uid, &o, &message).await?;
    c.commit().await?;
    Ok(Json(json!({"ok":true,"id":record})))
}

pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    vault: &Vault,
) -> Result<Value> {
    if !u.terminal.is_empty() || !(r.admin || r.wallet && r.member > 0) {
        return Ok(Value::Null);
    }
    let seals:Vec<(String,i64,i64,String)>=sqlx::query_as("SELECT id,instant,reopened,reason FROM ledger_close WHERE org=$1 AND yr=$2 ORDER BY instant DESC").bind(o).bind(y).fetch_all(&mut *c).await?;
    let closed = seals.iter().any(|a| a.2 == 0);
    if !r.admin {
        let allowed:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND minor=0 AND enabled=1").bind(o).bind(y).bind(r.member).fetch_one(&mut *c).await?;
        if allowed == 0 {
            return Ok(Value::Null);
        }
    }
    let claims = expenses::list(c, o, y, u, r.admin, vault).await?;
    if !r.admin {
        let entries: Vec<_> = claims
            .iter()
            .map(|a| {
                json!({"id":a["id"],"label":a["label"],"cents":a["cents"],"instant":a["instant"],
                "status":match a["status"].as_str(){
                    Some("requested")=>"requested",
                    Some("withdrawn"|"rejected"|"reversed")=>"rejected",
                    _=>"posted",
                }})
            })
            .collect();
        return Ok(json!({"closed":closed,"entries":entries,"claims":claims}));
    }
    let plan: Plan = read(c, o, y, "finance").await?;
    let entries = journal(c, o, y).await?;
    let delta = changes(c, o, y, &entries).await?;
    let summary = balance(&entries);
    let previous = balance(&journal(c, o, y - 1).await?);
    let banks:Vec<(String,i64,i64)>=sqlx::query_as("SELECT b.label,CAST(COALESCE(SUM(l.cents),0) AS BIGINT),COUNT(l.id) FROM bank_account b LEFT JOIN bank_line l ON l.org=b.org AND l.account=b.id AND l.yr=$2 WHERE b.org=$1 GROUP BY b.id,b.label ORDER BY b.label").bind(o).bind(y).fetch_all(&mut *c).await?;
    let people:Vec<(String,String)>=sqlx::query_as("SELECT uid,name FROM account WHERE uid IN (SELECT actor FROM journal WHERE org=$1 AND yr=$2 UNION SELECT reviewer FROM journal WHERE org=$1 AND yr=$2)").bind(o).bind(y).fetch_all(c).await?;
    Ok(
        json!({"plan":plan,"claims":claims,"entries":entries,"delta":delta,"summary":summary,"previous":previous,"banks":banks,"seals":seals,"closed":closed,"people":people,"me":u.uid}),
    )
}
