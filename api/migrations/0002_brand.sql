-- A single current logo per organisation, independent of the selected season.
CREATE TABLE demo_icon (
    org TEXT PRIMARY KEY REFERENCES demo_org(org) ON DELETE CASCADE,
    revision TEXT NOT NULL,
    png_base64 TEXT NOT NULL
);
