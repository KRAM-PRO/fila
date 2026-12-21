-- One visual identity per organisation, shared across seasons.
ALTER TABLE org_policy ADD COLUMN brand_kit TEXT NOT NULL DEFAULT '{}';
