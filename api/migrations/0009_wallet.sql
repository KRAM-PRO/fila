CREATE TABLE purse_config (
 org TEXT NOT NULL, yr BIGINT NOT NULL, settings TEXT NOT NULL,
 PRIMARY KEY(org,yr), FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE TABLE purse_family (
 org TEXT NOT NULL, yr BIGINT NOT NULL, household BIGINT NOT NULL,
 mode TEXT NOT NULL, expires BIGINT NOT NULL,
 PRIMARY KEY(org,yr,household), FOREIGN KEY(org,yr,household) REFERENCES demo_fee(org,yr,household)
);
CREATE TABLE purse_person (
 org TEXT NOT NULL, yr BIGINT NOT NULL, member BIGINT NOT NULL,
 reserved BIGINT NOT NULL DEFAULT 0 CHECK(reserved>=0), daily BIGINT NOT NULL DEFAULT 0,
 denied TEXT NOT NULL DEFAULT '', denied_item TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(org,yr,member), FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id)
);
CREATE TABLE credential (
 org TEXT NOT NULL, member BIGINT NOT NULL, blocked BIGINT NOT NULL DEFAULT 0,
 pin TEXT NOT NULL DEFAULT '', photo TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(org,member), FOREIGN KEY(org,member) REFERENCES demo_member(org,id)
);
CREATE TABLE rotating (
 fingerprint TEXT PRIMARY KEY, org TEXT NOT NULL, member BIGINT NOT NULL, expires BIGINT NOT NULL,
 FOREIGN KEY(org,member) REFERENCES demo_member(org,id)
);
CREATE INDEX rotating_member ON rotating(org,member);
CREATE TABLE point_lot (
 id TEXT PRIMARY KEY, org TEXT NOT NULL, yr BIGINT NOT NULL, member BIGINT NOT NULL,
 origin TEXT NOT NULL, minted BIGINT NOT NULL, remaining BIGINT NOT NULL CHECK(remaining>=0 AND remaining<=minted),
 expires BIGINT NOT NULL, source TEXT NOT NULL, meeting TEXT NOT NULL,
 FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id)
);
CREATE INDEX point_stock ON point_lot(org,yr,member);
CREATE TABLE point_movement (
 id TEXT PRIMARY KEY, org TEXT NOT NULL, yr BIGINT NOT NULL, member BIGINT NOT NULL,
 instant BIGINT NOT NULL, delta BIGINT NOT NULL, kind TEXT NOT NULL, cents BIGINT NOT NULL,
 method TEXT NOT NULL, meeting TEXT NOT NULL, other BIGINT NOT NULL, operation TEXT NOT NULL, parts TEXT NOT NULL,
 FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id)
);
CREATE INDEX point_history ON point_movement(org,yr,member,instant);
CREATE TABLE point_request (
 id TEXT PRIMARY KEY, org TEXT NOT NULL, yr BIGINT NOT NULL, sender BIGINT NOT NULL, recipient BIGINT NOT NULL,
 points BIGINT NOT NULL CHECK(points>0), status TEXT NOT NULL, initiator BIGINT NOT NULL, created BIGINT NOT NULL,
 FOREIGN KEY(org,yr,sender) REFERENCES roster(org,yr,id), FOREIGN KEY(org,yr,recipient) REFERENCES roster(org,yr,id)
);
