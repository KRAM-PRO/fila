-- Explicit per-season opt-in. The server provisions the private directory,
-- the treasurer chooses how to handle documents in a single account.
CREATE TABLE bank_inbox (
    org TEXT NOT NULL, yr BIGINT NOT NULL, account TEXT NOT NULL,
    channel TEXT NOT NULL UNIQUE,
    mode TEXT NOT NULL CHECK(mode IN ('off','read','credits')),
    actor TEXT NOT NULL, changed BIGINT NOT NULL, checked BIGINT NOT NULL DEFAULT 0,
    issue TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (org,yr,account),
    FOREIGN KEY (org,yr) REFERENCES demo_season(org,yr),
    FOREIGN KEY (org,account) REFERENCES bank_account(org,id)
);

CREATE TABLE bank_delivery (
    org TEXT NOT NULL, yr BIGINT NOT NULL, account TEXT NOT NULL,
    stamp TEXT NOT NULL, checksum TEXT NOT NULL, received BIGINT NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('read','credits')),
    added BIGINT NOT NULL, duplicates BIGINT NOT NULL, matched BIGINT NOT NULL,
    issue TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (org,yr,account,stamp),
    FOREIGN KEY (org,yr,account) REFERENCES bank_inbox(org,yr,account)
);
CREATE INDEX bank_delivery_recent ON bank_delivery(org,yr,account,received);
CREATE INDEX bank_delivery_checksum ON bank_delivery(org,yr,account,checksum);
