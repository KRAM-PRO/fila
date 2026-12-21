mod transfers;
use super::{ops::*, *};
use crate::{Fee, Member, write::ensure};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Pack {
    title: String,
    cents: i64,
    points: i64,
    bonus: i64,
    meeting: String,
    until: String,
    cap: i64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rules {
    reload: String,
    rate: i64,
    guest_rate: i64,
    cap: i64,
    pending: String,
    transfer: String,
    limit: i64,
    #[serde(default)]
    per_transfer: i64,
    #[serde(default)]
    incoming: i64,
    #[serde(default = "transfers::hours")]
    request_hours: i64,
    origins: Vec<String>,
    minors: bool,
    first_expiry: bool,
    days: i64,
    promo_days: i64,
    warning: i64,
    packs: Vec<Pack>,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            reload: "off".into(),
            rate: 1,
            guest_rate: 1,
            cap: 0,
            pending: "block".into(),
            transfer: "off".into(),
            limit: 50,
            per_transfer: 0,
            incoming: 0,
            request_hours: transfers::hours(),
            origins: vec!["purchase".into()],
            minors: false,
            first_expiry: true,
            days: 0,
            promo_days: 30,
            warning: 7,
            packs: vec![],
        }
    }
}
#[derive(FromRow, Serialize, Default)]
struct Profile {
    member: i64,
    reserved: i64,
    daily: i64,
    denied: String,
    denied_item: String,
}
#[derive(FromRow, Serialize, Default)]
struct Family {
    household: i64,
    mode: String,
    expires: i64,
}
#[derive(FromRow, Serialize, Deserialize, Clone)]
pub(crate) struct Lot {
    #[serde(default)]
    #[sqlx(default)]
    reserved: i64,
    id: String,
    origin: String,
    remaining: i64,
    expires: i64,
    meeting: String,
}
#[derive(FromRow, Serialize)]
struct RequestRow {
    id: String,
    sender: i64,
    recipient: i64,
    points: i64,
    status: String,
    initiator: i64,
    created: i64,
    expires: i64,
    decided: i64,
    #[serde(skip)]
    proposed_by: String,
    #[serde(skip)]
    funding: String,
    #[serde(skip)]
    breakdown: String,
    #[sqlx(skip)]
    parts: Vec<transfers::Part>,
    #[sqlx(skip)]
    can_answer: bool,
}
#[derive(FromRow, Serialize)]
struct Movement {
    member: i64,
    instant: i64,
    delta: i64,
    kind: String,
    cents: i64,
    method: String,
    other: i64,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Rules {
        rules: Rules,
    },
    Family {
        member: i64,
        mode: String,
        until: String,
    },
    Share {
        member: i64,
        reserved: i64,
        daily: i64,
        denied: String,
        denied_item: String,
    },
    Reload {
        #[serde(default)]
        till: Option<String>,
        member: i64,
        cents: i64,
        package: i64,
        method: String,
    },
    FindTransfer {
        member: i64,
        query: String,
    },
    TransferAlias {
        member: i64,
        label: String,
    },
    PreviewTransfer {
        member: i64,
        #[serde(default)]
        id: String,
        #[serde(default)]
        target: String,
        #[serde(default)]
        points: i64,
        #[serde(default)]
        request: bool,
    },
    Offer {
        member: i64,
        target: String,
        points: i64,
        request: bool,
        #[serde(default)]
        pin: String,
        #[serde(default)]
        expected: Option<String>,
    },
    Answer {
        member: i64,
        id: String,
        accept: bool,
        #[serde(default)]
        pin: String,
        #[serde(default)]
        expected: Option<String>,
    },
    Card {
        member: i64,
        operation: String,
        #[serde(default)]
        value: String,
    },
}
fn can_manage(r: &team::Rights, m: &Member) -> bool {
    r.wallet && (r.admin || r.member == m.id || r.member == m.household && m.minor == 1)
}
fn can_pay(r: &team::Rights, m: &Member) -> bool {
    r.wallet && (r.admin || r.member == m.id)
}
async fn person(c: &mut AnyConnection, o: &str, y: i64, id: i64) -> Result<Member> {
    sqlx::query_as("SELECT r.*,d.pass FROM roster r JOIN demo_member d ON d.org=r.org AND d.id=r.id WHERE r.org=$1 AND r.yr=$2 AND r.id=$3 AND r.enabled=1")
 .bind(o).bind(y).bind(id).fetch_optional(c).await?.ok_or(invalid("Socio no disponible."))
}
async fn policy(c: &mut AnyConnection, o: &str, y: i64) -> Result<Rules> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT settings FROM purse_config WHERE org=$1 AND yr=$2")
            .bind(o)
            .bind(y)
            .fetch_optional(c)
            .await?;
    raw.map(|s| decode(&s))
        .transpose()
        .map(Option::unwrap_or_default)
}
async fn family(c: &mut AnyConnection, o: &str, y: i64, h: i64) -> Result<Family> {
    Ok(
        sqlx::query_as("SELECT * FROM purse_family WHERE org=$1 AND yr=$2 AND household=$3")
            .bind(o)
            .bind(y)
            .bind(h)
            .fetch_optional(c)
            .await?
            .unwrap_or(Family {
                household: h,
                mode: "shared".into(),
                expires: 0,
            }),
    )
}
fn new_expiry(days: i64) -> i64 {
    if days == 0 { 0 } else { now() + 86400 * days }
}
fn valid(exp: i64) -> bool {
    exp == 0 || exp > now()
}
fn available(f: &Fee, mode: &str, member: i64, reserved: i64, all: i64) -> i64 {
    if f.paid != f.due {
        return 0;
    }
    let shared = (f.balance - all).max(0);
    match mode {
        "individual" if member != f.household => reserved,
        _ => reserved + shared,
    }
}
fn check_transfer(p: &Rules, from: &Member, to: &Member, points: i64) -> Result<()> {
    ensure(
        from.id != to.id
            && points > 0
            && points <= p.limit
            && (p.per_transfer == 0 || points <= p.per_transfer)
            && (p.incoming == 0 || points <= p.incoming),
        "Comprueba destinatario y límite de envío.",
    )?;
    ensure(
        p.transfer == "club" || p.transfer == "family" && from.household == to.household,
        "Transferencia no permitida entre estos socios.",
    )?;
    ensure(
        p.minors || from.minor == 0 && to.minor == 0,
        "Las transferencias con menores están desactivadas.",
    )
}
pub(crate) async fn resolve(c: &mut AnyConnection, o: &str, y: i64, pass: &str) -> Result<Member> {
    let i:Option<i64>=sqlx::query_scalar("SELECT d.id FROM demo_member d LEFT JOIN credential k ON k.org=d.org AND k.member=d.id WHERE d.org=$1 AND COALESCE(k.blocked,0)=0 AND (d.pass=$2 OR EXISTS(SELECT 1 FROM rotating x WHERE x.org=d.org AND x.member=d.id AND x.fingerprint=$3 AND x.expires>$4))")
 .bind(o).bind(pass).bind(digest(pass)).bind(now()).fetch_optional(&mut *c).await?;
    person(
        c,
        o,
        y,
        i.ok_or(invalid("Carnet no válido, bloqueado o caducado."))?,
    )
    .await
}

pub async fn temporary(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y, i)): Path<(String, i64, i64)>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut c = pool.begin().await?;
    sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
        .bind(&o)
        .execute(&mut *c)
        .await?;
    let r = team::scope(&mut c, &u, &o).await?;
    require(r.wallet && club::active(&mut c, &o).await? == y)?;
    let m = person(&mut c, &o, y, i).await?;
    require(can_manage(&r, &m))?;
    resolve(&mut c, &o, y, &m.pass).await?;
    let key = format!("T-{}", token());
    sqlx::query("DELETE FROM rotating WHERE expires<=$1 OR (org=$2 AND member=$3)")
        .bind(now())
        .bind(&o)
        .bind(i)
        .execute(&mut *c)
        .await?;
    sqlx::query("INSERT INTO rotating VALUES($1,$2,$3,$4)")
        .bind(digest(&key))
        .bind(&o)
        .bind(i)
        .bind(now() + 60)
        .execute(&mut *c)
        .await?;
    c.commit().await?;
    Ok(Json(json!({"pass":key,"seconds":60})))
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ReloadTerms {
    pub points: i64,
    pub bonus: i64,
    pub event: String,
    expiry: i64,
    days: i64,
    promo_days: i64,
    household: i64,
}

pub(crate) async fn may_reload(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    rights: &team::Rights,
    member: i64,
) -> Result<Member> {
    let m = person(c, o, y, member).await?;
    require(rights.cash || can_manage(rights, &m) && !(rights.member == member && m.minor == 1))?;
    Ok(m)
}
pub(crate) async fn online_quote(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    actor: &User,
    member: i64,
    cents: i64,
    package: i64,
) -> Result<ReloadTerms> {
    let rights = team::scope(c, actor, o).await?;
    require(rights.fee_tpv)?;
    let m = may_reload(c, o, y, &rights, member).await?;
    let p = policy(c, o, y).await?;
    Book { c, o, y, p }
        .quote_reload(&m, cents, package, "TPV")
        .await
}

pub(crate) async fn credit_online(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    member: i64,
    cents: i64,
    terms: ReloadTerms,
    code: &str,
) -> Result<bool> {
    let m = match person(c, o, y, member).await {
        Ok(m) => m,
        Err(e) if e.0 == StatusCode::UNPROCESSABLE_ENTITY => return Ok(false),
        Err(e) => return Err(e),
    };
    if m.household != terms.household || !valid(terms.expiry) {
        return Ok(false);
    }
    if !terms.event.is_empty() {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
        )
        .bind(o)
        .bind(y)
        .bind(&terms.event)
        .fetch_one(&mut *c)
        .await?;
        if n != 1 {
            return Ok(false);
        }
    }
    let p = policy(c, o, y).await?;
    let mut b = Book { c, o, y, p };
    let (fee, recovery) = b.fee(m.household).await?;
    if recovery == "debt" || (fee.paid != fee.due && b.p.pending == "block") {
        return Ok(false);
    }
    b.issue_reload(&m, cents, "TPV", terms, code.to_owned())
        .await?;
    Ok(true)
}

struct Book<'a> {
    c: &'a mut AnyConnection,
    o: &'a str,
    y: i64,
    p: Rules,
}
#[derive(Default)]
pub(crate) struct Debit<'a> {
    pub operation: &'a str,
    pub points: i64,
    pub target: i64,
    pub items: &'a [(String, String)],
    pub pin: &'a str,
}
struct Move<'a> {
    member: i64,
    delta: i64,
    kind: &'a str,
    cents: i64,
    method: &'a str,
    meeting: &'a str,
    other: i64,
    operation: &'a str,
    parts: &'a [Lot],
}
impl Book<'_> {
    async fn movement(&mut self, v: Move<'_>) -> Result<()> {
        sqlx::query(
            "INSERT INTO point_movement VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
        )
        .bind(id())
        .bind(self.o)
        .bind(self.y)
        .bind(v.member)
        .bind(now())
        .bind(v.delta)
        .bind(v.kind)
        .bind(v.cents)
        .bind(v.method)
        .bind(v.meeting)
        .bind(v.other)
        .bind(v.operation)
        .bind(encode(&v.parts)?)
        .execute(&mut *self.c)
        .await?;
        Ok(())
    }
    async fn mint(&mut self, member: i64, lot: &Lot, source: &str) -> Result<()> {
        sqlx::query("INSERT INTO point_lot VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,$9)")
            .bind(id())
            .bind(self.o)
            .bind(self.y)
            .bind(member)
            .bind(&lot.origin)
            .bind(lot.remaining)
            .bind(lot.expires)
            .bind(source)
            .bind(&lot.meeting)
            .execute(&mut *self.c)
            .await?;
        Ok(())
    }
    async fn fee(&mut self, h: i64) -> Result<(Fee, String)> {
        let f = sqlx::query_as("SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 AND household=$3")
            .bind(self.o)
            .bind(self.y)
            .bind(h)
            .fetch_one(&mut *self.c)
            .await?;
        let status = sqlx::query_scalar(
            "SELECT recovery FROM fee_terms WHERE org=$1 AND yr=$2 AND household=$3",
        )
        .bind(self.o)
        .bind(self.y)
        .bind(h)
        .fetch_optional(&mut *self.c)
        .await?;
        Ok((f, status.unwrap_or_default()))
    }
    async fn reserved(&mut self, h: i64) -> Result<i64> {
        Ok(sqlx::query_scalar("SELECT CAST(COALESCE(SUM(p.reserved),0) AS BIGINT) FROM purse_person p JOIN roster r ON r.org=p.org AND r.yr=p.yr AND r.id=p.member WHERE p.org=$1 AND p.yr=$2 AND r.household=$3").bind(self.o).bind(self.y).bind(h).fetch_one(&mut *self.c).await?)
    }
    async fn quote_reload(
        &mut self,
        m: &Member,
        cents: i64,
        package: i64,
        method: &str,
    ) -> Result<ReloadTerms> {
        let (f, rec) = self.fee(m.household).await?;
        let p = &self.p;
        ensure(
            rec != "debt" && (f.paid == f.due || p.pending != "block"),
            "Esta cuota no admite recargas pendientes.",
        )?;
        let methods: String =
            sqlx::query_scalar("SELECT methods FROM demo_season WHERE org=$1 AND yr=$2")
                .bind(self.o)
                .bind(self.y)
                .fetch_one(&mut *self.c)
                .await?;
        ensure(
            matches!(method, "Efectivo" | "TPV") && methods.split(',').any(|v| v == method),
            "Método no habilitado.",
        )?;
        let guest = f.paid != f.due && p.pending == "guest";
        let (points, bonus, event, limit, expiry) = if p.reload == "packs" && !guest {
            let a = p
                .packs
                .get(package as usize)
                .ok_or(invalid("Selecciona un paquete vigente."))?;
            let end = deadline(&a.until)?;
            ensure(
                valid(end) && a.cents == cents,
                "Paquete caducado o precio incorrecto.",
            )?;
            if !a.meeting.is_empty() {
                let n: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
                )
                .bind(self.o)
                .bind(self.y)
                .bind(&a.meeting)
                .fetch_one(&mut *self.c)
                .await?;
                ensure(n == 1, "El evento no está disponible.")?;
            }
            (a.points, a.bonus, a.meeting.clone(), a.cap, end)
        } else {
            ensure(
                p.reload != "off" && (100..=1000000).contains(&cents) && cents % 100 == 0,
                "Usa un importe en euros enteros con las recargas activas.",
            )?;
            (
                cents / 100 * if guest { p.guest_rate } else { p.rate },
                0,
                String::new(),
                0,
                0,
            )
        };
        let (total,partial):(i64,i64)=sqlx::query_as("SELECT CAST(COALESCE(sum(cents),0) AS BIGINT),CAST(COALESCE(sum(CASE WHEN meeting=$4 THEN cents ELSE 0 END),0) AS BIGINT) FROM point_movement WHERE org=$1 AND yr=$2 AND member=$3 AND kind='Recarga'").bind(self.o).bind(self.y).bind(m.id).bind(&event).fetch_one(&mut *self.c).await?;
        // A checkout already reserves part of the limit, including for cash sales.
        let (held,at_event):(i64,i64)=sqlx::query_as(
            "SELECT CAST(COALESCE(SUM(cents),0) AS BIGINT),CAST(COALESCE(SUM(CASE WHEN meeting=$4 THEN cents ELSE 0 END),0) AS BIGINT)
             FROM topup_order WHERE org=$1 AND yr=$2 AND member=$3 AND credited=0 AND status IN ('open','review')"
        ).bind(self.o).bind(self.y).bind(m.id).bind(&event).fetch_one(&mut *self.c).await?;
        ensure(
            (p.cap == 0 || total + held + cents <= p.cap)
                && (limit == 0 || partial + at_event + cents <= limit),
            "La recarga excede el límite de la temporada o del evento.",
        )?;
        Ok(ReloadTerms {
            points,
            bonus,
            event,
            expiry,
            days: p.days,
            promo_days: p.promo_days,
            household: m.household,
        })
    }

    async fn issue_reload(
        &mut self,
        m: &Member,
        cents: i64,
        method: &str,
        terms: ReloadTerms,
        key: String,
    ) -> Result<()> {
        let ReloadTerms {
            points,
            bonus,
            event,
            expiry,
            days,
            promo_days,
            ..
        } = terms;
        let mut parts = vec![];
        for (origin, n, days) in [("purchase", points, days), ("bonus", bonus, promo_days)] {
            if n > 0 {
                let until = new_expiry(days);
                let expires = if expiry != 0 && (until == 0 || expiry < until) {
                    expiry
                } else {
                    until
                };
                let lot = Lot {
                    reserved: 0,
                    id: id(),
                    origin: origin.into(),
                    remaining: n,
                    expires,
                    meeting: event.clone(),
                };
                self.mint(m.id, &lot, &key).await?;
                parts.push(lot)
            }
        }
        self.movement(Move {
            member: m.id,
            delta: points + bonus,
            kind: "Recarga",
            cents,
            method,
            meeting: &event,
            other: 0,
            operation: &key,
            parts: &parts,
        })
        .await
    }
    async fn plan(&mut self, m: &Member, d: &Debit<'_>) -> Result<Vec<Lot>> {
        let o = self.o;
        let y = self.y;
        let (f, rec) = self.fee(m.household).await?;
        ensure(
            rec != "debt" && (d.points == 0 || f.paid == f.due || self.p.pending != "block"),
            "Saldo insuficiente o cuota pendiente.",
        )?;
        let w = family(self.c, o, y, m.household).await?;
        let a: Profile =
            sqlx::query_as("SELECT * FROM purse_person WHERE org=$1 AND yr=$2 AND member=$3")
                .bind(o)
                .bind(y)
                .bind(m.id)
                .fetch_optional(&mut *self.c)
                .await?
                .unwrap_or_default();
        let all = self.reserved(m.household).await?;
        let fee = available(&f, &w.mode, m.id, a.reserved, all);
        let sent = d.target > 0;
        if !sent {
            let hash: String =
                sqlx::query_scalar("SELECT pin FROM credential WHERE org=$1 AND member=$2")
                    .bind(o)
                    .bind(m.id)
                    .fetch_optional(&mut *self.c)
                    .await?
                    .unwrap_or_default();
            if !hash.is_empty() {
                ensure(!d.pin.is_empty(), "El carnet requiere PIN.")?;
                verify(d.pin.into(), hash)
                    .await
                    .map_err(|_| invalid("PIN del carnet incorrecto."))?
            }
            for (id, category) in d.items {
                ensure(
                    !a.denied.split(',').any(|s| s == category)
                        && !a.denied_item.split(',').any(|s| s == id),
                    "Producto restringido por el responsable.",
                )?;
            }
        }
        if d.points == 0 {
            return Ok(vec![]);
        }
        if a.daily > 0 || sent {
            let (out,sends):(i64,i64)=sqlx::query_as("SELECT CAST(COALESCE(SUM(-delta),0) AS BIGINT),CAST(COALESCE(SUM(CASE WHEN other>0 THEN -delta ELSE 0 END),0) AS BIGINT) FROM point_movement WHERE org=$1 AND yr=$2 AND member=$3 AND delta<0 AND kind NOT IN ('Reserva','Reserva anulada') AND instant>=$4").bind(o).bind(y).bind(m.id).bind(now()/86400*86400).fetch_one(&mut *self.c).await?;
            ensure(
                (a.daily == 0 || out + d.points <= a.daily)
                    && (!sent || sends + d.points <= self.p.limit),
                "Se supera el límite diario.",
            )?;
        }
        let mut lots:Vec<Lot>=sqlx::query_as("SELECT * FROM point_lot WHERE org=$1 AND yr=$2 AND member=$3 AND remaining>0 AND (expires=0 OR expires>$4) ORDER BY id").bind(o).bind(y).bind(m.id).bind(now()).fetch_all(&mut *self.c).await?;
        if fee > 0 && valid(w.expires) {
            lots.push(Lot {
                reserved: 0,
                id: String::new(),
                origin: "fee".into(),
                remaining: fee,
                expires: w.expires,
                meeting: String::new(),
            })
        }
        if self.p.first_expiry {
            lots.sort_by_key(|l| if l.expires == 0 { i64::MAX } else { l.expires })
        }
        let mut left = d.points;
        let mut parts = vec![];
        for mut lot in lots {
            if left == 0 {
                break;
            }
            if sent && !self.p.origins.contains(&lot.origin) {
                continue;
            }
            let n = lot.remaining.min(left);
            if lot.id.is_empty() {
                lot.reserved = n.min(a.reserved);
            }
            lot.remaining = n;
            parts.push(lot);
            left -= n;
        }
        ensure(left == 0, "Saldo insuficiente o puntos no transferibles.")?;
        Ok(parts)
    }
    async fn debit(&mut self, m: &Member, d: Debit<'_>) -> Result<()> {
        let parts = self.plan(m, &d).await?;
        self.commit_parts(m, d, parts).await
    }
    async fn commit_parts(&mut self, m: &Member, d: Debit<'_>, parts: Vec<Lot>) -> Result<()> {
        if d.points == 0 {
            return Ok(());
        }
        let o = self.o;
        let y = self.y;
        let sent = d.target > 0;
        for lot in &parts {
            let n = lot.remaining;
            ensure(
                valid(lot.expires),
                "Ha caducado un lote de puntos. Actualiza el saldo.",
            )?;
            if lot.id.is_empty() {
                sqlx::query("UPDATE demo_fee SET balance=balance-$4 WHERE org=$1 AND yr=$2 AND household=$3").bind(o).bind(y).bind(m.household).bind(n).execute(&mut *self.c).await?;
                sqlx::query("UPDATE purse_person SET reserved=reserved-$4 WHERE org=$1 AND yr=$2 AND member=$3").bind(o).bind(y).bind(m.id).bind(lot.reserved).execute(&mut *self.c).await?;
            } else {
                sqlx::query("UPDATE point_lot SET remaining=remaining-$2 WHERE id=$1")
                    .bind(&lot.id)
                    .bind(n)
                    .execute(&mut *self.c)
                    .await?;
            }
            if sent {
                self.mint(d.target, lot, d.operation).await?;
            }
        }
        self.movement(Move {
            member: m.id,
            delta: -d.points,
            kind: if sent { "Envío" } else { "Consumo" },
            cents: 0,
            method: "Puntos",
            meeting: "",
            other: d.target,
            operation: d.operation,
            parts: &parts,
        })
        .await?;
        if sent {
            self.movement(Move {
                member: d.target,
                delta: d.points,
                kind: "Recepción",
                cents: 0,
                method: "Puntos",
                meeting: "",
                other: m.id,
                operation: d.operation,
                parts: &parts,
            })
            .await?
        }
        Ok(())
    }
}
pub(crate) async fn spend(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    m: &Member,
    d: Debit<'_>,
) -> Result<()> {
    let p = policy(c, o, y).await?;
    Book { c, o, y, p }.debit(m, d).await
}
pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(input): Json<Command<Change>>,
) -> Output {
    let u = user(&pool, &h).await?;
    match &input.change {
        Change::FindTransfer { .. } | Change::PreviewTransfer { .. } => {
            limit(&pool, &format!("transfer-find:{}", u.uid), 50).await?
        }
        Change::Offer { .. } | Change::Answer { accept: true, .. } => {
            limit(&pool, &format!("transfer-action:{}", u.uid), 20).await?
        }
        _ => (),
    }
    let mut tx = pool.begin().await?;
    let r = ops::lock(&mut tx, &o, y, &u, input.revision).await?;
    require(r.wallet || r.cash)?;
    let p = policy(&mut tx, &o, y).await?;
    let mut b = Book {
        c: &mut tx,
        o: &o,
        y,
        p,
    };
    let log = match input.change {
        Change::Rules { rules: p } => {
            require(r.admin && r.wallet)?;
            ensure(
                matches!(p.reload.as_str(), "off" | "fixed" | "packs")
                    && matches!(p.pending.as_str(), "block" | "allow" | "guest")
                    && matches!(p.transfer.as_str(), "off" | "family" | "club")
                    && (1..=1000).contains(&p.rate)
                    && (1..=1000).contains(&p.guest_rate)
                    && (0..=100000000).contains(&p.cap)
                    && (1..=1000000).contains(&p.limit)
                    && (0..=p.limit).contains(&p.per_transfer)
                    && (0..=1000000).contains(&p.incoming)
                    && (0..=720).contains(&p.request_hours)
                    && (p.transfer == "off" || !p.origins.is_empty())
                    && [p.days, p.promo_days, p.warning]
                        .iter()
                        .all(|v| (0..=3650).contains(v))
                    && p.packs.len() <= 30
                    && (p.reload != "packs" || !p.packs.is_empty())
                    && p.origins
                        .iter()
                        .all(|v| matches!(v.as_str(), "fee" | "purchase" | "bonus")),
                "Revisa los importes, orígenes y límites.",
            )?;
            for a in &p.packs {
                name(&a.title)?;
                deadline(&a.until)?;
                ensure(
                    (1..=1000000).contains(&a.cents)
                        && (1..=1000000).contains(&a.points)
                        && (0..=1000000).contains(&a.bonus)
                        && (0..=100000000).contains(&a.cap)
                        && a.meeting.len() <= 48,
                    "Paquete de puntos no válido.",
                )?
            }
            sqlx::query("INSERT INTO purse_config VALUES($1,$2,$3) ON CONFLICT(org,yr) DO UPDATE SET settings=excluded.settings").bind(&o).bind(y).bind(encode(&p)?).execute(&mut *b.c).await?;
            "Reglas de puntos".into()
        }
        Change::Family {
            member,
            mode,
            until,
        } => {
            require(r.admin && r.wallet)?;
            let m = person(b.c, &o, y, member).await?;
            ensure(
                matches!(mode.as_str(), "shared" | "individual" | "mixed"),
                "Modalidad no válida.",
            )?;
            let expires = deadline(&until)?;
            sqlx::query("INSERT INTO purse_family VALUES($1,$2,$3,$4,$5) ON CONFLICT(org,yr,household) DO UPDATE SET mode=excluded.mode,expires=excluded.expires").bind(&o).bind(y).bind(m.household).bind(&mode).bind(expires).execute(&mut *b.c).await?;
            if mode == "shared" {
                sqlx::query("UPDATE purse_person SET reserved=0 WHERE org=$1 AND yr=$2 AND member IN (SELECT id FROM roster WHERE org=$1 AND yr=$2 AND household=$3)").bind(&o).bind(y).bind(m.household).execute(&mut *b.c).await?;
            }
            format!("Saldo {mode} · #{}", m.household)
        }
        Change::Share {
            member,
            reserved,
            daily,
            denied,
            denied_item,
        } => {
            let m = person(b.c, &o, y, member).await?;
            require(r.wallet && (r.admin || r.member == m.household))?;
            let w = family(b.c, &o, y, m.household).await?;
            let (fee, _) = b.fee(m.household).await?;
            ensure(
                (0..=fee.award).contains(&reserved)
                    && (0..=1000000).contains(&daily)
                    && (w.mode != "shared" || reserved == 0)
                    && denied.len() < 64
                    && denied_item.len() < 4096,
                "Revisa las asignaciones y los límites.",
            )?;
            sqlx::query("INSERT INTO purse_person VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(org,yr,member) DO UPDATE SET reserved=excluded.reserved,daily=excluded.daily,denied=excluded.denied,denied_item=excluded.denied_item").bind(&o).bind(y).bind(member).bind(reserved).bind(daily).bind(denied).bind(denied_item).execute(&mut *b.c).await?;
            let spent: i64 = sqlx::query_scalar(
                "SELECT spent FROM fee_terms WHERE org=$1 AND yr=$2 AND household=$3",
            )
            .bind(&o)
            .bind(y)
            .bind(m.household)
            .fetch_optional(&mut *b.c)
            .await?
            .unwrap_or_default();
            ensure(
                b.reserved(m.household).await?
                    <= if fee.paid == fee.due {
                        fee.balance
                    } else {
                        fee.award - spent
                    },
                "No quedan suficientes puntos de cuota sin asignar.",
            )?;
            format!("Límites y asignación · #{member}")
        }
        Change::Reload {
            till,
            member,
            cents,
            package,
            method,
        } => {
            let m = person(b.c, &o, y, member).await?;
            require(
                r.allows_payment(&method)
                    && (r.cash
                        || method == "TPV"
                            && can_manage(&r, &m)
                            && !(r.member == member && m.minor == 1)),
            )?;
            let terms = b.quote_reload(&m, cents, package, &method).await?;
            let key = id();
            pos::cash::Desk::new(&o, y, &u, &r)
                .collect(
                    b.c,
                    &method,
                    till.as_deref(),
                    pos::cash::Source::Member(&key, &terms.event),
                    cents,
                )
                .await?;
            b.issue_reload(&m, cents, &method, terms, key).await?;
            format!("Recarga de puntos · #{member} · {cents} céntimos")
        }
        Change::FindTransfer { member, query } => {
            let out = b.find_transfer(&r, member, &query).await?;
            tx.rollback().await?;
            return Ok(Json(out));
        }
        Change::TransferAlias { member, label } => {
            b.alias(&r, &u, member, &label).await?;
            format!("Visibilidad en transferencias · #{member}")
        }
        Change::PreviewTransfer {
            member,
            id,
            target,
            points,
            request,
        } => {
            let a = if id.is_empty() {
                b.offer(&r, &u, member, &target, points, request).await?
            } else {
                b.pending(&r, &u, member, &id, true).await?
            };
            let review = b.review(&a, member, false).await?;
            tx.rollback().await?;
            return Ok(Json(review.summary));
        }
        Change::Offer {
            member,
            target,
            points,
            request,
            pin,
            expected,
        } => {
            let a = b.offer(&r, &u, member, &target, points, request).await?;
            b.propose(a, member, &pin, expected).await?;
            format!("Solicitud de {points} puntos · #{member}")
        }
        Change::Answer {
            member,
            id,
            accept,
            pin,
            expected,
        } => {
            let a = b.pending(&r, &u, member, &id, accept).await?;
            b.answer(a, &u, member, accept, &pin, expected).await?;
            format!("Resolución de transferencia · {id}")
        }
        Change::Card {
            member,
            operation,
            value,
        } => {
            let m = person(b.c, &o, y, member).await?;
            require(can_manage(&r, &m))?;
            sqlx::query("INSERT INTO credential(org,member) VALUES($1,$2) ON CONFLICT DO NOTHING")
                .bind(&o)
                .bind(member)
                .execute(&mut *b.c)
                .await?;
            match operation.as_str() {
                "block" | "renew" => {
                    require(
                        operation == "block"
                            || r.admin
                            || r.member == m.household
                            || r.member == m.id && m.minor == 0,
                    )?;
                    sqlx::query("UPDATE credential SET blocked=$3 WHERE org=$1 AND member=$2")
                        .bind(&o)
                        .bind(member)
                        .bind(i64::from(operation == "block"))
                        .execute(&mut *b.c)
                        .await?;
                    sqlx::query("DELETE FROM rotating WHERE org=$1 AND member=$2")
                        .bind(&o)
                        .bind(member)
                        .execute(&mut *b.c)
                        .await?;
                    sqlx::query("UPDATE demo_member SET pass=$3 WHERE org=$1 AND id=$2")
                        .bind(&o)
                        .bind(member)
                        .bind(token())
                        .execute(&mut *b.c)
                        .await?;
                }
                "photo" => {
                    let photo = if value.is_empty() {
                        String::new()
                    } else {
                        vault.seal(crate::brand::prepare(value).await?.as_bytes())?
                    };
                    sqlx::query("UPDATE credential SET photo=$3 WHERE org=$1 AND member=$2")
                        .bind(&o)
                        .bind(member)
                        .bind(photo)
                        .execute(&mut *b.c)
                        .await?;
                }
                "pin" => {
                    require(r.admin || m.minor == 0 || r.member == m.household)?;
                    ensure(
                        value.is_empty()
                            || value.len() == 6 && value.bytes().all(|v| v.is_ascii_digit()),
                        "El PIN debe tener seis dígitos.",
                    )?;
                    let pin = if value.is_empty() {
                        String::new()
                    } else {
                        hash(value).await?
                    };
                    sqlx::query("UPDATE credential SET pin=$3 WHERE org=$1 AND member=$2")
                        .bind(&o)
                        .bind(member)
                        .bind(pin)
                        .execute(&mut *b.c)
                        .await?;
                }
                _ => return Err(invalid("Acción de carnet no válida.")),
            }
            format!("Cambios de carnet · #{member} · {operation}")
        }
    };
    audit(&mut tx, &u.uid, &o, &log).await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}
pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    members: &[Member],
    fees: &[Fee],
    vault: &Vault,
) -> Result<Value> {
    if !r.wallet && !r.cash {
        return Ok(Value::Null);
    }
    let rules = policy(c, o, y).await?;
    let families: Vec<Family> = sqlx::query_as("SELECT * FROM purse_family WHERE org=$1 AND yr=$2")
        .bind(o)
        .bind(y)
        .fetch_all(&mut *c)
        .await?;
    let profiles: Vec<Profile> =
        sqlx::query_as("SELECT * FROM purse_person WHERE org=$1 AND yr=$2")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    let credentials: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "SELECT member,blocked,CAST(length(pin) AS BIGINT),photo FROM credential WHERE org=$1",
    )
    .bind(o)
    .fetch_all(&mut *c)
    .await?;
    let mut lots: BTreeMap<i64, Vec<Lot>> = BTreeMap::new();
    for (member,id,origin,remaining,expires,meeting) in sqlx::query_as::<_,(i64,String,String,i64,i64,String)>("SELECT member,id,origin,remaining,expires,meeting FROM point_lot WHERE org=$1 AND yr=$2 AND remaining>0 ORDER BY expires").bind(o).bind(y).fetch_all(&mut *c).await?{
 lots.entry(member).or_default().push(Lot{reserved:0,id,origin,remaining,expires,meeting});
 }
    let debts: Vec<i64> = sqlx::query_scalar(
        "SELECT household FROM fee_terms WHERE org=$1 AND yr=$2 AND recovery='debt'",
    )
    .bind(o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?;
    let mut balances = BTreeMap::new();
    let mut visible = vec![];
    for m in members {
        if !can_manage(r, m) && !(r.wallet && r.member == m.household) && !r.cash {
            continue;
        }
        let Some(f) = fees.iter().find(|f| f.household == m.household) else {
            continue;
        };
        let w = families.iter().find(|w| w.household == m.household);
        let (mode, expires) = w
            .map(|a| (a.mode.as_str(), a.expires))
            .unwrap_or(("shared", 0));
        let profile = profiles.iter().find(|p| p.member == m.id);
        let all = profiles
            .iter()
            .filter(|p| {
                members
                    .iter()
                    .any(|a| a.id == p.member && a.household == m.household)
            })
            .map(|a| a.reserved)
            .sum();
        let fee = if valid(expires) {
            available(f, mode, m.id, profile.map_or(0, |p| p.reserved), all)
        } else {
            0
        };
        let owned = lots.remove(&m.id).unwrap_or_default();
        let extra: i64 = owned
            .iter()
            .filter(|a| valid(a.expires))
            .map(|a| a.remaining)
            .sum();
        let credential = credentials.iter().find(|a| a.0 == m.id);
        let blocked = credential.is_some_and(|a| a.1 == 1);
        let locked = debts.contains(&m.household) || rules.pending == "block" && f.paid < f.due;
        let mut v = json!({"mode":mode,"expires":expires,"fee":fee,"extra":extra,"locked":locked,"total":if locked{0}else{fee+extra},"blocked":blocked});
        if r.wallet && (r.admin || r.member == m.id || r.member == m.household) {
            visible.push(m.id);
            v["profile"] = json!(profile);
            v["lots"] = json!(owned);
            if let Some((_, _, pin, photo)) = credential {
                v["pin"] = json!(*pin > 0);
                if !photo.is_empty() && can_manage(r, m) {
                    v["photo"] = json!(String::from_utf8(vault.open(photo)?).map_err(fail)?)
                }
            }
        }
        balances.insert(m.id, v);
    }
    let mut requests: Vec<RequestRow> =
        sqlx::query_as("SELECT * FROM point_request WHERE org=$1 AND yr=$2 ORDER BY created DESC")
            .bind(o)
            .bind(y)
            .fetch_all(&mut *c)
            .await?;
    requests.retain(|a| visible.contains(&a.sender) || visible.contains(&a.recipient));
    let directory =
        transfers::overview(c, o, y, r, u, &mut requests, &mut balances, &rules, members).await?;
    let mut history: Vec<Movement> = sqlx::query_as(
        "SELECT * FROM point_movement WHERE org=$1 AND yr=$2 ORDER BY instant DESC,id",
    )
    .bind(o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?;
    history.retain(|a| visible.contains(&a.member));
    Ok(
        json!({"alias":directory,"rules":rules,"balances":balances,"requests":requests,"history":history}),
    )
}
pub(super) async fn pass_card(
    c: &mut AnyConnection,
    o: &str,
    i: i64,
    name: &str,
    qr: &str,
) -> Result<Value> {
    let org: crate::Org = sqlx::query_as(&format!("{} WHERE o.org=$1", crate::ORG_SELECT))
        .bind(o)
        .fetch_one(&mut *c)
        .await?;
    let icons = [29, 58, 87].map(|size| crate::brand::icon_path(&org, size));
    let kit = crate::brand::kit::read(c, o).await?;
    let accent = if kit.card_color.is_empty() {
        org.accent
    } else {
        kit.card_color
    };
    let result = json!({"name":name,"pass":qr,"serial":digest(qr),"club":org.label,"accent":accent,"title":kit.card_title,"icons":icons,"number":i});
    Ok(result)
}

pub(super) async fn pass_points(c: &mut AnyConnection, o: &str, y: i64, m: &Member) -> Result<i64> {
    let p = policy(c, o, y).await?;
    let Some(f): Option<Fee> =
        sqlx::query_as("SELECT * FROM demo_fee WHERE org=$1 AND yr=$2 AND household=$3")
            .bind(o)
            .bind(y)
            .bind(m.household)
            .fetch_optional(&mut *c)
            .await?
    else {
        return Ok(0);
    };
    let debt:i64=sqlx::query_scalar("SELECT COUNT(*) FROM fee_terms WHERE org=$1 AND yr=$2 AND household=$3 AND recovery='debt'")
        .bind(o).bind(y).bind(m.household).fetch_one(&mut *c).await?;
    if debt > 0 || f.paid < f.due && p.pending == "block" {
        return Ok(0);
    }
    let w = family(c, o, y, m.household).await?;
    let fee = if valid(w.expires) {
        let reserved: i64 = sqlx::query_scalar(
            "SELECT reserved FROM purse_person WHERE org=$1 AND yr=$2 AND member=$3",
        )
        .bind(o)
        .bind(y)
        .bind(m.id)
        .fetch_optional(&mut *c)
        .await?
        .unwrap_or_default();
        let all = Book { c, o, y, p }.reserved(m.household).await?;
        available(&f, &w.mode, m.id, reserved, all)
    } else {
        0
    };
    let extra:i64=sqlx::query_scalar("SELECT CAST(COALESCE(SUM(remaining),0) AS BIGINT) FROM point_lot WHERE org=$1 AND yr=$2 AND member=$3 AND remaining>0 AND (expires=0 OR expires>$4)")
        .bind(o).bind(y).bind(m.id).bind(now()).fetch_one(c).await?;
    Ok(fee + extra)
}
pub async fn issue(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Path((o, y, i)): Path<(String, i64, i64)>,
) -> Output {
    let u = user(&pool, &h).await?;
    if h.contains_key("x-fila-google-bridge") {
        require(messages::google_pass::trusted(&h))?;
        limit(&pool, &format!("google-pass:{}", u.uid), 12).await?;
    }
    let mut c = pool.begin().await?;
    let r = team::scope(&mut c, &u, &o).await?;
    require(r.wallet && club::active(&mut c, &o).await? == y)?;
    let m = person(&mut c, &o, y, i).await?;
    require(can_manage(&r, &m))?;
    resolve(&mut c, &o, y, &m.pass).await?;
    let result = if h.contains_key("x-fila-google-bridge") {
        require(r.member == i && m.minor == 0 && u.terminal.is_empty())?;
        messages::google_pass::issue(&mut c, &o, y, &u.uid, &m).await?
    } else if h.contains_key("x-fila-apple-bridge") {
        require(
            r.member == i && m.minor == 0 && u.terminal.is_empty() && messages::apple::trusted(&h),
        )?;
        messages::apple::issue(&mut c, &vault, &o, y, &u.uid, &m).await?
    } else {
        pass_card(&mut c, &o, i, &m.fullname, &m.pass).await?
    };
    audit(&mut c, &u.uid, &o, &format!("Solicitud de pase · #{i}")).await?;
    c.commit().await?;
    Ok(Json(result))
}
pub(crate) async fn refund(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    key: &str,
    i: i64,
) -> Result<()> {
    let (delta,parts):(i64,String)=sqlx::query_as("SELECT delta,parts FROM point_movement WHERE org=$1 AND yr=$2 AND member=$3 AND operation=$4 AND kind='Consumo'").bind(o).bind(y).bind(i).bind(key).fetch_one(&mut *c).await?;
    let h: i64 =
        sqlx::query_scalar("SELECT household FROM roster WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(o)
            .bind(y)
            .bind(i)
            .fetch_one(&mut *c)
            .await?;
    let details: Vec<Lot> = decode(&parts)?;
    for a in &details {
        if a.id.is_empty() {
            let n=sqlx::query("UPDATE demo_fee SET balance=balance+$4 WHERE org=$1 AND yr=$2 AND household=$3 AND paid=due").bind(o).bind(y).bind(h).bind(a.remaining).execute(&mut *c).await?.rows_affected();
            if n == 0 {
                sqlx::query("UPDATE fee_terms SET spent=spent-$4 WHERE org=$1 AND yr=$2 AND household=$3 AND spent>=$4").bind(o).bind(y).bind(h).bind(a.remaining).execute(&mut *c).await?;
            }
            let reserved = a.reserved;
            if reserved > 0 && family(c, o, y, h).await?.mode != "shared" {
                sqlx::query("UPDATE purse_person SET reserved=reserved+$4 WHERE org=$1 AND yr=$2 AND member=$3").bind(o).bind(y).bind(i).bind(reserved).execute(&mut *c).await?;
            }
        } else {
            sqlx::query("UPDATE point_lot SET remaining=remaining+$4 WHERE org=$1 AND yr=$2 AND member=$3 AND id=$5").bind(o).bind(y).bind(i).bind(a.remaining).bind(&a.id).execute(&mut *c).await?;
        }
    }
    Book {
        c,
        o,
        y,
        p: Rules::default(),
    }
    .movement(Move {
        member: i,
        delta: -delta,
        kind: "Devolución",
        cents: 0,
        method: "Puntos",
        meeting: "",
        other: 0,
        operation: key,
        parts: &details,
    })
    .await
}

// Reuse the same family allocation as the wallet. A transfer keeps its
// expiry, but only the new owner has a remaining lot to be reminded about.
pub(super) async fn reminder_expiries(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    only: i64,
    from: i64,
    until: i64,
) -> Result<Vec<(i64, i64)>> {
    let p = policy(c, o, y).await?;
    let mut dates:Vec<(i64,i64)>=sqlx::query_as("SELECT DISTINCT l.member,l.expires FROM point_lot l
        JOIN roster r ON r.org=l.org AND r.yr=l.yr AND r.id=l.member
        JOIN demo_fee f ON f.org=r.org AND f.yr=r.yr AND f.household=r.household
        LEFT JOIN fee_terms t ON t.org=f.org AND t.yr=f.yr AND t.household=f.household
        WHERE l.org=$1 AND l.yr=$2 AND ($3=0 OR l.member=$3) AND r.enabled=1 AND l.remaining>0 AND l.expires>$4 AND l.expires<=$5
        AND COALESCE(t.recovery,'')<>'debt' AND ($6=0 OR f.paid=f.due)")
        .bind(o).bind(y).bind(only).bind(from).bind(until).bind(i64::from(p.pending=="block")).fetch_all(&mut *c).await?;
    #[derive(FromRow)]
    struct Balance {
        member: i64,
        mode: String,
        expires: i64,
        reserved: i64,
        total: i64,
        #[sqlx(flatten)]
        fee: Fee,
    }
    let balances:Vec<Balance>=sqlx::query_as("SELECT f.*, r.id AS member, w.mode,w.expires,COALESCE(p.reserved,0) AS reserved,
        (SELECT CAST(COALESCE(SUM(a.reserved),0) AS BIGINT) FROM purse_person a JOIN roster b ON b.org=a.org AND b.yr=a.yr AND b.id=a.member
         WHERE b.org=f.org AND b.yr=f.yr AND b.household=f.household) AS total
        FROM purse_family w JOIN demo_fee f ON f.org=w.org AND f.yr=w.yr AND f.household=w.household
        JOIN roster r ON r.org=w.org AND r.yr=w.yr AND r.household=w.household
        LEFT JOIN purse_person p ON p.org=r.org AND p.yr=r.yr AND p.member=r.id
        LEFT JOIN fee_terms t ON t.org=f.org AND t.yr=f.yr AND t.household=f.household
        WHERE w.org=$1 AND w.yr=$2 AND ($3=0 OR r.id=$3) AND r.enabled=1 AND f.paid=f.due AND f.balance>0
        AND w.expires>$4 AND w.expires<=$5 AND COALESCE(t.recovery,'')<>'debt'")
        .bind(o).bind(y).bind(only).bind(from).bind(until).fetch_all(c).await?;
    for b in balances {
        if available(&b.fee, &b.mode, b.member, b.reserved, b.total) > 0 {
            dates.push((b.member, b.expires));
        }
    }
    Ok(dates)
}
