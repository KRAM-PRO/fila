-- The sale stays immutable. Only the affected preparation zone changes.
ALTER TABLE kitchen ADD COLUMN prep_items TEXT NOT NULL DEFAULT '{}';
ALTER TABLE kitchen ADD COLUMN edit_no BIGINT NOT NULL DEFAULT 0 CHECK(edit_no>=0);
ALTER TABLE kitchen ADD COLUMN ack_no BIGINT NOT NULL DEFAULT 0 CHECK(ack_no>=0 AND ack_no<=edit_no);
ALTER TABLE kitchen ADD COLUMN edited BIGINT NOT NULL DEFAULT 0;

-- The private page, mobile menu and pickup screen use the same definition
-- of "ready". A served station cannot mask another one's pending change.
CREATE VIEW kitchen_progress AS
 SELECT t.org,t.yr,t.id,t.number,t.channel,t.operator,t.member,t.guest,t.instant,t.place,
 CASE WHEN t.voided<>0 THEN 'cancelled'
      WHEN EXISTS (SELECT 1 FROM kitchen k WHERE k.org=t.org AND k.yr=t.yr AND k.ticket=t.id
        AND (k.status IN ('queued','working') OR (k.status='ready' AND k.ack_no<k.edit_no))) THEN 'working'
      WHEN EXISTS (SELECT 1 FROM kitchen k WHERE k.org=t.org AND k.yr=t.yr AND k.ticket=t.id AND k.status='ready') THEN 'ready'
      ELSE 'served' END AS progress
 FROM sale_ticket t
 WHERE EXISTS (SELECT 1 FROM kitchen k WHERE k.org=t.org AND k.yr=t.yr AND k.ticket=t.id);

CREATE INDEX mobile_kitchen ON sale_ticket(org,yr,operator,channel,number);
