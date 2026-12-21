-- Each season is opt-in. Nothing is scheduled by this migration.
CREATE TABLE reminder_rule (
    org TEXT NOT NULL, yr BIGINT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('instalment','overdue','expiry','shift')),
    offset_units BIGINT NOT NULL CHECK(offset_units BETWEEN 1 AND 72),
    channels TEXT NOT NULL, sender TEXT NOT NULL DEFAULT '',
    enabled BIGINT NOT NULL CHECK(enabled IN (0,1)),
    generation TEXT NOT NULL, next_run BIGINT NOT NULL, last_run BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY(org,yr,kind),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX reminder_clock ON reminder_rule(enabled,next_run);
CREATE TABLE reminder_preference (
    org TEXT NOT NULL, uid TEXT NOT NULL, muted TEXT NOT NULL,
    PRIMARY KEY(org,uid), FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);

-- Changing the rule or restarting the service must not reissue an occurrence.
CREATE TABLE reminder_hit (
    org TEXT NOT NULL, yr BIGINT NOT NULL, kind TEXT NOT NULL, uid TEXT NOT NULL,
    occurrence TEXT NOT NULL, campaign TEXT NOT NULL REFERENCES campaign(id),
    created BIGINT NOT NULL, PRIMARY KEY(org,yr,kind,uid,occurrence),
    UNIQUE(campaign,uid),
    FOREIGN KEY(org,yr,kind) REFERENCES reminder_rule(org,yr,kind),
    FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE INDEX reminder_history ON reminder_hit(org,yr,kind,created);
