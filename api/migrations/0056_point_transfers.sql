-- Historical requests had no deadline, decision time or recorded account.
ALTER TABLE point_request ADD COLUMN expires BIGINT NOT NULL DEFAULT 0;
ALTER TABLE point_request ADD COLUMN decided BIGINT NOT NULL DEFAULT 0;
ALTER TABLE point_request ADD COLUMN proposed_by TEXT NOT NULL DEFAULT '';
ALTER TABLE point_request ADD COLUMN decided_by TEXT NOT NULL DEFAULT '';
ALTER TABLE point_request ADD COLUMN funding TEXT NOT NULL DEFAULT '';
ALTER TABLE point_request ADD COLUMN breakdown TEXT NOT NULL DEFAULT '[]';
CREATE INDEX transfer_queue ON point_request(org,yr,initiator,status,expires);
CREATE INDEX transfer_receipts ON point_movement(org,yr,operation,member);

-- A voluntary, seasonal alias. Changing the member linked to the account
-- must not transfer its visibility to another person.
CREATE TABLE transfer_alias (
  org TEXT NOT NULL,yr BIGINT NOT NULL,member BIGINT NOT NULL,uid TEXT NOT NULL,
  label TEXT NOT NULL,search_key TEXT NOT NULL,changed BIGINT NOT NULL,
  PRIMARY KEY(org,yr,member), UNIQUE(org,yr,search_key),
  FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id),
  FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
