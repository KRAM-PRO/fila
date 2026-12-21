-- Existing assignments keep their original, fixed payment calendar.
ALTER TABLE fee_terms ADD COLUMN plan_options TEXT NOT NULL DEFAULT '[]';
