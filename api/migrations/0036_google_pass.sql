-- Keep a revocation record even if the user's membership has been removed.
-- These objects are separate from the legacy, static Google Wallet cards.
CREATE TABLE google_pass (
    id TEXT PRIMARY KEY, org TEXT NOT NULL, yr BIGINT NOT NULL, member BIGINT NOT NULL,
    holder TEXT NOT NULL, qr TEXT NOT NULL, class_id TEXT NOT NULL,
    created BIGINT NOT NULL, closed BIGINT NOT NULL DEFAULT 0,
    state TEXT NOT NULL DEFAULT 'queued', saved TEXT NOT NULL DEFAULT '',
    pending TEXT NOT NULL DEFAULT '', lease TEXT NOT NULL DEFAULT '',
    attempts BIGINT NOT NULL DEFAULT 0, retry BIGINT NOT NULL DEFAULT 0,
    scan_due BIGINT NOT NULL DEFAULT 0, synced BIGINT NOT NULL DEFAULT 0,
    issue TEXT NOT NULL DEFAULT ''
);
CREATE UNIQUE INDEX google_pass_owner ON google_pass(org,yr,member,holder,qr,class_id) WHERE closed=0;
CREATE INDEX google_pass_scan ON google_pass(class_id,scan_due);
CREATE INDEX google_pass_work ON google_pass(class_id,state,retry);
CREATE INDEX google_pass_holder ON google_pass(org,yr,holder,closed);

-- Empty target means a static QR pass. A new object always requires new consent.
ALTER TABLE google_opt ADD COLUMN pass_id TEXT NOT NULL DEFAULT '';
ALTER TABLE delivery ADD COLUMN google_pass_id TEXT NOT NULL DEFAULT '';
