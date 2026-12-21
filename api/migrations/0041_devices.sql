-- Outbound agents hold a random bearer key. Store only its digest.
CREATE TABLE print_device (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL, label TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN ('ticket','kitchen','display','private')),
 site TEXT NOT NULL, zone TEXT NOT NULL, width BIGINT NOT NULL CHECK(width IN (58,80)),
 automatic BIGINT NOT NULL CHECK(automatic IN (0,1)),
 fingerprint TEXT NOT NULL UNIQUE, created BIGINT NOT NULL,
 seen BIGINT NOT NULL DEFAULT 0, revoked BIGINT NOT NULL DEFAULT 0,
 PRIMARY KEY (org,yr,id), FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr),
 CHECK(kind<>'private' OR automatic=0)
);

-- Store the internal document reference only. Rebuild the job at pickup.
CREATE TABLE print_job (
 org TEXT NOT NULL, yr BIGINT NOT NULL, device TEXT NOT NULL, id TEXT NOT NULL,
 document TEXT NOT NULL CHECK(document IN ('sale','visitor','entry')),
 subject TEXT NOT NULL, actor TEXT NOT NULL, created BIGINT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('pending','taken','written','failed','cancelled')),
 changed BIGINT NOT NULL,
 PRIMARY KEY (org,yr,device,id),
 FOREIGN KEY (org,yr,device) REFERENCES print_device(org,yr,id)
);
CREATE INDEX print_pending ON print_job(org,yr,device,state,created);
CREATE INDEX print_recent ON print_job(org,yr,created);
CREATE INDEX print_repeat ON print_job(org,yr,device,document,subject,created);
