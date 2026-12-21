-- Platform controls are separate from membership and seasonal configuration.
CREATE TABLE org_policy (
    org TEXT PRIMARY KEY REFERENCES demo_org(org),
    paused BIGINT NOT NULL DEFAULT 0 CHECK(paused IN (0,1)),
    sample BIGINT NOT NULL DEFAULT 0 CHECK(sample IN (0,1)),
    disabled TEXT NOT NULL DEFAULT '',
    locale TEXT NOT NULL DEFAULT 'es' CHECK(locale IN ('es','va','en')),
    labels TEXT NOT NULL DEFAULT '{}',
    version BIGINT NOT NULL DEFAULT 1
);
CREATE TABLE platform_log (
    id TEXT PRIMARY KEY, actor TEXT NOT NULL REFERENCES account(uid),
    org TEXT NOT NULL, detail TEXT NOT NULL, instant BIGINT NOT NULL
);
CREATE INDEX platform_history ON platform_log(instant);
CREATE TABLE support_request (
    org TEXT PRIMARY KEY REFERENCES demo_org(org),
    ticket TEXT NOT NULL UNIQUE,
    issuer TEXT NOT NULL REFERENCES account(uid),
    reason TEXT NOT NULL, until_at BIGINT NOT NULL,
    approved_by TEXT REFERENCES account(uid)
);
CREATE TABLE bulletin (
    id TEXT PRIMARY KEY, org TEXT REFERENCES demo_org(org),
    title TEXT NOT NULL, body TEXT NOT NULL, created BIGINT NOT NULL,
    expires BIGINT NOT NULL, withdrawn BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX bulletin_audience ON bulletin(org,expires);
-- A stable, per-database directory keeps snapshots of different demos apart.
CREATE TABLE installation (
    singleton BIGINT PRIMARY KEY CHECK(singleton=1), instance TEXT NOT NULL
);
