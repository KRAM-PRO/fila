-- Separate consent per merchant version and season. A fee terminal alone
-- can never issue spendable points.
CREATE TABLE topup_access (
    org TEXT NOT NULL, yr BIGINT NOT NULL, terminal TEXT NOT NULL,
    members BIGINT NOT NULL CHECK(members IN (0,1)),
    guests BIGINT NOT NULL CHECK(guests IN (0,1)),
    PRIMARY KEY(org,yr),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
    FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);

CREATE TABLE topup_order (
    order_code TEXT PRIMARY KEY, callback TEXT NOT NULL UNIQUE,
    org TEXT NOT NULL, yr BIGINT NOT NULL, terminal TEXT NOT NULL,
    purpose TEXT NOT NULL CHECK(purpose IN ('guest','member')),
    owner TEXT NOT NULL, member BIGINT NOT NULL DEFAULT 0,
    guest TEXT REFERENCES visitor(id), contact TEXT NOT NULL DEFAULT '',
    request_hash TEXT NOT NULL UNIQUE, fingerprint TEXT NOT NULL,
    channel TEXT NOT NULL CHECK(channel IN ('stripe_live_card','redsys_live_card','redsys_live_bizum')),
    cents BIGINT NOT NULL CHECK(cents>0), points BIGINT NOT NULL CHECK(points>0),
    bonus BIGINT NOT NULL CHECK(bonus>=0), meeting TEXT NOT NULL,
    terms TEXT NOT NULL, created BIGINT NOT NULL, decided BIGINT NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','authorized','declined','expired','review','closed','reviewed')),
    credited BIGINT NOT NULL DEFAULT 0 CHECK(credited IN (0,1)),
    CHECK((purpose='member' AND member>0 AND guest IS NULL AND owner<>'') OR
          (purpose='guest' AND member=0 AND owner='')),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
    FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);
CREATE INDEX topup_recent ON topup_order(org,yr,status,created);
CREATE INDEX topup_buyer ON topup_order(org,yr,owner,created);
CREATE UNIQUE INDEX topup_member_open ON topup_order(org,yr,member) WHERE purpose='member' AND status='open';
CREATE UNIQUE INDEX topup_guest_open ON topup_order(org,yr,guest) WHERE guest IS NOT NULL AND status='open';

CREATE TABLE topup_stripe (
    order_code TEXT PRIMARY KEY REFERENCES topup_order(order_code),
    session_id TEXT NOT NULL UNIQUE,
    sealed_url TEXT NOT NULL, expires BIGINT NOT NULL
);
CREATE TABLE topup_event (
    event_id TEXT PRIMARY KEY, order_code TEXT NOT NULL REFERENCES topup_stripe(order_code),
    outcome TEXT NOT NULL, received BIGINT NOT NULL
);
