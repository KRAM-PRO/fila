CREATE TABLE contact_opt (
 org TEXT NOT NULL, uid TEXT NOT NULL, channels TEXT NOT NULL,
 phone TEXT NOT NULL, changed BIGINT NOT NULL, PRIMARY KEY(org,uid),
 FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE TABLE campaign (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT PRIMARY KEY, title TEXT NOT NULL,
 body TEXT NOT NULL, segment TEXT NOT NULL, channels TEXT NOT NULL, due BIGINT NOT NULL,
 created BIGINT NOT NULL, cancelled BIGINT NOT NULL DEFAULT 0, automatic TEXT NOT NULL DEFAULT '',
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE TABLE delivery (
 org TEXT NOT NULL, uid TEXT NOT NULL, campaign TEXT NOT NULL REFERENCES campaign(id),
 id TEXT PRIMARY KEY, channel TEXT NOT NULL, status TEXT NOT NULL, instant BIGINT NOT NULL,
 seen BIGINT NOT NULL DEFAULT 0, tries BIGINT NOT NULL DEFAULT 0, retry BIGINT NOT NULL DEFAULT 0,
 UNIQUE(campaign,uid,channel), FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE INDEX delivery_inbox ON delivery(org,uid,channel,seen);
CREATE INDEX send_due ON delivery(status,retry);
