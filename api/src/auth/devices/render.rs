use super::*;
use crate::peripheral::Job;

async fn allowed(c: &mut AnyConnection, o: &str, d: &Device, doc: &str) -> Result<bool> {
    let disabled: String = sqlx::query_scalar("SELECT disabled FROM org_policy WHERE org=$1")
        .bind(o)
        .fetch_one(c)
        .await?;
    let on = |module| !disabled.split(',').any(|v| v == module);
    Ok(match (d.kind.as_str(), doc) {
        ("kitchen", "sale") => on("kitchen"),
        ("display" | "ticket", "sale") => on("bar") || on("cash"),
        ("private", "visitor") => on("cash") && on("guest"),
        ("private", "entry") => on("cash") && on("gate"),
        _ => false,
    })
}

pub(super) async fn authorize(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    d: &Device,
    r: &team::Rights,
    doc: &str,
    reference: &str,
) -> Result<String> {
    require(allowed(c, o, d, doc).await?)?;
    match doc {
        "sale" => {
            let t:pos::Ticket=sqlx::query_as("SELECT * FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3 AND site=$4 AND voided=0")
                .bind(o).bind(y).bind(reference).bind(&d.site).fetch_optional(&mut *c).await?.ok_or_else(denied)?;
            let duty = |role| r.at(role, &t.site, Some(&t.meeting));
            if d.kind == "kitchen" {
                require(r.admin || (r.kitchen && duty("cocina")) || (r.bar && duty("camarero")))?;
                ensure(
                    kitchen(c, o, y, &t.id, &d.zone).await?.is_some(),
                    "La zona ya no tiene una comanda activa para este ticket.",
                )?;
            } else {
                require((r.cash && duty("cajero")) || (r.bar && duty("camarero")))?;
            }
            Ok(t.id)
        }
        "visitor" => {
            require(r.cash && r.at("cajero", &d.site, None) && reference.starts_with("G-"))?;
            Ok(visitors::lookup(c, o, y, reference).await?.id)
        }
        "entry" => {
            require(r.cash && reference.starts_with("E-"))?;
            let (id,meeting):(String,String)=sqlx::query_as("SELECT id,meeting FROM event_pass WHERE org=$1 AND yr=$2 AND hash=$3 AND revoked=0 AND NOT EXISTS(SELECT 1 FROM entry_order x WHERE x.pass_id=event_pass.id AND x.refund_held>0)")
                .bind(o).bind(y).bind(digest(reference)).fetch_optional(c).await?.ok_or_else(denied)?;
            require(r.at("cajero", &d.site, Some(&meeting)))?;
            Ok(id)
        }
        _ => Err(denied()),
    }
}

#[derive(FromRow)]
struct Station {
    note: String,
    prep_items: String,
    edit_no: i64,
}
async fn kitchen(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    ticket: &str,
    zone: &str,
) -> Result<Option<Station>> {
    Ok(sqlx::query_as("SELECT note,prep_items,edit_no FROM kitchen WHERE org=$1 AND yr=$2 AND ticket=$3 AND zone=$4 AND status IN ('queued','working','ready')")
        .bind(o).bind(y).bind(ticket).bind(zone).fetch_optional(c).await?)
}

#[derive(Deserialize)]
struct Product {
    #[serde(default)]
    sku: String,
    label: String,
    quantity: i64,
    zone: String,
    allergens: String,
    cents: i64,
    points: i64,
}
fn amount(points: i64, cents: i64) -> String {
    let euros = format!("{},{:02} EUR", cents / 100, cents % 100);
    if points == 0 {
        euros
    } else if cents == 0 {
        format!("{points} pt")
    } else {
        format!("{euros} + {points} pt")
    }
}
fn sale(job: &mut Job, d: &Device, t: &pos::Ticket, station: Option<&Station>) -> Result<()> {
    if d.kind == "display" {
        job.lines = if t.cents > 0 && t.points > 0 {
            vec![amount(t.points, 0), amount(0, t.cents)]
        } else {
            vec![format!("Ticket #{}", t.number), amount(t.points, t.cents)]
        };
        return Ok(());
    }
    let kitchen = d.kind == "kitchen";
    job.lines.push(format!(
        "{} #{}",
        if kitchen { "Comanda" } else { "Ticket" },
        t.number
    ));
    let items: std::collections::BTreeMap<String, String> = if let Some(s) = station {
        job.lines.push(format!("Zona: {}", d.zone));
        if s.edit_no > 0 {
            job.lines
                .push(format!("CAMBIO v{} - SUSTITUYE ANTERIOR", s.edit_no));
        }
        ops::decode(&s.prep_items)?
    } else {
        Default::default()
    };
    if !t.place.is_empty() {
        job.lines.push(format!("Mesa: {}", t.place));
    }
    for l in ops::decode::<Vec<Product>>(&t.detail)? {
        if kitchen && l.zone != d.zone {
            continue;
        }
        job.lines.push(format!("{} x {}", l.quantity, l.label));
        if !kitchen {
            job.lines.push(format!("  {}", amount(l.points, l.cents)));
        }
        if let Some(instruction) = items.get(&l.sku) {
            job.lines.push(format!("  -> {instruction}"));
        }
        if kitchen && !l.allergens.is_empty() {
            job.lines.push(format!("Alergenos: {}", l.allergens));
        }
    }
    if let Some(s) = station {
        if !t.note.is_empty() {
            job.lines.push(format!("Pedido original: {}", t.note));
        }
        if !s.note.is_empty() {
            job.lines.push(format!("Cocina: {}", s.note));
        }
    } else {
        job.lines
            .push(format!("Total: {}", amount(t.points, t.cents)));
        if !t.method.is_empty() {
            job.lines.push(t.method.clone());
        }
        job.lines.push("Ticket interno - Sin valor fiscal".into());
    }
    Ok(())
}

pub(super) async fn build(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    d: &Device,
    doc: &str,
    subject: &str,
    vault: &Vault,
) -> Result<Option<Job>> {
    if !allowed(c, o, d, doc).await? {
        return Ok(None);
    }
    let label: String = sqlx::query_scalar("SELECT label FROM demo_org WHERE org=$1")
        .bind(o)
        .fetch_one(&mut *c)
        .await?;
    let mut job = Job {
        kind: if d.kind == "private" {
            "ticket".into()
        } else {
            d.kind.clone()
        },
        width: d.width as u16,
        lines: vec![label],
        qr: String::new(),
        wallet_url: String::new(),
    };
    match doc {
        "sale" => {
            let Some(t)=sqlx::query_as::<_,pos::Ticket>("SELECT * FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3 AND site=$4 AND voided=0")
                .bind(o).bind(y).bind(subject).bind(&d.site).fetch_optional(&mut *c).await? else{return Ok(None)};
            let note = if d.kind == "kitchen" {
                let Some(note) = kitchen(c, o, y, subject, &d.zone).await? else {
                    return Ok(None);
                };
                Some(note)
            } else {
                None
            };
            sale(&mut job, d, &t, note.as_ref())?;
        }
        "visitor" => {
            let row:Option<(String,i64,String)>=sqlx::query_as("SELECT secret,balance,fingerprint FROM visitor WHERE org=$1 AND yr=$2 AND id=$3 AND blocked=0")
                .bind(o).bind(y).bind(subject).fetch_optional(&mut *c).await?;
            let Some((secret, balance, hash)) = row else {
                return Ok(None);
            };
            job.qr = String::from_utf8(vault.open(&secret)?).map_err(fail)?;
            require(digest(&job.qr) == hash && job.qr.starts_with("G-"))?;
            job.lines.extend([
                "Monedero de invitado".into(),
                format!("{balance} pt - #{:.8}", subject),
                "Uso interno - QR privado".into(),
            ]);
            if let Ok(origin) = std::env::var("FILA_PUBLIC_ORIGIN") {
                let url = format!("{origin}/invitado?cabila={o}#{}", job.qr);
                if url.len() <= 180 {
                    job.wallet_url = url;
                }
            }
        }
        "entry" => {
            let row:Option<(String,String,String,String)>=sqlx::query_as("SELECT e.wallet,e.description,m.title,e.hash FROM event_pass e JOIN meeting m ON m.org=e.org AND m.yr=e.yr AND m.id=e.meeting
                WHERE e.org=$1 AND e.yr=$2 AND e.id=$3 AND e.revoked=0 AND m.cancelled=0 AND NOT EXISTS(SELECT 1 FROM entry_order x WHERE x.pass_id=e.id AND x.refund_held>0)")
                .bind(o).bind(y).bind(subject).fetch_optional(&mut *c).await?;
            let Some((secret, description, title, hash)) = row else {
                return Ok(None);
            };
            job.qr = String::from_utf8(vault.open(&secret)?).map_err(fail)?;
            require(digest(&job.qr) == hash && job.qr.starts_with("E-"))?;
            job.lines.extend([
                format!("Entrada - {title}"),
                description,
                "Uso interno - QR privado".into(),
            ]);
        }
        _ => return Ok(None),
    }
    if job.kind == "ticket" {
        let footer = crate::brand::kit::read(c, o).await?.ticket;
        if !footer.is_empty() {
            job.lines.push(footer);
        }
    }
    for line in &mut job.lines {
        *line = line.replace(char::is_control, " ");
    }
    Ok(Some(job))
}
