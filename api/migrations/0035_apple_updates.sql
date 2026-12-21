-- Opaque change tags are ordered across all cábilas sharing an Apple issuer.
CREATE TABLE apple_clock (singleton BIGINT PRIMARY KEY, rev BIGINT NOT NULL);
INSERT INTO apple_clock VALUES (1,0);

CREATE TABLE apple_pass (
    serial TEXT PRIMARY KEY, org TEXT NOT NULL, uid TEXT NOT NULL, yr BIGINT NOT NULL,
    member BIGINT NOT NULL, pass_type TEXT NOT NULL, qr TEXT NOT NULL,
    secret TEXT NOT NULL, auth_hash TEXT NOT NULL,
    fingerprint TEXT NOT NULL DEFAULT '', modified BIGINT NOT NULL DEFAULT 0,
    collision BIGINT NOT NULL DEFAULT 0, scan_due BIGINT NOT NULL DEFAULT 0,
    opted BIGINT NOT NULL DEFAULT 0, notice TEXT NOT NULL DEFAULT '',
    UNIQUE(org,uid,yr,member,pass_type,qr),
    FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE INDEX apple_scan ON apple_pass(pass_type,scan_due);

-- One outstanding update per device and pass. A newer change supersedes
-- any older pending push. Neither the device ID nor its token is plaintext.
CREATE TABLE apple_registration (
    serial TEXT NOT NULL REFERENCES apple_pass(serial) ON DELETE CASCADE,
    device TEXT NOT NULL, push_key TEXT NOT NULL, push_hash TEXT NOT NULL,
    id TEXT NOT NULL UNIQUE, rev BIGINT NOT NULL,
    job TEXT NOT NULL DEFAULT '', state TEXT NOT NULL DEFAULT 'idle',
    attempts BIGINT NOT NULL DEFAULT 0, retry BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY(serial,device)
);
CREATE INDEX apple_changes ON apple_registration(device,rev);
CREATE INDEX apple_jobs ON apple_registration(state,retry);
ALTER TABLE campaign ADD COLUMN apple_type TEXT NOT NULL DEFAULT '';
