//! Recurring, season-scoped notices. A hit is an occurrence for one account,
//! not a subscription to every future version of a campaign.
use super::*;
use std::collections::BTreeSet;
use time::Date;

const KINDS: [&str; 4] = ["instalment", "overdue", "expiry", "shift"];
const BAD: &str = "Revisa el tipo de recordatorio, el plazo y los canales.";
const DAY: i64 = 86400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    kind: String,
    lead: i64,
    channels: Vec<String>,
    #[serde(default)]
    sender: String,
    enabled: bool,
}

#[derive(Serialize, FromRow)]
struct Rule {
    org: String,
    yr: i64,
    kind: String,
    #[sqlx(rename = "offset_units")]
    lead: i64,
    channels: String,
    sender: String,
    enabled: i64,
    #[serde(skip)]
    generation: String,
    last_run: i64,
    next_run: i64,
}

#[derive(FromRow)]
struct Recipient {
    uid: String,
    member: i64,
    household: i64,
    minor: i64,
    locale: String,
    pref: String,
}

struct Target {
    uid: String,
    occurrence: String,
    locale: String,
    when: String,
    routes: Vec<String>,
}

fn stamp_date(stamp: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(stamp)
        .map_err(|_| invalid("Fecha de recordatorio no válida."))
}

fn fee_matches(kind: &str, due: Date, grace: i64, day: Date, lead: i64) -> bool {
    let days = (due - day).whole_days();
    match kind {
        "instalment" => (0..=lead).contains(&days),
        "overdue" => days <= -(grace + lead),
        _ => false,
    }
}

fn message(kind: &str, locale: &str, when: &str) -> (&'static str, String) {
    let (title, body) = match (kind, locale) {
        ("instalment", "va") => (
            "Venciment de la quota",
            "Revisa el pròxim pagament en El meu carnet.",
        ),
        ("instalment", "en") => (
            "Upcoming fee payment",
            "Check your next payment in My pass.",
        ),
        ("instalment", _) => (
            "Vencimiento de cuota",
            "Consulta el próximo pago en Mi carnet.",
        ),
        ("overdue", "va") => (
            "Termini pendent",
            "Revisa la quota en El meu carnet i consulta amb tresoreria si ja has pagat.",
        ),
        ("overdue", "en") => (
            "Outstanding instalment",
            "Check your fee in My pass. If you have already paid, contact the treasurer.",
        ),
        ("overdue", _) => (
            "Plazo pendiente",
            "Revisa la cuota en Mi carnet y consulta con tesorería si ya has pagado.",
        ),
        ("expiry", "va") => (
            "Punts a punt de caducar",
            "Consulta el saldo i la data exacta en El meu carnet.",
        ),
        ("expiry", "en") => (
            "Points expiring soon",
            "Check your balance and the exact expiry time in My pass.",
        ),
        ("expiry", _) => (
            "Puntos próximos a caducar",
            "Consulta el saldo y la fecha exacta en Mi carnet.",
        ),
        ("shift", "va") => (
            "Pròxim torn",
            "Consulta el teu horari i el lloc assignat en Torns.",
        ),
        ("shift", "en") => (
            "Upcoming shift",
            "Check your schedule and location in Shifts.",
        ),
        _ => (
            "Próximo turno",
            "Consulta tu horario y el puesto asignado en Turnos.",
        ),
    };
    (title, format!("{when} · {body}"))
}

impl Rule {
    async fn from_settings(c: &mut AnyConnection, org: &str, yr: i64, s: Settings) -> Result<Self> {
        let max = if s.kind == "shift" { 72 } else { 30 };
        ensure(
            KINDS.contains(&s.kind.as_str())
                && (1..=max).contains(&s.lead)
                && !s.channels.is_empty()
                && s.channels
                    .iter()
                    .all(|v| matches!(v.as_str(), "inbox" | "web" | "email")),
            BAD,
        )?;
        let routes = channels(s.channels)?;
        if s.enabled && accepts(&routes, "email") {
            ensure(
                !s.sender.is_empty()
                    && direct::sender(c, org).await?.as_deref() == Some(s.sender.as_str()),
                "El remitente de correo ha cambiado. Revisa la configuración.",
            )?;
        } else if s.enabled {
            ensure(s.sender.is_empty(), BAD)?;
        }
        Ok(Self {
            org: org.into(),
            yr,
            kind: s.kind,
            lead: s.lead,
            channels: routes,
            sender: s.sender,
            enabled: s.enabled.into(),
            generation: id(),
            last_run: 0,
            next_run: now(),
        })
    }

    async fn targets(&self, c: &mut AnyConnection, stamp: i64, only: &str) -> Result<Vec<Target>> {
        let org = &self.org;
        let y = self.yr;
        let day = stamp_date(stamp)?.date();
        // Keep the built-in language of custom packs for protected messages.
        let people:Vec<Recipient>=sqlx::query_as("SELECT m.uid,COALESCE(m.member_id,0) AS member,COALESCE(r.household,0) AS household,COALESCE(r.minor,0) AS minor,
            COALESCE(NULLIF(m.menu_locale,''),p.locale) AS locale,COALESCE(t.channels,'inbox') AS pref
            FROM membership m JOIN org_policy p ON p.org=m.org JOIN club b ON b.org=m.org AND b.active=$2
            JOIN calendar a ON a.org=b.org AND a.yr=b.active
            LEFT JOIN roster r ON r.org=m.org AND r.yr=$2 AND r.id=m.member_id
            LEFT JOIN contact_opt t ON t.org=m.org AND t.uid=m.uid
            LEFT JOIN reminder_preference x ON x.org=m.org AND x.uid=m.uid
            WHERE m.org=$1 AND ($3='' OR m.uid=$3) AND p.paused=0 AND ($5 IN ('instalment','overdue') OR (a.begins<=$4 AND a.finishes>=$4))
            AND (m.member_id IS NULL OR r.enabled=1)
            AND NOT EXISTS(SELECT 1 FROM minor_hold h WHERE h.org=m.org AND h.uid=m.uid)
            AND (','||COALESCE(x.muted,'')||',') NOT LIKE ('%,'||$5||',%')
            AND ($5='shift' OR (r.enabled=1 AND (','||p.disabled||',') NOT LIKE '%,wallet,%'
                AND ((','||m.roles||',') LIKE '%,socio,%' OR (','||m.roles||',') LIKE '%,admin,%')))")
            .bind(org).bind(y).bind(only).bind(day.to_string()).bind(&self.kind).fetch_all(&mut *c).await?;
        if people.is_empty() {
            return Ok(vec![]);
        }
        let member = if only.is_empty() { 0 } else { people[0].member };
        let mut events = Map::<i64, BTreeSet<(String, String)>>::new();
        let mut shifts = Map::<String, BTreeSet<(String, String)>>::new();
        match self.kind.as_str() {
            "instalment" | "overdue" => {
                for (household, (due, grace)) in
                    billing::reminder_dates(c, org, y, member, day).await?
                {
                    if fee_matches(&self.kind, due, grace, day, self.lead) {
                        events
                            .entry(household)
                            .or_default()
                            .insert((format!("{household}/{due}"), due.to_string()));
                    }
                }
            }
            "expiry" => {
                let until = stamp + self.lead * DAY;
                for (owner, expires) in
                    wallet::reminder_expiries(c, org, y, member, stamp, until).await?
                {
                    let last = stamp_date(expires - 1)?.date();
                    events
                        .entry(owner)
                        .or_default()
                        .insert((format!("{owner}/{last}"), format!("{last} UTC")));
                }
            }
            "shift" => {
                let rows:Vec<(String,String,i64)>=sqlx::query_as("SELECT d.assignee,d.id,d.begins FROM duty d WHERE d.org=$1 AND d.yr=$2 AND ($3='' OR d.assignee=$3)
                    AND d.cancelled=0 AND d.started=0 AND d.assignee<>'' AND d.begins>$4 AND d.begins<=$5
                    AND (d.meeting='' OR EXISTS(SELECT 1 FROM meeting m WHERE m.org=d.org AND m.yr=d.yr AND m.id=d.meeting AND m.cancelled=0))")
                    .bind(org).bind(y).bind(only).bind(stamp).bind(stamp+self.lead*3600).fetch_all(&mut *c).await?;
                for (uid, id, start) in rows {
                    let t = stamp_date(start)?;
                    shifts.entry(uid).or_default().insert((
                        format!("{id}/{start}"),
                        format!("{} {:02}:{:02} UTC", t.date(), t.hour(), t.minute()),
                    ));
                }
            }
            _ => return Err(invalid(BAD)),
        }
        let mut out = Vec::new();
        for p in people {
            if matches!(self.kind.as_str(), "instalment" | "overdue")
                && (p.minor != 0 || p.member != p.household)
            {
                continue;
            }
            let list = if self.kind == "shift" {
                shifts.get(&p.uid)
            } else {
                events.get(&p.member)
            };
            let Some(items) = list else { continue };
            let routes: Vec<_> = self
                .channels
                .split(',')
                .filter(|ch| accepts(&p.pref, ch) && (p.minor == 0 || *ch == "inbox"))
                .map(str::to_owned)
                .collect();
            if routes.is_empty() {
                continue;
            }
            for (key, when) in items {
                out.push(Target {
                    uid: p.uid.clone(),
                    occurrence: digest(key),
                    locale: p.locale.clone(),
                    when: when.clone(),
                    routes: routes.clone(),
                });
            }
        }
        Ok(out)
    }

    async fn fresh(&self, c: &mut AnyConnection, stamp: i64, prune: bool) -> Result<Vec<Target>> {
        let mut targets = self.targets(c, stamp, "").await?;
        let prior: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT uid,occurrence,campaign FROM reminder_hit WHERE org=$1 AND yr=$2 AND kind=$3",
        )
        .bind(&self.org)
        .bind(self.yr)
        .bind(&self.kind)
        .fetch_all(&mut *c)
        .await?;
        let mut unseen = prior
            .into_iter()
            .map(|(uid, event, campaign)| ((uid, event), campaign))
            .collect::<Map<_, _>>();
        targets.retain(|t| {
            unseen
                .remove(&(t.uid.clone(), t.occurrence.clone()))
                .is_none()
        });
        if prune && !unseen.is_empty() {
            // Withdraw only unresolved notices. Previously read items remain part of the history.
            let live:Vec<(String,String,String)>=sqlx::query_as("SELECT DISTINCT h.uid,h.occurrence,h.campaign FROM reminder_hit h JOIN delivery d ON d.campaign=h.campaign AND d.uid=h.uid
                WHERE h.org=$1 AND h.yr=$2 AND h.kind=$3 AND d.status IN ('ready','queued') AND d.seen=0")
                .bind(&self.org).bind(self.yr).bind(&self.kind).fetch_all(&mut *c).await?;
            for (uid, key, campaign) in live {
                if unseen.contains_key(&(uid.clone(), key)) {
                    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE campaign=$1 AND uid=$2 AND seen=0 AND status IN ('queued','ready')")
                        .bind(campaign).bind(uid).execute(&mut *c).await?;
                }
            }
        }
        Ok(targets)
    }

    async fn publish(&self, c: &mut AnyConnection, t: &Target, stamp: i64) -> Result<()> {
        // Batch by exact event, language and rule revision. The digest never
        // contains an email address, name, amount, balance or bank reference.
        let group = if self.kind == "shift" {
            &t.occurrence
        } else {
            &t.when
        };
        let campaign = format!(
            "rem-{}",
            digest(&format!("{}/{}/{}", self.generation, t.locale, group))
        );
        let (title, body) = message(&self.kind, &t.locale, &t.when);
        sqlx::query("INSERT INTO campaign(org,yr,id,title,body,segment,channels,due,created,automatic,sender)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$8,'done',$9) ON CONFLICT(id) DO NOTHING")
            .bind(&self.org).bind(self.yr).bind(&campaign).bind(title).bind(body).bind(format!("reminder_{}",self.kind))
            .bind(&self.channels).bind(stamp).bind(&self.sender).execute(&mut *c).await?;
        let claimed=sqlx::query("INSERT INTO reminder_hit(org,yr,kind,uid,occurrence,campaign,created)
            SELECT $1,$2,$3,$4,$5,$6,$7 WHERE EXISTS (SELECT 1 FROM campaign WHERE id=$6 AND org=$1 AND yr=$2 AND cancelled=0) ON CONFLICT DO NOTHING")
            .bind(&self.org).bind(self.yr).bind(&self.kind).bind(&t.uid).bind(&t.occurrence).bind(&campaign).bind(stamp)
            .execute(&mut *c).await?.rows_affected();
        if claimed == 0 {
            return Ok(());
        }
        for route in &t.routes {
            let delivery = id();
            sqlx::query("INSERT INTO delivery(org,uid,campaign,id,channel,status,instant) VALUES($1,$2,$3,$4,$5,$6,$7)")
                .bind(&self.org).bind(&t.uid).bind(&campaign).bind(&delivery).bind(route)
                .bind(if route=="email"{"queued"}else{"ready"}).bind(stamp).execute(&mut *c).await?;
            if route == "web" {
                push::enqueue(c, &self.org, &t.uid, &delivery).await?;
            }
        }
        Ok(())
    }
}

pub(super) async fn preview(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    s: Settings,
) -> Result<Value> {
    require(s.enabled)?;
    let rule = Rule::from_settings(c, org, yr, s).await?;
    let targets = rule.fresh(c, now(), false).await?;
    let people = targets.iter().map(|t| &t.uid).collect::<BTreeSet<_>>();
    let mut routes = Map::<&str, usize>::new();
    for target in &targets {
        for channel in &target.routes {
            *routes.entry(channel).or_default() += 1;
        }
    }
    Ok(json!({"people":people.len(),"events":targets.len(),"routes":routes}))
}

pub(super) async fn save_rule(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    s: Settings,
    confirmed: bool,
) -> Result<String> {
    ensure(confirmed, "Confirma los cambios en los recordatorios.")?;
    let rule = Rule::from_settings(c, org, yr, s).await?;
    if rule.enabled == 1 {
        sqlx::query("INSERT INTO reminder_rule(org,yr,kind,offset_units,channels,sender,enabled,generation,next_run)
            VALUES($1,$2,$3,$4,$5,$6,1,$7,$8) ON CONFLICT(org,yr,kind) DO UPDATE SET
            offset_units=excluded.offset_units,channels=excluded.channels,sender=excluded.sender,enabled=1,generation=excluded.generation,
            next_run=excluded.next_run,last_run=0")
            .bind(org).bind(yr).bind(&rule.kind).bind(rule.lead).bind(&rule.channels).bind(&rule.sender)
            .bind(&rule.generation).bind(now()).execute(&mut *c).await?;
    } else {
        let n=sqlx::query("UPDATE reminder_rule SET enabled=0,next_run=0 WHERE org=$1 AND yr=$2 AND kind=$3 AND enabled=1")
            .bind(org).bind(yr).bind(&rule.kind).execute(&mut *c).await?.rows_affected();
        ensure(n == 1, BAD)?;
    }
    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE org=$1 AND seen=0 AND status IN ('ready','queued')
        AND campaign IN (SELECT campaign FROM reminder_hit WHERE org=$1 AND yr=$2 AND kind=$3)
        AND ($4=0 OR (','||$5||',') NOT LIKE ('%,'||channel||',%') OR (channel='email' AND campaign IN (SELECT id FROM campaign WHERE sender<>$6)))")
        .bind(org).bind(yr).bind(&rule.kind).bind(rule.enabled).bind(&rule.channels).bind(&rule.sender).execute(c).await?;
    Ok(if rule.enabled == 1 {
        format!(
            "Recordatorios · {} · {yr} · {} · {}",
            rule.kind, rule.lead, rule.channels
        )
    } else {
        format!("Recordatorios desactivados · {} · {yr}", rule.kind)
    })
}

pub(super) async fn preferences(
    c: &mut AnyConnection,
    org: &str,
    uid: &str,
    mut muted: Vec<String>,
) -> Result<String> {
    muted.sort();
    muted.dedup();
    ensure(muted.iter().all(|k| KINDS.contains(&k.as_str())), BAD)?;
    let muted = muted.join(",");
    sqlx::query("INSERT INTO reminder_preference(org,uid,muted) VALUES($1,$2,$3) ON CONFLICT(org,uid) DO UPDATE SET muted=excluded.muted")
        .bind(org).bind(uid).bind(&muted).execute(&mut *c).await?;
    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE org=$1 AND uid=$2 AND seen=0 AND status IN ('ready','queued')
        AND campaign IN (SELECT campaign FROM reminder_hit WHERE org=$1 AND uid=$2 AND (','||$3||',') LIKE ('%,'||kind||',%'))")
        .bind(org).bind(uid).bind(&muted).execute(c).await?;
    Ok(format!(
        "Preferencias de recordatorios · Silenciados · {muted}"
    ))
}

pub(super) async fn overview(
    c: &mut AnyConnection,
    org: &str,
    yr: i64,
    uid: &str,
    admin: bool,
    data: &mut Value,
) -> Result<()> {
    let muted: Option<String> =
        sqlx::query_scalar("SELECT muted FROM reminder_preference WHERE org=$1 AND uid=$2")
            .bind(org)
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    data["muted_reminders"] = json!(
        muted
            .unwrap_or_default()
            .split(',')
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
    );
    if admin {
        let rules: Vec<Rule> =
            sqlx::query_as("SELECT * FROM reminder_rule WHERE org=$1 AND yr=$2 ORDER BY kind")
                .bind(org)
                .bind(yr)
                .fetch_all(&mut *c)
                .await?;
        let stats:Vec<(String,i64,i64,i64)>=sqlx::query_as("SELECT kind,COUNT(*),COUNT(DISTINCT uid),MAX(created) FROM reminder_hit WHERE org=$1 AND yr=$2 GROUP BY kind")
            .bind(org).bind(yr).fetch_all(c).await?;
        data["reminders"] = json!({"rules":rules,"stats":stats});
    }
    Ok(())
}

// Re-evaluate the exact occurrence immediately before leasing any external
// delivery. Never move a pending email to a new sender, member or assignment.
pub(super) async fn current(c: &mut AnyConnection, delivery: &str, stamp: i64) -> Result<bool> {
    let info:Option<(String,i64,String,String,String,String,String)>=sqlx::query_as(
        "SELECT h.org,h.yr,h.kind,h.uid,h.occurrence,d.channel,v.sender FROM delivery d JOIN reminder_hit h ON h.campaign=d.campaign AND h.uid=d.uid AND h.org=d.org
        JOIN campaign v ON v.id=h.campaign WHERE d.id=$1")
        .bind(delivery).fetch_optional(&mut *c).await?;
    let Some((org, yr, kind, uid, occurrence, channel, sender)) = info else {
        return Ok(true);
    };
    let rule: Option<Rule> = sqlx::query_as(
        "SELECT * FROM reminder_rule WHERE org=$1 AND yr=$2 AND kind=$3 AND enabled=1",
    )
    .bind(org)
    .bind(yr)
    .bind(kind)
    .fetch_optional(&mut *c)
    .await?;
    let Some(rule) = rule else { return Ok(false) };
    if channel == "email"
        && (rule.sender != sender
            || direct::sender(c, &rule.org).await?.as_deref() != Some(sender.as_str()))
    {
        return Ok(false);
    }
    Ok(rule
        .targets(c, stamp, &uid)
        .await?
        .iter()
        .any(|t| t.occurrence == occurrence && t.routes.contains(&channel)))
}

async fn process(pool: &AnyPool, org: &str, yr: i64, kind: &str, stamp: i64) -> Result<()> {
    let mut tx = pool.begin().await?;
    // Same lock order as billing, shifts, preferences and rule edits.
    let locked = sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1 AND paused=0")
        .bind(org)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if locked == 0 || club::active(&mut tx, org).await? != yr {
        return Ok(());
    }
    let rule:Option<Rule>=sqlx::query_as("UPDATE reminder_rule SET next_run=$4,last_run=$5 WHERE org=$1 AND yr=$2 AND kind=$3 AND enabled=1 AND next_run<=$5 RETURNING *")
        .bind(org).bind(yr).bind(kind).bind(stamp+300).bind(stamp).fetch_optional(&mut *tx).await?;
    let Some(rule) = rule else { return Ok(()) };
    let targets = rule.fresh(&mut tx, stamp, true).await?;
    for target in &targets {
        rule.publish(&mut tx, target, stamp).await?;
    }
    if !targets.is_empty() {
        audit(
            &mut tx,
            "system",
            org,
            &format!("Recordatorios · {kind} · {yr} · {} avisos", targets.len()),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn tick(pool: &AnyPool) -> Result<()> {
    let stamp = now();
    let rows:Vec<(String,i64,String)>=sqlx::query_as("SELECT r.org,r.yr,r.kind FROM reminder_rule r JOIN org_policy p ON p.org=r.org JOIN club b ON b.org=r.org AND b.active=r.yr
        WHERE r.enabled=1 AND p.paused=0 AND r.next_run<=$1 ORDER BY r.next_run,r.org,r.kind")
        .bind(stamp).fetch_all(pool).await?;
    let mut error = None;
    for (org, yr, kind) in rows {
        if let Err(e) = process(pool, &org, yr, &kind, stamp).await {
            error = Some(e);
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    const NOW: i64 = datetime!(2027-01-10 10:00 UTC).unix_timestamp();
    fn draft(kind: &str) -> Settings {
        Settings {
            kind: kind.into(),
            lead: 7,
            channels: vec!["inbox".into(), "web".into()],
            sender: String::new(),
            enabled: true,
        }
    }
    async fn fixture(kind: &str) -> AnyPool {
        let pool = crate::init_workspace("sqlite::memory:", false)
            .await
            .unwrap();
        for statement in [
            "INSERT INTO demo_org VALUES('fiesta','Fiesta','#126653','bandera')",
            "INSERT INTO demo_season VALUES('fiesta',2027,'2027-01-01','2027-01-21','Efectivo')",
            "INSERT INTO club(org,active) VALUES('fiesta',2027)",
            "INSERT INTO calendar VALUES('fiesta',2027,'2027-01-01','2027-12-31')",
            "INSERT INTO org_policy(org) VALUES('fiesta')",
            "INSERT INTO account(uid,email,name,password_hash,created) VALUES('u','a@example.invalid','Cuenta','',0)",
            "INSERT INTO demo_member VALUES('fiesta',1,1,'Nombre',0,'qr')",
            "INSERT INTO demo_fee VALUES('fiesta',2027,1,100,0,4,0)",
            "INSERT INTO fee_terms(org,yr,household,plan) VALUES('fiesta',2027,1,2)",
            "INSERT INTO roster(org,yr,id,household,fullname,minor) VALUES('fiesta',2027,1,1,'Nombre',0)",
            "INSERT INTO membership(org,uid,roles,member_id,menu_locale) VALUES('fiesta','u','socio',1,'va')",
            "INSERT INTO contact_opt VALUES('fiesta','u','inbox,web','',0)",
        ] {
            sqlx::query(statement).execute(&pool).await.unwrap();
        }
        save_rule(
            &mut pool.acquire().await.unwrap(),
            "fiesta",
            2027,
            draft(kind),
            true,
        )
        .await
        .unwrap();
        sqlx::query("UPDATE reminder_rule SET next_run=0")
            .execute(&pool)
            .await
            .unwrap();
        pool
    }
    async fn count(pool: &AnyPool) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM reminder_hit")
            .fetch_one(pool)
            .await
            .unwrap()
    }
    #[test]
    fn final_grace_is_followed_by_the_overdue_offset() {
        let due = date!(2027 - 01 - 11);
        assert!(fee_matches("instalment", due, 2, date!(2027 - 01 - 04), 7));
        assert!(!fee_matches("overdue", due, 2, date!(2027 - 01 - 14), 2));
        assert!(fee_matches("overdue", due, 2, date!(2027 - 01 - 15), 2));
    }
    #[tokio::test]
    async fn payment_reservation_removes_first_notice_but_not_next_due_date() {
        let pool = fixture("instalment").await;
        for t in [NOW, NOW + 360, NOW + 720] {
            process(&pool, "fiesta", 2027, "instalment", t)
                .await
                .unwrap();
        }
        assert_eq!(count(&pool).await, 1);
        let (key,title):(String,String)=sqlx::query_as("SELECT d.id,v.title FROM delivery d JOIN campaign v ON v.id=d.campaign WHERE d.channel='web'").fetch_one(&pool).await.unwrap();
        assert_eq!(title, "Venciment de la quota");
        sqlx::query("INSERT INTO receipt(org,yr,ref,household,member,cents,method,status,rule,created) VALUES('fiesta',2027,'r1',1,1,50,'Domiciliación','sent','bank',0)").execute(&pool).await.unwrap();
        assert!(
            !current(&mut pool.acquire().await.unwrap(), &key, NOW + 750)
                .await
                .unwrap()
        );
        process(&pool, "fiesta", 2027, "instalment", NOW + 5 * DAY)
            .await
            .unwrap();
        assert_eq!(count(&pool).await, 2);
        let withdrawn: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM delivery WHERE status='withdrawn'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(withdrawn, 2);
    }
    #[tokio::test]
    async fn shared_points_and_lots_collapse_by_expiry_day_with_inbox_only_for_minors() {
        let pool = fixture("expiry").await;
        sqlx::query("UPDATE demo_fee SET paid=due,balance=4")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE roster SET minor=1")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO purse_family VALUES('fiesta',2027,1,'shared',$1)")
            .bind(NOW + DAY)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO point_lot VALUES('l','fiesta',2027,1,'purchase',5,5,$1,'cash','')",
        )
        .bind(NOW + DAY + 60)
        .execute(&pool)
        .await
        .unwrap();
        process(&pool, "fiesta", 2027, "expiry", NOW).await.unwrap();
        assert_eq!(count(&pool).await, 1);
        let channels: Vec<String> = sqlx::query_scalar("SELECT channel FROM delivery")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(channels, vec!["inbox"]);
        preferences(
            &mut pool.acquire().await.unwrap(),
            "fiesta",
            "u",
            vec!["expiry".into()],
        )
        .await
        .unwrap();
        let ready: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM delivery WHERE status='ready'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ready, 0);
    }
    #[tokio::test]
    async fn two_shifts_and_a_cancellation() {
        let pool = fixture("shift").await;
        for n in 1..=2 {
            sqlx::query("INSERT INTO duty(org,yr,id,duty_role,begins,ends,site,meeting,assignee) VALUES('fiesta',2027,$1,'cajero',$2,$3,'main','','u')")
                .bind(n.to_string()).bind(NOW+n*3600).bind(NOW+n*3600+600).execute(&pool).await.unwrap();
        }
        process(&pool, "fiesta", 2027, "shift", NOW).await.unwrap();
        assert_eq!(count(&pool).await, 2);
        sqlx::query("UPDATE duty SET cancelled=1 WHERE id='1'")
            .execute(&pool)
            .await
            .unwrap();
        process(&pool, "fiesta", 2027, "shift", NOW + 330)
            .await
            .unwrap();
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM delivery WHERE status='ready'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 2);
    }
}
