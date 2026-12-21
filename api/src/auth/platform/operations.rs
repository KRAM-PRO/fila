//! Operational information that a local administrator may share with support.
//! Never select names, network addresses, identifiers or free-form messages.
use super::*;

#[derive(Serialize, FromRow)]
struct Totals {
    service: String,
    pending: i64,
    review: i64,
}

// Fixed categories and counts only. There is intentionally no combined
// "number of incidents": a single order may affect several work queues.
const QUEUES: &str = "
WITH scope AS (
    SELECT CAST($1 AS TEXT) AS org, CAST($2 AS BIGINT) AS yr, CAST($3 AS BIGINT) AS stamp
)
SELECT 'fees' AS service,
  COUNT(CASE WHEN p.status='open' THEN 1 END) AS pending,
  COUNT(CASE WHEN p.status='review' THEN 1 END) AS review
FROM payment_order p JOIN scope s ON s.org=p.org AND s.yr=p.yr
WHERE p.status IN ('open','review')
UNION ALL
SELECT 'topups',
  COUNT(CASE WHEN p.status='open' AND p.created>s.stamp-86400 THEN 1 END),
  COUNT(CASE WHEN p.status='review' OR (p.status='open' AND p.created<=s.stamp-86400) THEN 1 END)
FROM topup_order p JOIN scope s ON s.org=p.org AND s.yr=p.yr
WHERE p.status IN ('open','review')
UNION ALL
SELECT 'orders',
  COUNT(CASE WHEN p.status='open' AND p.expires>s.stamp THEN 1 END),
  COUNT(CASE WHEN p.status='review' OR (p.status='open' AND p.expires<=s.stamp) THEN 1 END)
FROM sale_order p JOIN scope s ON s.org=p.org AND s.yr=p.yr
WHERE p.status IN ('open','review')
UNION ALL
SELECT 'bank',
  COUNT(CASE WHEN i.checked=0 AND i.changed>s.stamp-300 AND i.issue='' THEN 1 END),
  COUNT(CASE WHEN i.issue<>'' OR (i.checked<=s.stamp-300 AND i.changed<=s.stamp-300) THEN 1 END)
FROM bank_inbox i JOIN scope s ON s.org=i.org AND s.yr=i.yr WHERE i.mode<>'off'
UNION ALL
SELECT 'statements',CAST(0 AS BIGINT),COUNT(*)
FROM bank_delivery d JOIN scope s ON s.org=d.org AND s.yr=d.yr
WHERE d.issue<>'' AND d.received>s.stamp-86400
UNION ALL
SELECT 'offline',
  (SELECT COUNT(*) FROM offline_hold h JOIN scope s ON s.org=h.org AND s.yr=h.yr WHERE h.settled=0),
  (SELECT COUNT(*) FROM offline_review r JOIN scope s ON s.org=r.org AND s.yr=r.yr WHERE r.state='pending')
UNION ALL
SELECT 'printing',
  COUNT(CASE WHEN (j.state='pending' AND j.created>s.stamp-$4) OR
    (j.state='taken' AND j.changed>s.stamp-60) THEN 1 END),
  COUNT(CASE WHEN j.state='failed' OR (j.state='pending' AND j.created<=s.stamp-$4)
    OR (j.state='taken' AND j.changed<=s.stamp-60) THEN 1 END)
FROM print_job j JOIN scope s ON s.org=j.org AND s.yr=j.yr WHERE j.created>s.stamp-86400
UNION ALL
SELECT 'messages',
  COUNT(CASE WHEN d.status IN ('queued','sending') THEN 1 END),
  COUNT(CASE WHEN d.status='review' THEN 1 END)
FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org
JOIN scope s ON s.org=v.org AND s.yr=v.yr
WHERE v.cancelled=0 AND d.status IN ('queued','sending','review')
UNION ALL
SELECT 'push',
  COUNT(CASE WHEN j.status IN ('queued','sending') AND j.deadline>s.stamp THEN 1 END),
  COUNT(CASE WHEN (j.status IN ('expired','failed') AND j.changed>s.stamp-86400)
    OR (j.status IN ('queued','sending') AND j.deadline<=s.stamp) THEN 1 END)
FROM push_job j JOIN delivery d ON d.id=j.delivery_id
JOIN campaign v ON v.id=d.campaign AND v.org=d.org
JOIN scope s ON s.org=v.org AND s.yr=v.yr WHERE v.cancelled=0
UNION ALL
SELECT 'apple',
  COUNT(CASE WHEN r.state IN ('queued','sending') THEN 1 END),
  COUNT(CASE WHEN r.state='review' THEN 1 END)
FROM apple_registration r JOIN apple_pass a ON a.serial=r.serial
JOIN scope s ON s.org=a.org AND s.yr=a.yr
UNION ALL
SELECT 'google',
  COUNT(CASE WHEN g.state IN ('queued','sending') THEN 1 END),
  COUNT(CASE WHEN g.state='review' THEN 1 END)
FROM google_pass g JOIN scope s ON s.org=g.org AND s.yr=g.yr
UNION ALL
SELECT 'sessions',COUNT(*),CAST(0 AS BIGINT)
FROM local_sync l JOIN scope s ON s.org=l.org JOIN org_policy p ON p.org=l.org
JOIN access_session a ON a.sid=l.sid JOIN membership m ON m.uid=a.uid AND m.org=l.org
WHERE p.paused=0 AND l.data_rev<p.data_rev AND a.locked=0
AND a.seen>s.stamp-1800 AND a.created>s.stamp-43200
";

pub(super) async fn snapshot(c: &mut AnyConnection, org: &str, yr: i64) -> Result<Value> {
    let at = now();
    let rows = sqlx::query_as::<_, Totals>(QUEUES)
        .bind(org)
        .bind(yr)
        .bind(at)
        .bind(devices::TTL)
        .fetch_all(&mut *c)
        .await?;
    let grants:Option<(String,i64,i64,i64,i64,i64)>=sqlx::query_as(
        "SELECT CASE t.adapter WHEN 'redsys-live' THEN 'redsys' WHEN 'stripe-live' THEN 'stripe' ELSE 'sandbox' END,
         COALESCE(s.mobile,0),COALESCE(s.bar,0),COALESCE(s.physical,0),COALESCE(u.members,0),COALESCE(u.guests,0)
         FROM payment_terminal t LEFT JOIN sale_access s ON s.org=t.org AND s.terminal=t.id AND s.yr=$2
         LEFT JOIN topup_access u ON u.org=t.org AND u.terminal=t.id AND u.yr=$2 WHERE t.org=$1 AND t.enabled=1")
        .bind(org).bind(yr).fetch_optional(&mut *c).await?;
    let merchant = grants.map(|(provider, mobile, bar, reader, members, guests)| {
        json!({
            "provider":provider,"mobile":mobile==1,"bar":bar==1,"reader":reader==1,
            "members":members==1,"guests":guests==1
        })
    });
    Ok(json!({"at":at,"year":yr,"rows":rows,"merchant":merchant}))
}
