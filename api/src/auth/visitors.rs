use super::{ops::*, *};
use crate::write::ensure;
use std::collections::BTreeMap as Map;

#[derive(Default, Serialize, Deserialize)]
struct Config {
    rules: Map<String, Door>,
    guests: Policy,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Door {
    price: i64,
    paid: bool,
    pass_only: bool,
    reentry: bool,
    advance: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Policy {
    rate: i64,
    cap: i64,
    age: String,
    web: bool,
    verify_hours: i64,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            rate: 1,
            cap: 50000,
            age: "block".into(),
            web: false,
            verify_hours: 12,
        }
    }
}
#[derive(FromRow)]
pub(crate) struct Visitor {
    pub id: String,
    pub owner: String,
    pub age: String,
    pub verified: i64,
    balance: i64,
}
#[derive(FromRow, Serialize)]
struct DoorRow {
    id: String,
    title: String,
    begins: String,
    finishes: String,
    capacity: i64,
    inside: i64,
    visits: i64,
    issued: i64,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Policy {
        guests: Policy,
    },
    Door {
        meeting: String,
        rule: Door,
    },
    Purchase {
        #[serde(default)]
        till: Option<String>,
        pass: String,
        cents: i64,
        method: String,
        contact: String,
        link: bool,
    },
    Link {
        pass: String,
    },
    Verify {
        pass: String,
        age: String,
    },
    Block {
        pass: String,
    },
    Lookup {
        pass: String,
    },
    Issue {
        #[serde(default)]
        till: Option<String>,
        meeting: String,
        description: String,
        method: String,
    },
    Revoke {
        #[serde(default)]
        till: Option<String>,
        id: String,
    },
    Scan {
        meeting: String,
        pass: String,
        enter: bool,
    },
}
fn enabled(disabled: &str, key: &str) -> bool {
    !disabled.split(',').any(|k| k == key)
}
pub(crate) async fn lookup(c: &mut AnyConnection, o: &str, y: i64, pass: &str) -> Result<Visitor> {
    sqlx::query_as("SELECT v.* FROM visitor v JOIN org_policy p ON v.org=p.org WHERE v.org=$1 AND v.yr=$2 AND v.fingerprint=$3 AND v.blocked=0 AND (','||p.disabled||',') NOT LIKE '%,guest,%'").bind(o).bind(y).bind(digest(pass)).fetch_optional(c).await?.ok_or(invalid("QR de invitado desconocido o bloqueado."))
}
pub(crate) async fn age_ok(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    v: &Visitor,
    checked: bool,
) -> Result<bool> {
    let config: Config = read(c, o, y, "visitors").await?;
    Ok(v.age != "minor"
        && match config.guests.age.as_str() {
            "each" => checked,
            "desk" => {
                matches!(v.age.as_str(), "adult" | "band")
                    && v.verified + config.guests.verify_hours * 3600 > now()
            }
            _ => false,
        })
}
pub(crate) async fn adjust(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    visitor: &str,
    points: i64,
    key: &str,
    kind: &str,
) -> Result<()> {
    let n = sqlx::query(
        "UPDATE visitor SET balance=balance+$4 WHERE org=$1 AND yr=$2 AND id=$3 AND balance+$4>=0",
    )
    .bind(o)
    .bind(y)
    .bind(visitor)
    .bind(points)
    .execute(&mut *c)
    .await?
    .rows_affected();
    ensure(n == 1, "El invitado no dispone de suficientes puntos.")?;
    sqlx::query("INSERT INTO visitor_move VALUES($1,$2,$3,$4,$5,$6,0,$7)")
        .bind(o)
        .bind(y)
        .bind(key)
        .bind(visitor)
        .bind(now())
        .bind(points)
        .bind(kind)
        .execute(c)
        .await?;
    Ok(())
}
async fn summary(c: &mut AnyConnection, v: &Visitor) -> Result<Value> {
    let rows:Vec<(i64,i64,i64,String)>=sqlx::query_as("SELECT instant,points,cents,method FROM visitor_move WHERE guest=$1 ORDER BY instant DESC LIMIT 100").bind(&v.id).fetch_all(c).await?;
    Ok(json!({"balance":v.balance,"history":rows,"code":&v.id[..8]}))
}
async fn check_cap(c: &mut AnyConnection, id: &str, cents: i64, cap: i64) -> Result<()> {
    let used: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(cents),0) AS BIGINT) FROM visitor_move WHERE guest=$1",
    )
    .bind(id)
    .fetch_one(&mut *c)
    .await?;
    let held:i64=sqlx::query_scalar("SELECT CAST(COALESCE(SUM(cents),0) AS BIGINT) FROM topup_order WHERE guest=$1 AND credited=0 AND status IN ('open','review')")
        .bind(id).fetch_one(c).await?;
    ensure(
        cap == 0 || used + held + cents <= cap,
        "Se supera el límite de recargas del invitado.",
    )
}
pub(crate) async fn online_quote(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    pass: &str,
    cents: i64,
    rate: i64,
) -> Result<Option<String>> {
    let cfg: Config = read(c, o, y, "visitors").await?;
    ensure(
        cfg.guests.rate == rate && rate > 0,
        "Ha cambiado la equivalencia de puntos. Actualiza la página.",
    )?;
    ensure(
        (100..=1000000).contains(&cents) && cents % 100 == 0,
        "Escribe un importe en euros enteros.",
    )?;
    if pass.is_empty() {
        ensure(
            cfg.guests.cap == 0 || cents <= cfg.guests.cap,
            "Se supera el límite del monedero.",
        )?;
        return Ok(None);
    }
    let v = lookup(c, o, y, pass).await?;
    check_cap(c, &v.id, cents, cfg.guests.cap).await?;
    Ok(Some(v.id))
}

pub(crate) struct WebCredit<'a> {
    pub guest: Option<String>,
    pub contact: &'a str,
    pub cents: i64,
    pub points: i64,
    pub code: &'a str,
}
pub(crate) async fn credit_online(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    vault: &Vault,
    tx: WebCredit<'_>,
) -> Result<Option<String>> {
    let guest = if let Some(v) = tx.guest {
        v
    } else {
        let pass = format!("G-{}", token());
        let v = id();
        sqlx::query("INSERT INTO visitor(org,yr,id,fingerprint,secret,contact,balance,created) VALUES($1,$2,$3,$4,$5,$6,0,$7)")
           .bind(o).bind(y).bind(&v).bind(digest(&pass)).bind(vault.seal(pass.as_bytes())?).bind(tx.contact).bind(now()).execute(&mut *c).await?;
        v
    };
    let n = sqlx::query(
        "UPDATE visitor SET balance=balance+$4 WHERE org=$1 AND yr=$2 AND id=$3 AND blocked=0",
    )
    .bind(o)
    .bind(y)
    .bind(&guest)
    .bind(tx.points)
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(None);
    }
    sqlx::query("INSERT INTO visitor_move VALUES($1,$2,$3,$4,$5,$6,$7,'TPV')")
        .bind(o)
        .bind(y)
        .bind(tx.code)
        .bind(&guest)
        .bind(now())
        .bind(tx.points)
        .bind(tx.cents)
        .execute(c)
        .await?;
    Ok(Some(guest))
}

struct Purchase<'a> {
    key: String,
    pass: String,
    cents: i64,
    contact: String,
    method: String,
    owner: &'a str,
    policy: &'a Policy,
}
async fn purchase(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    vault: &Vault,
    request: Purchase<'_>,
) -> Result<Value> {
    let Purchase {
        key,
        mut pass,
        cents,
        contact,
        method,
        owner,
        policy: p,
    } = request;
    ensure(
        (100..=1000000).contains(&cents) && cents % 100 == 0,
        "Escribe un importe en euros enteros.",
    )?;
    let points = cents / 100 * p.rate;
    if pass.is_empty() {
        pass = format!("G-{}", token());
        let contact = if contact.trim().is_empty() {
            String::new()
        } else {
            vault.seal(email(&contact)?.as_bytes())?
        };
        sqlx::query("INSERT INTO visitor(org,yr,id,fingerprint,secret,contact,owner,balance,created) VALUES($1,$2,$3,$4,$5,$6,$7,0,$8)").bind(o).bind(y).bind(id()).bind(digest(&pass)).bind(vault.seal(pass.as_bytes())?).bind(contact).bind(owner).bind(now()).execute(&mut *c).await?;
    }
    let mut v = lookup(c, o, y, &pass).await?;
    check_cap(c, &v.id, cents, p.cap).await?;
    sqlx::query("UPDATE visitor SET balance=balance+$2 WHERE id=$1")
        .bind(&v.id)
        .bind(points)
        .execute(&mut *c)
        .await?;
    sqlx::query("INSERT INTO visitor_move VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(o)
        .bind(y)
        .bind(key)
        .bind(&v.id)
        .bind(now())
        .bind(points)
        .bind(cents)
        .bind(&method)
        .execute(&mut *c)
        .await?;
    v.balance += points;
    let mut result = summary(c, &v).await?;
    result["pass"] = json!(pass);
    Ok(result)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Public {
    #[serde(default)]
    pass: String,
    #[serde(default)]
    cents: i64,
    #[serde(default)]
    contact: String,
    #[serde(default)]
    key: String,
}
pub async fn web(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    Path(o): Path<String>,
    Json(a): Json<Public>,
) -> Output {
    let mut c = pool.begin().await?;
    if a.cents != 0 {
        Uuid::parse_str(&a.key).map_err(|_| invalid("Identificador de compra no válido."))?;
        sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
            .bind(&o)
            .execute(&mut *c)
            .await?;
    }
    let (name,disabled,y):(String,String,i64)=sqlx::query_as("SELECT d.label,p.disabled,c.active FROM demo_org d JOIN org_policy p ON p.org=d.org JOIN club c ON c.org=d.org WHERE p.paused=0 AND p.org=$1").bind(&o).fetch_one(&mut *c).await?;
    let p: Config = read(&mut c, &o, y, "visitors").await?;
    require(enabled(&disabled, "guest"))?;
    let web = p.guests.web && enabled(&disabled, "tpv") && !local(&mut c).await?;
    let mut data = if a.cents != 0 {
        require(web)?;
        let n = sqlx::query("INSERT INTO visitor_request VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(&o)
            .bind(y)
            .bind(a.key)
            .execute(&mut *c)
            .await?
            .rows_affected();
        ensure(n == 1, "Compra ya registrada. Consulta el saldo.")?;
        purchase(
            &mut c,
            &o,
            y,
            &vault,
            Purchase {
                key: id(),
                pass: a.pass,
                cents: a.cents,
                contact: a.contact,
                method: "TPV".into(),
                owner: "",
                policy: &p.guests,
            },
        )
        .await?
    } else if !a.pass.is_empty() {
        let v = lookup(&mut c, &o, y, &a.pass).await?;
        summary(&mut c, &v).await?
    } else {
        json!({})
    };
    let identity: crate::Org = sqlx::query_as(&format!("{} WHERE o.org=$1", crate::ORG_SELECT))
        .bind(&o)
        .fetch_one(&mut *c)
        .await?;
    data["icon"] = json!(crate::brand::icon_path(&identity, 192));
    data["accent"] = json!(identity.accent);
    data["kit"] = crate::brand::kit::read(&mut c, &o).await?.guest();
    data["name"] = json!(name);
    let terminal = billing::gateway::topups::shop(&mut c, &vault, &o, y).await?;
    data["web"] = json!(web || !terminal.is_null());
    data["online"] = terminal;
    data["rate"] = json!(p.guests.rate);
    c.commit().await?;
    Ok(Json(data))
}
async fn doors(c: &mut AnyConnection, o: &str, y: i64) -> Result<Vec<DoorRow>> {
    Ok(sqlx::query_as("SELECT m.id,m.title,m.begins,m.finishes,m.capacity,
 (SELECT COUNT(*) FROM attendance a WHERE a.org=m.org AND a.yr=m.yr AND a.meeting=m.id AND a.inside=1) AS inside,
 (SELECT CAST(COALESCE(SUM(a.visits),0) AS BIGINT) FROM attendance a WHERE a.org=m.org AND a.yr=m.yr AND a.meeting=m.id) AS visits,
 (SELECT COUNT(*) FROM event_pass p WHERE p.org=m.org AND p.yr=m.yr AND p.meeting=m.id AND p.revoked=0) AS issued
 FROM meeting m WHERE m.org=$1 AND m.yr=$2 AND m.cancelled=0 ORDER BY m.begins").bind(o).bind(y).fetch_all(c).await?)
}
async fn event(c: &mut AnyConnection, o: &str, y: i64, k: &str) -> Result<DoorRow> {
    doors(c, o, y)
        .await?
        .into_iter()
        .find(|a| a.id == k)
        .ok_or(invalid("Evento cancelado o desconocido."))
}
async fn scan(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    pass: &str,
    m: &DoorRow,
    p: &Door,
    enter: bool,
) -> Result<Value> {
    let stamp = club::calendar::stamp()?;
    let (subject, label, paid, member) = if pass.starts_with("E-") {
        let (id,description,revoked):(String,String,i64)=sqlx::query_as("SELECT id,description,revoked FROM event_pass WHERE org=$1 AND yr=$2 AND meeting=$3 AND hash=$4").bind(o).bind(y).bind(&m.id).bind(digest(pass)).fetch_optional(&mut *c).await?.ok_or(invalid("Entrada desconocida en este evento."))?;
        ensure(!enter || revoked == 0, "Entrada revocada.")?;
        (format!("E{id}"), description, true, false)
    } else if pass.starts_with("G-") {
        let v = lookup(c, o, y, pass).await?;
        (format!("G{}", v.id), "Invitado".into(), false, false)
    } else {
        let person = wallet::resolve(c, o, y, pass).await?;
        let paid:i64=sqlx::query_scalar("SELECT CAST(CASE WHEN paid=due THEN 1 ELSE 0 END AS BIGINT) FROM demo_fee WHERE org=$1 AND yr=$2 AND household=$3").bind(o).bind(y).bind(person.household).fetch_one(&mut *c).await?;
        (format!("M{}", person.id), person.fullname, paid == 1, true)
    };
    let (visits, inside): (i64, i64) = sqlx::query_as(
        "SELECT visits,inside FROM attendance WHERE org=$1 AND yr=$2 AND meeting=$3 AND subject=$4",
    )
    .bind(o)
    .bind(y)
    .bind(&m.id)
    .bind(&subject)
    .fetch_optional(&mut *c)
    .await?
    .unwrap_or_default();
    if enter {
        ensure(
            stamp >= m.begins && stamp <= m.finishes,
            "Fuera del horario de acceso.",
        )?;
        ensure(
            inside == 0 && (visits == 0 || p.reentry),
            "Credencial ya utilizada.",
        )?;
        ensure(
            (!p.pass_only || pass.starts_with("E-")) && (!p.paid || paid),
            "Se exige entrada o cuota al corriente.",
        )?;
        ensure(m.capacity == 0 || m.inside < m.capacity, "Aforo completo.")?;
    } else {
        ensure(inside == 1, "Esta credencial no está dentro.")?;
    }
    sqlx::query("INSERT INTO attendance VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(org,yr,meeting,subject) DO UPDATE SET visits=excluded.visits,inside=excluded.inside,instant=excluded.instant").bind(o).bind(y).bind(&m.id).bind(&subject).bind(visits+i64::from(enter)).bind(i64::from(enter)).bind(now()).execute(c).await?;
    Ok(
        json!({"label":label,"subject":subject,"member":member,"inside":m.inside+if enter{1}else{-1}}),
    )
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
    let disabled: String = sqlx::query_scalar("SELECT disabled FROM org_policy WHERE org=$1")
        .bind(&o)
        .fetch_one(&mut *c)
        .await?;
    let mut cfg: Config = read(&mut c, &o, y, "visitors").await?;
    let mut data = json!({"ok":true});
    let log = match input.change {
        Change::Policy { guests: p } => {
            require(r.admin)?;
            ensure(
                (1..=1000).contains(&p.rate)
                    && (0..=100000000).contains(&p.cap)
                    && (1..=168).contains(&p.verify_hours)
                    && matches!(p.age.as_str(), "block" | "each" | "desk"),
                "Revisa la tarifa o la verificación de edad.",
            )?;
            cfg.guests = p;
            "Reglas de invitados".into()
        }
        Change::Door { meeting, rule } => {
            require(r.admin && r.gate)?;
            event(&mut c, &o, y, &meeting).await?;
            ensure(
                (0..=10000000).contains(&rule.price),
                "Precio de entrada fuera de rango.",
            )?;
            cfg.rules.insert(meeting, rule);
            "Configuración de acceso".into()
        }
        Change::Purchase {
            till,
            pass,
            cents,
            method,
            contact,
            link,
        } => {
            require(
                enabled(&disabled, "guest")
                    && ((r.cash && method == "Efectivo")
                        || method == "TPV" && r.tpv && (r.cash || r.guest && cfg.guests.web)),
            )?;
            require(!link || r.guest)?;
            let key = id();
            pos::cash::Desk::new(&o, y, &u, &r)
                .collect(
                    &mut c,
                    &method,
                    till.as_deref(),
                    pos::cash::Source::Guest(&key),
                    cents,
                )
                .await?;
            data = purchase(
                &mut c,
                &o,
                y,
                &vault,
                Purchase {
                    key,
                    pass,
                    cents,
                    method,
                    contact,
                    owner: if link { &u.uid } else { "" },
                    policy: &cfg.guests,
                },
            )
            .await?;
            format!("Compra de invitado · {cents} céntimos")
        }
        Change::Link { pass } => {
            require(r.guest)?;
            let v = lookup(&mut c, &o, y, &pass).await?;
            require(v.owner.is_empty())?;
            sqlx::query("UPDATE visitor SET owner=$2 WHERE id=$1")
                .bind(&v.id)
                .bind(&u.uid)
                .execute(&mut *c)
                .await?;
            "Vinculación de invitado".into()
        }
        Change::Lookup { pass } => {
            require(r.cash || r.guest)?;
            let v = lookup(&mut c, &o, y, &pass).await?;
            require(r.cash || v.owner == u.uid)?;
            data = summary(&mut c, &v).await?;
            data["pass"] = json!(pass);
            "Consulta de invitado".into()
        }
        Change::Verify { pass, age } => {
            require(r.cash)?;
            let v = lookup(&mut c, &o, y, &pass).await?;
            ensure(
                matches!(age.as_str(), "adult" | "minor" | "band" | "unknown"),
                "Verificación desconocida.",
            )?;
            require(r.admin || v.age != "minor" || age == "minor")?;
            sqlx::query("UPDATE visitor SET age=$2,verified=$3 WHERE id=$1")
                .bind(&v.id)
                .bind(&age)
                .bind(now())
                .execute(&mut *c)
                .await?;
            format!("Comprobación de edad · {} · {age}", v.id)
        }
        Change::Block { pass } => {
            let v = lookup(&mut c, &o, y, &pass).await?;
            require(r.admin || r.guest && u.uid == v.owner)?;
            sqlx::query("UPDATE visitor SET blocked=1 WHERE id=$1")
                .bind(&v.id)
                .execute(&mut *c)
                .await?;
            "Bloqueo de invitado".into()
        }
        Change::Issue {
            till,
            meeting,
            description,
            method,
        } => {
            require(enabled(&disabled, "gate") && (r.cash || r.wallet || r.guest))?;
            let m = event(&mut c, &o, y, &meeting).await?;
            let p = cfg
                .rules
                .get(&meeting)
                .ok_or(invalid("Configura el acceso al evento."))?;
            let stamp = club::calendar::stamp()?;
            ensure(
                stamp <= m.finishes && (p.advance || stamp >= m.begins),
                "Fuera del periodo de venta.",
            )?;
            ensure(
                m.capacity == 0 || m.issued < m.capacity,
                "Entradas agotadas.",
            )?;
            let invite = method == "Invitación";
            require(if invite {
                r.admin
            } else if p.price > 0 {
                method == "TPV" && r.tpv || method == "Efectivo" && r.cash
            } else {
                method == "Gratis"
            })?;
            if p.price > 0 && !invite && !r.cash && r.member > 0 {
                let minor: i64 = sqlx::query_scalar(
                    "SELECT minor FROM roster WHERE org=$1 AND yr=$2 AND id=$3 AND enabled=1",
                )
                .bind(&o)
                .bind(y)
                .bind(r.member)
                .fetch_one(&mut *c)
                .await?;
                require(minor == 0)?;
            }
            let pass = format!("E-{}", token());
            let cents = if invite { 0 } else { p.price };
            let key = id();
            pos::cash::Desk::new(&o, y, &u, &r)
                .collect(
                    &mut c,
                    &method,
                    till.as_deref(),
                    pos::cash::Source::Entry(&key, &meeting),
                    cents,
                )
                .await?;
            let owner = if r.cash { "" } else { &u.uid };
            let label = name(&description)?;
            sqlx::query("INSERT INTO event_pass(org,yr,meeting,id,hash,wallet,issuer,owner,description,cents,method,issued) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)").bind(&o).bind(y).bind(meeting).bind(&key).bind(digest(&pass)).bind(vault.seal(pass.as_bytes())?).bind(&u.uid).bind(owner).bind(&label).bind(cents).bind(&method).bind(now()).execute(&mut *c).await?;
            data = json!({"pass":pass,"name":m.title,"label":label,"cents":cents});
            format!("Entrada · {method} · {cents} céntimos")
        }
        Change::Revoke { id, till } => {
            require(r.admin)?;
            let n=sqlx::query("UPDATE event_pass SET revoked=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND revoked=0 AND NOT EXISTS(SELECT 1 FROM attendance WHERE org=$1 AND yr=$2 AND subject=$5)").bind(&o).bind(y).bind(&id).bind(now()).bind(format!("E{id}")).execute(&mut *c).await?.rows_affected();
            ensure(n == 1, "La entrada ya está usada o revocada.")?;
            let meeting: String = sqlx::query_scalar(
                "SELECT meeting FROM event_pass WHERE org=$1 AND yr=$2 AND id=$3",
            )
            .bind(&o)
            .bind(y)
            .bind(&id)
            .fetch_one(&mut *c)
            .await?;
            pos::cash::Desk::new(&o, y, &u, &r)
                .refund(
                    &mut c,
                    till.as_deref(),
                    pos::cash::Source::Entry(&id, &meeting),
                )
                .await?;
            "Anulación de entrada".into()
        }
        Change::Scan {
            meeting,
            pass,
            enter,
        } => {
            require(r.gate && r.at("acceso", "", Some(&meeting)))?;
            let m = event(&mut c, &o, y, &meeting).await?;
            let p = cfg
                .rules
                .get(&meeting)
                .ok_or(invalid("Acceso no configurado."))?;
            data = scan(&mut c, &o, y, &pass, &m, p, enter).await?;
            sqlx::query("INSERT INTO gate_log VALUES($1,$2,$3,$4,$5,$6,$7)")
                .bind(&o)
                .bind(y)
                .bind(&meeting)
                .bind(data["subject"].as_str().unwrap_or_default())
                .bind(now())
                .bind(&u.uid)
                .bind(i64::from(enter))
                .execute(&mut *c)
                .await?;
            data.as_object_mut().unwrap().remove("subject");
            format!("{} · {}", if enter { "Entrada" } else { "Salida" }, m.title)
        }
    };
    save(&mut c, &o, y, "visitors", &cfg).await?;
    audit(&mut c, &u.uid, &o, &log).await?;
    c.commit().await?;
    Ok(Json(data))
}
pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    vault: &Vault,
) -> Result<Value> {
    if !(r.guest || r.admin || r.cash || r.gate || r.wallet || r.bar) {
        return Ok(Value::Null);
    }
    let cfg: Config = read(c, o, y, "visitors").await?;
    let disabled: String = sqlx::query_scalar("SELECT disabled FROM org_policy WHERE org=$1")
        .bind(o)
        .fetch_one(&mut *c)
        .await?;
    let mut events = doors(c, o, y).await?;
    if !r.admin {
        events.retain(|m| cfg.rules.contains_key(&m.id));
    }
    if !(r.admin || r.gate || r.cash) {
        for m in &mut events {
            m.visits = 0;
            m.inside = 0;
        }
    }
    let mut tickets = vec![];
    let mut visitors = vec![];
    if r.admin || r.cash || r.wallet || r.guest {
        type PassRow = (String, String, String, i64, String, String, i64, String);
        let rows:Vec<PassRow>=sqlx::query_as("SELECT id,meeting,description,cents,method,wallet,revoked,owner FROM event_pass WHERE org=$1 AND yr=$2 AND ($3=1 OR owner=$4 OR issuer=$4) ORDER BY issued DESC").bind(o).bind(y).bind(i64::from(r.admin)).bind(&u.uid).fetch_all(&mut *c).await?;
        for (id, m, label, cents, method, raw, revoked, owner) in rows {
            let pass =
                if revoked == 0 && (owner == u.uid || owner.is_empty() && (r.admin || r.cash)) {
                    String::from_utf8(vault.open(&raw)?).map_err(fail)?
                } else {
                    String::new()
                };
            tickets.push(json!({"id":id,"meeting":m,"label":label,"cents":cents,"method":method,"pass":pass,"revoked":revoked}))
        }
    }
    if r.guest {
        for (secret, balance) in sqlx::query_as::<_, (String, i64)>(
            "SELECT secret,balance FROM visitor WHERE org=$1 AND yr=$2 AND owner=$3 AND blocked=0",
        )
        .bind(o)
        .bind(y)
        .bind(&u.uid)
        .fetch_all(&mut *c)
        .await?
        {
            visitors.push(json!({"pass":String::from_utf8(vault.open(&secret)?).map_err(fail)?,"balance":balance}))
        }
    }
    let shop = if enabled(&disabled, "guest") {
        billing::gateway::topups::shop(c, vault, o, y).await?
    } else {
        Value::Null
    };
    Ok(
        json!({"online":shop,"config":cfg,"events":events,"tickets":tickets,"visitors":visitors,"guest_enabled":enabled(&disabled,"guest"),"entry_enabled":enabled(&disabled,"gate")}),
    )
}
