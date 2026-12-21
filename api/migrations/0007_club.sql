-- Calendar dates are independent of demo_season's payment window.
CREATE TABLE club (
  org TEXT PRIMARY KEY, active BIGINT NOT NULL,
  manual BIGINT NOT NULL DEFAULT 1, imports BIGINT NOT NULL DEFAULT 1,
  invites BIGINT NOT NULL DEFAULT 1, join_code TEXT UNIQUE,
  FOREIGN KEY(org,active) REFERENCES demo_season(org,yr)
);
CREATE TABLE calendar (
  org TEXT NOT NULL, yr BIGINT NOT NULL, begins TEXT NOT NULL, finishes TEXT NOT NULL,
  PRIMARY KEY(org,yr), CHECK(begins<=finishes),
  FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
-- Snapshot of the household at each renewal. A suspension retains its history.
CREATE TABLE roster (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id BIGINT NOT NULL, household BIGINT NOT NULL,
  fullname TEXT NOT NULL, minor BIGINT NOT NULL CHECK(minor IN (0,1)),
  enabled BIGINT NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  contact TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org,yr,id),
  FOREIGN KEY(org,id) REFERENCES demo_member(org,id),
  FOREIGN KEY(org,yr,household) REFERENCES demo_fee(org,yr,household)
);
CREATE INDEX family ON roster(org,yr,household);
CREATE TABLE meeting (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL,
  title TEXT NOT NULL, place TEXT NOT NULL, begins TEXT NOT NULL, finishes TEXT NOT NULL,
  capacity BIGINT NOT NULL CHECK(capacity>=0), cancelled BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY(org,yr,id), CHECK(begins<finishes),
  FOREIGN KEY(org,yr) REFERENCES calendar(org,yr)
);
CREATE TABLE booking (
  org TEXT NOT NULL, yr BIGINT NOT NULL, meeting TEXT NOT NULL, member_id BIGINT NOT NULL,
  PRIMARY KEY(org,yr,meeting,member_id),
  FOREIGN KEY(org,yr,meeting) REFERENCES meeting(org,yr,id),
  FOREIGN KEY(org,yr,member_id) REFERENCES roster(org,yr,id)
);
CREATE TABLE admission (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL, email TEXT NOT NULL,
  people TEXT NOT NULL, created BIGINT NOT NULL,
  PRIMARY KEY(org,yr,id), UNIQUE(org,yr,email),
  FOREIGN KEY(org,yr) REFERENCES calendar(org,yr)
);
CREATE TABLE imported_family (
  org TEXT NOT NULL, yr BIGINT NOT NULL, reference TEXT NOT NULL,
  PRIMARY KEY(org,yr,reference),
  FOREIGN KEY(org,yr) REFERENCES calendar(org,yr)
);
