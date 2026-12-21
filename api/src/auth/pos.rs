pub(crate) mod cash;
pub mod kitchen;
use super::billing::gateway::sales;
use super::{ops::*, *};
use crate::{Item, write::ensure};
use kitchen::{Action, Job};
use std::collections::BTreeMap as Map;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    points: bool,
    cash: bool,
    card: bool,
    mixed: String,
    rate: i64,
    round: String,
    kitchen: bool,
    mobile: bool,
    limit: i64,
    starts: String,
    ends: String,
    table: bool,
    pickup: bool,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            points: true,
            cash: true,
            card: true,
            mixed: "proportional".into(),
            rate: 100,
            round: "nearest".into(),
            kitchen: false,
            mobile: false,
            limit: 30,
            starts: "".into(),
            ends: "".into(),
            table: true,
            pickup: true,
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Config {
    #[serde(default)]
    integrated: bool,
    pub rules: Map<String, Rule>,
    overrides: Map<String, Conversion>,
    guest: Map<String, (i64, i64)>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Conversion {
    mixed: String,
    rate: i64,
    round: String,
}
impl Config {
    pub(super) fn points_enabled(&self, site: &str, meeting: &str) -> bool {
        self.active(site, meeting).points
    }
    fn active(&self, site: &str, meeting: &str) -> Rule {
        self.rules
            .get(&format!("{site}/{meeting}"))
            .or_else(|| self.rules.get(&format!("*/{meeting}")))
            .or_else(|| self.rules.get(&format!("{site}/")))
            .or_else(|| self.rules.get("*/"))
            .cloned()
            .unwrap_or_default()
    }
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Options {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub channel: String,
    pub method: String,
    pub applied: Map<String, i64>,
    pub expected: i64,
    pub expected_points: i64,
    pub meeting: String,
    pub mobile: bool,
    pub place: String,
    pub note: String,
    #[serde(default)]
    pub checked: bool,
}
#[derive(FromRow, Serialize)]
struct Till {
    #[sqlx(skip)]
    breakdown: Map<String, i64>,
    #[sqlx(skip)]
    available: bool,
    id: String,
    site: String,
    operator: String,
    opened: i64,
    float_cents: i64,
    closed: i64,
    counted: i64,
    expected: i64,
    note: String,
}
#[derive(FromRow, Serialize)]
pub(crate) struct Ticket {
    pub id: String,
    pub number: i64,
    pub member: i64,
    pub site: String,
    pub till: String,
    pub meeting: String,
    pub instant: i64,
    pub channel: String,
    pub place: String,
    pub detail: String,
    pub note: String,
    pub points: i64,
    pub cents: i64,
    pub method: String,
    pub voided: i64,
    pub reason: String,
    pub guest: String,
}
#[derive(Serialize, Deserialize)]
struct Line {
    sku: String,
    label: String,
    quantity: i64,
    price: i64,
    unit_points: i64,
    cents: i64,
    points: i64,
    zone: String,
    allergens: String,
}
fn conversion(v: &str, rate: i64, round: &str) -> Result<()> {
    ensure(
        matches!(v, "fixed" | "proportional" | "none")
            && (1..=1000000).contains(&rate)
            && matches!(round, "up" | "down" | "nearest"),
        "Revisa la regla de conversión.",
    )
}
fn price(q: i64, points: i64, cents: i64, pay: i64, policy: &Conversion) -> Result<i64> {
    ensure(
        (0..=q * points).contains(&pay),
        "Los puntos superan el importe de la línea.",
    )?;
    if pay == q * points {
        return Ok(0);
    }
    if pay == 0 {
        return Ok(q * cents);
    }
    ensure(cents > 0, "Este artículo solo se vende por puntos.")?;
    let full = pay / points;
    let partial = pay % points;
    let rest = match policy.mixed.as_str() {
        "none" => {
            ensure(
                partial == 0,
                "No se pueden mezclar medios en una unidad de este producto.",
            )?;
            cents
        }
        "fixed" => {
            let discount = partial * policy.rate;
            ensure(
                discount < cents,
                "Revisa la equivalencia fija. Para cubrir el producto usa todos los puntos.",
            )?;
            cents - discount
        }
        _ => {
            let offset = match policy.round.as_str() {
                "up" => points - 1,
                "down" => 0,
                _ => points / 2,
            };
            ((points - partial) * cents + offset) / points
        }
    };
    Ok((q - full - 1) * cents + rest)
}
pub(crate) struct Checkout<'a> {
    pub vault: Option<&'a Vault>,
    pub o: &'a str,
    pub y: i64,
    pub key: &'a str,
    pub site: &'a str,
    pub pass: &'a str,
    pub pin: &'a str,
    pub cart: Map<String, i64>,
    pub options: Option<Options>,
    pub u: &'a User,
    pub r: &'a team::Rights,
    pub digest: &'a str,
}
async fn till(c: &mut AnyConnection, o: &str, y: i64, site: &str) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT id FROM till WHERE org=$1 AND yr=$2 AND site=$3 AND closed=0")
            .bind(o)
            .bind(y)
            .bind(site)
            .fetch_optional(c)
            .await?
            .unwrap_or_default(),
    )
}
pub(crate) async fn checkout(c: &mut AnyConnection, input: Checkout<'_>) -> Result<Value> {
    let Checkout {
        vault,
        o,
        y,
        key,
        site,
        pass,
        pin,
        cart,
        options,
        u,
        r,
        digest,
    } = input;
    let checked = options.is_some();
    let opt = options.unwrap_or_else(|| Options {
        method: "Puntos".into(),
        ..Default::default()
    });
    ensure(
        !cart.is_empty()
            && cart.len() <= 80
            && opt.place.len() <= 64
            && opt.note.len() <= 300
            && opt.applied.keys().all(|k| cart.contains_key(k)),
        "Revisa la cesta y las notas.",
    )?;
    let guest = if pass.starts_with("G-") {
        Some(visitors::lookup(c, o, y, pass).await?)
    } else {
        None
    };
    let person = if guest.is_none() {
        Some(wallet::resolve(c, o, y, pass).await?)
    } else {
        None
    };
    let member = person.as_ref().map_or(0, |m| m.id);
    let minor = person.as_ref().is_some_and(|m| m.minor != 0);
    let guest_id = guest.as_ref().map_or("", |v| v.id.as_str());
    if opt.mobile {
        require(if let Some(v) = &guest {
            r.guest && v.owner == u.uid
        } else {
            r.wallet && r.member == member
        })?
    } else {
        require(r.bar && r.at("camarero", site, Some(&opt.meeting)))?
    }
    let adult = if let Some(v) = &guest {
        visitors::age_ok(c, o, y, v, opt.checked && !opt.mobile).await?
    } else {
        !minor
    };
    let cfg: Config = read(c, o, y, "pos").await?;
    let rule = cfg.active(site, &opt.meeting);
    let stamp = club::calendar::stamp()?;
    if !opt.meeting.is_empty() {
        let n:i64=sqlx::query_scalar("SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0 AND begins<=$4 AND finishes>=$4").bind(o).bind(y).bind(&opt.meeting).bind(&stamp).fetch_one(&mut *c).await?;
        ensure(n > 0, "El evento no está activo.")?
    }
    if opt.mobile {
        ensure(
            rule.mobile
                && if opt.place.is_empty() {
                    rule.pickup
                } else {
                    rule.table
                },
            "No se admiten pedidos móviles con esta entrega.",
        )?;
        ensure(
            (rule.starts.is_empty() || stamp >= rule.starts)
                && (rule.ends.is_empty() || stamp <= rule.ends),
            "Fuera del horario de pedidos.",
        )?;
    }
    let method = opt.method.as_str();
    let real = method == "TPV" && local(c).await?;
    ensure(
        real != opt.channel.is_empty(),
        "Revisa el canal de cobro de la cesta.",
    )?;
    // Offline sales never reserve or replace an online request.
    let occupied: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sale_order WHERE org=$1 AND yr=$2 AND request_id=$3",
    )
    .bind(o)
    .bind(y)
    .bind(key)
    .fetch_one(&mut *c)
    .await?;
    ensure(
        occupied == 0,
        "Esta cesta ya está vinculada a un pedido por TPV.",
    )?;
    ensure(
        match method {
            "Puntos" => rule.points,
            "Efectivo" => rule.cash && !opt.mobile,
            "TPV" => rule.card && (r.tpv || real) && (!opt.mobile || !minor),
            _ => false,
        },
        "Medio de cobro desactivado.",
    )?;
    let mut products = vec![];
    let mut lines = vec![];
    let (mut points, mut cents) = (0, 0);
    let mut inventory = inventory::Stock::load(c, o, y).await?;
    for (k, q) in &cart {
        ensure((1..=999).contains(q), "Cantidad no válida.")?;
        let a: Item = sqlx::query_as("SELECT * FROM demo_item WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(o)
            .bind(y)
            .bind(k)
            .fetch_one(&mut *c)
            .await?;
        let spec = &inventory.skus[k];
        ensure(
            adult || !inventory.alcohol(k),
            "Alcohol bloqueado por edad o verificación pendiente.",
        )?;
        let category = if inventory.alcohol(k) {
            "Alcohol"
        } else {
            &a.category
        };
        products.push((k.clone(), category.into()));
        for ingredient in spec.recipe.keys() {
            products.push((
                ingredient.clone(),
                inventory.skus[ingredient].category.clone(),
            ));
        }
        let standard = (a.cost, spec.price);
        let (unit_points, unit_price) = if guest.is_some() {
            cfg.guest.get(k).copied().unwrap_or(standard)
        } else {
            standard
        };
        let paid = if method == "Puntos" {
            q * unit_points
        } else {
            *opt.applied.get(k).unwrap_or(&0)
        };
        ensure(
            paid == 0 || rule.points,
            "El pago por puntos no está disponible.",
        )?;
        ensure(
            paid == q * unit_points || unit_price > 0,
            "Este artículo solo admite puntos.",
        )?;
        let default = Conversion {
            mixed: rule.mixed.clone(),
            rate: rule.rate,
            round: rule.round.clone(),
        };
        let conv = cfg
            .overrides
            .get(&format!("sku:{k}"))
            .or_else(|| cfg.overrides.get(&format!("cat:{category}")))
            .unwrap_or(&default);
        let due = price(*q, unit_points, unit_price, paid, conv)?;
        points += paid;
        cents += due;
        lines.push(Line {
            sku: k.clone(),
            label: a.label,
            quantity: *q,
            price: unit_price,
            unit_points,
            cents: due,
            points: paid,
            zone: spec.zone.clone(),
            allergens: spec.allergens.clone(),
        });
    }
    ensure(
        !checked || opt.expected == cents && opt.expected_points == points,
        "Los importes han cambiado. Actualiza la carta.",
    )?;
    ensure(
        method == "Puntos" || cents > 0,
        "Selecciona el pago por puntos.",
    )?;
    let till = if opt.mobile {
        String::new()
    } else {
        till(c, o, y, site).await?
    };
    ensure(
        cents == 0 || opt.mobile || !till.is_empty(),
        "Abre una caja en esta ubicación.",
    )?;
    let kitchen = rule.kitchen || opt.mobile;
    if kitchen {
        let n:i64=sqlx::query_scalar("SELECT COUNT(DISTINCT k.ticket) FROM kitchen k JOIN sale_ticket t ON t.id=k.ticket AND t.org=k.org AND t.yr=k.yr WHERE t.org=$1 AND t.yr=$2 AND t.site=$3 AND k.status IN ('queued','working')").bind(o).bind(y).bind(site).fetch_one(&mut *c).await?;
        ensure(
            n + sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM sale_order WHERE org=$1 AND yr=$2 AND site=$3 AND kitchen=1 AND status='open'").bind(o).bind(y).bind(site).fetch_one(&mut *c).await? < rule.limit,
            "Cocina ha alcanzado su capacidad. Inténtalo más tarde.",
        )?;
    }
    inventory.sell(c, o, y, key, site, &cart).await?;
    if let Some(m) = person {
        wallet::spend(
            c,
            o,
            y,
            &m,
            wallet::Debit {
                operation: key,
                points,
                target: 0,
                items: &products,
                pin,
            },
        )
        .await?;
    } else {
        visitors::adjust(
            c,
            o,
            y,
            guest_id,
            -points,
            key,
            if opt.checked && !opt.mobile && adult {
                "Barra · Edad verificada"
            } else {
                "Barra"
            },
        )
        .await?;
    }
    let draft = Draft {
        key: key.into(),
        member,
        guest: guest_id.into(),
        operator: u.uid.clone(),
        site: site.into(),
        till,
        meeting: opt.meeting,
        mobile: opt.mobile,
        place: opt.place,
        lines,
        note: opt.note,
        points,
        cents,
        method: opt.method,
        payload: digest.into(),
        kitchen,
        checked: opt.checked && !opt.mobile && adult,
        alcohol: products.iter().any(|t| t.1 == "Alcohol"),
        minor,
    };
    if real {
        let v = vault.ok_or_else(denied)?;
        return sales::start(c, o, y, &draft, v, &opt.channel).await;
    }
    let number = finish(c, o, y, &draft).await?;
    Ok(json!({"ok":true,"ticket":number,"points":points,"cents":cents}))
}

// The order contains a frozen, server-priced basket. No QR or PIN is retained.
#[derive(Serialize, Deserialize)]
pub(crate) struct Draft {
    pub key: String,
    pub member: i64,
    pub guest: String,
    pub operator: String,
    pub site: String,
    pub till: String,
    pub meeting: String,
    pub mobile: bool,
    place: String,
    lines: Vec<Line>,
    note: String,
    pub points: i64,
    pub cents: i64,
    method: String,
    pub payload: String,
    pub kitchen: bool,
    pub checked: bool,
    pub alcohol: bool,
    pub minor: bool,
}

pub(crate) async fn finish(c: &mut AnyConnection, o: &str, y: i64, d: &Draft) -> Result<i64> {
    let number: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(number),0)+1 FROM sale_ticket WHERE org=$1 AND yr=$2",
    )
    .bind(o)
    .bind(y)
    .fetch_one(&mut *c)
    .await?;
    sqlx::query("INSERT INTO sale_ticket(org,yr,id,number,member,operator,site,till,meeting,instant,channel,place,detail,note,points,cents,method,payload,guest) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)")
        .bind(o).bind(y).bind(&d.key).bind(number).bind(d.member).bind(&d.operator).bind(&d.site).bind(&d.till)
        .bind(&d.meeting).bind(now()).bind(if d.mobile{"mobile"}else{"bar"}).bind(&d.place).bind(encode(&d.lines)?)
        .bind(&d.note).bind(d.points).bind(d.cents).bind(&d.method).bind(&d.payload).bind(&d.guest).execute(&mut *c).await?;
    if d.kitchen {
        for line in &d.lines {
            sqlx::query("INSERT INTO kitchen(org,yr,ticket,zone,status,changed,changes) VALUES($1,$2,$3,$4,'queued',$5,'[]') ON CONFLICT DO NOTHING").bind(o).bind(y).bind(&d.key).bind(&line.zone).bind(now()).execute(&mut *c).await?;
        }
    }
    devices::automatic(c, o, y, &d.key, &d.site).await?;
    if d.guest.is_empty() {
        let detail = d
            .lines
            .iter()
            .map(|l| format!("{} × {}", l.quantity, l.label))
            .collect::<Vec<_>>()
            .join(", ");
        sqlx::query("INSERT INTO demo_entry VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(o)
            .bind(y)
            .bind(&d.key)
            .bind(d.member)
            .bind(now())
            .bind(d.cents)
            .bind(-d.points)
            .bind(if d.points > 0 {
                "Puntos"
            } else {
                d.method.as_str()
            })
            .bind(detail)
            .bind(&d.payload)
            .execute(c)
            .await?;
    }
    Ok(number)
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    OrderAccess {
        version: String,
        mobile: bool,
        bar: bool,
        #[serde(default)]
        physical: bool,
    },
    CloseOrder {
        order: String,
        reason: String,
    },
    Rules {
        site: String,
        meeting: String,
        rule: Rule,
    },
    Override {
        scope: String,
        conversion: Option<Conversion>,
    },
    Guest {
        sku: String,
        points: i64,
        cents: i64,
    },
    Photo {
        sku: String,
        value: String,
    },
    Integration {
        enabled: bool,
    },
    Open {
        site: String,
        cents: i64,
    },
    Close {
        id: String,
        cents: i64,
        note: String,
    },
    Refund {
        id: String,
        reason: String,
        restock: bool,
        #[serde(default)]
        external: bool,
    },
    Step {
        id: String,
        zone: String,
        status: String,
        note: String,
        #[serde(default)]
        version: Option<i64>,
    },
    Amend {
        id: String,
        zone: String,
        status: String,
        sku: String,
        note: String,
        version: i64,
    },
    ConfirmChanges {
        id: String,
        zone: String,
        version: i64,
    },
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut c = pool.begin().await?;
    let r = ops::lock(&mut c, &o, y, &u, input.revision).await?;
    let mut cfg: Config = read(&mut c, &o, y, "pos").await?;
    let mut result = json!({"ok":true});
    let log = match input.change {
        Change::Integration { enabled } => {
            require(r.admin)?;
            cfg.integrated = enabled;
            if enabled {
                "Activación del arqueo integrado"
            } else {
                "Desactivación del arqueo integrado"
            }
            .to_owned()
        }
        Change::OrderAccess {
            version,
            mobile,
            bar,
            physical,
        } => {
            require(r.admin)?;
            sales::access(&mut c, &vault, &o, y, &version, mobile, bar, physical).await?
        }
        Change::CloseOrder { order, reason } => {
            require(r.admin)?;
            sales::close(&mut c, &o, y, &order, &reason).await?
        }
        Change::Rules {
            site,
            meeting,
            rule: p,
        } => {
            require(r.admin)?;
            conversion(&p.mixed, p.rate, &p.round)?;
            ensure(
                (p.points || p.cash || p.card)
                    && (!p.mobile || p.pickup || p.table)
                    && (1..=500).contains(&p.limit)
                    && (p.starts.is_empty() || p.ends.is_empty() || p.starts < p.ends)
                    && p.starts.len() <= 16
                    && p.ends.len() <= 16,
                "Revisa formas de pago, horario y capacidad.",
            )?;
            if site != "*" {
                let stock = inventory::Stock::load(&mut c, &o, y).await?;
                ensure(stock.sites.contains_key(&site), "Ubicación no válida.")?;
            }
            if !meeting.is_empty() {
                Uuid::parse_str(&meeting).map_err(|_| invalid("Evento no válido."))?;
            }
            cfg.rules.insert(format!("{site}/{meeting}"), p);
            "Reglas del terminal".into()
        }
        Change::Override {
            scope,
            conversion: v,
        } => {
            require(r.admin)?;
            ensure(
                (scope.starts_with("cat:") || scope.starts_with("sku:")) && scope.len() < 100,
                "Ámbito no válido.",
            )?;
            if let Some(a) = v {
                conversion(&a.mixed, a.rate, &a.round)?;
                cfg.overrides.insert(scope, a);
            } else {
                cfg.overrides.remove(&scope);
            }
            "Conversión de puntos".into()
        }
        Change::Guest { sku, points, cents } => {
            require(r.admin)?;
            ensure(
                (1..=100000).contains(&points)
                    && (0..=100000000).contains(&cents)
                    && sku.len() <= 50,
                "Tarifa no válida.",
            )?;
            cfg.guest.insert(sku, (points, cents));
            "Tarifa de invitado".into()
        }
        Change::Photo { sku, value } => {
            require(r.catalog)?;
            let data = crate::brand::prepare(value).await?;
            sqlx::query("INSERT INTO product_photo VALUES($1,$2,$3,$4) ON CONFLICT(org,yr,sku) DO UPDATE SET photo=excluded.photo").bind(&o).bind(y).bind(&sku).bind(data).execute(&mut *c).await?;
            "Foto de producto".into()
        }
        Change::Open { site, cents } => {
            require(r.cash && r.at("cajero", &site, None))?;
            let stock = inventory::Stock::load(&mut c, &o, y).await?;
            ensure(
                stock.sites.contains_key(&site) && (0..=100000000).contains(&cents),
                "Revisa la ubicación y el fondo.",
            )?;
            let code = id();
            let n=sqlx::query("INSERT INTO till(org,yr,id,site,operator,opened,float_cents) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(&o).bind(y).bind(&code).bind(site).bind(&u.uid).bind(now()).bind(cents).execute(&mut *c).await?.rows_affected();
            ensure(n == 1, "Ya hay una caja abierta en esa ubicación.")?;
            result["id"] = json!(code);
            format!("Apertura de caja · {code}")
        }
        Change::Close { id, cents, note } => {
            require(r.cash)?;
            let drawer: Till =
                sqlx::query_as("SELECT * FROM till WHERE org=$1 AND yr=$2 AND id=$3 AND closed=0")
                    .bind(&o)
                    .bind(y)
                    .bind(&id)
                    .fetch_one(&mut *c)
                    .await?;
            require((r.admin || drawer.operator == u.uid) && r.at("cajero", &drawer.site, None))?;
            let holds:i64=sqlx::query_scalar("SELECT COUNT(*) FROM sale_order WHERE org=$1 AND yr=$2 AND till=$3 AND status='open'")
                .bind(&o).bind(y).bind(&id).fetch_one(&mut *c).await?;
            ensure(
                holds == 0,
                "Quedan pedidos de barra pendientes de pago en esta caja.",
            )?;
            let expected = cash::expected(&mut c, &o, y, &drawer).await?;
            ensure(
                (0..=1000000000).contains(&cents)
                    && note.len() <= 300
                    && (cents == expected || note.trim().len() >= 4),
                "Revisa el importe y justifica el descuadre.",
            )?;
            sqlx::query("UPDATE till SET expected=$2,counted=$3,closed=$4,note=$5 WHERE id=$1")
                .bind(&id)
                .bind(expected)
                .bind(cents)
                .bind(now())
                .bind(note)
                .execute(&mut *c)
                .await?;
            result["difference"] = json!(cents - expected);
            format!("Cierre de caja · {id}")
        }
        Change::Step {
            id,
            zone,
            status,
            note,
            version,
        } => {
            kitchen::apply(
                &mut c,
                &o,
                y,
                &r,
                &u,
                &id,
                &zone,
                Action::Step {
                    status,
                    note,
                    version,
                },
            )
            .await?
        }
        Change::Amend {
            id,
            zone,
            sku,
            note,
            status,
            version,
        } => {
            kitchen::apply(
                &mut c,
                &o,
                y,
                &r,
                &u,
                &id,
                &zone,
                Action::Amend {
                    sku,
                    note,
                    status,
                    version,
                },
            )
            .await?
        }
        Change::ConfirmChanges { id, zone, version } => {
            kitchen::apply(
                &mut c,
                &o,
                y,
                &r,
                &u,
                &id,
                &zone,
                Action::Confirm { version },
            )
            .await?
        }
        Change::Refund {
            id,
            reason,
            restock,
            external,
        } => {
            require(r.admin)?;
            let v: Ticket =
                sqlx::query_as("SELECT * FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3")
                    .bind(&o)
                    .bind(y)
                    .bind(&id)
                    .fetch_one(&mut *c)
                    .await?;
            ensure(
                v.voided == 0 && reason.trim().len() >= 4 && reason.len() <= 250,
                "Venta ya devuelta o motivo incompleto.",
            )?;
            if v.method == "TPV" && local(&mut c).await? {
                ensure(
                    external,
                    "Confirma primero la devolución en el comercio del TPV.",
                )?;
            }
            if v.cents > 0 && !v.till.is_empty() {
                ensure(
                    till(&mut c, &o, y, &v.site).await? == v.till,
                    "La caja de esta venta se ha cerrado.",
                )?
            }
            if !v.guest.is_empty() {
                visitors::adjust(&mut c, &o, y, &v.guest, v.points, &ops::id(), "Devolución")
                    .await?;
            } else if v.points > 0 {
                wallet::refund(&mut c, &o, y, &id, v.member).await?;
            }
            if restock {
                inventory::restore(&mut c, &o, y, &id).await?;
            }
            sqlx::query(
                "UPDATE sale_ticket SET voided=$4,reason=$5 WHERE org=$1 AND yr=$2 AND id=$3",
            )
            .bind(&o)
            .bind(y)
            .bind(&id)
            .bind(now())
            .bind(&reason)
            .execute(&mut *c)
            .await?;
            sqlx::query("UPDATE kitchen SET status='cancelled',changed=$4 WHERE org=$1 AND yr=$2 AND ticket=$3").bind(&o).bind(y).bind(&id).bind(now()).execute(&mut *c).await?;
            if v.guest.is_empty() {
                sqlx::query(
                    "INSERT INTO demo_entry VALUES($1,$2,$3,$4,$5,$6,$7,'Devolución',$8,'')",
                )
                .bind(&o)
                .bind(y)
                .bind(ops::id())
                .bind(v.member)
                .bind(now())
                .bind(-v.cents)
                .bind(v.points)
                .bind(format!("Ticket #{} · {reason}", v.number))
                .execute(&mut *c)
                .await?;
            }
            format!(
                "Devolución del ticket #{} · {} · reintegro externo confirmado {external}",
                v.number, v.method
            )
        }
    };
    save(&mut c, &o, y, "pos", &cfg).await?;
    audit(&mut c, &u.uid, &o, &log).await?;
    c.commit().await?;
    Ok(Json(result))
}

pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    vault: &Vault,
) -> Result<Value> {
    if !(r.admin || r.wallet || r.guest || r.cash || r.kitchen || r.bar || r.catalog) {
        return Ok(Value::Null);
    }
    let mut cfg: Config = read(c, o, y, "pos").await?;
    cfg.rules.entry("*/".into()).or_default();
    let photos: Map<String, String> = sqlx::query_as::<_, (String, String)>(
        "SELECT sku,photo FROM product_photo WHERE org=$1 AND yr=$2 AND photo<>''",
    )
    .bind(o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?
    .into_iter()
    .collect();
    let mut tills: Vec<Till> = vec![];
    let mut linked = Value::Null;
    if r.cash || r.admin {
        tills=sqlx::query_as("SELECT * FROM till WHERE org=$1 AND yr=$2 AND ($3=1 OR operator=$4) ORDER BY opened DESC").bind(o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(&mut *c).await?;
        linked = cash::Desk::new(o, y, u, r).overview(c, &mut tills).await?;
    }
    let general = r.admin || r.cash || r.bar || r.kitchen;
    let mut tickets:Vec<Ticket>=sqlx::query_as("SELECT * FROM sale_ticket WHERE org=$1 AND yr=$2 AND ($3=1 OR (member=$4 AND member>0) OR guest IN (SELECT id FROM visitor WHERE org=$1 AND yr=$2 AND owner=$5)) ORDER BY number DESC").bind(o).bind(y).bind(i64::from(general)).bind(if r.wallet{r.member}else{0}).bind(if r.guest{&u.uid[..]}else{"-"}).fetch_all(&mut *c).await?;
    let owned: std::collections::BTreeSet<String> = if r.guest && general {
        sqlx::query_scalar("SELECT id FROM visitor WHERE org=$1 AND yr=$2 AND owner=$3")
            .bind(o)
            .bind(y)
            .bind(&u.uid)
            .fetch_all(&mut *c)
            .await?
            .into_iter()
            .collect()
    } else {
        Default::default()
    };
    let own =
        |t: &Ticket| r.wallet && r.member > 0 && t.member == r.member || owned.contains(&t.guest);
    if general && !r.admin {
        tickets.retain(|t| kitchen::allowed(r, t) || own(t));
    }
    let staff = tickets
        .iter()
        .map(|t| (t.id.as_str(), t))
        .collect::<Map<_, _>>();
    let mut jobs: Vec<Job> =
        sqlx::query_as("SELECT * FROM kitchen WHERE org=$1 AND yr=$2 ORDER BY changed,zone")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    jobs.retain(|a| staff.contains_key(a.ticket.as_str()));
    for j in &mut jobs {
        j.visible(r, staff[j.ticket.as_str()])?;
    }
    for a in &mut tickets {
        if !r.admin && !(r.cash && r.at("cajero", &a.site, Some(&a.meeting))) {
            let only_prep =
                r.kitchen && !(r.bar && r.at("camarero", &a.site, Some(&a.meeting))) && !own(a);
            a.member = 0;
            a.guest.clear();
            a.till.clear();
            if only_prep {
                a.points = 0;
                a.cents = 0;
                a.method.clear();
                a.reason.clear();
                a.detail=encode(&decode::<Vec<Value>>(&a.detail)?.iter().map(|l|json!({"sku":l["sku"],"label":l["label"],"quantity":l["quantity"],"zone":l["zone"],"allergens":l["allergens"]})).collect::<Vec<_>>())?;
            }
        }
    }
    let mut out = json!({"config":cfg,"photos":photos,"tickets":tickets,"jobs":jobs,"tills":tills,"linked":linked});
    if r.bar || r.cash || r.admin {
        out["open"] = json!(
            sqlx::query_scalar::<_, String>(
                "SELECT site FROM till WHERE org=$1 AND yr=$2 AND closed=0"
            )
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?
        );
    }
    if local(c).await? {
        sales::overview(c, vault, o, y, r, u, &mut out).await?;
    }
    Ok(out)
}
pub async fn board(State(pool): State<AnyPool>, Path(o): Path<String>) -> Output {
    let visible:Vec<(i64,String)>=sqlx::query_as("SELECT t.number,t.progress FROM kitchen_progress t JOIN club c ON t.org=c.org AND t.yr=c.active
        JOIN org_policy p ON p.org=c.org AND p.paused=0 WHERE t.org=$1 AND t.progress IN ('working','ready')
        ORDER BY t.number LIMIT 100").bind(o).fetch_all(&pool).await?;
    Ok(Json(json!({"orders":visible})))
}
