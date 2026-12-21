-- Keep the existing constrained locales as fallbacks for built-in languages.
ALTER TABLE org_policy ADD COLUMN language_code TEXT NOT NULL DEFAULT '';
ALTER TABLE membership ADD COLUMN language_code TEXT NOT NULL DEFAULT '';
CREATE TABLE language_pack (
    org TEXT NOT NULL REFERENCES org_policy(org) ON DELETE CASCADE,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    base TEXT NOT NULL CHECK (base IN ('es', 'va', 'en')),
    terms TEXT NOT NULL,
    PRIMARY KEY (org,code)
);
