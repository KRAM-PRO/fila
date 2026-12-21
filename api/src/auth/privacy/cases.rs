//! Requests are account-owned. Only a current administrator of the named
//! organisation can resolve them. A receipt never confers membership.
use super::*;

const STALE: &str = "La solicitud o sus datos han cambiado. Vuelve a abrirla.";
const INVALID: &str = "Revisa las categorías y el texto de la solicitud.";
const TOPICS: [&str; 5] = ["documents", "contact", "photo", "alerts", "other"];

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Mine {
        org: Option<String>,
    },
    Queue {
        org: String,
    },
    Ask {
        org: String,
        topics: Vec<String>,
        note: String,
    },
    Withdraw {
        org: String,
        id: String,
    },
    Read {
        org: String,
        id: String,
    },
    Review {
        org: String,
        id: String,
    },
    Resolve {
        org: String,
        id: String,
        ticket: String,
        applied: Vec<String>,
        reply: String,
        days: i64,
        confirmed: bool,
    },
}

#[derive(FromRow)]
struct Case {
    id: String,
    org: String,
    uid: String,
    member: i64,
    detached: i64,
    topics: String,
    created: i64,
    reviewed: i64,
    closed: i64,
    expires: i64,
    result: String,
    sealed: String,
    legacy: i64,
}
impl Case {
    fn has(&self, topic: &str) -> bool {
        self.topics.split(',').any(|v| v == topic)
    }
    fn content(&self, vault: &Vault) -> Result<Value> {
        if self.legacy == 1 && self.closed == 0 && self.sealed.is_empty() {
            return Ok(json!({"note":"","applied":[],"reply":""}));
        }
        let doc: Value = serde_json::from_slice(&vault.open(&self.sealed)?).map_err(fail)?;
        require(
            doc["type"] == "privacy-case-v1"
                && doc["org"] == self.org
                && doc["uid"] == self.uid
                && doc["id"] == self.id
                && doc["topics"] == self.topics
                && doc["closed"] == self.closed,
        )?;
        Ok(doc["body"].clone())
    }
    fn receipt(&self, vault: &Vault) -> Result<Value> {
        let body = self.content(vault)?;
        Ok(
            json!({"id":self.id,"org":self.org,"topics":self.topics.split(',').collect::<Vec<_>>(),
           "created":self.created,"reviewed":self.reviewed,"closed":self.closed,"expires":self.expires,
           "result":self.result,"note":body["note"],"reply":body["reply"],"applied":body["applied"]}),
        )
    }
}

fn seal(vault: &Vault, row: &Case, body: Value) -> Result<String> {
    vault.seal(
        &serde_json::to_vec(
            &json!({"type":"privacy-case-v1","org":row.org,"uid":row.uid,
        "id":row.id,"topics":row.topics,"closed":row.closed,"body":body}),
        )
        .map_err(fail)?,
    )
}
fn text_ok(text: &str, min: usize) -> bool {
    (min..=2000).contains(&text.trim().chars().count())
        && !text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\r')
}
fn topics(mut names: Vec<String>) -> Result<String> {
    let n = names.len();
    names.sort();
    names.dedup();
    ensure(
        n == names.len() && names.iter().all(|v| TOPICS.contains(&v.as_str())),
        INVALID,
    )?;
    Ok(names.join(","))
}
async fn find(c: &mut AnyConnection, o: &str, id: &str) -> Result<Case> {
    sqlx::query_as("SELECT * FROM privacy_case WHERE org=$1 AND id=$2 AND (closed=0 OR expires>$3)")
        .bind(o)
        .bind(id)
        .bind(now())
        .fetch_optional(c)
        .await?
        .ok_or_else(denied)
}
pub(super) async fn history(
    c: &mut AnyConnection,
    vault: &Vault,
    o: &str,
    uid: &str,
) -> Result<Value> {
    let rows:Vec<Case>=sqlx::query_as("SELECT * FROM privacy_case WHERE org=$1 AND uid=$2 AND (closed=0 OR expires>$3) ORDER BY created DESC,id")
        .bind(o).bind(uid).bind(now()).fetch_all(c).await?;
    Ok(Value::Array(
        rows.into_iter()
            .map(|r| r.receipt(vault))
            .collect::<Result<Vec<_>>>()?,
    ))
}

#[derive(Serialize, FromRow)]
struct Summary {
    id: String,
    org: String,
    label: String,
    name: String,
    topics: String,
    created: i64,
    reviewed: i64,
    closed: i64,
    expires: i64,
    result: String,
}
async fn list(c: &mut AnyConnection, uid: &str, o: &str, admin: bool) -> Result<Value> {
    // Admin scope is always a single club. Keep free text out of every list.
    require(!admin || !o.is_empty())?;
    let rows:Vec<Summary>=sqlx::query_as(
        "SELECT p.id,p.org,d.label,a.name,p.topics,p.created,p.reviewed,p.closed,p.expires,p.result
         FROM privacy_case p JOIN demo_org d ON d.org=p.org JOIN account a ON a.uid=p.uid
         WHERE ($1='' OR p.org=$1) AND ($2=1 OR p.uid=$3) AND (p.closed=0 OR p.expires>$4)
         ORDER BY CASE WHEN p.closed=0 THEN 0 ELSE 1 END,CASE WHEN p.closed=0 THEN p.created ELSE -p.closed END,p.id")
        .bind(o).bind(i64::from(admin)).bind(uid).bind(now()).fetch_all(c).await?;
    Ok(json!({"rows":rows}))
}

async fn block_uploads(c: &mut AnyConnection, o: &str, uid: &str) -> Result<()> {
    sqlx::query("DELETE FROM privacy_approval WHERE org=$1 AND uid=$2")
        .bind(o)
        .bind(uid)
        .execute(c)
        .await?;
    Ok(())
}
pub(super) async fn legacy_request(c: &mut AnyConnection, o: &str, uid: &str) -> Result<()> {
    let result = sqlx::query(
        "INSERT INTO privacy_case(org,uid,id,created,topics,legacy)
        VALUES($1,$2,$3,$4,'documents',1) ON CONFLICT DO NOTHING",
    )
    .bind(o)
    .bind(uid)
    .bind(Uuid::new_v4().simple().to_string())
    .bind(now())
    .execute(&mut *c)
    .await?;
    ensure(
        result.rows_affected() == 1,
        "Ya hay una solicitud abierta en esta cábila.",
    )?;
    block_uploads(c, o, uid).await
}

async fn ask(
    c: &mut AnyConnection,
    vault: &Vault,
    org: &str,
    u: &User,
    member: i64,
    selected: Vec<String>,
    note: String,
) -> Result<Value> {
    let row = Case {
        id: Uuid::new_v4().simple().to_string(),
        org: org.into(),
        uid: u.uid.clone(),
        member,
        topics: topics(selected)?,
        created: now(),
        reviewed: 0,
        closed: 0,
        expires: 0,
        result: String::new(),
        detached: 0,
        sealed: String::new(),
        legacy: 0,
    };
    ensure(
        !row.topics.is_empty() && text_ok(&note, if row.has("other") { 10 } else { 0 }),
        INVALID,
    )?;
    ensure(
        member > 0 || !(row.has("contact") || row.has("photo")),
        INVALID,
    )?;
    let sealed = seal(
        vault,
        &row,
        json!({"note":note.trim(),"reply":"","applied":[]}),
    )?;
    let n = sqlx::query(
        "INSERT INTO privacy_case(id,org,uid,member,topics,created,sealed)
        VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
    )
    .bind(&row.id)
    .bind(org)
    .bind(&u.uid)
    .bind(member)
    .bind(&row.topics)
    .bind(row.created)
    .bind(sealed)
    .execute(&mut *c)
    .await?
    .rows_affected();
    ensure(n == 1, "Ya hay una solicitud abierta en esta cábila.")?;
    if row.has("documents") {
        block_uploads(c, org, &u.uid).await?;
    }
    audit(
        c,
        &u.uid,
        org,
        &format!("Privacidad · solicitud {}", row.id),
    )
    .await?;
    Ok(json!({"id":row.id}))
}

// Bind the administrative review to the affected records, rather than a global
// revision that changes on unrelated sales. No personal values leave the server.
async fn snapshot(c: &mut AnyConnection, r: &Case, u: &User) -> Result<(Vec<String>, String)> {
    let o = &r.org;
    let uid = &r.uid;
    let current: Option<i64> =
        sqlx::query_scalar("SELECT COALESCE(member_id,0) FROM membership WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    let active = current.is_some() && r.detached == 0;
    let same = active && r.member > 0 && current == Some(r.member);
    let mut allowed = vec![];
    let mut values = json!({});
    if active && r.has("documents") {
        allowed.push("documents".to_string());
        let docs: Vec<String> =
            sqlx::query_scalar("SELECT id FROM privacy_record WHERE org=$1 AND uid=$2 ORDER BY id")
                .bind(o)
                .bind(uid)
                .fetch_all(&mut *c)
                .await?;
        values["docs"] = json!(docs);
    }
    if same && r.has("contact") {
        allowed.push("contact".to_string());
        let addresses: Vec<(i64, String)> =
            sqlx::query_as("SELECT yr,contact FROM roster WHERE org=$1 AND id=$2 ORDER BY yr")
                .bind(o)
                .bind(r.member)
                .fetch_all(&mut *c)
                .await?;
        let invites: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM invitation WHERE org=$1 AND member_id=$2 ORDER BY id",
        )
        .bind(o)
        .bind(r.member)
        .fetch_all(&mut *c)
        .await?;
        values["contact"] = json!([addresses, invites]);
    }
    if same && r.has("photo") {
        allowed.push("photo".to_string());
        let photo: Option<String> =
            sqlx::query_scalar("SELECT photo FROM credential WHERE org=$1 AND member=$2")
                .bind(o)
                .bind(r.member)
                .fetch_optional(&mut *c)
                .await?;
        values["photo"] = json!(photo.as_deref().map(digest));
    }
    if active && r.has("alerts") {
        allowed.push("alerts".to_string());
        let preferences: Option<(String, String, i64)> = sqlx::query_as(
            "SELECT channels,phone,changed FROM contact_opt WHERE org=$1 AND uid=$2",
        )
        .bind(o)
        .bind(uid)
        .fetch_optional(&mut *c)
        .await?;
        let devices: Vec<(String, i64)> = sqlx::query_as(
            "SELECT id,changed FROM push_device WHERE org=$1 AND uid=$2 ORDER BY id",
        )
        .bind(o)
        .bind(uid)
        .fetch_all(&mut *c)
        .await?;
        let google: Option<(String, String, String, i64)> = sqlx::query_as(
            "SELECT serial,class_id,pass_id,changed FROM google_opt WHERE org=$1 AND uid=$2",
        )
        .bind(o)
        .bind(uid)
        .fetch_optional(&mut *c)
        .await?;
        let apple: Vec<String> = sqlx::query_scalar(
            "SELECT serial FROM apple_pass WHERE org=$1 AND uid=$2 AND opted=1 ORDER BY serial",
        )
        .bind(o)
        .bind(uid)
        .fetch_all(&mut *c)
        .await?;
        values["alerts"] = json!([preferences, devices, google, apple]);
    }
    if r.has("other") {
        allowed.push("other".to_string());
    }
    let fingerprint = digest(
        &serde_json::to_string(&(
            "review-v1",
            o,
            uid,
            &r.id,
            &r.sealed,
            &r.topics,
            &u.uid,
            &u.sid,
            r.detached,
            r.member,
            current,
            &allowed,
            values,
        ))
        .map_err(fail)?,
    );
    Ok((allowed, fingerprint))
}

async fn review(c: &mut AnyConnection, vault: &Vault, mut r: Case, u: &User) -> Result<Value> {
    let mut out = json!({});
    if r.closed == 0 {
        if r.reviewed == 0 {
            r.reviewed = now();
            require(
                sqlx::query("UPDATE privacy_case SET reviewed=$2 WHERE id=$1 AND closed=0")
                    .bind(&r.id)
                    .bind(r.reviewed)
                    .execute(&mut *c)
                    .await?
                    .rows_affected()
                    == 1,
            )?;
        }
        let (allowed, binding) = snapshot(c, &r, u).await?;
        out["allowed"] = json!(allowed);
        out["ticket"] = json!(
            vault
                .seal(&serde_json::to_vec(&("case-review", binding, now() + 900)).map_err(fail)?)?
        );
    }
    out["record"] = r.receipt(vault)?;
    audit(
        c,
        &u.uid,
        &r.org,
        &format!("Privacidad · revisión {}", r.id),
    )
    .await?;
    Ok(out)
}

async fn finish(
    c: &mut AnyConnection,
    vault: &Vault,
    mut r: Case,
    u: &User,
    applied: Vec<String>,
    reply: &str,
    days: i64,
) -> Result<Value> {
    let note = r.content(vault)?["note"].clone();
    let o = &r.org;
    let uid = &r.uid;
    let selected = |name: &str| applied.iter().any(|v| v == name);
    if selected("documents") {
        block_uploads(c, o, uid).await?;
        sqlx::query("DELETE FROM privacy_record WHERE org=$1 AND uid=$2")
            .bind(o)
            .bind(uid)
            .execute(&mut *c)
            .await?;
    }
    if selected("contact") {
        sqlx::query("DELETE FROM invitation WHERE org=$1 AND member_id=$2 AND member_id>0")
            .bind(o)
            .bind(r.member)
            .execute(&mut *c)
            .await?;
        sqlx::query("UPDATE roster SET contact='' WHERE org=$1 AND id=$2 AND id>0")
            .bind(o)
            .bind(r.member)
            .execute(&mut *c)
            .await?;
    }
    if selected("photo") {
        sqlx::query("UPDATE credential SET photo='' WHERE org=$1 AND member=$2 AND member>0")
            .bind(o)
            .bind(r.member)
            .execute(&mut *c)
            .await?;
    }
    if selected("alerts") {
        messages::erase_external(c, o, uid).await?;
    }
    if selected("contact") || selected("alerts") || selected("photo") {
        sqlx::query("UPDATE org_policy SET data_rev=data_rev+1 WHERE org=$1")
            .bind(o)
            .execute(&mut *c)
            .await?;
    }
    r.closed = now();
    if r.reviewed == 0 {
        r.reviewed = r.closed;
    }
    r.expires = r.closed + days * 86400;
    r.result = if applied.is_empty() {
        "declined"
    } else if applied.len() == r.topics.split(',').count() {
        "done"
    } else {
        "partial"
    }
    .into();
    r.sealed = seal(
        vault,
        &r,
        json!({"note":note,"applied":applied,"reply":reply.trim()}),
    )?;
    let n = sqlx::query(
        "UPDATE privacy_case SET closed=$1,expires=$2,sealed=$3,result=$4,reviewed=$5,member=0
        WHERE org=$6 AND uid=$7 AND id=$8 AND closed=0",
    )
    .bind(r.closed)
    .bind(r.expires)
    .bind(&r.sealed)
    .bind(&r.result)
    .bind(r.reviewed)
    .bind(o)
    .bind(uid)
    .bind(&r.id)
    .execute(&mut *c)
    .await?
    .rows_affected();
    ensure(n == 1, STALE)?;
    audit(
        c,
        &u.uid,
        o,
        &format!("Privacidad · resolución {} · {}", r.id, r.result),
    )
    .await?;
    Ok(json!({"record":r.receipt(vault)?}))
}

pub(super) async fn legacy_erase(
    c: &mut AnyConnection,
    vault: &Vault,
    o: &str,
    u: &User,
    id: &str,
) -> Result<()> {
    let r = find(c, o, id).await?;
    require(r.legacy == 1 && r.closed == 0 && r.detached == 0 && r.topics == "documents")?;
    finish(
        c,
        vault,
        r,
        u,
        vec!["documents".into()],
        "Se han eliminado los campos y documentos adicionales de esta cuenta en la cábila.",
        90,
    )
    .await?;
    Ok(())
}

pub(crate) async fn change(
    State(pool): State<AnyPool>,
    Extension(vault): Extension<Vault>,
    h: HeaderMap,
    Json(input): Json<Action>,
) -> Output {
    let u = user(&pool, &h).await?;
    require(u.terminal.is_empty() && u.preview_role.is_empty())?;
    if matches!(&input, Action::Ask { .. }) {
        limit(&pool, &format!("privacy-request:{}", u.uid), 12).await?;
    }
    let org = match &input {
        Action::Mine { org } => org.as_deref().unwrap_or(""),
        Action::Queue { org }
        | Action::Ask { org, .. }
        | Action::Withdraw { org, .. }
        | Action::Read { org, .. }
        | Action::Review { org, .. }
        | Action::Resolve { org, .. } => org.as_str(),
    }
    .to_owned();
    let mut tx = pool.begin().await?;
    let c = &mut *tx;
    // The owner can still read and withdraw their own requests on leaving.
    // These actions confer no access to the club, its members or live records.
    let scoped = matches!(
        &input,
        Action::Queue { .. } | Action::Review { .. } | Action::Resolve { .. } | Action::Ask { .. }
    );
    if scoped || matches!(&input, Action::Withdraw { .. }) {
        require(
            sqlx::query("UPDATE org_policy SET data_rev=data_rev WHERE org=$1")
                .bind(&org)
                .execute(&mut *c)
                .await?
                .rows_affected()
                == 1,
        )?;
    }
    if scoped {
        require(
            sqlx::query("UPDATE membership SET roles=roles WHERE org=$1 AND uid=$2")
                .bind(&org)
                .bind(&u.uid)
                .execute(&mut *c)
                .await?
                .rows_affected()
                == 1,
        )?;
    }
    require(sqlx::query("UPDATE access_session SET seen=seen WHERE sid=$1 AND uid=$2 AND locked=0 AND terminal=''
        AND NOT EXISTS(SELECT 1 FROM demo_view v WHERE v.sid=$1)")
        .bind(&u.sid).bind(&u.uid).execute(&mut *c).await?.rows_affected()==1)?;
    let member = if scoped {
        let rights = team::scope(c, &u, &org).await?;
        require(rights.admin || matches!(&input, Action::Ask { .. }))?;
        rights.member
    } else {
        0
    };
    let out = match input {
        Action::Mine { .. } => list(c, &u.uid, &org, false).await?,
        Action::Queue { .. } => list(c, &u.uid, &org, true).await?,
        Action::Ask { topics, note, .. } => ask(c, &vault, &org, &u, member, topics, note).await?,
        Action::Withdraw { id, .. } => {
            require(
                sqlx::query(
                    "DELETE FROM privacy_case WHERE org=$1 AND uid=$2 AND id=$3 AND closed=0",
                )
                .bind(&org)
                .bind(&u.uid)
                .bind(&id)
                .execute(&mut *c)
                .await?
                .rows_affected()
                    == 1,
            )?;
            audit(
                c,
                &u.uid,
                &org,
                &format!("Privacidad · solicitud retirada {id}"),
            )
            .await?;
            json!({"withdrawn":true})
        }
        Action::Read { id, .. } => {
            let r = find(c, &org, &id).await?;
            require(r.uid == u.uid)?;
            audit(
                c,
                &u.uid,
                &org,
                &format!("Privacidad · consulta propia {id}"),
            )
            .await?;
            json!({"record":r.receipt(&vault)?})
        }
        Action::Review { id, .. } => {
            let row = find(c, &org, &id).await?;
            review(c, &vault, row, &u).await?
        }
        Action::Resolve {
            id,
            ticket,
            applied,
            reply,
            days,
            confirmed,
            ..
        } => {
            ensure(
                confirmed && (1..=3650).contains(&days) && text_ok(&reply, 20),
                "Confirma la decisión, explica el resultado y revisa el plazo de conservación.",
            )?;
            let r = find(c, &org, &id).await?;
            ensure(
                r.closed == 0 && r.reviewed > 0 && ticket.len() <= 1024,
                STALE,
            )?;
            let raw = vault.open(&ticket).map_err(|_| invalid(STALE))?;
            let (purpose, key, expiry): (String, String, i64) =
                serde_json::from_slice(&raw).map_err(|_| invalid(STALE))?;
            let (allowed, current) = snapshot(c, &r, &u).await?;
            ensure(
                purpose == "case-review" && key == current && expiry > now(),
                STALE,
            )?;
            topics(applied.clone())?;
            require(applied.iter().all(|v| allowed.contains(v)))?;
            finish(c, &vault, r, &u, applied, &reply, days).await?
        }
    };
    tx.commit().await?;
    Ok(Json(out))
}
