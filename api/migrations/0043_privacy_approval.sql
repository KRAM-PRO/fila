-- Existing forms keep their original, named acceptance policy.
ALTER TABLE privacy_field ADD COLUMN declaration TEXT NOT NULL DEFAULT '';
ALTER TABLE privacy_field ADD COLUMN require_key BIGINT NOT NULL DEFAULT 0
    CHECK (require_key IN (0,1) AND (require_key=0 OR kind IN ('guardian','consent')));

-- Only one outstanding challenge per session and declaration. The state and
-- the commitment to the exact response are kept exclusively on the server.
CREATE TABLE privacy_approval (
    org TEXT NOT NULL,
    uid TEXT NOT NULL,
    sid TEXT NOT NULL REFERENCES access_session(sid) ON DELETE CASCADE,
    field_id TEXT NOT NULL,
    ticket_hash TEXT UNIQUE NOT NULL,
    sealed TEXT NOT NULL,
    expires BIGINT NOT NULL,
    PRIMARY KEY (org, uid, sid, field_id),
    FOREIGN KEY (org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE,
    FOREIGN KEY (org,field_id) REFERENCES privacy_field(org,id) ON DELETE CASCADE
);
CREATE INDEX privacy_approval_expiry ON privacy_approval(expires);
