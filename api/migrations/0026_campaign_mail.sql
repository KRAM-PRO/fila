-- Existing campaigns continue to use the operator's relay.
ALTER TABLE campaign ADD COLUMN sender TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN first_attempt BIGINT NOT NULL DEFAULT 0;
ALTER TABLE delivery ADD COLUMN mail_digest TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN mail_issue TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN provider_ref TEXT NOT NULL DEFAULT '';
CREATE INDEX delivery_campaign_mail ON delivery(campaign,channel,status);
-- One Resend account per worker. Respect provider throttling across batches.
CREATE TABLE mail_pause (singleton BIGINT PRIMARY KEY CHECK (singleton=1), resume_at BIGINT NOT NULL);
INSERT INTO mail_pause(singleton,resume_at) VALUES (1,0);
