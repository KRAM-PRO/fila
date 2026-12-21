-- Permit several receipts for one bank entry while retaining one link per
-- receipt and direction. Keep the 0008 table as an immutable migration source.
CREATE TABLE bank_allocation (
  org TEXT NOT NULL, yr BIGINT NOT NULL, ref TEXT NOT NULL,
  direction BIGINT NOT NULL CHECK(direction IN (-1,1)), line_id TEXT NOT NULL,
  PRIMARY KEY(org,yr,ref,direction),
  FOREIGN KEY(org,yr,ref) REFERENCES receipt(org,yr,ref),
  FOREIGN KEY(org,line_id) REFERENCES bank_line(org,id)
);
INSERT INTO bank_allocation SELECT org,yr,ref,direction,line_id FROM match_receipt;
CREATE INDEX allocation_line ON bank_allocation(org,yr,line_id);

ALTER TABLE bank_line ADD COLUMN origin TEXT NOT NULL DEFAULT 'N43';
ALTER TABLE bank_account ADD COLUMN booking TEXT NOT NULL DEFAULT 'single'
  CHECK(booking IN ('single','group','contract'));

CREATE TABLE debit_snapshot (
  org TEXT NOT NULL, yr BIGINT NOT NULL, ref TEXT NOT NULL, batch TEXT NOT NULL,
  mandate_ref TEXT NOT NULL, debtor_digest TEXT NOT NULL,
  PRIMARY KEY(org,yr,ref,batch),
  FOREIGN KEY(org,yr,ref) REFERENCES receipt(org,yr,ref),
  FOREIGN KEY(org,yr,batch) REFERENCES debit_batch(org,yr,id)
);
CREATE TABLE bank_incident (
  org TEXT NOT NULL, yr BIGINT NOT NULL, ref TEXT NOT NULL, account TEXT NOT NULL,
  report_digest TEXT NOT NULL, kind TEXT NOT NULL, code TEXT NOT NULL,
  uid TEXT NOT NULL, instant BIGINT NOT NULL, PRIMARY KEY(org,yr,ref),
  FOREIGN KEY(org,yr,ref) REFERENCES receipt(org,yr,ref),
  FOREIGN KEY(org,account) REFERENCES bank_account(org,id)
);
