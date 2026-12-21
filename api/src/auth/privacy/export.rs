//! Personal history. Explicit columns only. A member number is scoped by org,
//! never inferred from roles, a household or who operated the cash register.
use super::*;

pub(super) async fn extend(
    c: &mut AnyConnection,
    vault: &Vault,
    org: &str,
    uid: &str,
    member: i64,
    out: &mut Value,
) -> Result<()> {
    out["format"] = json!("fila.personal.v2");
    out["exported_at"] = json!(now());
    // Each section has its own typed list. Keep the original movements,
    // profile and Web Push arrays intact for older readers.
    macro_rules! section {
        ($name:literal,$sql:literal,[$($arg:expr),+],{$($field:ident:$ty:ty),+}) => {{
            #[derive(Serialize,FromRow)]
            struct Row { $($field:$ty),+ }
            let rows = sqlx::query_as::<_, Row>($sql).bind(org)$(.bind($arg))+
                .fetch_all(&mut *c).await?;
            out[$name]=serde_json::to_value(rows).map_err(fail)?;
        }};
    }
    // Zero denotes a user with no member record. In particular it must never
    // grant access to all the tickets issued to guest wallets.
    section!("supervision",
        "SELECT yr,member,minimum,approved FROM minor_approval WHERE org=$1 AND (guardian=$2 OR uid=$2) ORDER BY yr,member",
        [uid],{yr:i64,member:i64,minimum:i64,approved:i64});
    section!("fees",
        "SELECT yr,due,paid,award,balance FROM demo_fee WHERE org=$1 AND household=$2 AND household>0 ORDER BY yr",
        [member],{yr:i64,due:i64,paid:i64,award:i64,balance:i64});
    section!("receipts",
        "SELECT yr,created,cents,method,status FROM receipt WHERE org=$1 AND member=$2 AND member>0 ORDER BY yr,created,ref",
        [member],{yr:i64,created:i64,cents:i64,method:String,status:String});
    section!("points",
        "SELECT yr,instant,kind,delta,cents,method FROM point_movement WHERE org=$1 AND member=$2 AND member>0 ORDER BY yr,instant,id",
        [member],{yr:i64,instant:i64,kind:String,delta:i64,cents:i64,method:String});
    section!("lots",
        "SELECT yr,origin,minted,remaining,expires FROM point_lot WHERE org=$1 AND member=$2 AND member>0 ORDER BY yr,expires,id",
        [member],{yr:i64,origin:String,minted:i64,remaining:i64,expires:i64});
    section!("transfers",
        "SELECT yr,created,points,CASE WHEN status='open' AND expires>0 AND expires<=$3 THEN 'expired' ELSE status END AS status,
         CASE WHEN sender=$2 THEN 'out' ELSE 'in' END AS direction,expires,decided
         FROM point_request WHERE org=$1 AND (sender=$2 OR recipient=$2) AND $2>0 ORDER BY yr,created,id",
        [member,now()],{yr:i64,created:i64,points:i64,status:String,direction:String,expires:i64,decided:i64});
    section!("transfer_aliases",
        "SELECT yr,label,changed FROM transfer_alias WHERE org=$1 AND uid=$2 AND member=$3 ORDER BY yr",
        [uid,member],{yr:i64,label:String,changed:i64});
    section!("guest_wallets",
        "SELECT yr,created,balance,age,verified,blocked FROM visitor WHERE org=$1 AND owner=$2 ORDER BY yr,created,id",
        [uid],{yr:i64,created:i64,balance:i64,age:String,verified:i64,blocked:i64});
    section!("guest_movements",
        "SELECT m.yr,m.instant,m.points,m.cents,m.method FROM visitor_move m JOIN visitor v
         ON v.org=m.org AND v.yr=m.yr AND v.id=m.guest WHERE m.org=$1 AND v.owner=$2 ORDER BY m.yr,m.instant,m.id",
        [uid],{yr:i64,instant:i64,points:i64,cents:i64,method:String});
    section!("tickets",
        "SELECT t.yr,t.number,t.instant,t.points,t.cents,t.method,t.voided FROM sale_ticket t
         WHERE t.org=$1 AND ((t.member=$2 AND t.member>0 AND t.guest='') OR
            EXISTS(SELECT 1 FROM visitor v WHERE v.org=t.org AND v.yr=t.yr AND v.id=t.guest AND v.owner=$3))
         ORDER BY t.yr,t.instant,t.number",
        [member,uid],{yr:i64,number:i64,instant:i64,points:i64,cents:i64,method:String,voided:i64});
    section!("topups",
        "SELECT t.yr,t.created,t.cents,t.points,t.bonus,t.channel,t.status,t.credited FROM topup_order t
         WHERE t.org=$1 AND (t.owner=$2 OR EXISTS(SELECT 1 FROM visitor v
            WHERE v.org=t.org AND v.yr=t.yr AND v.id=t.guest AND v.owner=$2))
         ORDER BY t.yr,t.created,t.order_code",
        [uid],{yr:i64,created:i64,cents:i64,points:i64,bonus:i64,channel:String,status:String,credited:i64});
    section!("expense_claims",
        "SELECT yr,id,submitted,label,cents,status,reviewed,decision,paid,withdrawn,reversed FROM expense_progress
         WHERE org=$1 AND actor=$2 ORDER BY yr,submitted,id",
        [uid],{yr:i64,id:String,submitted:i64,label:String,cents:i64,status:String,reviewed:i64,decision:String,paid:i64,withdrawn:i64,reversed:String});
    section!("expense_payments",
        "SELECT p.yr,p.claim,j.instant,p.cents,p.method FROM expense_payment p
         JOIN journal a ON a.org=p.org AND a.yr=p.yr AND a.id=p.claim
         JOIN journal j ON j.org=p.org AND j.yr=p.yr AND j.id=p.id
         WHERE p.org=$1 AND a.actor=$2 ORDER BY p.yr,j.instant,p.id",
        [uid],{yr:i64,claim:String,instant:i64,cents:i64,method:String});
    section!("bookings",
        "SELECT b.yr,m.title,m.begins,m.finishes,m.cancelled FROM booking b JOIN meeting m
            ON m.org=b.org AND m.yr=b.yr AND m.id=b.meeting
         WHERE b.org=$1 AND b.member_id=$2 AND b.member_id>0 ORDER BY b.yr,m.begins,m.id",
        [member],{yr:i64,title:String,begins:String,finishes:String,cancelled:i64});
    section!("entries",
        "SELECT e.yr,m.title,e.issued,e.cents,e.method,e.revoked FROM event_pass e JOIN meeting m
            ON m.org=e.org AND m.yr=e.yr AND m.id=e.meeting
         WHERE e.org=$1 AND e.owner=$2 ORDER BY e.yr,e.issued,e.id",
        [uid],{yr:i64,title:String,issued:i64,cents:i64,method:String,revoked:i64});
    let own_pass = if member > 0 {
        format!("M{member}")
    } else {
        "-".to_owned()
    };
    section!("accesses",
        "SELECT g.yr,m.title,g.instant,g.inside FROM gate_log g JOIN meeting m
            ON m.org=g.org AND m.yr=g.yr AND m.id=g.meeting
         WHERE g.org=$1 AND (g.subject=$2 OR EXISTS (SELECT 1 FROM visitor v WHERE
            v.org=g.org AND v.yr=g.yr AND v.owner=$3 AND g.subject='G'||v.id)
         OR EXISTS(SELECT 1 FROM event_pass e WHERE e.org=g.org AND e.yr=g.yr AND e.meeting=g.meeting
            AND e.owner=$3 AND g.subject='E'||e.id)) ORDER BY g.yr,g.instant",
        [own_pass,uid],{yr:i64,title:String,instant:i64,inside:i64});
    section!("shifts",
        "SELECT yr,duty_role,begins,ends,started,stopped,cancelled FROM duty
            WHERE org=$1 AND assignee=$2 ORDER BY yr,begins,id",
        [uid],{yr:i64,duty_role:String,begins:i64,ends:i64,started:i64,stopped:i64,cancelled:i64});
    section!("availability",
        "SELECT yr,begins,ends,available FROM availability WHERE org=$1 AND uid=$2 ORDER BY yr,begins,id",
        [uid],{yr:i64,begins:i64,ends:i64,available:i64});
    section!("reminder_preferences",
        "SELECT muted FROM reminder_preference WHERE org=$1 AND uid=$2",
        [uid],{muted:String});
    section!("reminders",
        "SELECT yr,kind,created FROM reminder_hit WHERE org=$1 AND uid=$2 ORDER BY created,kind",
        [uid],{yr:i64,kind:String,created:i64});
    section!("channel_choices",
        "SELECT instant,channels,changed_number FROM channel_choice WHERE org=$1 AND uid=$2 ORDER BY revision",
        [uid],{instant:i64,channels:String,changed_number:i64});
    section!("deliveries",
        "SELECT channel,status,instant,seen FROM delivery WHERE org=$1 AND uid=$2 ORDER BY instant,id",
        [uid],{channel:String,status:String,instant:i64,seen:i64});
    section!("apple_wallet",
        "SELECT yr,modified,opted FROM apple_pass WHERE org=$1 AND uid=$2 ORDER BY yr,modified",
        [uid],{yr:i64,modified:i64,opted:i64});
    section!("google_wallet",
        "SELECT changed FROM google_opt WHERE org=$1 AND uid=$2",
        [uid],{changed:i64});
    if let Some((channels, phone, changed)) = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT channels,phone,changed FROM contact_opt WHERE org=$1 AND uid=$2",
    )
    .bind(org)
    .bind(uid)
    .fetch_optional(&mut *c)
    .await?
    {
        let phone = if phone.is_empty() {
            String::new()
        } else {
            String::from_utf8(vault.open(&phone)?).map_err(fail)?
        };
        out["preferences"] = json!({"channels":channels,"phone":phone,"changed":changed});
    }
    Ok(())
}
