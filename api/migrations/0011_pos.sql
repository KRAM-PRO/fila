CREATE TABLE till (
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT PRIMARY KEY,site TEXT NOT NULL,operator TEXT NOT NULL,
 opened BIGINT NOT NULL,float_cents BIGINT NOT NULL,closed BIGINT NOT NULL DEFAULT 0,
 counted BIGINT NOT NULL DEFAULT 0,expected BIGINT NOT NULL DEFAULT 0,note TEXT NOT NULL DEFAULT '',
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE UNIQUE INDEX one_till ON till(org,yr,site) WHERE closed=0;
CREATE TABLE sale_ticket (
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT NOT NULL,number BIGINT NOT NULL,
 member BIGINT NOT NULL,operator TEXT NOT NULL,site TEXT NOT NULL,till TEXT NOT NULL,meeting TEXT NOT NULL,
 instant BIGINT NOT NULL,channel TEXT NOT NULL,place TEXT NOT NULL,detail TEXT NOT NULL,note TEXT NOT NULL,
 points BIGINT NOT NULL,cents BIGINT NOT NULL,method TEXT NOT NULL,voided BIGINT NOT NULL DEFAULT 0,
 reason TEXT NOT NULL DEFAULT '',payload TEXT NOT NULL,guest TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(org,yr,id),UNIQUE(org,yr,number),FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX site_sales ON sale_ticket(org,yr,till);
CREATE TABLE kitchen (
 org TEXT NOT NULL,yr BIGINT NOT NULL,ticket TEXT NOT NULL,zone TEXT NOT NULL,
 status TEXT NOT NULL,changed BIGINT NOT NULL,changes TEXT NOT NULL,note TEXT NOT NULL DEFAULT '',
 PRIMARY KEY(org,yr,ticket,zone),FOREIGN KEY(org,yr,ticket) REFERENCES sale_ticket(org,yr,id)
);
CREATE TABLE product_photo (
 org TEXT NOT NULL,yr BIGINT NOT NULL,sku TEXT NOT NULL,photo TEXT NOT NULL,
 PRIMARY KEY(org,yr,sku),FOREIGN KEY(org,yr,sku) REFERENCES demo_item(org,yr,id)
);
