-- Store the immutable basket and its digest, never the QR or its redemption proof.
CREATE TABLE offline_review (
  org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL,
  operator TEXT NOT NULL, device TEXT NOT NULL, site TEXT NOT NULL, meeting TEXT NOT NULL,
  hold_id TEXT NOT NULL, payload TEXT NOT NULL, basket TEXT NOT NULL,
  points BIGINT NOT NULL CHECK(points > 0),
  submitted BIGINT NOT NULL, updated BIGINT NOT NULL, attempts BIGINT NOT NULL DEFAULT 1,
  issue TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','posted','dismissed')),
  reviewer TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '', number BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY(org,yr,id),
  FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX offline_review_by_state ON offline_review(org,yr,state,updated);
CREATE INDEX offline_review_by_operator ON offline_review(org,yr,operator,updated);

