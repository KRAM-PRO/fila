-- Technical queue totals require a separate, explicit grant. Prior tickets
-- and old clients retain the original summary-only access.
ALTER TABLE support_request ADD COLUMN operations BIGINT NOT NULL DEFAULT 0
    CHECK(operations IN (0,1));
CREATE INDEX support_delivery_state ON delivery(org,status,campaign);
CREATE INDEX support_payment_state ON payment_order(org,yr,status);
CREATE INDEX support_offline_hold ON offline_hold(org,yr,settled);
CREATE INDEX support_apple ON apple_pass(org,yr,serial);
