//! The preview and distribution share one decision for each account and
//! channel. Only aggregate counts go to the composer or into the snapshot.
use super::*;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Draft {
    title: String,
    body: String,
    channels: Vec<String>,
    due: i64,
    segment: String,
    automatic: bool,
    #[serde(default)]
    meeting: String,
    #[serde(default)]
    sender: String,
    #[serde(default)]
    sms_route: String,
    #[serde(default)]
    whatsapp_route: String,
    #[serde(default, skip_serializing)]
    confirm_phone: bool,
    #[serde(default)]
    google_class: String,
    #[serde(default)]
    apple_type: String,
    #[serde(default, skip_serializing)]
    expected: Option<String>,
}
#[derive(Serialize, Default)]
struct Reach {
    selected: usize,
    people: usize,
    deliveries: usize,
    devices: i64,
    channels: Map<String, usize>,
    declined: usize,
    restricted: usize,
    unavailable: usize,
}
#[derive(Serialize)]
struct Destination {
    uid: String,
    channel: String,
    serial: String,
    google_pass: String,
    apple_pass: Option<String>,
}
#[derive(Default)]
pub(super) struct Audience {
    reach: Reach,
    destinations: Vec<Destination>,
}

impl Draft {
    pub(super) async fn prepare(
        self,
        c: &mut AnyConnection,
        org: &str,
        yr: i64,
        preview: bool,
    ) -> Result<(Campaign, Audience, Value)> {
        content(&self.title, &self.body)?;
        let watch = matches!(self.segment.as_str(), "unpaid" | "expiry" | "shift");
        let event = matches!(
            self.segment.as_str(),
            "booking" | "ticket" | "participants" | "staff"
        );
        ensure(
            (!self.automatic || watch)
                && (self.segment == "all"
                    || watch
                    || event
                    || team::ROLES.contains(&self.segment.as_str()))
                && event != self.meeting.is_empty(),
            "Revisa el segmento, el evento y la automatización.",
        )?;
        if event {
            let enabled: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM meeting WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
            )
            .bind(org)
            .bind(yr)
            .bind(&self.meeting)
            .fetch_one(&mut *c)
            .await?;
            ensure(
                enabled == 1,
                "Elige un evento de la temporada que no esté cancelado.",
            )?;
        }
        ensure(
            !self.channels.is_empty() && (0..=now() + 366 * 86400).contains(&self.due),
            "Elige canales y una fecha válida.",
        )?;
        if !self.sender.is_empty() {
            ensure(
                self.channels.iter().any(|ch| ch == "email")
                    && direct::sender(c, org).await?.as_deref() == Some(self.sender.as_str()),
                "Revisa el remitente y el canal de correo antes de publicar.",
            )?;
        }
        ensure(
            preview
                || self.confirm_phone
                || (self.sms_route.is_empty() && self.whatsapp_route.is_empty()),
            "Confirma el envío por Twilio con las tarifas de la cuenta configurada.",
        )?;
        let original = digest(&encode(&self)?);
        let v = Campaign {
            id: id(),
            org: org.into(),
            yr,
            title: self.title,
            body: self.body,
            channels: channels(self.channels)?,
            due: self.due.max(now()),
            meeting: self.meeting,
            segment: self.segment,
            automatic: if self.automatic {
                "watch".into()
            } else {
                String::new()
            },
            sender: self.sender,
            sms_route: self.sms_route,
            whatsapp_route: self.whatsapp_route,
            google_class: self.google_class,
            apple_type: self.apple_type,
            cancelled: 0,
        };
        phone::validate(c, &v).await?;
        apple::validate(c, &v).await?;
        google::validate(c, &v).await?;
        let audience = select(c, &v).await?;
        let token = digest(&encode(&(
            org,
            yr,
            original,
            &audience.reach,
            &audience.destinations,
        ))?);
        if !preview && let Some(expected) = self.expected {
            ensure(
                expected == token,
                "Ha cambiado la audiencia o el mensaje. Revisa el alcance otra vez.",
            )?;
        }
        let summary = json!({"reach":audience.reach,"expected":token,"at":now()});
        Ok((v, audience, summary))
    }
}
#[derive(FromRow)]
struct Person {
    uid: String,
    roles: String,
    channels: String,
    unpaid: i64,
    shift: i64,
    expiry: i64,
    minor: i64,
    member: i64,
}

pub(super) async fn select(c: &mut AnyConnection, v: &Campaign) -> Result<Audience> {
    let stamp = now();
    let targets:Vec<Person>=sqlx::query_as(
        "SELECT m.uid,m.roles,COALESCE(m.member_id,0) AS member,COALESCE(p.channels,'inbox') AS channels,COALESCE(r.minor,0) AS minor,
         (SELECT COUNT(*) FROM demo_fee f WHERE f.org=m.org AND f.yr=$2 AND f.household=r.household AND f.paid<f.due) AS unpaid,
         (SELECT COUNT(*) FROM duty d WHERE d.org=m.org AND d.yr=$2 AND d.assignee=m.uid AND d.cancelled=0 AND d.begins>=$3 AND d.begins<$4) AS shift,
         (SELECT COUNT(*) FROM point_lot l WHERE l.org=m.org AND l.yr=$2 AND l.member=m.member_id AND l.remaining>0 AND l.expires>$3 AND l.expires<=$5) AS expiry
         FROM membership m LEFT JOIN contact_opt p ON p.org=m.org AND p.uid=m.uid
         LEFT JOIN roster r ON r.org=m.org AND r.yr=$2 AND r.id=m.member_id
         WHERE m.org=$1 AND (m.member_id IS NULL OR r.enabled=1)
           AND NOT EXISTS(SELECT 1 FROM minor_hold h WHERE h.org=m.org AND h.uid=m.uid)
           AND ($6='' OR EXISTS (SELECT 1 FROM message_event_scope a WHERE a.org=m.org AND a.yr=$2 AND a.meeting=$6 AND a.uid=m.uid AND a.segment=$7))
         ORDER BY m.uid")
        .bind(&v.org).bind(v.yr).bind(stamp).bind(stamp+86400).bind(stamp+604800).bind(&v.meeting).bind(&v.segment)
        .fetch_all(&mut *c).await?;
    let devices = if accepts(&v.channels, "web") {
        push::device_counts(c, &v.org).await?
    } else {
        Map::new()
    };
    let mut result = Audience::default();
    let reach = &mut result.reach;
    for ch in v.channels.split(',') {
        reach.channels.insert(ch.into(), 0);
    }
    for t in targets {
        if !match v.segment.as_str() {
            "all" => true,
            "booking" | "ticket" | "participants" | "staff" => !v.meeting.is_empty(),
            "unpaid" => t.unpaid > 0,
            "shift" => t.shift > 0,
            "expiry" => t.expiry > 0,
            role => accepts(&t.roles, role),
        } {
            continue;
        }
        reach.selected += 1;
        let before = result.destinations.len();
        for channel in v.channels.split(',') {
            if t.minor == 1 && channel != "inbox" {
                reach.restricted += 1;
                continue;
            }
            if !accepts(&t.channels, channel) {
                reach.declined += 1;
                continue;
            }
            if t.member == 0 && matches!(channel, "wallet" | "google_wallet" | "apple_wallet") {
                reach.unavailable += 1;
                continue;
            }
            let mut dest = Destination {
                uid: t.uid.clone(),
                channel: channel.into(),
                serial: String::new(),
                google_pass: String::new(),
                apple_pass: None,
            };
            match channel {
                "google_wallet" => {
                    let Some((serial, pass)) = google::authorized(c, v, &t.uid).await? else {
                        reach.unavailable += 1;
                        continue;
                    };
                    dest.serial = serial;
                    dest.google_pass = pass;
                }
                "apple_wallet" => {
                    let Some(pass) = apple::authorized(c, v, &t.uid).await? else {
                        reach.unavailable += 1;
                        continue;
                    };
                    dest.apple_pass = Some(pass);
                }
                "web" => reach.devices += devices.get(&t.uid).copied().unwrap_or_default(),
                _ => {}
            }
            *reach.channels.entry(channel.into()).or_default() += 1;
            result.destinations.push(dest);
        }
        if before != result.destinations.len() {
            reach.people += 1;
        }
    }
    reach.deliveries = result.destinations.len();
    Ok(result)
}
pub(super) async fn deliver(c: &mut AnyConnection, v: &Campaign, audience: Audience) -> Result<()> {
    sqlx::query("INSERT INTO campaign_reach(campaign,measured,summary) VALUES($1,$2,$3) ON CONFLICT(campaign) DO NOTHING")
        .bind(&v.id).bind(now()).bind(encode(&audience.reach)?).execute(&mut *c).await?;
    for dest in audience.destinations {
        let channel = dest.channel.as_str();
        let status = match channel {
            "apple_wallet" => "published",
            "inbox" | "web" => "ready",
            _ => "queued",
        };
        let route = match channel {
            "sms" => v.sms_route.as_str(),
            "whatsapp" => v.whatsapp_route.as_str(),
            _ => "",
        };
        let delivery = id();
        let added=sqlx::query("INSERT INTO delivery(org,uid,campaign,id,channel,status,instant,twilio_route,google_serial,google_pass_id)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT DO NOTHING")
          .bind(&v.org).bind(&dest.uid).bind(&v.id).bind(&delivery).bind(channel).bind(status).bind(now())
          .bind(route).bind(dest.serial).bind(dest.google_pass).execute(&mut *c).await?.rows_affected();
        if added == 1
            && let Some(pass) = dest.apple_pass
        {
            apple::publish(c, &pass, &delivery).await?;
        }
        if added == 1 && channel == "web" {
            push::enqueue(c, &v.org, &dest.uid, &delivery).await?;
        }
    }
    if v.automatic.is_empty() {
        sqlx::query("UPDATE campaign SET automatic='done' WHERE id=$1")
            .bind(&v.id)
            .execute(c)
            .await?;
    }
    Ok(())
}

pub(super) async fn current(c: &mut AnyConnection, id: &str) -> Result<bool> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_current WHERE id=$1")
        .bind(id)
        .fetch_one(c)
        .await?;
    Ok(n == 1)
}
#[derive(FromRow)]
struct Totals {
    campaign: String,
    people: i64,
    read: i64,
    app_read: i64,
    attempts: i64,
    latest: i64,
}
pub(super) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    data: &mut Value,
) -> Result<()> {
    let rows: Vec<Totals> = sqlx::query_as(
        "SELECT d.campaign,COUNT(DISTINCT d.uid) AS people,
          COUNT(DISTINCT CASE WHEN d.seen>0 OR d.status='read' THEN d.uid END) AS read,
          COUNT(DISTINCT CASE WHEN d.seen>0 THEN d.uid END) AS app_read,
          CAST(SUM(d.tries) AS BIGINT) AS attempts,MAX(d.instant) AS latest
         FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org
         WHERE d.org=$1 AND v.yr=$2 GROUP BY d.campaign",
    )
    .bind(o)
    .bind(y)
    .fetch_all(&mut *c)
    .await?;
    let mut result = json!({});
    for r in rows {
        result[&r.campaign] = json!({"people":r.people,"read":r.read,"app_read":r.app_read,"attempts":r.attempts,"latest":r.latest});
    }
    let initial:Vec<(String,i64,String)>=sqlx::query_as(
        "SELECT r.campaign,r.measured,r.summary FROM campaign_reach r JOIN campaign v ON v.id=r.campaign WHERE v.org=$1 AND v.yr=$2")
        .bind(o).bind(y).fetch_all(c).await?;
    for (id, measured, raw) in initial {
        if result[&id].is_null() {
            result[&id] = json!({"people":0,"read":0,"app_read":0,"attempts":0,"latest":0});
        }
        result[&id]["first"] = decode::<Value>(&raw)?;
        result[&id]["measured"] = json!(measured);
    }
    data["reach"] = result;
    Ok(())
}
