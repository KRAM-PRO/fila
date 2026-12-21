CREATE TABLE journal (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT PRIMARY KEY, instant BIGINT NOT NULL,
 actor TEXT NOT NULL, label TEXT NOT NULL, debit TEXT NOT NULL, credit TEXT NOT NULL,
 cents BIGINT NOT NULL CHECK(cents>0), status TEXT NOT NULL, source TEXT NOT NULL DEFAULT '',
 reviewer TEXT NOT NULL DEFAULT '', reviewed BIGINT NOT NULL DEFAULT 0, reversal TEXT NOT NULL DEFAULT '',
 CHECK(debit<>credit AND status IN ('posted','requested','rejected')),
 FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE INDEX journal_season ON journal(org,yr,status);
CREATE UNIQUE INDEX journal_reverse ON journal(reversal) WHERE reversal<>'';
CREATE TABLE ledger_close (
 org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT PRIMARY KEY, instant BIGINT NOT NULL,
 actor TEXT NOT NULL, report TEXT NOT NULL, reopened BIGINT NOT NULL DEFAULT 0,
 reason TEXT NOT NULL DEFAULT '', FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
CREATE UNIQUE INDEX ledger_closed ON ledger_close(org,yr) WHERE reopened=0;
