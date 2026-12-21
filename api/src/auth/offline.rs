use super::{ops::*, *};
mod reconcile;
mod reopen;
use crate::write::ensure;
use std::collections::BTreeMap as Map;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    mode: String,
    cap: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sale {
    id: String,
    site: String,
    meeting: String,
    device: String,
    hold: String,
    fingerprint: String,
    points: i64,
    cart: Map<String, i64>,
    // Omit empty fields to preserve the digest of previously queued sales.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    prices: Map<String, i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recorded: Option<i64>,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Policy {
        meeting: String,
        rule: Rule,
    },
    Reserve {
        device: String,
        meeting: String,
        site: String,
        pass: String,
        points: i64,
        pin: String,
    },
    Release {
        id: String,
    },
    Prepare {
        operator: String,
        device: String,
        site: String,
        meeting: String,
    },
    Reconcile {
        operator: String,
        device: String,
        sales: Vec<Sale>,
    },
    Resolve {
        id: String,
        reason: String,
        release_hold: bool,
    },
    Sync {
        sale: Sale,
    },
}
#[derive(FromRow, Serialize)]
struct Hold {
    id: String,
    operator: String,
    device: String,
    site: String,
    meeting: String,
    #[serde(skip_serializing)]
    member: i64,
    fingerprint: String,
    points: i64,
    created: i64,
}
type Policies = Map<String, Rule>;
fn rule<'a>(policies: &'a Policies, event: &str) -> Result<&'a Rule> {
    policies
        .get(event)
        .or_else(|| policies.get(""))
        .filter(|v| v.mode != "block")
        .ok_or(invalid("Los canjes aislados están bloqueados."))
}
async fn release(c: &mut AnyConnection, o: &str, y: i64, h: &Hold, ticket: &str) -> Result<()> {
    let n=sqlx::query("UPDATE offline_hold SET settled=$4,ticket=$5 WHERE org=$1 AND yr=$2 AND id=$3 AND settled=0").bind(o).bind(y).bind(&h.id).bind(now()).bind(ticket).execute(&mut *c).await?.rows_affected();
    ensure(n == 1, "Reserva ya liquidada.")?;
    wallet::refund(c, o, y, &h.id, h.member).await?;
    sqlx::query("UPDATE point_movement SET kind=CASE WHEN delta<0 THEN 'Reserva' ELSE 'Liberación' END WHERE org=$1 AND yr=$2 AND operation=$3").bind(o).bind(y).bind(&h.id).execute(c).await?;
    Ok(())
}
async fn hold(c: &mut AnyConnection, o: &str, y: i64, key: &str) -> Result<Hold> {
    sqlx::query_as("SELECT * FROM offline_hold WHERE org=$1 AND yr=$2 AND id=$3 AND settled=0")
        .bind(o)
        .bind(y)
        .bind(key)
        .fetch_optional(c)
        .await?
        .ok_or(invalid("No se encuentra una reserva disponible."))
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    if let Change::Reconcile {
        operator,
        device,
        sales,
    } = &input.change
    {
        require(operator == &u.uid)?;
        return reconcile::batch(&pool, &o, y, &u, device, sales).await;
    }
    let mut c = pool.begin().await?;
    let r = ops::lock(&mut c, &o, y, &u, input.revision).await?;
    let mut policies: Policies = read(&mut c, &o, y, "offline").await?;
    let mut result = json!({"ok":true});
    let msg = match input.change {
        Change::Policy { meeting, rule: p } => {
            require(r.admin)?;
            ensure(
                matches!(p.mode.as_str(), "risk" | "block" | "reserve")
                    && (1..=10000).contains(&p.cap),
                "Revisa el modo y el máximo de puntos.",
            )?;
            if !meeting.is_empty() {
                let n: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
                )
                .bind(&o)
                .bind(y)
                .bind(&meeting)
                .fetch_one(&mut *c)
                .await?;
                require(n == 1)?
            }
            policies.insert(meeting, p);
            save(&mut c, &o, y, "offline", &policies).await?;
            "Política sin conexión".into()
        }
        Change::Reserve {
            device,
            meeting,
            site,
            pass,
            points,
            pin,
        } => {
            require(r.bar && r.at("camarero", &site, Some(&meeting)))?;
            let p = rule(&policies, &meeting)?;
            ensure(
                p.mode == "reserve"
                    && Uuid::parse_str(&device).is_ok()
                    && (1..=p.cap).contains(&points),
                "Revisa los puntos o la política de reserva.",
            )?;
            ensure(
                inventory::Stock::load(&mut c, &o, y)
                    .await?
                    .sites
                    .contains_key(&site),
                "Ubicación desconocida.",
            )?;
            let m = wallet::resolve(&mut c, &o, y, &pass).await?;
            let pin_set: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM credential WHERE org=$1 AND member=$2 AND pin<>''",
            )
            .bind(&o)
            .bind(m.id)
            .fetch_one(&mut *c)
            .await?;
            ensure(
                m.pass == pass && m.minor == 0 && pin_set == 0,
                "Se necesita el QR fijo de una persona adulta sin PIN.",
            )?;
            let key = id();
            wallet::spend(
                &mut c,
                &o,
                y,
                &m,
                wallet::Debit {
                    operation: &key,
                    points,
                    target: 0,
                    items: &[],
                    pin: &pin,
                },
            )
            .await?;
            sqlx::query("INSERT INTO offline_hold(org,yr,id,operator,device,member,fingerprint,meeting,site,points,created) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(&o).bind(y).bind(&key).bind(&u.uid).bind(device).bind(m.id).bind(digest(&pass)).bind(meeting).bind(site).bind(points).bind(now()).execute(&mut *c).await?;
            result["id"] = json!(key);
            format!("Reserva de {points} puntos · {key}")
        }
        Change::Prepare {
            operator,
            device,
            site,
            meeting,
        } => {
            require(operator == u.uid && r.bar && r.at("camarero", &site, Some(&meeting)))?;
            ensure(Uuid::parse_str(&device).is_ok(), "Dispositivo desconocido.")?;
            let p = rule(&policies, &meeting)?;
            result["snapshot"] =
                reopen::prepare(&mut c, &o, y, &u, &r, p, &device, &site, &meeting).await?;
            format!("Preparación de barra sin red · {device} · {site} · {meeting}")
        }
        Change::Release { id } => {
            let v = hold(&mut c, &o, y, &id).await?;
            require(r.admin || u.uid == v.operator)?;
            let outstanding:i64=sqlx::query_scalar("SELECT COUNT(*) FROM offline_review WHERE org=$1 AND yr=$2 AND hold_id=$3 AND operator=$4 AND state='pending'")
                .bind(&o).bind(y).bind(&id).bind(&v.operator).fetch_one(&mut *c).await?;
            ensure(
                outstanding == 0,
                "Resuelve primero la incidencia de esta reserva.",
            )?;
            release(&mut c, &o, y, &v, "").await?;
            format!("Liberación de reserva · {id}")
        }
        Change::Sync { sale } => {
            reconcile::check_review(&mut c, &o, y, &u, &sale).await?;
            result = settle(&mut c, &o, y, &u, &r, &policies, &sale).await?;
            reconcile::posted(&mut c, &o, y, &u, &sale, &result).await?;
            format!("Sincronización de venta · {}", sale.id)
        }
        Change::Resolve {
            id,
            reason,
            release_hold,
        } => {
            require(r.admin)?;
            reconcile::dismiss(&mut c, &o, y, &u, &id, &reason, release_hold).await?;
            format!("Incidencia de terminal cerrada sin venta · {id}")
        }
        Change::Reconcile { .. } => unreachable!(),
    };
    audit(&mut c, &u.uid, &o, &msg).await?;
    c.commit().await?;
    Ok(Json(result))
}
pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
) -> Result<Value> {
    if !(r.admin || r.bar || r.cash || r.kitchen) {
        return Ok(Value::Null);
    }
    let rules: Policies = read(c, o, y, "offline").await?;
    let holds:Vec<Hold>=sqlx::query_as("SELECT * FROM offline_hold WHERE org=$1 AND yr=$2 AND settled=0 AND ($3=1 OR operator=$4) ORDER BY created").bind(o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(&mut *c).await?;
    let used:Vec<(String,i64)>=sqlx::query_as("SELECT meeting,CAST(SUM(points) AS BIGINT) FROM offline_sale WHERE org=$1 AND yr=$2 AND operator=$3 AND instant>=$4 AND hold_id='' GROUP BY meeting").bind(o).bind(y).bind(&u.uid).bind(now()-86400).fetch_all(&mut *c).await?;
    let events: Vec<(String, String)> =
        sqlx::query_as("SELECT id,title FROM meeting WHERE org=$1 AND yr=$2 AND cancelled=0")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    let stock = inventory::Stock::load(c, o, y).await?;
    let safe: Vec<_> = stock
        .skus
        .keys()
        .filter(|k| !k.starts_with("mat-") && !stock.alcohol(k))
        .collect();
    let reviews = reconcile::reviews(c, o, y, u, r.admin).await?;
    let mut valid = vec![];
    let mut sites = Map::new();
    let nonce = id();
    if r.bar && rules.values().any(|p| p.mode != "block") {
        // The salted eligibility list cannot be submitted as a payment proof.
        valid = eligible(c, o, y)
            .await?
            .iter()
            .map(|pass| digest(&format!("fila-eligible:{nonce}:{pass}")))
            .collect::<Vec<_>>();
        valid.sort_unstable();
        for meeting in std::iter::once("").chain(events.iter().map(|e| e.0.as_str())) {
            let allowed = stock
                .sites
                .keys()
                .filter(|site| r.at("camarero", site, Some(meeting)))
                .collect::<Vec<_>>();
            sites.insert(meeting, allowed);
        }
    }
    Ok(
        json!({"direct":devices::available() && local(c).await?,"eligibility":{"nonce":nonce,"valid":valid},"sites":sites,"reviews":reviews,"me":u.uid,"rules":rules,"holds":holds,"used":used,"events":events,"allowed":safe}),
    )
}

async fn settle(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    u: &User,
    r: &team::Rights,
    policies: &Policies,
    s: &Sale,
) -> Result<Value> {
    require(r.bar && r.at("camarero", &s.site, Some(&s.meeting)))?;
    ensure(
        Uuid::parse_str(&s.id).is_ok() && Uuid::parse_str(&s.device).is_ok() && s.points > 0,
        "Revisa terminal, operación y puntos.",
    )?;
    let payload = digest(&encode(s)?);
    let old: Option<(String, i64)> = sqlx::query_as(
        "SELECT payload,number FROM offline_sale WHERE org=$1 AND yr=$2 AND id=$3 AND operator=$4",
    )
    .bind(o)
    .bind(y)
    .bind(&s.id)
    .bind(&u.uid)
    .fetch_optional(&mut *c)
    .await?;
    if let Some((hash, number)) = old {
        ensure(
            hash == payload,
            "El identificador ya corresponde a otra venta.",
        )?;
        return Ok(json!({"ok":true,"ticket":number,"repeated":true}));
    }
    let p = rule(policies, &s.meeting)?;
    if !s.prices.is_empty() {
        let prices: Vec<(String, i64)> =
            sqlx::query_as("SELECT id,cost FROM demo_item WHERE org=$1 AND yr=$2")
                .bind(o)
                .bind(y)
                .fetch_all(&mut *c)
                .await?;
        let prices: Map<String, i64> = prices.into_iter().collect();
        ensure(
            s.prices.len() == s.cart.len()
                && s.cart.keys().all(|k| {
                    s.prices
                        .get(k)
                        .is_some_and(|price| prices.get(k) == Some(price))
                }),
            "El precio en puntos de un artículo ha cambiado.",
        )?;
    }
    let stock = inventory::Stock::load(c, o, y).await?;
    ensure(
        stock.sites.contains_key(&s.site),
        "La ubicación ya no está disponible.",
    )?;
    ensure(
        s.cart
            .keys()
            .all(|k| !k.starts_with("mat-") && stock.skus.contains_key(k) && !stock.alcohol(k)),
        "Sin conexión solo se admite la carta sin alcohol.",
    )?;
    let passes = eligible(c, o, y).await?;
    let pass = passes
        .into_iter()
        .find(|pass| digest(pass) == s.fingerprint)
        .ok_or(invalid("Se requiere carnet fijo de adulto sin PIN."))?;
    if p.mode == "reserve" {
        let v = hold(c, o, y, &s.hold).await?;
        require(
            v.operator == u.uid
                && v.device == s.device
                && v.fingerprint == s.fingerprint
                && v.meeting == s.meeting
                && v.site == s.site,
        )?;
        ensure(
            s.points <= v.points && s.points <= p.cap,
            "El canje supera la reserva o el límite vigente.",
        )?;
        release(c, o, y, &v, &s.id).await?;
    } else {
        let total:i64=sqlx::query_scalar("SELECT CAST(COALESCE(SUM(points),0) AS BIGINT) FROM offline_sale WHERE org=$1 AND yr=$2 AND operator=$3 AND meeting=$4 AND instant>=$5 AND hold_id=''").bind(o).bind(y).bind(&u.uid).bind(&s.meeting).bind(now()-86400).fetch_one(&mut *c).await?;
        ensure(
            s.hold.is_empty() && s.points <= p.cap - total,
            "Límite de riesgo acumulado en 24 horas.",
        )?;
    }
    let opt = pos::Options {
        method: "Puntos".into(),
        expected_points: s.points,
        meeting: s.meeting.clone(),
        ..Default::default()
    };
    let result = pos::checkout(
        c,
        pos::Checkout {
            vault: None,
            o,
            y,
            key: &s.id,
            site: &s.site,
            pass: &pass,
            pin: "",
            cart: s.cart.clone(),
            options: Some(opt),
            u,
            r,
            digest: &payload,
        },
    )
    .await?;
    sqlx::query("INSERT INTO offline_sale VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)")
        .bind(o)
        .bind(y)
        .bind(&s.id)
        .bind(&u.uid)
        .bind(&s.device)
        .bind(&s.meeting)
        .bind(&s.site)
        .bind(s.points)
        .bind(now())
        .bind(payload)
        .bind(&s.hold)
        .bind(result["ticket"].as_i64().ok_or_else(denied)?)
        .execute(&mut *c)
        .await?;
    Ok(result)
}

async fn eligible(c: &mut AnyConnection, o: &str, y: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT d.pass FROM demo_member d JOIN roster r ON r.org=d.org AND r.id=d.id LEFT JOIN credential k ON k.org=d.org AND k.member=d.id WHERE d.org=$1 AND r.yr=$2 AND r.minor=0 AND r.enabled=1 AND COALESCE(k.pin,'')='' AND COALESCE(k.blocked,0)=0").bind(o).bind(y).fetch_all(&mut *c).await?)
}
