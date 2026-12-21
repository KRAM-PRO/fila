//! Transfer proposals never reserve a balance. Only acceptance can move points.
use super::*;

pub(super) fn hours() -> i64 {
    48
}
const STALE: &str = "Han cambiado las condiciones. Revisa la transferencia de nuevo.";
const CHANGED: &str = "Los puntos de la propuesta han cambiado. Cancélala y prepara otra.";
const DENIED: &str = "Este carnet no admite transferencias en este momento.";

#[derive(Serialize, Deserialize)]
pub(super) struct Part {
    origin: String,
    points: i64,
    expires: i64,
    meeting: String,
}
fn breakdown(lots: &[Lot]) -> Vec<Part> {
    lots.iter()
        .map(|l| Part {
            origin: l.origin.clone(),
            points: l.remaining,
            expires: l.expires,
            meeting: l.meeting.clone(),
        })
        .collect()
}

pub(super) struct Review {
    pub summary: Value,
    parts: Vec<Lot>,
    lot_deadline: i64,
    funding: String,
    pin: String,
}
impl Review {
    async fn approve(&self, expected: Option<String>, pin: &str) -> Result<()> {
        if let Some(v) = expected {
            ensure(self.summary["expected"] == v, STALE)?;
        }
        if !self.pin.is_empty() {
            ensure(
                pin.len() == 6 && pin.bytes().all(|v| v.is_ascii_digit()),
                "El carnet requiere PIN.",
            )?;
            verify(pin.to_owned(), self.pin.clone())
                .await
                .map_err(|_| invalid("PIN del carnet incorrecto."))?;
        }
        Ok(())
    }
}

fn fold(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' => 'a',
            'è' | 'é' => 'e',
            'í' | 'ï' => 'i',
            'ò' | 'ó' => 'o',
            'ú' | 'ü' => 'u',
            v => v,
        })
        .collect()
}
fn directory_text(value: &str, max: usize) -> Result<String> {
    let s = value.trim();
    ensure(
        (3..=max).contains(&s.chars().count())
            && s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.'))
            && s.chars().any(|c| c.is_alphabetic()),
        "Escribe un alias de 3 a 32 caracteres con letras, números, espacios, punto o guion.",
    )?;
    Ok(fold(s))
}

impl Book<'_> {
    pub(super) async fn alias(
        &mut self,
        r: &team::Rights,
        u: &User,
        member: i64,
        label: &str,
    ) -> Result<()> {
        require(r.wallet && r.member == member && member > 0 && u.preview_role.is_empty())?;
        let label = label.trim();
        sqlx::query("DELETE FROM transfer_alias WHERE org=$1 AND yr=$2 AND (member=$3 OR uid=$4)")
            .bind(self.o)
            .bind(self.y)
            .bind(member)
            .bind(&u.uid)
            .execute(&mut *self.c)
            .await?;
        if label.is_empty() {
            return Ok(());
        }
        let m = person(self.c, self.o, self.y, member).await?;
        require(self.p.transfer == "club" && m.minor == 0)?;
        let key = directory_text(label, 32)?;
        let n=sqlx::query("INSERT INTO transfer_alias(org,yr,member,uid,label,search_key,changed) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING")
            .bind(self.o).bind(self.y).bind(member).bind(&u.uid).bind(label).bind(key).bind(now()).execute(&mut *self.c).await?.rows_affected();
        ensure(n == 1, "Elige otro alias. Este ya está en uso.")
    }

    pub(super) async fn find_transfer(
        &mut self,
        r: &team::Rights,
        member: i64,
        query: &str,
    ) -> Result<Value> {
        let m = person(self.c, self.o, self.y, member).await?;
        require(can_pay(r, &m) && self.p.transfer == "club" && m.minor == 0)?;
        let key = directory_text(query, 32)?;
        let rows:Vec<(i64,String)>=sqlx::query_as("SELECT a.member,a.label FROM transfer_alias a JOIN membership m ON m.org=a.org AND m.uid=a.uid AND m.member_id=a.member
          JOIN roster t ON t.org=a.org AND t.yr=a.yr AND t.id=a.member AND t.enabled=1 AND t.minor=0
          WHERE a.org=$1 AND a.yr=$2 AND a.member<>$3 AND a.search_key LIKE $4
            AND NOT EXISTS (SELECT 1 FROM credential k WHERE k.org=a.org AND k.member=a.member AND k.blocked<>0)
          ORDER BY a.search_key LIMIT 8")
            .bind(self.o).bind(self.y).bind(member).bind(format!("{key}%")).fetch_all(&mut *self.c).await?;
        Ok(json!({"matches":rows}))
    }

    async fn label(&mut self, m: &Member, viewer: &Member) -> Result<String> {
        if m.household == viewer.household {
            return Ok(m.fullname.clone());
        }
        if self.p.transfer != "club" || m.minor != 0 || viewer.minor != 0 {
            return Ok(String::new());
        }
        Ok(sqlx::query_scalar("SELECT a.label FROM transfer_alias a JOIN membership m ON m.org=a.org AND m.uid=a.uid AND m.member_id=a.member
            WHERE a.org=$1 AND a.yr=$2 AND a.member=$3")
            .bind(self.o).bind(self.y).bind(m.id).fetch_optional(&mut *self.c).await?.unwrap_or_default())
    }

    pub(super) async fn offer(
        &mut self,
        r: &team::Rights,
        u: &User,
        member: i64,
        target: &str,
        points: i64,
        request: bool,
    ) -> Result<RequestRow> {
        let me = person(self.c, self.o, self.y, member).await?;
        require(can_pay(r, &me))?;
        ensure(
            !target.trim().is_empty() && target.len() <= 256,
            "Comprueba destinatario y límite de envío.",
        )?;
        let other = if let Ok(i) = target.trim().trim_start_matches('#').parse::<i64>() {
            person(self.c, self.o, self.y, i).await?
        } else {
            resolve(self.c, self.o, self.y, target.trim()).await?
        };
        let (sender, recipient) = if request {
            (other.id, member)
        } else {
            (member, other.id)
        };
        let stamp = now();
        let hours = self.p.request_hours;
        Ok(RequestRow {
            id: String::new(),
            sender,
            recipient,
            points,
            initiator: member,
            created: stamp,
            status: "open".into(),
            expires: if hours > 0 { stamp + 3600 * hours } else { 0 },
            decided: 0,
            proposed_by: u.uid.clone(),
            funding: String::new(),
            breakdown: "[]".into(),
            parts: vec![],
            can_answer: false,
        })
    }

    pub(super) async fn pending(
        &mut self,
        r: &team::Rights,
        u: &User,
        member: i64,
        key: &str,
        accept: bool,
    ) -> Result<RequestRow> {
        let a: RequestRow = sqlx::query_as(
            "SELECT * FROM point_request WHERE org=$1 AND yr=$2 AND id=$3 AND status='open'",
        )
        .bind(self.o)
        .bind(self.y)
        .bind(key)
        .fetch_optional(&mut *self.c)
        .await?
        .ok_or(invalid("Solicitud ya procesada."))?;
        let me = person(self.c, self.o, self.y, member).await?;
        require(can_pay(r, &me) && [a.sender, a.recipient].contains(&member))?;
        ensure(valid(a.expires), "Esta solicitud de puntos ha caducado.")?;
        if accept {
            require(a.initiator != member && a.proposed_by != u.uid)?;
        }
        Ok(a)
    }

    pub(super) async fn review(
        &mut self,
        a: &RequestRow,
        member: i64,
        committing: bool,
    ) -> Result<Review> {
        let from = person(self.c, self.o, self.y, a.sender).await?;
        let to = person(self.c, self.o, self.y, a.recipient).await?;
        check_transfer(&self.p, &from, &to, a.points)?;
        let blocked:i64=sqlx::query_scalar("SELECT COUNT(*) FROM roster r WHERE r.org=$1 AND r.yr=$2 AND r.id IN ($3,$4)
            AND (EXISTS (SELECT 1 FROM credential k WHERE k.org=r.org AND k.member=r.id AND k.blocked<>0)
             OR EXISTS (SELECT 1 FROM minor_hold h WHERE h.org=r.org AND h.member_id=r.id))")
            .bind(self.o).bind(self.y).bind(a.sender).bind(a.recipient).fetch_one(&mut *self.c).await?;
        ensure(blocked == 0, DENIED)?;
        let new = a.id.is_empty();
        let paying = a.sender == member;
        let mut parts = vec![];
        let mut funding = String::new();
        let mut pin = String::new();
        // Requesting points must not reveal the other person's funds or PIN.
        if paying || (committing && !new) {
            let hash: String =
                sqlx::query_scalar("SELECT pin FROM credential WHERE org=$1 AND member=$2")
                    .bind(self.o)
                    .bind(a.sender)
                    .fetch_optional(&mut *self.c)
                    .await?
                    .unwrap_or_default();
            if paying {
                pin = hash.clone();
            }
            if self.p.incoming > 0 && !new && committing {
                let received: i64 = sqlx::query_scalar(
                    "SELECT CAST(COALESCE(SUM(delta),0) AS BIGINT) FROM point_movement
                    WHERE org=$1 AND yr=$2 AND member=$3 AND other>0 AND delta>0 AND instant>=$4",
                )
                .bind(self.o)
                .bind(self.y)
                .bind(a.recipient)
                .bind(now() / 86400 * 86400)
                .fetch_one(&mut *self.c)
                .await?;
                ensure(
                    received + a.points <= self.p.incoming,
                    "Se supera el límite diario de recepción.",
                )?;
            }
            parts = self
                .plan(
                    &from,
                    &Debit {
                        target: a.recipient,
                        points: a.points,
                        ..Default::default()
                    },
                )
                .await?;
            funding = digest(&encode(&(
                self.o,
                self.y,
                from.id,
                from.household,
                to.id,
                to.household,
                &from.pass,
                &to.pass,
                &hash,
                &parts,
            ))?);
            if !new && !paying {
                // Older proposals do not bind lots or a PIN. Never spend
                // PIN-protected points from an unsigned legacy proposal.
                ensure(
                    if a.funding.is_empty() {
                        hash.is_empty()
                    } else {
                        a.funding == funding
                    },
                    CHANGED,
                )?;
            }
        }
        let viewer = if paying { &from } else { &to };
        let other = self.label(if paying { &to } else { &from }, viewer).await?;
        let shown = if paying {
            breakdown(&parts)
        } else {
            decode(&a.breakdown)?
        };
        // Only a new gift is tied to specific points before acceptance.
        // Derive its cutoff here so that clock drift on the phone cannot
        // change the deadline displayed by the review dialog.
        let lot_deadline = if new && paying {
            parts
                .iter()
                .map(|l| l.expires)
                .filter(|t| *t > 0 && (a.expires == 0 || *t <= a.expires))
                .min()
                .unwrap_or_default()
        } else {
            0
        };
        let mut summary = json!({"sender":a.sender,"recipient":a.recipient,"points":a.points,
            "other":other,"parts":shown,"pin":!pin.is_empty(),"hours":self.p.request_hours, "lot_deadline":lot_deadline,
            "limit":self.p.limit,"incoming":self.p.incoming,"per_transfer":self.p.per_transfer});
        summary["expected"] = json!(digest(&encode(&(
            &a.id,
            a.initiator,
            member,
            &summary,
            if paying { &funding } else { &a.funding }
        ))?));
        Ok(Review {
            summary,
            parts,
            lot_deadline,
            funding,
            pin,
        })
    }

    pub(super) async fn propose(
        &mut self,
        mut a: RequestRow,
        member: i64,
        pin: &str,
        expected: Option<String>,
    ) -> Result<()> {
        let open:i64=sqlx::query_scalar("SELECT COUNT(*) FROM point_request WHERE org=$1 AND yr=$2 AND initiator=$3 AND status='open' AND (expires=0 OR expires>$4)")
            .bind(self.o).bind(self.y).bind(member).bind(now()).fetch_one(&mut *self.c).await?;
        ensure(open < 30, "Resuelve primero las solicitudes pendientes.")?;
        let review = self.review(&a, member, true).await?;
        review.approve(expected, pin).await?;
        if review.lot_deadline > 0 {
            a.expires = review.lot_deadline;
        }
        ensure(valid(a.expires), "Esta solicitud de puntos ha caducado.")?;
        sqlx::query("INSERT INTO point_request(id,org,yr,sender,recipient,points,status,initiator,created,expires,proposed_by,funding,breakdown)
            VALUES($1,$2,$3,$4,$5,$6,'open',$7,$8,$9,$10,$11,$12)")
            .bind(id()).bind(self.o).bind(self.y).bind(a.sender).bind(a.recipient).bind(a.points)
            .bind(member).bind(a.created).bind(a.expires).bind(a.proposed_by).bind(review.funding)
            .bind(encode(&breakdown(&review.parts))?).execute(&mut *self.c).await?;
        Ok(())
    }

    pub(super) async fn answer(
        &mut self,
        a: RequestRow,
        u: &User,
        member: i64,
        accept: bool,
        pin: &str,
        expected: Option<String>,
    ) -> Result<()> {
        let mut detail = a.breakdown.clone();
        let state = if accept {
            let review = self.review(&a, member, true).await?;
            review.approve(expected, pin).await?;
            let sender = person(self.c, self.o, self.y, a.sender).await?;
            detail = encode(&breakdown(&review.parts))?;
            self.commit_parts(
                &sender,
                Debit {
                    operation: &a.id,
                    points: a.points,
                    target: a.recipient,
                    ..Default::default()
                },
                review.parts,
            )
            .await?;
            "accepted"
        } else if a.initiator == member {
            "cancelled"
        } else {
            "declined"
        };
        let n = sqlx::query(
            "UPDATE point_request SET status=$2,decided=$3,decided_by=$4,breakdown=$5,funding=''
          WHERE id=$1 AND status='open' AND (expires=0 OR expires>$3)",
        )
        .bind(a.id)
        .bind(state)
        .bind(now())
        .bind(&u.uid)
        .bind(detail)
        .execute(&mut *self.c)
        .await?
        .rows_affected();
        ensure(n == 1, "Esta solicitud de puntos ha caducado.")
    }
}

pub(super) async fn overview(
    c: &mut AnyConnection,
    o: &str,
    y: i64,
    r: &team::Rights,
    u: &User,
    requests: &mut [RequestRow],
    balances: &mut BTreeMap<i64, Value>,
    rules: &Rules,
    members: &[Member],
) -> Result<String> {
    if !r.wallet {
        return Ok(String::new());
    }
    let stamp = now();
    for a in requests {
        if a.status == "open" && a.expires > 0 && a.expires <= stamp {
            a.status = "expired".into();
        }
        a.can_answer = a.status == "open" && a.proposed_by != u.uid;
        a.parts = decode(&a.breakdown)?;
    }
    let today:Vec<(i64,i64,i64,i64)>=sqlx::query_as("SELECT member,
      CAST(SUM(CASE WHEN other>0 AND delta<0 THEN -delta ELSE 0 END) AS BIGINT),
      CAST(SUM(CASE WHEN other>0 AND delta>0 THEN delta ELSE 0 END) AS BIGINT),
      CAST(SUM(CASE WHEN delta<0 THEN -delta ELSE 0 END) AS BIGINT)
      FROM point_movement WHERE org=$1 AND yr=$2 AND instant>=$3 AND kind NOT IN ('Reserva','Reserva anulada') GROUP BY member")
        .bind(o).bind(y).bind(stamp/86400*86400).fetch_all(&mut *c).await?;
    let totals: BTreeMap<_, _> = today
        .into_iter()
        .map(|(m, s, i, out)| (m, (s, i, out)))
        .collect();
    for (&member, b) in balances.iter_mut() {
        if !(r.admin || r.member == member) {
            continue;
        }
        let (sent, received, used) = totals.get(&member).copied().unwrap_or_default();
        let daily = b["profile"]["daily"].as_i64().unwrap_or_default();
        let left = (rules.limit - sent).max(0);
        let mut max = if daily > 0 {
            left.min((daily - used).max(0))
        } else {
            left
        };
        if rules.per_transfer > 0 {
            max = max.min(rules.per_transfer);
        }
        if rules.incoming > 0 {
            max = max.min(rules.incoming);
        }
        let mut available = if rules.origins.iter().any(|k| k == "fee") {
            b["fee"].as_i64().unwrap_or_default()
        } else {
            0
        };
        if let Some(lots) = b["lots"].as_array() {
            for lot in lots {
                if rules.origins.iter().any(|k| lot["origin"] == *k)
                    && valid(lot["expires"].as_i64().unwrap_or_default())
                {
                    available += lot["remaining"].as_i64().unwrap_or_default();
                }
            }
        }
        if b["locked"] == true
            || b["blocked"] == true
            || rules.transfer == "off"
            || members
                .iter()
                .any(|m| m.id == member && (m.enabled == 0 || (!rules.minors && m.minor != 0)))
        {
            max = 0;
        }
        b["transfer"] = json!({"sent":sent,"received":received,"available":max.min(available)});
    }
    Ok(sqlx::query_scalar(
        "SELECT label FROM transfer_alias WHERE org=$1 AND yr=$2 AND member=$3 AND uid=$4",
    )
    .bind(o)
    .bind(y)
    .bind(r.member)
    .bind(&u.uid)
    .fetch_optional(c)
    .await?
    .unwrap_or_default())
}
