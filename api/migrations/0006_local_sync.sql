ALTER TABLE org_policy ADD COLUMN data_rev BIGINT NOT NULL DEFAULT 1;
CREATE TABLE local_sync (
    org TEXT NOT NULL REFERENCES demo_org(org),
    sid TEXT NOT NULL REFERENCES access_session(sid) ON DELETE CASCADE,
    data_rev BIGINT NOT NULL, received BIGINT NOT NULL,
    PRIMARY KEY(org,sid)
);
