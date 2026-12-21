CREATE TABLE duty (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT PRIMARY KEY, duty_role TEXT NOT NULL,
 begins BIGINT NOT NULL, ends BIGINT NOT NULL, site TEXT NOT NULL, meeting TEXT NOT NULL,
 assignee TEXT NOT NULL DEFAULT '', candidate TEXT NOT NULL DEFAULT '',
 offered BIGINT NOT NULL DEFAULT 0, cancelled BIGINT NOT NULL DEFAULT 0,
 started BIGINT NOT NULL DEFAULT 0, stopped BIGINT NOT NULL DEFAULT 0,
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
 CHECK(ends>begins AND (stopped=0 OR stopped>=started))
);
CREATE INDEX duty_schedule ON duty(org, yr, assignee, ends);
CREATE TABLE duty_only (
 org TEXT NOT NULL, uid TEXT NOT NULL, duty_role TEXT NOT NULL,
 PRIMARY KEY(org,uid,duty_role),
 FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE
);
CREATE TABLE availability (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT PRIMARY KEY,
 uid TEXT NOT NULL, begins BIGINT NOT NULL, ends BIGINT NOT NULL, available BIGINT NOT NULL,
 FOREIGN KEY(org,uid) REFERENCES membership(org,uid) ON DELETE CASCADE,
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr), CHECK(ends>begins)
);
