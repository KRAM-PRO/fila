CREATE TABLE privacy_field (
 org TEXT NOT NULL REFERENCES demo_org(org), id TEXT NOT NULL, label TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN ('text','document','guardian','consent')),
 audience TEXT NOT NULL CHECK(audience IN ('self','admin')),
 days BIGINT NOT NULL CHECK(days BETWEEN 1 AND 3650), enabled BIGINT NOT NULL DEFAULT 1,
 PRIMARY KEY(org,id)
);
CREATE TABLE privacy_record (
 org TEXT NOT NULL, uid TEXT NOT NULL, field_id TEXT NOT NULL, subject BIGINT NOT NULL,
 id TEXT NOT NULL UNIQUE, sealed TEXT NOT NULL, created BIGINT NOT NULL, expires BIGINT NOT NULL,
 PRIMARY KEY(org,uid,field_id,subject),
 FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE,
 FOREIGN KEY(org,field_id) REFERENCES privacy_field(org,id)
);
CREATE INDEX privacy_expiry ON privacy_record(expires);
CREATE TABLE privacy_request (
 org TEXT NOT NULL, uid TEXT NOT NULL, id TEXT NOT NULL UNIQUE, created BIGINT NOT NULL,
 PRIMARY KEY(org,uid), FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
