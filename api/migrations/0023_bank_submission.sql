-- The external bank receipt is distinct from a bank statement and from settlement.
CREATE TABLE debit_submission (
    org TEXT NOT NULL,
    yr BIGINT NOT NULL,
    batch TEXT NOT NULL,
    account TEXT NOT NULL,
    actor TEXT NOT NULL,
    recorded BIGINT NOT NULL,
    reference_enc TEXT NOT NULL,
    reference_hash TEXT NOT NULL,
    PRIMARY KEY (org,yr,batch),
    UNIQUE (org,yr,account,reference_hash),
    FOREIGN KEY (org,yr,batch) REFERENCES debit_batch(org,yr,id),
    FOREIGN KEY (org,account) REFERENCES bank_account(org,id)
);
