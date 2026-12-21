-- Physical collection is a separate grant from web checkout.
ALTER TABLE sale_access ADD COLUMN physical BIGINT NOT NULL DEFAULT 0 CHECK(physical IN (0,1));

-- A sale_reader order never receives a Checkout Session. The payment intent
-- is associated before asking the reader to present a card prompt.
CREATE TABLE sale_reader (
 order_code TEXT PRIMARY KEY REFERENCES sale_order(order_code),
 reader_id TEXT NOT NULL, label TEXT NOT NULL,
 intent_id TEXT NOT NULL DEFAULT '', attempts BIGINT NOT NULL DEFAULT 0,
 busy_until BIGINT NOT NULL DEFAULT 0, active BIGINT NOT NULL DEFAULT 1 CHECK(active IN (0,1))
);
CREATE UNIQUE INDEX reader_busy ON sale_reader(reader_id) WHERE active=1;
CREATE UNIQUE INDEX reader_intent ON sale_reader(intent_id) WHERE intent_id<>'';

CREATE TABLE reader_event (
 event_id TEXT PRIMARY KEY, order_code TEXT NOT NULL REFERENCES sale_reader(order_code),
 outcome TEXT NOT NULL, received BIGINT NOT NULL
);
