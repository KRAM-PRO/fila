CREATE TABLE visitor (
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT PRIMARY KEY,fingerprint TEXT UNIQUE NOT NULL,
 secret TEXT NOT NULL,contact TEXT NOT NULL,owner TEXT NOT NULL DEFAULT '',
 balance BIGINT NOT NULL CHECK(balance>=0),age TEXT NOT NULL DEFAULT 'unknown',verified BIGINT NOT NULL DEFAULT 0,
 blocked BIGINT NOT NULL DEFAULT 0,created BIGINT NOT NULL,
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX visitor_owner ON visitor(org,yr,owner);
CREATE TABLE visitor_move (
 org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT NOT NULL,guest TEXT NOT NULL REFERENCES visitor(id),
 instant BIGINT NOT NULL,points BIGINT NOT NULL,cents BIGINT NOT NULL,method TEXT NOT NULL,
 PRIMARY KEY(org,yr,id)
);
CREATE TABLE event_pass (
 org TEXT NOT NULL,yr BIGINT NOT NULL,meeting TEXT NOT NULL,id TEXT PRIMARY KEY,hash TEXT NOT NULL UNIQUE,
 wallet TEXT NOT NULL DEFAULT '',issuer TEXT NOT NULL,owner TEXT NOT NULL,description TEXT NOT NULL,
 cents BIGINT NOT NULL,method TEXT NOT NULL,issued BIGINT NOT NULL,revoked BIGINT NOT NULL DEFAULT 0,
 FOREIGN KEY(org,yr,meeting) REFERENCES meeting(org,yr,id)
);
CREATE TABLE attendance (
 org TEXT NOT NULL,yr BIGINT NOT NULL,meeting TEXT NOT NULL,subject TEXT NOT NULL,
 visits BIGINT NOT NULL,inside BIGINT NOT NULL CHECK(inside IN (0,1)),instant BIGINT NOT NULL,
 PRIMARY KEY(org,yr,meeting,subject),FOREIGN KEY(org,yr,meeting) REFERENCES meeting(org,yr,id)
);
CREATE TABLE gate_log (
 org TEXT NOT NULL,yr BIGINT NOT NULL,meeting TEXT NOT NULL,subject TEXT NOT NULL,instant BIGINT NOT NULL,
 operator TEXT NOT NULL,inside BIGINT NOT NULL,FOREIGN KEY(org,yr,meeting,subject) REFERENCES attendance(org,yr,meeting,subject)
);
CREATE TABLE visitor_request(org TEXT NOT NULL,yr BIGINT NOT NULL,id TEXT NOT NULL,PRIMARY KEY(org,yr,id),FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr));
