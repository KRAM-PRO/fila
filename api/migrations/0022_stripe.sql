-- Webhook endpoints address a single immutable version of a merchant.
CREATE UNIQUE INDEX terminal_callback ON payment_terminal(id);

CREATE TABLE stripe_session (
    order_code TEXT PRIMARY KEY REFERENCES payment_order(order_code),
    session_id TEXT NOT NULL UNIQUE,
    sealed_url TEXT NOT NULL,
    expires BIGINT NOT NULL
);
-- Keep identifiers for replay protection, never the webhook body.
CREATE TABLE stripe_event (
    event_id TEXT PRIMARY KEY,
    order_code TEXT NOT NULL REFERENCES stripe_session(order_code),
    outcome TEXT NOT NULL,
    received BIGINT NOT NULL
);
