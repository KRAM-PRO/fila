pub(crate) mod apple;
mod audience;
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
    PreviewCampaign {
        draft: audience::Draft,
    },
    Publish(audience::Draft),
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
    meeting: String,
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

pub async fn tick(pool: &AnyPool) -> Result<()> {
    sqlx::query("UPDATE delivery SET status='withdrawn',retry=0 WHERE stop_retry=1 AND
        (status='queued' OR (status='sending' AND retry<=$1 AND twilio_route='' AND channel<>'google_wallet'))")
        .bind(now()).execute(pool).await?;
    push::cleanup(pool).await?;
    google::cleanup(pool).await?;
    let ready:Vec<Campaign>=sqlx::query_as("SELECT v.* FROM campaign v JOIN org_policy p ON p.org=v.org JOIN club b ON b.org=v.org AND b.active=v.yr WHERE p.paused=0 AND v.cancelled=0 AND v.automatic<>'done' AND v.due<=$1 ORDER BY v.due").bind(now()).fetch_all(pool).await?;
    for v in ready {
        let mut c = pool.begin().await?;
        // Use the same lock order as changes to event registrations, consent and shifts.
        let locked =
            sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1 AND paused=0")
                .bind(&v.org)
                .execute(&mut *c)
                .await?
                .rows_affected();
        if locked == 0 || club::active(&mut c, &v.org).await? != v.yr {
            continue;
        }
        let n = sqlx::query(
            "UPDATE campaign SET due=due WHERE id=$1 AND cancelled=0 AND automatic<>'done' AND due<=$2",
        )
        .bind(&v.id).bind(now())
        .execute(&mut *c)
        .await?
        .rows_affected();
        if n == 1 {
            let selected = audience::select(&mut c, &v).await?;
            audience::deliver(&mut c, &v, selected).await?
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
            let prior: Option<String> =
                sqlx::query_scalar("SELECT phone FROM contact_opt WHERE org=$1 AND uid=$2")
                    .bind(&o)
                    .bind(&u.uid)
                    .fetch_optional(&mut *c)
                    .await?;
            let changed_number = match prior.as_deref().filter(|v| !v.is_empty()) {
                Some(old) => !mobile || vault.open(old)?.as_slice() != phone.as_bytes(),
                None => mobile,
            };
            // Do not redirect a failed relay attempt to a replacement number.
            if changed_number {
                sqlx::query("UPDATE delivery SET status=CASE WHEN status='queued' THEN 'withdrawn' ELSE status END,stop_retry=1
                    WHERE org=$1 AND uid=$2 AND channel IN ('sms','whatsapp') AND status IN ('queued','sending')")
                    .bind(&o).bind(&u.uid).execute(&mut *c).await?;
            }
            sqlx::query(
                "UPDATE delivery SET stop_retry=1 WHERE org=$1 AND uid=$2 AND status='sending'
               AND (','||$3||',') NOT LIKE ('%,'||channel||',%')",
            )
            .bind(&o)
            .bind(&u.uid)
            .bind(&pref)
            .execute(&mut *c)
            .await?;
            sqlx::query(
                "INSERT INTO channel_choice(org,uid,revision,instant,channels,changed_number)
                VALUES($1,$2,(SELECT data_rev FROM org_policy WHERE org=$1),$3,$4,$5)",
            )
            .bind(&o)
            .bind(&u.uid)
            .bind(now())
            .bind(&pref)
            .bind(i64::from(changed_number))
            .execute(&mut *c)
            .await?;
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
        Change::PreviewCampaign { draft } => {
            require(r.admin)?;
            let (_, _, preview) = draft.prepare(&mut c, &o, y, true).await?;
            c.rollback().await?;
            return Ok(Json(preview));
        }
        Change::Publish(draft) => {
            require(r.admin)?;
            let (v, selected, _) = draft.prepare(&mut c, &o, y, false).await?;
            sqlx::query("INSERT INTO campaign(org,yr,id,title,body,segment,channels,due,created,automatic,sender,sms_route,whatsapp_route,google_class,apple_type,meeting) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)").bind(&o).bind(y).bind(&v.id).bind(&v.title).bind(&v.body).bind(&v.segment).bind(&v.channels).bind(v.due).bind(now()).bind(&v.automatic).bind(&v.sender).bind(&v.sms_route).bind(&v.whatsapp_route).bind(&v.google_class).bind(&v.apple_type).bind(&v.meeting).execute(&mut *c).await?;
            if v.due <= now() {
                audience::deliver(&mut c, &v, selected).await?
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
    let choices:Vec<(i64,String,i64)>=sqlx::query_as("SELECT instant,channels,changed_number FROM channel_choice WHERE org=$1 AND uid=$2 ORDER BY revision DESC LIMIT 20")
        .bind(o).bind(&u.uid).fetch_all(&mut *c).await?;
    data["choices"] = json!(choices);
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
        audience::overview(c, o, y, &mut data).await?;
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
            sqlx::query("UPDATE delivery SET status=CASE WHEN stop_retry=1 AND $2='queued' THEN 'withdrawn' ELSE $2 END,retry=$3 WHERE id=$1 AND status='sending' AND twilio_route='' AND channel NOT IN ('google_wallet','apple_wallet') AND (channel<>'email' OR campaign IN (SELECT id FROM campaign WHERE sender=''))")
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
    if !audience::current(&mut c, &id).await? {
        sqlx::query("UPDATE delivery SET status='withdrawn',retry=0 WHERE id=$1")
            .bind(&id)
            .execute(&mut *c)
            .await?;
        c.commit().await?;
        return Ok(Json(json!({"skipped":true})));
    }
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
    sqlx::query("UPDATE delivery SET stop_retry=1 WHERE org=$1 AND uid=$2 AND status='sending'")
        .bind(org)
        .bind(uid)
        .execute(&mut *c)
        .await?;
    sqlx::query("DELETE FROM transfer_alias WHERE org=$1 AND uid=$2")
        .bind(org)
        .bind(uid)
        .execute(&mut *c)
        .await?;
    sqlx::query("DELETE FROM channel_choice WHERE org=$1 AND uid=$2")
        .bind(org)
        .bind(uid)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE contact_opt SET phone='',channels=CASE WHEN (','||channels||',') LIKE '%,inbox,%' THEN 'inbox' ELSE '' END,changed=$3 WHERE org=$1 AND uid=$2")
        .bind(org).bind(uid).bind(now()).execute(c).await?;
    Ok(())
}
