-- Empty routes keep every existing campaign and delivery on its original transport.
ALTER TABLE campaign ADD COLUMN sms_route TEXT NOT NULL DEFAULT '';
ALTER TABLE campaign ADD COLUMN whatsapp_route TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN twilio_route TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN twilio_account TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN phone_issue TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN receipt_round BIGINT NOT NULL DEFAULT 0;
ALTER TABLE delivery ADD COLUMN receipt_open BIGINT NOT NULL DEFAULT 0;
CREATE INDEX delivery_phone_work ON delivery(status,retry,instant) WHERE twilio_route<>'';

