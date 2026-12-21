-- One browser subscription can serve multiple clubs belonging to the same
-- account, with an independent opt-in for each. Only the worker gets the URL.
CREATE TABLE push_endpoint (
 fingerprint TEXT PRIMARY KEY, uid TEXT NOT NULL REFERENCES account(uid) ON DELETE CASCADE,
 sealed TEXT NOT NULL, app_key TEXT NOT NULL, created BIGINT NOT NULL,
 UNIQUE(fingerprint,uid)
);
CREATE TABLE push_device (
 id TEXT PRIMARY KEY, org TEXT NOT NULL, uid TEXT NOT NULL, fingerprint TEXT NOT NULL,
 label TEXT NOT NULL, preview BIGINT NOT NULL CHECK(preview IN (0,1)), changed BIGINT NOT NULL,
 FOREIGN KEY(org,uid) REFERENCES contact_opt(org,uid) ON DELETE CASCADE,
 FOREIGN KEY(fingerprint,uid) REFERENCES push_endpoint(fingerprint,uid) ON DELETE CASCADE,
 UNIQUE(org,fingerprint)
);
CREATE INDEX push_device_user ON push_device(org,uid);
CREATE INDEX push_device_target ON push_device(fingerprint);
-- A ready inbox message remains readable if the push service expires or fails.
CREATE TABLE push_job (
 id TEXT PRIMARY KEY, delivery_id TEXT NOT NULL REFERENCES delivery(id) ON DELETE CASCADE,
 device TEXT REFERENCES push_device(id) ON DELETE SET NULL,
 status TEXT NOT NULL CHECK(status IN ('queued','sending','accepted','failed','expired','withdrawn')),
 tries BIGINT NOT NULL DEFAULT 0, retry BIGINT NOT NULL DEFAULT 0, issue TEXT NOT NULL DEFAULT '',
 deadline BIGINT NOT NULL, changed BIGINT NOT NULL,
 UNIQUE(delivery_id,device)
);
CREATE INDEX push_due ON push_job(status,retry,deadline);
CREATE INDEX push_target ON push_job(device);
