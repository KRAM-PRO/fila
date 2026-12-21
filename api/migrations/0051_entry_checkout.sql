-- Event sales require explicit consent for this event and merchant version.
CREATE TABLE entry_access (
  org TEXT NOT NULL, yr BIGINT NOT NULL, meeting TEXT NOT NULL, terminal TEXT NOT NULL,
  PRIMARY KEY(org,yr,meeting),
  FOREIGN KEY(org,yr,meeting) REFERENCES meeting(org,yr,id),
  FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);

-- A held place has no admission credential and creates no ledger income.
CREATE TABLE entry_order (
  order_code TEXT PRIMARY KEY, callback TEXT NOT NULL UNIQUE,
  org TEXT NOT NULL, yr BIGINT NOT NULL, meeting TEXT NOT NULL, terminal TEXT NOT NULL,
  request_id TEXT NOT NULL, owner TEXT NOT NULL, member BIGINT NOT NULL,
  desk BIGINT NOT NULL CHECK(desk IN (0,1)),
  label_enc TEXT NOT NULL, access_hash TEXT NOT NULL, access_enc TEXT NOT NULL,
  channel TEXT NOT NULL CHECK(channel IN ('stripe_live_card','redsys_live_card','redsys_live_bizum')),
  cents BIGINT NOT NULL CHECK(cents>0), created BIGINT NOT NULL, expires BIGINT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','authorized','declined','expired','review','closed','reviewed')),
  decided BIGINT NOT NULL DEFAULT 0, pass_id TEXT UNIQUE REFERENCES event_pass(id),
  refund_held BIGINT NOT NULL DEFAULT 0, refund_ref TEXT NOT NULL DEFAULT '',
  CHECK(refund_held=0 OR pass_id IS NOT NULL),
  UNIQUE(org,yr,request_id),
  FOREIGN KEY(org,yr,meeting) REFERENCES meeting(org,yr,id),
  FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);
CREATE UNIQUE INDEX entry_one_pending ON entry_order(org,yr,meeting,owner) WHERE status='open';
CREATE INDEX entry_capacity ON entry_order(org,yr,meeting,status,expires);
CREATE UNIQUE INDEX entry_pass_refund ON entry_order(org,terminal,refund_ref) WHERE refund_ref<>'';
CREATE INDEX entry_due ON entry_order(status,expires);

CREATE TABLE entry_stripe (
  order_code TEXT PRIMARY KEY REFERENCES entry_order(order_code),
  session_id TEXT NOT NULL UNIQUE, sealed_url TEXT NOT NULL, expires BIGINT NOT NULL
);
CREATE TABLE entry_event (
  event_id TEXT PRIMARY KEY, order_code TEXT NOT NULL REFERENCES entry_stripe(order_code),
  outcome TEXT NOT NULL, received BIGINT NOT NULL
);
