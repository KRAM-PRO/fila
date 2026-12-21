-- Direct delivery requires fresh consent for the exact pass and issuer class.
-- Existing Wallet relay permissions do not authorize a new provider.
CREATE TABLE google_opt (
    org TEXT NOT NULL, uid TEXT NOT NULL, serial TEXT NOT NULL, class_id TEXT NOT NULL,
    changed BIGINT NOT NULL, PRIMARY KEY(org,uid),
    FOREIGN KEY(org,uid) REFERENCES contact_opt(org,uid) ON DELETE CASCADE
);
ALTER TABLE campaign ADD COLUMN google_class TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN google_serial TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN google_issue TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN google_reserved BIGINT NOT NULL DEFAULT 0;
CREATE INDEX google_notify_rate ON delivery(google_serial,google_reserved) WHERE channel='google_wallet';
CREATE INDEX google_notify_due ON delivery(retry,instant) WHERE channel='google_wallet' AND status='queued';
