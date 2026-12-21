-- Provider subjects are never used as email addresses or as local permissions.
CREATE TABLE linked_identity(
    uid TEXT NOT NULL REFERENCES account(uid) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK(provider IN ('google','apple')),
    subject TEXT NOT NULL,
    id TEXT NOT NULL UNIQUE,
    created BIGINT NOT NULL,
    PRIMARY KEY(provider,subject),
    UNIQUE(uid,provider)
);
ALTER TABLE access_session ADD COLUMN identity_provider TEXT NOT NULL DEFAULT '';
