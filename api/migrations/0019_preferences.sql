ALTER TABLE membership ADD COLUMN menu_locale TEXT NOT NULL DEFAULT '' CHECK(menu_locale IN ('','es','va','en'));
ALTER TABLE org_policy ADD COLUMN plan_draft TEXT NOT NULL DEFAULT 'null';
