-- Policy and configuration documents are scoped to one module and season.
CREATE TABLE season_document (
 org TEXT NOT NULL, yr BIGINT NOT NULL, module TEXT NOT NULL, body TEXT NOT NULL,
 PRIMARY KEY (org,yr,module), FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE TABLE warehouse_event (
 id TEXT PRIMARY KEY, org TEXT NOT NULL, yr BIGINT NOT NULL, instant BIGINT NOT NULL,
 site TEXT NOT NULL, sku TEXT NOT NULL, quantity BIGINT NOT NULL, reason TEXT NOT NULL,
 operation TEXT NOT NULL, details TEXT NOT NULL,
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX warehouse_history ON warehouse_event(org,yr,instant);
CREATE INDEX warehouse_sale ON warehouse_event(org,yr,operation);
CREATE TABLE supply_document (
 org TEXT NOT NULL,yr BIGINT NOT NULL, reference TEXT NOT NULL,id TEXT NOT NULL,
 mime TEXT NOT NULL, content TEXT NOT NULL, PRIMARY KEY(org,yr,id),
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
