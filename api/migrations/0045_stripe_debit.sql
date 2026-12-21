-- Hosted SEPA mandates belong to the provider. No bank details are copied.
CREATE TABLE sepa_access (
    org TEXT NOT NULL, yr BIGINT NOT NULL, terminal TEXT NOT NULL,
    PRIMARY KEY(org,yr),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
    FOREIGN KEY(org,terminal) REFERENCES payment_terminal(org,id)
);

-- Keep a separate provider state even when the club grants points on submission.
CREATE TABLE stripe_debit (
    order_code TEXT PRIMARY KEY REFERENCES stripe_session(order_code),
    intent_hash TEXT NOT NULL DEFAULT '',
    phase TEXT NOT NULL DEFAULT 'hosted' CHECK(phase IN ('hosted','submitted','paid','failed','expired','disputed','review')),
    updated BIGINT NOT NULL
);
CREATE UNIQUE INDEX stripe_debit_intent ON stripe_debit(intent_hash) WHERE intent_hash<>'';

-- A dispute can reach the versioned endpoint before the Checkout event.
CREATE TABLE stripe_debit_notice (
    terminal TEXT NOT NULL REFERENCES payment_terminal(id),
    intent_hash TEXT NOT NULL,
    event_id TEXT NOT NULL UNIQUE,
    cents BIGINT NOT NULL,
    received BIGINT NOT NULL,
    PRIMARY KEY(terminal,intent_hash)
);
