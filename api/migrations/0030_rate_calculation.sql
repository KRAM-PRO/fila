-- Tariffs remain JSON definitions. Freeze only the amounts and grouped
-- brackets used for this season. Never store birthdays or submitted ages.
ALTER TABLE fee_terms ADD COLUMN calculation TEXT NOT NULL DEFAULT '';
