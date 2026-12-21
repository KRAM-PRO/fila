-- Cash attributed to a drawer. Financial income remains in the source documents.
CREATE UNIQUE INDEX till_scope ON till(org,yr,id);
CREATE TABLE till_cash (
    org TEXT NOT NULL, yr BIGINT NOT NULL, till TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('fee','member','guest','entry')),
    source TEXT NOT NULL, instant BIGINT NOT NULL, operator TEXT NOT NULL,
    cents BIGINT NOT NULL, reversal BIGINT NOT NULL,
    PRIMARY KEY(org,yr,kind,source,reversal),
    FOREIGN KEY(org,yr,till) REFERENCES till(org,yr,id),
    CHECK ((reversal=0 AND cents>0) OR (reversal=1 AND cents<0 AND kind IN ('fee','entry')))
);
CREATE INDEX till_cash_drawer ON till_cash(org,yr,till);
