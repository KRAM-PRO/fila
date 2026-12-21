-- The stock snapshot stays small even after many deliveries and payments.
-- The same operation id appears in the audit and in the stock movements.
CREATE TABLE supply_activity (
    org TEXT NOT NULL, yr BIGINT NOT NULL, purchase TEXT NOT NULL,
    operation TEXT NOT NULL, revision BIGINT NOT NULL, actor TEXT NOT NULL,
    instant BIGINT NOT NULL, kind TEXT NOT NULL, fingerprint TEXT NOT NULL,
    details TEXT NOT NULL,
    PRIMARY KEY(org,yr,operation),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX supply_timeline ON supply_activity(org,yr,purchase,revision);
CREATE UNIQUE INDEX supply_once
    ON supply_activity(org,yr,purchase,kind,fingerprint) WHERE fingerprint<>'';
