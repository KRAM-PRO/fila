CREATE TABLE billing_policy (
  org TEXT PRIMARY KEY REFERENCES demo_org(org), settings TEXT NOT NULL
);
CREATE TABLE tariff (
  org TEXT NOT NULL REFERENCES demo_org(org), code TEXT NOT NULL, definition TEXT NOT NULL,
  PRIMARY KEY(org,code)
);
CREATE TABLE fee_terms (
  org TEXT NOT NULL, yr BIGINT NOT NULL, household BIGINT NOT NULL,
  title TEXT NOT NULL DEFAULT '', plan BIGINT NOT NULL DEFAULT 0,
  opens TEXT NOT NULL DEFAULT '', closes TEXT NOT NULL DEFAULT '',
  grace BIGINT NOT NULL DEFAULT 0, penalty BIGINT NOT NULL DEFAULT 0,
  percent BIGINT NOT NULL DEFAULT 0, extension TEXT NOT NULL DEFAULT '',
  reason TEXT NOT NULL DEFAULT '', extra BIGINT NOT NULL DEFAULT 0,
  charged BIGINT NOT NULL DEFAULT 0, spent BIGINT NOT NULL DEFAULT 0,
  recovery TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org,yr,household),
  FOREIGN KEY(org,yr,household) REFERENCES demo_fee(org,yr,household)
);
CREATE TABLE receipt (
  org TEXT NOT NULL, yr BIGINT NOT NULL, ref TEXT NOT NULL,
  household BIGINT NOT NULL, member BIGINT NOT NULL, cents BIGINT NOT NULL CHECK(cents>0),
  method TEXT NOT NULL, provider TEXT NOT NULL DEFAULT '', status TEXT NOT NULL,
  rule TEXT NOT NULL, delay_days BIGINT NOT NULL DEFAULT 0, release_at BIGINT NOT NULL DEFAULT 0,
  created BIGINT NOT NULL, batch TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org,yr,ref),
  FOREIGN KEY(org,yr,household) REFERENCES demo_fee(org,yr,household),
  FOREIGN KEY(org,member) REFERENCES demo_member(org,id),
  CHECK(status IN ('pending','prepared','sent','waiting','confirmed','returned','cancelled'))
);
CREATE INDEX receipt_family ON receipt(org,yr,household,status);
CREATE TABLE bank_account (
  org TEXT NOT NULL REFERENCES demo_org(org), id TEXT NOT NULL, label TEXT NOT NULL,
  fingerprint TEXT NOT NULL, ending TEXT NOT NULL, secret TEXT NOT NULL,
  PRIMARY KEY(org,id), UNIQUE(org,fingerprint)
);
CREATE TABLE mandate (
  org TEXT NOT NULL, household BIGINT NOT NULL, reference TEXT NOT NULL, signed TEXT NOT NULL,
  ending TEXT NOT NULL, secret TEXT NOT NULL, revoked BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY(org,reference), FOREIGN KEY(org,household) REFERENCES demo_member(org,id)
);
CREATE TABLE debit_batch (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL, account TEXT NOT NULL,
  charge_date TEXT NOT NULL, amount BIGINT NOT NULL, quantity BIGINT NOT NULL, sent BIGINT NOT NULL DEFAULT 0,
  xml TEXT NOT NULL, PRIMARY KEY(org,yr,id),
  FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr), FOREIGN KEY(org,account) REFERENCES bank_account(org,id)
);
CREATE TABLE bank_line (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL, account TEXT NOT NULL,
  booked TEXT NOT NULL, cents BIGINT NOT NULL, concept TEXT NOT NULL, ref TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org,id), FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
  FOREIGN KEY(org,account) REFERENCES bank_account(org,id)
);
CREATE INDEX statement_year ON bank_line(org,yr,booked);
CREATE TABLE match_receipt (
  org TEXT NOT NULL, yr BIGINT NOT NULL, ref TEXT NOT NULL, direction BIGINT NOT NULL, line_id TEXT NOT NULL,
  PRIMARY KEY(org,yr,ref,direction), UNIQUE(org,line_id),
  FOREIGN KEY(org,yr,ref) REFERENCES receipt(org,yr,ref), FOREIGN KEY(org,line_id) REFERENCES bank_line(org,id)
);
INSERT INTO receipt(org,yr,ref,household,member,cents,method,status,rule,created)
 SELECT e.org,e.yr,e.request_id,r.household,e.member_id,e.cents,e.method,'confirmed','legacy',e.instant
 FROM demo_entry e JOIN roster r ON r.org=e.org AND r.yr=e.yr AND r.id=e.member_id WHERE e.cents>0;
