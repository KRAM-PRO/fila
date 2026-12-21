-- A request is never an operative mandate. Only explicit review creates
-- a mandate row. Closed, unapproved requests retain no document contents.
CREATE TABLE mandate_request (
    org TEXT NOT NULL, reference TEXT NOT NULL, yr BIGINT NOT NULL,
    household BIGINT NOT NULL, owner_uid TEXT NOT NULL, account TEXT NOT NULL,
    creator TEXT NOT NULL, created BIGINT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('requested','submitted','active','closed')),
    original TEXT NOT NULL, original_hash TEXT NOT NULL,
    delivered BIGINT NOT NULL DEFAULT 0, document TEXT NOT NULL DEFAULT '',
    document_hash TEXT NOT NULL DEFAULT '', details TEXT NOT NULL DEFAULT '',
    ending TEXT NOT NULL DEFAULT '', signed TEXT NOT NULL DEFAULT '',
    reviewer TEXT NOT NULL DEFAULT '', reviewed BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY(org,reference),
    FOREIGN KEY(org,yr,household) REFERENCES demo_fee(org,yr,household),
    FOREIGN KEY(org,account) REFERENCES bank_account(org,id)
);
CREATE UNIQUE INDEX mandate_open ON mandate_request(org,household)
    WHERE status IN ('requested','submitted');
CREATE INDEX mandate_recipient ON mandate_request(org,owner_uid,household);

CREATE TABLE mandate_challenge (
    org TEXT NOT NULL, reference TEXT NOT NULL,
    uid TEXT NOT NULL, sid TEXT NOT NULL REFERENCES access_session(sid) ON DELETE CASCADE,
    ticket_hash TEXT UNIQUE NOT NULL, sealed TEXT NOT NULL, expires BIGINT NOT NULL,
    PRIMARY KEY(org,reference,uid,sid),
    FOREIGN KEY(org,reference) REFERENCES mandate_request(org,reference) ON DELETE CASCADE,
    FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE INDEX mandate_expiry ON mandate_challenge(expires);
