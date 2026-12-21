-- Versioned merchant credentials. Rotating a key must never change the
-- verification identity of an existing order.
CREATE TABLE payment_terminal (
    org TEXT NOT NULL REFERENCES demo_org(org),
    id TEXT NOT NULL,
    adapter TEXT NOT NULL,
    enabled BIGINT NOT NULL CHECK (enabled IN (0,1)),
    settings TEXT NOT NULL,
    created BIGINT NOT NULL,
    PRIMARY KEY (org,id)
);
CREATE UNIQUE INDEX one_terminal ON payment_terminal(org) WHERE enabled=1;
CREATE TABLE payment_order (
    org TEXT NOT NULL,
    yr BIGINT NOT NULL,
    ref TEXT NOT NULL,
    request_id TEXT NOT NULL,
    owner TEXT NOT NULL,
    terminal TEXT NOT NULL,
    channel TEXT NOT NULL,
    order_code TEXT NOT NULL UNIQUE,
    callback TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','authorized','declined','cancelled','review')),
    created BIGINT NOT NULL,
    decision_at BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY(org,yr,ref),
    UNIQUE(org,yr,request_id),
    FOREIGN KEY(org,yr,ref) REFERENCES receipt(org,yr,ref),
    FOREIGN KEY(org,yr,request_id) REFERENCES demo_entry(org,yr,request_id),
    FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);
CREATE INDEX payment_inbox ON payment_order(org,yr,status);
