pub(crate) mod apple;
pub(super) mod direct;
mod google;
pub(crate) mod google_pass;
mod phone;
mod push;
mod reminders;
use super::{ops::*, *};
use crate::write::ensure;
use std::collections::BTreeMap as Map;
#[derive(Deserialize, Serialize)]
struct Template {
    title: String,
    body: String,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    PreviewReminders {
        settings: reminders::Settings,
    },
    Reminders {
        settings: reminders::Settings,
        confirmed: bool,
    },
    ReminderChoices {
        muted: Vec<String>,
    },
    Subscribe {
        registration: push::Registration,
    },
    Unsubscribe {
        id: String,
    },
    Preferences {
        channels: Vec<String>,
        phone: String,
        #[serde(default)]
        google_class: String,
        #[serde(default)]
        apple_serial: String,
        #[serde(default)]
        google_pass_id: String,
    },
    Template {
        title: String,
        body: String,
    },
    Remove {
        id: String,
    },
    Publish {
        title: String,
        body: String,
        channels: Vec<String>,
        due: i64,
        segment: String,
        automatic: bool,
        #[serde(default)]
        sender: String,
        #[serde(default)]
        sms_route: String,
        #[serde(default)]
        whatsapp_route: String,
        #[serde(default)]
        confirm_phone: bool,
        #[serde(default)]
        google_class: String,
        #[serde(default)]
        apple_type: String,
    },
    Cancel {
        id: String,
    },
    StopGooglePass {
        id: String,
    },
    RetryGooglePasses,
    ResolveGoogle {
        id: String,
        note: String,
    },
    ResolvePhone {
        id: String,
        note: String,
    },
    ResolveMail {
        id: String,
        note: String,
    },
    Seen {
        id: String,
    },
}
#[derive(FromRow, Serialize)]
struct Campaign {
    id: String,
    org: String,
    yr: i64,
    title: String,
    body: String,
    channels: String,
    segment: String,
    automatic: String,
    sender: String,
    sms_route: String,
    whatsapp_route: String,
    google_class: String,
    apple_type: String,
    due: i64,
    cancelled: i64,
}
fn channels(mut list: Vec<String>) -> Result<String> {
    list.sort();
    list.dedup();
    ensure(
        list.iter().all(|v| {
            matches!(
                v.as_str(),
                "inbox"
                    | "web"
                    | "email"
                    | "sms"
                    | "whatsapp"
                    | "wallet"
                    | "google_wallet"
                    | "apple_wallet"
            )
        }),
        "Canal desconocido.",
    )?;
    Ok(list.join(","))
}
fn content(title: &str, body: &str) -> Result<()> {
    ensure(
        (2..=90).contains(&title.trim().chars().count())
            && (2..=1600).contains(&body.trim().chars().count())
            && !title.chars().any(char::is_control),
        "Revisa el título y el contenido.",
    )
}
fn accepts(csv: &str, channel: &str) -> bool {
    csv.split(',').any(|v| v == channel)
}
async fn serial(c: &mut AnyConnection, o: &str, y: i64, uid: &str) -> Result<Option<String>> {
    let pass:Option<String>=sqlx::query_scalar("SELECT d.pass FROM membership m JOIN demo_member d ON m.org=d.org AND m.member_id=d.id
       JOIN roster r ON r.org=d.org AND r.id=d.id AND r.yr=$2 JOIN org_policy p ON p.org=d.org
       LEFT JOIN credential k ON k.org=d.org AND k.member=d.id JOIN club b ON b.org=d.org AND b.active=r.yr
       WHERE d.org=$1 AND m.uid=$3 AND r.minor=0 AND r.enabled=1 AND COALESCE(k.blocked,0)=0
       AND p.paused=0 AND (','||p.disabled||',') NOT LIKE '%,wallet,%'
       AND ((','||m.roles||',') LIKE '%,socio,%' OR (','||m.roles||',') LIKE '%,admin,%')")
       .bind(o).bind(y).bind(uid).fetch_optional(c).await?;
    Ok(pass.filter(|v| !v.is_empty()).map(|v| digest(&v)))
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
async fn deliver(c: &mut AnyConnection, v: &Campaign) -> Result<()> {
    let targets:Vec<Person>=sqlx::query_as("SELECT m.uid,m.roles,COALESCE(m.member_id,0) AS member,COALESCE(p.channels,'inbox') AS channels,COALESCE(r.minor,0) AS minor,
 (SELECT COUNT(*) FROM demo_fee f WHERE f.org=m.org AND f.yr=$2 AND f.household=r.household AND f.paid<f.due) AS unpaid,
 (SELECT COUNT(*) FROM duty d WHERE d.org=m.org AND d.yr=$2 AND d.assignee=m.uid AND d.cancelled=0 AND d.begins>=$3 AND d.begins<$4) AS shift,
 (SELECT COUNT(*) FROM point_lot l WHERE l.org=m.org AND l.yr=$2 AND l.member=m.member_id AND l.remaining>0 AND l.expires>$3 AND l.expires<=$5) AS expiry
 FROM membership m LEFT JOIN contact_opt p ON p.org=m.org AND p.uid=m.uid
 LEFT JOIN roster r ON r.org=m.org AND r.yr=$2 AND r.id=m.member_id
 WHERE m.org=$1 AND (m.member_id IS NULL OR r.enabled=1) AND NOT EXISTS(SELECT 1 FROM minor_hold h WHERE h.org=m.org AND h.uid=m.uid)").bind(&v.org).bind(v.yr).bind(now()).bind(now()+86400).bind(now()+604800).fetch_all(&mut *c).await?;
    for t in targets {
        if !match v.segment.as_str() {
            "all" => true,
            "unpaid" => t.unpaid > 0,
            "shift" => t.shift > 0,
            "expiry" => t.expiry > 0,
            role => accepts(&t.roles, role),
        } {
            continue;
        }
        for channel in v.channels.split(',') {
            if matches!(channel, "wallet" | "google_wallet" | "apple_wallet") && t.member == 0
                || !accepts(&t.channels, channel)
                || t.minor == 1 && channel != "inbox"
            {
                continue;
            }
            let status = if channel == "apple_wallet" {
                "published"
            } else if matches!(channel, "inbox" | "web") {
                "ready"
            } else {
                "queued"
            };
            let route = match channel {
                "sms" => v.sms_route.as_str(),
                "whatsapp" => v.whatsapp_route.as_str(),
                _ => "",
            };
            let (serial, google_target) = if channel == "google_wallet" {
                let Some(serial) = google::authorized(c, v, &t.uid).await? else {
                    continue;
                };
                serial
            } else {
                (String::new(), String::new())
            };
            let apple_pass = if channel == "apple_wallet" {
                let Some(pass) = apple::authorized(c, v, &t.uid).await? else {
                    continue;
                };
                Some(pass)
            } else {
                None
            };
            let delivery = id();
            let added=sqlx::query("INSERT INTO delivery(org,uid,campaign,id,channel,status,instant,twilio_route,google_serial,google_pass_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT DO NOTHING").bind(&v.org).bind(&t.uid).bind(&v.id).bind(&delivery).bind(channel).bind(status).bind(now()).bind(route).bind(serial).bind(google_target).execute(&mut *c).await?.rows_affected();
            if added == 1
                && let Some(pass) = apple_pass
            {
                apple::publish(c, &pass, &delivery).await?;
            }
            if added == 1 && channel == "web" {
                push::enqueue(c, &v.org, &t.uid, &delivery).await?;
            }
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
pub async fn tick(pool: &AnyPool) -> Result<()> {
    push::cleanup(pool).await?;
    google::cleanup(pool).await?;
    let ready:Vec<Campaign>=sqlx::query_as("SELECT v.* FROM campaign v JOIN org_policy p ON p.org=v.org JOIN club b ON b.org=v.org AND b.active=v.yr WHERE p.paused=0 AND v.cancelled=0 AND v.automatic<>'done' AND v.due<=$1 ORDER BY v.due").bind(now()).fetch_all(pool).await?;
    for v in ready {
        let mut c = pool.begin().await?;
        let n = sqlx::query(
            "UPDATE campaign SET due=due WHERE id=$1 AND cancelled=0 AND automatic<>'done'",
        )
        .bind(&v.id)
        .execute(&mut *c)
        .await?
        .rows_affected();
        if n == 1 {
            deliver(&mut c, &v).await?
        }
        c.commit().await?;
    }
    google_pass::scan(pool).await?;
    apple::scan(pool).await?;
    reminders::tick(pool).await
}
async fn inbox(c: &mut AnyConnection, o: &str, y: i64, uid: &str) -> Result<Value> {
    let rows:Vec<(String,String,String,i64,i64,String)>=sqlx::query_as("SELECT d.id,v.title,v.body,d.instant,d.seen,d.channel FROM delivery d JOIN campaign v ON v.id=d.campaign WHERE d.org=$1 AND v.yr=$2 AND d.uid=$3 AND v.cancelled=0 AND d.status='ready' ORDER BY d.instant DESC LIMIT 300").bind(o).bind(y).bind(uid).fetch_all(c).await?;
    Ok(json!(rows))
}
pub(crate) async fn poll(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
) -> Output {
    // Polling must never extend the inactivity timeout or unlock a terminal.
    let u = session(&pool, &h, true).await?;
    require(u.locked == 0 && u.terminal.is_empty())?;
    let mut c = pool.acquire().await?;
    team::scope(&mut c, &u, &o).await?;
    Ok(Json(inbox(&mut c, &o, y, &u.uid).await?))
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
    if matches!(&input.change, Change::Subscribe { .. }) {
        limit(&pool, &format!("push:{}", u.uid), 20).await?;
    }
    let mut c = pool.begin().await?;
    let r = ops::lock(&mut c, &o, y, &u, input.revision).await?;
    let mut templates: Map<String, Template> = read(&mut c, &o, y, "messages").await?;
    let msg = match input.change {
        Change::PreviewReminders { settings } => {
            require(r.admin)?;
            let preview = reminders::preview(&mut c, &o, y, settings).await?;
            c.rollback().await?;
            return Ok(Json(preview));
        }
        Change::Reminders {
            settings,
            confirmed,
        } => {
            require(r.admin)?;
            reminders::save_rule(&mut c, &o, y, settings, confirmed).await?
        }
        Change::ReminderChoices { muted } => {
            reminders::preferences(&mut c, &o, &u.uid, muted).await?
        }
        Change::Subscribe { registration } => {
            push::register(&mut c, &vault, &o, y, &u.uid, registration).await?
        }
        Change::Unsubscribe { id } => push::remove(&mut c, &o, &u.uid, Some(&id)).await?,
        Change::Preferences {
            channels: list,
            phone,
            google_class,
            apple_serial,
            google_pass_id,
        } => {
            let pref = channels(list)?;
            if !accepts(&pref, "web") {
                push::remove(&mut c, &o, &u.uid, None).await?;
            }
            let mobile = accepts(&pref, "sms") || accepts(&pref, "whatsapp");
            let number = if mobile {
                ensure(
                    phone::international(&phone),
                    "Indica teléfono internacional con prefijo.",
                )?;
                vault.seal(phone.as_bytes())?
            } else {
                String::new()
            };
            // Never redirect pending phone messages to a newly supplied number.
            if mobile {
                let prior: Option<String> =
                    sqlx::query_scalar("SELECT phone FROM contact_opt WHERE org=$1 AND uid=$2")
                        .bind(&o)
                        .bind(&u.uid)
                        .fetch_optional(&mut *c)
                        .await?;
                if let Some(old) = prior.filter(|v| !v.is_empty())
                    && vault.open(&old)?.as_slice() != phone.as_bytes()
                {
                    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE org=$1 AND uid=$2 AND channel IN ('sms','whatsapp') AND status='queued'")
                        .bind(&o).bind(&u.uid).execute(&mut *c).await?;
                }
            }
            sqlx::query("INSERT INTO contact_opt VALUES($1,$2,$3,$4,$5) ON CONFLICT(org,uid) DO UPDATE SET channels=excluded.channels,phone=excluded.phone,changed=excluded.changed").bind(&o).bind(&u.uid).bind(&pref).bind(number).bind(now()).execute(&mut *c).await?;
            sqlx::query("UPDATE delivery SET status='withdrawn' WHERE org=$1 AND uid=$2 AND status IN ('queued','ready') AND (','||$3||',') NOT LIKE ('%,'||channel||',%') AND (channel<>'inbox' OR seen=0)").bind(&o).bind(&u.uid).bind(&pref).execute(&mut *c).await?;
            apple::consent(
                &mut c,
                &o,
                y,
                &u.uid,
                accepts(&pref, "apple_wallet"),
                &apple_serial,
            )
            .await?;
            google::consent(
                &mut c,
                &o,
                y,
                &u.uid,
                accepts(&pref, "google_wallet"),
                &google_class,
                &google_pass_id,
            )
            .await?;
            format!("Preferencias de comunicación · {pref}")
        }
        Change::StopGooglePass { id } => google_pass::stop(&mut c, &o, y, &u.uid, &id).await?,
        Change::RetryGooglePasses => {
            require(r.admin)?;
            google_pass::retry(&mut c, &o).await?
        }
        Change::ResolveGoogle { id, note } => {
            require(r.admin)?;
            google::resolve(&mut c, &o, y, &id, &note).await?
        }
        Change::ResolvePhone { id, note } => {
            require(r.admin)?;
            phone::resolve(&mut c, &o, y, &id, &note).await?
        }
        Change::ResolveMail { id, note } => {
            require(r.admin)?;
            let note = note.trim();
            ensure(
                (5..=120).contains(&note.chars().count()) && !note.chars().any(char::is_control),
                "Escribe una justificación de 5 a 120 caracteres.",
            )?;
            let n=sqlx::query("UPDATE delivery SET status='reviewed' WHERE org=$1 AND id=$2 AND channel='email' AND status='review' AND campaign IN (SELECT id FROM campaign WHERE org=$1 AND yr=$3 AND sender<>'')")
                .bind(&o).bind(&id).bind(y).execute(&mut *c).await?.rows_affected();
            ensure(
                n == 1,
                "El correo ya está revisado o pertenece a otra temporada.",
            )?;
            format!("Correo revisado · {id} · {note}")
        }
        Change::Seen { id } => {
            // The same campaign can reach both inbox and browser. Mark both
            // copies as seen before leasing any further browser notifications.
            let campaign:Option<String>=sqlx::query_scalar("SELECT d.campaign FROM delivery d JOIN campaign v ON v.id=d.campaign WHERE d.org=$1 AND d.uid=$2 AND d.id=$3 AND d.status='ready' AND d.seen=0 AND v.yr=$4 AND v.cancelled=0").bind(&o).bind(&u.uid).bind(id).bind(y).fetch_optional(&mut *c).await?;
            let campaign = campaign.ok_or_else(denied)?;
            sqlx::query("UPDATE delivery SET seen=$4 WHERE org=$1 AND uid=$2 AND campaign=$3 AND status='ready' AND seen=0").bind(&o).bind(&u.uid).bind(&campaign).bind(now()).execute(&mut *c).await?;
            sqlx::query("UPDATE push_job SET status='withdrawn',changed=$4 WHERE status='queued' AND delivery_id IN (SELECT id FROM delivery WHERE org=$1 AND uid=$2 AND campaign=$3)").bind(&o).bind(&u.uid).bind(campaign).bind(now()).execute(&mut *c).await?;
            "Lectura de aviso".into()
        }
        Change::Template { title, body } => {
            require(r.admin)?;
            content(&title, &body)?;
            ensure(templates.len() < 100, "Límite de plantillas alcanzado.")?;
            templates.insert(id(), Template { title, body });
            save(&mut c, &o, y, "messages", &templates).await?;
            "Plantilla creada".into()
        }
        Change::Remove { id } => {
            require(r.admin && templates.remove(&id).is_some())?;
            save(&mut c, &o, y, "messages", &templates).await?;
            "Plantilla eliminada".into()
        }
        Change::Publish {
            title,
            body,
            channels: list,
            due,
            segment,
            automatic,
            sender,
            sms_route,
            whatsapp_route,
            confirm_phone,
            google_class,
            apple_type,
        } => {
            require(r.admin)?;
            content(&title, &body)?;
            let group = matches!(segment.as_str(), "unpaid" | "expiry" | "shift");
            ensure(
                (!automatic || group)
                    && (segment == "all" || group || team::ROLES.contains(&segment.as_str())),
                "Revisa el segmento y la automatización.",
            )?;
            ensure(
                !list.is_empty() && (0..=now() + 366 * 86400).contains(&due),
                "Elige canales y una fecha válida.",
            )?;
            if !sender.is_empty() {
                ensure(
                    list.iter().any(|ch| ch == "email")
                        && direct::sender(&mut c, &o).await?.as_deref() == Some(sender.as_str()),
                    "Revisa el remitente y el canal de correo antes de publicar.",
                )?;
            }
            let v = Campaign {
                apple_type,
                google_class,
                sender,
                sms_route,
                whatsapp_route,
                title,
                body,
                org: o.clone(),
                yr: y,
                id: id(),
                due: due.max(now()),
                channels: channels(list)?,
                segment,
                cancelled: 0,
                automatic: if automatic { "watch".into() } else { "".into() },
            };
            ensure(
                (v.sms_route.is_empty() && v.whatsapp_route.is_empty()) || confirm_phone,
                "Confirma el envío por Twilio con las tarifas de la cuenta configurada.",
            )?;
            phone::validate(&mut c, &v).await?;
            apple::validate(&mut c, &v).await?;
            google::validate(&mut c, &v).await?;
            sqlx::query("INSERT INTO campaign(org,yr,id,title,body,segment,channels,due,created,automatic,sender,sms_route,whatsapp_route,google_class,apple_type) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)").bind(&o).bind(y).bind(&v.id).bind(&v.title).bind(&v.body).bind(&v.segment).bind(&v.channels).bind(v.due).bind(now()).bind(&v.automatic).bind(&v.sender).bind(&v.sms_route).bind(&v.whatsapp_route).bind(&v.google_class).bind(&v.apple_type).execute(&mut *c).await?;
            if v.due <= now() {
                deliver(&mut c, &v).await?
            }
            format!(
                "Comunicado · {} · {}{}{}{}{}{}",
                v.id,
                v.segment,
                if v.apple_type.is_empty() {
                    ""
                } else {
                    " · Apple Wallet"
                },
                if v.google_class.is_empty() {
                    ""
                } else {
                    " · Google Wallet"
                },
                if v.sender.is_empty() {
                    ""
                } else {
                    " · Resend"
                },
                if v.sms_route.is_empty() {
                    ""
                } else {
                    " · SMS Twilio"
                },
                if v.whatsapp_route.is_empty() {
                    ""
                } else {
                    " · WhatsApp Twilio"
                }
            )
        }
        Change::Cancel { id } => {
            require(r.admin)?;
            let n = sqlx::query(
                "UPDATE campaign SET cancelled=$4 WHERE org=$1 AND yr=$2 AND id=$3 AND cancelled=0",
            )
            .bind(&o)
            .bind(y)
            .bind(&id)
            .bind(now())
            .execute(&mut *c)
            .await?
            .rows_affected();
            ensure(n == 1, "Comunicado ya retirado.")?;
            sqlx::query(
                "UPDATE delivery SET status='withdrawn' WHERE campaign=$1 AND status='queued'",
            )
            .bind(&id)
            .execute(&mut *c)
            .await?;
            sqlx::query("UPDATE push_job SET status='withdrawn',changed=$2 WHERE status='queued' AND delivery_id IN (SELECT id FROM delivery WHERE campaign=$1)").bind(&id).bind(now()).execute(&mut *c).await?;
            apple::cancel(&mut c, &id).await?;
            format!("Aviso retirado · {id}")
        }
    };
    audit(&mut c, &u.uid, &o, &msg).await?;
    c.commit().await?;
    Ok(Json(json!({"ok":true})))
}
pub(crate) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    vault: &Vault,
) -> Result<Value> {
    if !u.terminal.is_empty() {
        return Ok(Value::Null);
    }
    let (pref, phone, changed): (String, String, i64) =
        sqlx::query_as("SELECT channels,phone,changed FROM contact_opt WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(&u.uid)
            .fetch_optional(&mut *c)
            .await?
            .unwrap_or_else(|| ("inbox".into(), String::new(), 0));
    let number = if phone.is_empty() {
        String::new()
    } else {
        String::from_utf8(vault.open(&phone)?).map_err(fail)?
    };
    let mut data =
        json!({"inbox":inbox(c,o,y,&u.uid).await?,"pref":pref,"phone":number,"changed":changed});
    reminders::overview(c, o, y, &u.uid, r.admin, &mut data).await?;
    push::overview(c, o, y, &u.uid, r.admin, &mut data).await?;
    apple::overview(c, o, y, &u.uid, r.admin, &mut data).await?;
    google_pass::overview(c, o, y, &u.uid, r.admin, &mut data).await?;
    google::overview(c, o, y, &u.uid, r.admin, &mut data).await?;
    if r.admin {
        let templates: Map<String, Template> = read(c, o, y, "messages").await?;
        let campaigns: Vec<Campaign> = sqlx::query_as(
            "SELECT * FROM campaign WHERE org=$1 AND yr=$2 ORDER BY created DESC,id",
        )
        .bind(o)
        .bind(y)
        .fetch_all(&mut *c)
        .await?;
        let stats:Vec<(String,String,String,i64,i64)>=sqlx::query_as("SELECT d.campaign,d.channel,d.status,COUNT(*),COUNT(NULLIF(d.seen,0)) FROM delivery d JOIN campaign v ON v.id=d.campaign WHERE d.org=$1 AND v.yr=$2 GROUP BY d.campaign,d.channel,d.status").bind(o).bind(y).fetch_all(&mut *c).await?;
        data["templates"] = json!(templates);
        data["campaigns"] = json!(campaigns);
        data["stats"] = json!(stats);
        direct::overview(c, o, y, &mut data).await?;
        phone::overview(c, o, y, &mut data).await?;
    }
    Ok(data)
}
async fn signed_body(c: &mut AnyConnection, org: &str, body: String) -> Result<String> {
    let kit = crate::brand::kit::read(c, org).await?;
    if kit.signature.trim().is_empty() {
        Ok(body)
    } else {
        Ok(format!("{body}\n\n{}", kit.signature.trim()))
    }
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Relay {
    id: String,
    accepted: bool,
    driver: String,
    attempt: i64,
    reference: String,
    issue: String,
    pause: i64,
    receipt: String,
}
pub(crate) async fn relay(
    State(pool): State<AnyPool>,
    Extension(runtime): Extension<platform::Runtime>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Relay>,
) -> Output {
    let key = std::env::var("FILA_RELAY_KEY").unwrap_or_default();
    require(
        key.len() >= 32
            && !h.contains_key("origin")
            && h.get("authorization").is_some_and(|v| {
                v.to_str()
                    .is_ok_and(|s| digest(s) == digest(&format!("Bearer {key}")))
            }),
    )?;
    // Only the authenticated worker can update this indicator. A successful
    // poll says nothing about delivery by an external provider.
    if input.id.is_empty() {
        return runtime
            .monitor
            .observe(
                platform::monitor::Task::Channels,
                dispatch_relay(pool, vault, input),
            )
            .await;
    }
    dispatch_relay(pool, vault, input).await
}
async fn dispatch_relay(pool: AnyPool, vault: Vault, input: Relay) -> Output {
    if matches!(input.driver.as_str(), "twilio" | "twilio_status") {
        return phone::step(&pool, &vault, &input).await;
    }
    if input.driver == "apple_wallet" {
        return apple::step(&pool, &vault, &input).await;
    }
    if input.driver == "google_sync" {
        return google_pass::step(&pool, &input).await;
    }
    if input.driver == "google_wallet" {
        return google::step(&pool, &input).await;
    }
    if input.driver == "web_push" {
        return push::step(&pool, &vault, &input).await;
    }
    if input.driver == "resend" {
        return direct::step(&pool, &input).await;
    }
    ensure(input.driver.is_empty(), "Canal de envío desconocido.")?;
    let mut c = pool.begin().await?;
    let stamp = now();
    if !input.id.is_empty() {
        let n =
            sqlx::query("UPDATE delivery SET status=$2,retry=$3 WHERE id=$1 AND status='sending' AND twilio_route='' AND channel NOT IN ('google_wallet','apple_wallet') AND (channel<>'email' OR campaign IN (SELECT id FROM campaign WHERE sender=''))")
                .bind(&input.id)
                .bind(if input.accepted { "accepted" } else { "queued" })
                .bind(stamp + 300)
                .execute(&mut *c)
                .await?
                .rows_affected();
        ensure(n == 1, "Entrega desconocida.")?;
        c.commit().await?;
        return Ok(Json(json!({"ok":true})));
    }
    let row:Option<(String,String,String,String)>=sqlx::query_as("UPDATE delivery SET status='sending',tries=tries+1,retry=$2 WHERE id=(SELECT d.id FROM delivery d JOIN campaign v ON v.id=d.campaign JOIN org_policy p ON p.org=d.org JOIN club b ON b.org=d.org JOIN contact_opt t ON t.org=d.org AND t.uid=d.uid
        JOIN membership m ON m.org=d.org AND m.uid=d.uid
        LEFT JOIN roster r ON r.org=d.org AND r.yr=v.yr AND r.id=m.member_id
        WHERE (m.member_id IS NULL OR (r.enabled=1 AND r.minor=0))
        AND d.status IN ('sending','queued') AND d.twilio_route='' AND d.channel NOT IN ('google_wallet','apple_wallet') AND d.retry<=$1 AND (d.channel<>'email' OR v.sender='') AND p.paused=0 AND v.cancelled=0 AND v.yr=b.active AND (','||t.channels||',') LIKE ('%,'||d.channel||',%') ORDER BY d.instant,d.id LIMIT 1) AND twilio_route='' AND channel NOT IN ('google_wallet','apple_wallet') AND status IN ('sending','queued') AND retry<=$1 RETURNING id,org,uid,channel").bind(stamp).bind(stamp+120).fetch_optional(&mut *c).await?;
    let Some((id, org, _uid, channel)) = row else {
        return Ok(Json(Value::Null));
    };
    let (title,body,email,phone,member):(String,String,String,String,i64)=sqlx::query_as("SELECT v.title,v.body,a.email,p.phone,COALESCE(m.member_id,0) FROM delivery d JOIN campaign v ON v.id=d.campaign JOIN account a ON a.uid=d.uid JOIN contact_opt p ON p.org=d.org AND p.uid=d.uid JOIN membership m ON m.org=d.org AND m.uid=d.uid WHERE d.id=$1").bind(&id).fetch_one(&mut *c).await?;
    let body = if channel == "email" {
        signed_body(&mut c, &org, body).await?
    } else {
        body
    };
    let to = match channel.as_str() {
        "email" => email,
        "wallet" => format!("{org}:{member}"),
        "whatsapp" | "sms" => String::from_utf8(vault.open(&phone)?).map_err(fail)?,
        _ => return Err(denied()),
    };
    c.commit().await?;
    Ok(Json(
        json!({"id":id,"org":org,"channel":channel,"to":to,"title":title,"body":body}),
    ))
}

// Preserve the user's explicit inbox choice. Deleting the preference row would
// implicitly opt a person who previously refused it back into the inbox.
pub(super) async fn erase_external(c: &mut AnyConnection, org: &str, uid: &str) -> Result<()> {
    let year = club::active(c, org).await?;
    push::remove(c, org, uid, None).await?;
    apple::consent(c, org, year, uid, false, "").await?;
    google::consent(c, org, year, uid, false, "", "").await?;
    sqlx::query("UPDATE delivery SET status='withdrawn' WHERE org=$1 AND uid=$2 AND channel<>'inbox' AND status IN ('queued','ready')")
        .bind(org).bind(uid).execute(&mut *c).await?;
    sqlx::query("UPDATE contact_opt SET phone='',channels=CASE WHEN (','||channels||',') LIKE '%,inbox,%' THEN 'inbox' ELSE '' END,changed=$3 WHERE org=$1 AND uid=$2")
        .bind(org).bind(uid).bind(now()).execute(c).await?;
    Ok(())
}
