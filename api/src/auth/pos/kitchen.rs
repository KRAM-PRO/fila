//! Preparation belongs to a zone. Correcting a note never reopens a sale.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    id: String,
    zone: String,
}

#[derive(FromRow, Serialize)]
pub(super) struct Job {
    pub ticket: String,
    pub zone: String,
    status: String,
    changed: i64,
    note: String,
    #[serde(skip)]
    changes: String,
    #[serde(skip)]
    prep_items: String,
    #[serde(skip)]
    edit_no: i64,
    #[serde(skip)]
    ack_no: i64,
    #[serde(skip)]
    edited: i64,
    #[sqlx(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    prep: Option<Value>,
}

fn cook(r: &team::Rights, t: &Ticket) -> bool {
    r.admin || (r.kitchen && r.at("cocina", &t.site, Some(&t.meeting)))
}
fn staff(r: &team::Rights, t: &Ticket) -> bool {
    cook(r, t) || (r.bar && r.at("camarero", &t.site, Some(&t.meeting)))
}
pub(super) fn allowed(r: &team::Rights, t: &Ticket) -> bool {
    staff(r, t) || (r.cash && r.at("cajero", &t.site, Some(&t.meeting)))
}

impl Job {
    pub(super) fn visible(&mut self, r: &team::Rights, t: &Ticket) -> Result<()> {
        if !staff(r, t) {
            self.note.clear();
            return Ok(());
        }
        let items: Map<String, String> = decode(&self.prep_items)?;
        let mut pending = Vec::new();
        if self.ack_no < self.edit_no {
            for event in decode::<Vec<Value>>(&self.changes)? {
                if event[5] == "edit" && event[7].as_i64().unwrap_or_default() > self.ack_no {
                    pending.push(json!({"seq":event[7],"sku":event[6],"before":event[8],"note":event[4],"at":event[0]}));
                }
            }
        }
        self.prep = Some(json!({"version":self.edit_no,"confirmed":self.ack_no,
            "can_prepare":cook(r,t),"items":items,"edited":self.edited,"pending":pending}));
        Ok(())
    }
}

pub(super) enum Action {
    Step {
        status: String,
        note: String,
        version: Option<i64>,
    },
    Amend {
        sku: String,
        note: String,
        status: String,
        version: i64,
    },
    Confirm {
        version: i64,
    },
}

async fn load(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    id: &str,
    zone: &str,
    r: &team::Rights,
) -> Result<(Ticket, Job)> {
    require(r.admin || r.kitchen || r.bar)?;
    let ticket: Ticket =
        sqlx::query_as("SELECT * FROM sale_ticket WHERE org=$1 AND yr=$2 AND id=$3")
            .bind(o)
            .bind(y)
            .bind(id)
            .fetch_one(&mut *c)
            .await?;
    require(staff(r, &ticket))?;
    let job =
        sqlx::query_as("SELECT * FROM kitchen WHERE org=$1 AND yr=$2 AND ticket=$3 AND zone=$4")
            .bind(o)
            .bind(y)
            .bind(id)
            .bind(zone)
            .fetch_one(&mut *c)
            .await?;
    Ok((ticket, job))
}

const STALE: &str = "La comanda ha cambiado. Revisa las indicaciones actuales.";
const WAIT: &str = "Cocina debe confirmar las correcciones antes de continuar.";
const CLOSED: &str = "La comanda ya está entregada o anulada.";

fn valid_note(note: &str) -> Result<()> {
    ensure(
        note.chars().count() <= 280
            && note.len() <= 500
            && !note.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            }),
        "Revisa las indicaciones de cocina.",
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn apply(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    id: &str,
    zone: &str,
    action: Action,
) -> Result<String> {
    let (t, mut j) = load(c, o, y, id, zone, r).await?;
    let prev = j.status.clone();
    ensure(
        t.voided == 0 && matches!(prev.as_str(), "queued" | "working" | "ready"),
        CLOSED,
    )?;
    let mut list: Vec<Value> = decode(&j.changes)?;
    let stamp = now();
    let chef = cook(r, &t);
    // Previous clients used Step without a version for same-state notes.
    // Once a correction exists they cannot overwrite it with an old card.
    let action = match action {
        Action::Step {
            status,
            note,
            version: None,
        } if j.edit_no == 0
            && note != j.note
            && (status == prev || (prev == "ready" && status == "working")) =>
        {
            Action::Amend {
                sku: String::new(),
                note,
                status: prev.clone(),
                version: 0,
            }
        }
        v => v,
    };
    let mut reprint = false;
    let log = match action {
        Action::Amend {
            sku,
            note,
            status,
            version,
        } => {
            ensure(j.edit_no == version && status == prev, STALE)?;
            let note = note.trim();
            valid_note(note)?;
            let mut items: Map<String, String> = decode(&j.prep_items)?;
            let before = if sku.is_empty() {
                std::mem::replace(&mut j.note, note.to_owned())
            } else {
                ensure(
                    decode::<Vec<Line>>(&t.detail)?
                        .iter()
                        .any(|l| l.zone == j.zone && l.sku == sku),
                    "El artículo no pertenece a esta zona de la comanda.",
                )?;
                let before = items.remove(&sku).unwrap_or_default();
                if !note.is_empty() {
                    items.insert(sku.clone(), note.to_owned());
                }
                j.prep_items = encode(&items)?;
                before
            };
            ensure(before != note, "No hay cambios en las indicaciones.")?;
            if prev == "ready" {
                j.status = "working".to_owned();
            }
            j.edit_no += 1;
            j.edited = stamp;
            list.push(json!([
                stamp, u.uid, prev, j.status, note, "edit", sku, j.edit_no, before
            ]));
            reprint = true;
            "Corrección de comanda"
        }
        Action::Confirm { version } => {
            require(chef)?;
            ensure(version == j.edit_no && j.ack_no < version, STALE)?;
            j.ack_no = version;
            list.push(json!([
                stamp, u.uid, prev, prev, "", "confirm", "", version
            ]));
            "Confirmación de cocina"
        }
        Action::Step {
            status,
            note,
            version,
        } => {
            ensure(j.ack_no == j.edit_no, WAIT)?;
            ensure(version.unwrap_or(0) == j.edit_no, STALE)?;
            ensure(
                matches!(
                    (prev.as_str(), status.as_str()),
                    ("queued", "working")
                        | ("working", "ready")
                        | ("ready", "served")
                        | ("ready", "working")
                ),
                "Cambio de comanda no válido.",
            )?;
            require(chef || status == "served")?;
            // A pre-upgrade cook could include the first preparation note
            // when starting work. A server may never change it on delivery.
            if note != j.note {
                ensure(
                    chef && version.is_none() && status == "working" && prev == "queued",
                    STALE,
                )?;
                valid_note(&note)?;
                j.note = note;
            }
            list.push(json!([
                stamp, u.uid, prev, status, j.note, "step", "", j.edit_no
            ]));
            j.status = status;
            "Comanda"
        }
    };
    if prev != j.status {
        j.changed = stamp;
    }
    sqlx::query("UPDATE kitchen SET status=$5,changed=$6,changes=$7,note=$8,prep_items=$9,edit_no=$10,ack_no=$11,edited=$12 WHERE org=$1 AND yr=$2 AND ticket=$3 AND zone=$4")
        .bind(o).bind(y).bind(id).bind(zone).bind(j.status).bind(j.changed).bind(encode(&list)?)
        .bind(j.note).bind(j.prep_items).bind(j.edit_no).bind(j.ack_no).bind(j.edited).execute(&mut *c).await?;
    if reprint {
        devices::correction(c, o, y, id, &t.site, zone).await?;
    }
    Ok(format!("{log} · #{}, {zone} · v{}", t.number, j.edit_no))
}

pub async fn history(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
    Json(q): Json<Reference>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut c = pool.begin().await?;
    let r = team::scope(&mut c, &u, &o).await?;
    let (t, j) = load(&mut c, &o, y, &q.id, &q.zone, &r).await?;
    let mut steps = vec![json!({"at":t.instant,"to":"queued","kind":"created"})];
    let mut actors = Map::<String, String>::new();
    let mut prev = "queued".to_owned();
    for row in decode::<Vec<Value>>(&j.changes)? {
        let uid = row[1].as_str().unwrap_or_default();
        let mut event = json!({"at":row[0],"from":row[2],"to":row[3],"note":row[4],
            "kind":row[5].as_str().unwrap_or("step"),"sku":row[6],"seq":row[7],"before":row[8],"mine":uid==u.uid});
        if r.admin {
            if !actors.contains_key(uid) {
                let name:Option<String>=sqlx::query_scalar("SELECT a.name FROM account a JOIN membership m ON m.uid=a.uid WHERE m.org=$1 AND a.uid=$2")
                    .bind(&o).bind(uid).fetch_optional(&mut *c).await?;
                actors.insert(uid.into(), name.unwrap_or_default());
            }
            event["actor"] = json!(actors[uid]);
        }
        prev = row[3].as_str().unwrap_or_default().into();
        steps.push(event);
    }
    if t.voided > 0 || j.status == "cancelled" {
        steps.push(json!({"at":j.changed,"from":prev,"to":"cancelled","kind":"step"}));
    }
    Ok(Json(json!({"number":t.number,"zone":j.zone,"steps":steps})))
}

// Only the account that placed the mobile order can follow it on this route.
// Order numbers are not capabilities. Staff access is intentionally irrelevant.
pub async fn pickup(
    State(pool): State<AnyPool>,
    h: HeaderMap,
    Path((o, y)): Path<(String, i64)>,
) -> Output {
    let u = user(&pool, &h).await?;
    let mut c = pool.acquire().await?;
    let r = team::scope(&mut c, &u, &o).await?;
    require((r.wallet || r.guest) && club::active(&mut c, &o).await? == y)?;
    let records:Vec<(i64,String,String,String,String)>=sqlx::query_as(
        "SELECT t.number,t.place,t.progress,k.zone,k.status FROM kitchen_progress t JOIN kitchen k
         ON k.org=t.org AND k.yr=t.yr AND k.ticket=t.id
         WHERE t.org=$1 AND t.yr=$2 AND t.operator=$3 AND t.channel='mobile'
         AND ((t.member=$4 AND t.member>0) OR ($5=1 AND EXISTS
            (SELECT 1 FROM visitor v WHERE v.org=t.org AND v.yr=t.yr AND v.id=t.guest AND v.owner=$3)))
         AND t.progress IN ('working','ready') ORDER BY t.number DESC,k.zone")
         .bind(&o).bind(y).bind(&u.uid).bind(if r.wallet{r.member}else{0}).bind(i64::from(r.guest)).fetch_all(&mut *c).await?;
    let mut rows: Vec<Value> = Vec::new();
    for (number, place, progress, zone, status) in records {
        if rows.last().is_none_or(|v| v["number"] != number) {
            rows.push(json!({"number":number,"place":place,"progress":progress,"zones":[]}));
        }
        if let Some(zones) = rows.last_mut().and_then(|v| v["zones"].as_array_mut()) {
            zones.push(json!([zone, status]));
        }
    }
    Ok(Json(json!({"orders":rows})))
}
