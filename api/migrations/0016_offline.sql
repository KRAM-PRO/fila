CREATE TABLE offline_hold(
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT PRIMARY KEY,operator TEXT NOT NULL,
 device TEXT NOT NULL,member BIGINT NOT NULL,fingerprint TEXT NOT NULL,
 meeting TEXT NOT NULL,site TEXT NOT NULL,points BIGINT NOT NULL CHECK(points>0),
 created BIGINT NOT NULL,settled BIGINT NOT NULL DEFAULT 0,ticket TEXT NOT NULL DEFAULT '',
 FOREIGN KEY(org,yr,member) REFERENCES roster(org,yr,id)
);
CREATE TABLE offline_sale(
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT PRIMARY KEY,operator TEXT NOT NULL,
 device TEXT NOT NULL,meeting TEXT NOT NULL,site TEXT NOT NULL,points BIGINT NOT NULL,
 instant BIGINT NOT NULL,payload TEXT NOT NULL,hold_id TEXT NOT NULL,number BIGINT NOT NULL,
 FOREIGN KEY(org,yr,id) REFERENCES sale_ticket(org,yr,id)
);
