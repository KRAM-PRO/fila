CREATE TABLE account (
    uid TEXT PRIMARY KEY, email TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
    password_hash TEXT NOT NULL, root BIGINT UNIQUE CHECK (root IS NULL OR root=1),
    factor TEXT NOT NULL DEFAULT '', last_code BIGINT NOT NULL DEFAULT -1,
    pin_hash TEXT NOT NULL DEFAULT '', created BIGINT NOT NULL,
    CHECK (root IS NULL OR factor <> '')
);
CREATE TABLE membership (
    org TEXT NOT NULL REFERENCES demo_org(org),
    uid TEXT NOT NULL REFERENCES account(uid),
    roles TEXT NOT NULL, member_id BIGINT,
    PRIMARY KEY(org,uid), UNIQUE(org,member_id),
    FOREIGN KEY(org,member_id) REFERENCES demo_member(org,id)
);
CREATE TABLE access_session (
    digest TEXT PRIMARY KEY, sid TEXT NOT NULL UNIQUE, uid TEXT NOT NULL REFERENCES account(uid),
    device TEXT NOT NULL, created BIGINT NOT NULL, seen BIGINT NOT NULL,
    locked BIGINT NOT NULL DEFAULT 0, terminal TEXT NOT NULL DEFAULT ''
);
CREATE INDEX session_owner ON access_session(uid);
CREATE TABLE access_event (
    uid TEXT NOT NULL, org TEXT NOT NULL, action TEXT NOT NULL, instant BIGINT NOT NULL
);
CREATE INDEX access_events ON access_event(uid,instant);
CREATE TABLE auth_limit (
    tag TEXT PRIMARY KEY, first_try BIGINT NOT NULL, attempts BIGINT NOT NULL
);
CREATE TABLE auth_flow (
    digest TEXT PRIMARY KEY, kind TEXT NOT NULL, owner TEXT NOT NULL,
    state TEXT NOT NULL, expires BIGINT NOT NULL
);
CREATE TABLE recovery_code (
    uid TEXT NOT NULL REFERENCES account(uid), digest TEXT NOT NULL,
    PRIMARY KEY(uid,digest)
);
CREATE TABLE invitation (
    digest TEXT PRIMARY KEY, id TEXT NOT NULL UNIQUE, issuer TEXT NOT NULL REFERENCES account(uid),
    org TEXT NOT NULL REFERENCES demo_org(org), email TEXT NOT NULL,
    roles TEXT NOT NULL, member_id BIGINT, expires BIGINT NOT NULL,
    FOREIGN KEY(org,member_id) REFERENCES demo_member(org,id), UNIQUE(org,email)
);
CREATE TABLE passkey (
    id TEXT PRIMARY KEY, uid TEXT NOT NULL REFERENCES account(uid), value TEXT NOT NULL,
    created BIGINT NOT NULL
);
