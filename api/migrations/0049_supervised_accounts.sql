-- The value 18 reserves all minor profiles for their household holder.
-- Existing organisations choose explicitly before enabling new minor links.
CREATE TABLE minor_policy (
  org TEXT PRIMARY KEY REFERENCES club(org),
  minimum BIGINT NOT NULL CHECK (minimum BETWEEN 1 AND 18)
);

-- Keep the active attestation, never the stated age or birth date.
CREATE TABLE minor_approval (
  org TEXT NOT NULL REFERENCES minor_policy(org), yr BIGINT NOT NULL, member BIGINT NOT NULL,
  uid TEXT NOT NULL, guardian TEXT NOT NULL, minimum BIGINT NOT NULL, approved BIGINT NOT NULL,
  PRIMARY KEY(org,member),
  CHECK (guardian<>uid AND minimum BETWEEN 1 AND 17),
  FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id),
  FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE,
  FOREIGN KEY(org,guardian) REFERENCES membership(org,uid) ON DELETE CASCADE
);

-- A linked account remains separate from the guardian and may belong to other clubs.
-- Use this same condition in authorisation, the club selector and the delivery queues.
CREATE VIEW minor_hold AS
SELECT m.org,m.uid,m.member_id
FROM membership m
JOIN demo_member d ON d.org=m.org AND d.id=m.member_id
JOIN club b ON b.org=m.org
JOIN minor_policy p ON p.org=m.org
WHERE d.minor=1 AND NOT EXISTS (
    SELECT 1 FROM minor_approval a
    JOIN roster r ON r.org=a.org AND r.yr=a.yr AND r.id=a.member AND r.enabled=1 AND r.minor=1
    JOIN roster h ON h.org=r.org AND h.yr=r.yr AND h.id=r.household AND h.id=h.household AND h.enabled=1 AND h.minor=0
    JOIN membership g ON g.org=h.org AND g.member_id=h.id AND g.uid=a.guardian
    WHERE a.org=m.org AND a.member=m.member_id AND a.uid=m.uid AND a.yr=b.active
      AND a.minimum=p.minimum AND m.roles='socio' AND m.grants=''
);
