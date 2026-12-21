ALTER TABLE campaign ADD COLUMN meeting TEXT NOT NULL DEFAULT '';
CREATE INDEX event_claimant ON event_pass(org,yr,meeting,owner,revoked);
CREATE INDEX meeting_team ON duty(org,yr,meeting,assignee,cancelled);

-- An account can have a booking and several tickets. Consumers use EXISTS,
-- so neither this union nor repeated shifts duplicate a campaign delivery.
CREATE VIEW event_audience AS
 SELECT b.org,b.yr,b.meeting,m.uid,'booking' AS segment
 FROM booking b JOIN membership m ON m.org=b.org AND m.member_id=b.member_id
 UNION ALL
 SELECT e.org,e.yr,e.meeting,e.owner,'ticket'
 FROM event_pass e WHERE e.owner<>'' AND e.revoked=0 AND NOT EXISTS
  (SELECT 1 FROM entry_order x WHERE x.pass_id=e.id AND x.refund_held<>0)
 UNION ALL
 SELECT d.org,d.yr,d.meeting,d.assignee,'staff'
 FROM duty d WHERE d.meeting<>'' AND d.assignee<>'' AND d.cancelled=0;
CREATE VIEW message_event_scope AS
 SELECT a.org,a.yr,a.meeting,a.uid,a.segment FROM event_audience a
 JOIN meeting m ON m.org=a.org AND m.yr=a.yr AND m.id=a.meeting AND m.cancelled=0
 UNION ALL
 SELECT a.org,a.yr,a.meeting,a.uid,'participants' FROM event_audience a
 JOIN meeting m ON m.org=a.org AND m.yr=a.yr AND m.id=a.meeting AND m.cancelled=0
 WHERE a.segment IN ('booking','ticket');

-- An in-flight request may still succeed, but it must not be sent again
-- after a person withdraws the channel or replaces the telephone number.
ALTER TABLE delivery ADD COLUMN stop_retry BIGINT NOT NULL DEFAULT 0 CHECK(stop_retry IN (0,1));

-- The relay, direct channels and web push all recheck the selected event.
CREATE VIEW message_current AS
 SELECT d.id FROM delivery d JOIN campaign v ON v.id=d.campaign AND v.org=d.org
 WHERE d.stop_retry=0 AND v.cancelled=0 AND NOT EXISTS (SELECT 1 FROM minor_hold h WHERE h.org=d.org AND h.uid=d.uid)
 AND (v.meeting='' OR EXISTS
    (SELECT 1 FROM message_event_scope e WHERE e.org=d.org AND e.yr=v.yr AND e.meeting=v.meeting
       AND e.uid=d.uid AND e.segment=v.segment));

-- Aggregate snapshot at the start of distribution. Watches are evaluated
-- again later. Historical campaigns have no reconstructed estimate.
CREATE TABLE campaign_reach (
 campaign TEXT PRIMARY KEY REFERENCES campaign(id) ON DELETE CASCADE,
 measured BIGINT NOT NULL, summary TEXT NOT NULL
);

CREATE TABLE channel_choice (
 org TEXT NOT NULL, uid TEXT NOT NULL, revision BIGINT NOT NULL,
 instant BIGINT NOT NULL, channels TEXT NOT NULL, changed_number BIGINT NOT NULL,
 PRIMARY KEY(org,uid,revision),
 FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
