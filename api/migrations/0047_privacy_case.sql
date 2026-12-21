-- A reply remains available to the account that opened the case, even after
-- leaving the club. The case itself never grants membership or access to data.
CREATE TABLE privacy_case (
    id TEXT PRIMARY KEY, org TEXT NOT NULL REFERENCES demo_org(org),
    uid TEXT NOT NULL REFERENCES account(uid) ON DELETE CASCADE,
    member BIGINT NOT NULL DEFAULT 0, detached BIGINT NOT NULL DEFAULT 0 CHECK(detached IN (0,1)),
    topics TEXT NOT NULL, created BIGINT NOT NULL, reviewed BIGINT NOT NULL DEFAULT 0,
    closed BIGINT NOT NULL DEFAULT 0, expires BIGINT NOT NULL DEFAULT 0,
    result TEXT NOT NULL DEFAULT '' CHECK(result IN ('','done','partial','declined')),
    sealed TEXT NOT NULL DEFAULT '', legacy BIGINT NOT NULL DEFAULT 0 CHECK(legacy IN (0,1)),
    CHECK ((closed=0 AND expires=0 AND result='') OR (closed>0 AND expires>closed AND result<>''))
);
CREATE UNIQUE INDEX privacy_one_open ON privacy_case(org,uid) WHERE closed=0;
CREATE INDEX privacy_account_cases ON privacy_case(uid,created);
CREATE INDEX privacy_org_cases ON privacy_case(org,closed,created);
CREATE INDEX privacy_closed_expiry ON privacy_case(expires) WHERE closed>0;

-- Carry existing document-only requests over without expanding their scope.
INSERT INTO privacy_case (id,org,uid,topics,created,legacy)
SELECT id,org,uid,'documents',created,1 FROM privacy_request;
DROP TABLE privacy_request;
