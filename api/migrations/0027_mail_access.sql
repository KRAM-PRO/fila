-- Access by email is opt-in. Pending challenges use auth_flow and are cleared on restore.
ALTER TABLE account ADD COLUMN mail_access BIGINT NOT NULL DEFAULT 0 CHECK(mail_access IN (0,1));
ALTER TABLE access_session ADD COLUMN via_mail BIGINT NOT NULL DEFAULT 0 CHECK(via_mail IN (0,1));
CREATE INDEX auth_flow_owner_kind ON auth_flow(owner,kind);
CREATE INDEX auth_flow_expiry ON auth_flow(expires);
ALTER TABLE invitation ADD COLUMN provider_ref TEXT NOT NULL DEFAULT '';
