-- Authorisation is scoped to a merchant version, season and sales channel.
CREATE TABLE sale_access (
 org TEXT NOT NULL,yr BIGINT NOT NULL,terminal TEXT NOT NULL,
 mobile BIGINT NOT NULL CHECK(mobile IN (0,1)), bar BIGINT NOT NULL CHECK(bar IN (0,1)),
 PRIMARY KEY(org,yr),
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
 FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);
-- Holds never appear in the ledger or kitchen as paid tickets.
CREATE TABLE sale_order (
 order_code TEXT PRIMARY KEY,callback TEXT NOT NULL UNIQUE,
 org TEXT NOT NULL,yr BIGINT NOT NULL,terminal TEXT NOT NULL,request_id TEXT NOT NULL,
 owner TEXT NOT NULL,member BIGINT NOT NULL,guest TEXT NOT NULL,
 site TEXT NOT NULL,till TEXT NOT NULL,mobile BIGINT NOT NULL,kitchen BIGINT NOT NULL,
 channel TEXT NOT NULL CHECK(channel IN ('stripe_live_card','redsys_live_card','redsys_live_bizum')),
 cents BIGINT NOT NULL CHECK(cents>0),points BIGINT NOT NULL CHECK(points>=0),
 fingerprint TEXT NOT NULL,access_hash TEXT NOT NULL UNIQUE,access_enc TEXT NOT NULL,snapshot TEXT NOT NULL,
 created BIGINT NOT NULL,expires BIGINT NOT NULL,decided BIGINT NOT NULL DEFAULT 0,
 status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','authorized','declined','expired','review','closed','reviewed')),
 ticket BIGINT NOT NULL DEFAULT 0,issue TEXT NOT NULL DEFAULT '',
 UNIQUE(org,yr,request_id),
 CHECK((member>0 AND guest='') OR (member=0 AND guest<>'')),
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
 FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);
CREATE UNIQUE INDEX sale_order_person ON sale_order(org,yr,member) WHERE status='open' AND member>0;
CREATE UNIQUE INDEX sale_order_guest ON sale_order(org,yr,guest) WHERE status='open' AND guest<>'';
CREATE INDEX sale_order_expiry ON sale_order(status,expires);
CREATE INDEX sale_order_owner ON sale_order(org,yr,owner,created);
CREATE INDEX sale_order_capacity ON sale_order(org,yr,site,status);
CREATE TABLE sale_stripe (
 order_code TEXT PRIMARY KEY REFERENCES sale_order(order_code),
 session_id TEXT NOT NULL UNIQUE, sealed_url TEXT NOT NULL, expires BIGINT NOT NULL
);
CREATE TABLE sale_event (
 event_id TEXT PRIMARY KEY,order_code TEXT NOT NULL REFERENCES sale_stripe(order_code),
 outcome TEXT NOT NULL,received BIGINT NOT NULL
);
