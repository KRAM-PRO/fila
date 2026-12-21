CREATE TABLE demo_org (
  org TEXT PRIMARY KEY, label TEXT NOT NULL, accent TEXT NOT NULL, emblem TEXT NOT NULL
);
CREATE TABLE demo_season (
  org TEXT NOT NULL REFERENCES demo_org(org), yr BIGINT NOT NULL,
  starts TEXT NOT NULL, ends TEXT NOT NULL, methods TEXT NOT NULL,
  PRIMARY KEY (org,yr), CHECK(starts<=ends)
);
CREATE TABLE demo_member (
  org TEXT NOT NULL REFERENCES demo_org(org), id BIGINT NOT NULL, household BIGINT NOT NULL,
  fullname TEXT NOT NULL, minor BIGINT NOT NULL CHECK (minor IN (0,1)), pass TEXT NOT NULL UNIQUE,
  PRIMARY KEY(org,id)
);
CREATE TABLE demo_fee (
  org TEXT NOT NULL, yr BIGINT NOT NULL, household BIGINT NOT NULL,
  due BIGINT NOT NULL CHECK(due>0), paid BIGINT NOT NULL CHECK(paid>=0 AND paid<=due),
  award BIGINT NOT NULL CHECK(award>=0), balance BIGINT NOT NULL CHECK(balance>=0 AND balance<=award),
  PRIMARY KEY(org,yr,household),
  FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
  FOREIGN KEY(org,household) REFERENCES demo_member(org,id),
  CHECK(paid=due OR balance=0)
);
CREATE TABLE demo_item (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL, label TEXT NOT NULL,
  category TEXT NOT NULL CHECK(category IN ('Comida','Bebida','Alcohol')),
  cost BIGINT NOT NULL CHECK(cost>0), stock BIGINT NOT NULL CHECK(stock>=0),
  PRIMARY KEY(org,yr,id), FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE TABLE demo_entry (
  org TEXT NOT NULL, yr BIGINT NOT NULL, request_id TEXT NOT NULL, member_id BIGINT NOT NULL,
  instant BIGINT NOT NULL, cents BIGINT NOT NULL, points BIGINT NOT NULL, method TEXT NOT NULL,
  detail TEXT NOT NULL, payload TEXT NOT NULL,
  PRIMARY KEY(org,yr,request_id),
  FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
  FOREIGN KEY(org,member_id) REFERENCES demo_member(org,id)
);
CREATE INDEX demo_history ON demo_entry(org,yr,instant);
