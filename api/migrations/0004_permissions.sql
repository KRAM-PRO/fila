-- Extra grants belong to one organisation and are never copied to a PIN session.
ALTER TABLE membership ADD COLUMN grants TEXT NOT NULL DEFAULT '';
ALTER TABLE invitation ADD COLUMN grants TEXT NOT NULL DEFAULT '';
