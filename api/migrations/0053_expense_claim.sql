-- The original journal row remains the request. New approvals recognise the
-- expense against a payable. Only recorded disbursements touch bank or cash.
CREATE TABLE expense_claim (
    org TEXT NOT NULL, yr BIGINT NOT NULL, id TEXT NOT NULL REFERENCES journal(id),
    submitted BIGINT NOT NULL, decision TEXT NOT NULL DEFAULT '',
    withdrawn BIGINT NOT NULL DEFAULT 0 CHECK(withdrawn IN (0,1)),
    legacy BIGINT NOT NULL DEFAULT 0 CHECK(legacy IN (0,1)),
    mime TEXT NOT NULL DEFAULT '', evidence TEXT NOT NULL DEFAULT '',
    PRIMARY KEY(org,yr,id),
    FOREIGN KEY(org,yr) REFERENCES demo_season(org,yr)
);
-- Older approved claims already credited the bank. Never create a second
-- liability. Manual entries against the same account are not claims.
INSERT INTO expense_claim(org,yr,id,submitted,legacy)
 SELECT org,yr,id,instant,CASE WHEN status='posted' THEN 1 ELSE 0 END
 FROM journal WHERE debit='6291' AND reversal='' AND source=''
 AND (status IN ('requested','rejected') OR reviewer<>'');

CREATE TABLE expense_payment (
    org TEXT NOT NULL, yr BIGINT NOT NULL, claim TEXT NOT NULL,
    id TEXT NOT NULL PRIMARY KEY REFERENCES journal(id),
    method TEXT NOT NULL CHECK(method IN ('bank','cash')),
    till TEXT, cents BIGINT NOT NULL CHECK(cents<>0),
    fingerprint TEXT NOT NULL, memo TEXT NOT NULL,
    FOREIGN KEY(org,yr,claim) REFERENCES expense_claim(org,yr,id),
    FOREIGN KEY(org,yr,till) REFERENCES till(org,yr,id),
    CHECK(till IS NULL OR method='cash')
);
CREATE INDEX expense_breakdown ON expense_payment(org,yr,till);
CREATE INDEX expense_by_claim ON expense_payment(org,yr,claim);
CREATE UNIQUE INDEX expense_reference ON expense_payment(org,yr,fingerprint) WHERE fingerprint<>'';
CREATE VIEW expense_progress AS
SELECT x.org,x.yr,x.id,x.submitted,x.legacy,x.withdrawn,x.decision,x.mime,
       j.actor,j.label,j.status,j.reviewer,j.reviewed,j.cents,j.credit,
       COALESCE(r.id,'') AS reversed,
       CASE WHEN r.id IS NOT NULL THEN 0
            WHEN x.legacy=1 THEN j.cents
            ELSE COALESCE((SELECT CAST(SUM(p.cents) AS BIGINT) FROM expense_payment p
                   WHERE p.org=x.org AND p.yr=x.yr AND p.claim=x.id),0) END AS paid
FROM expense_claim x JOIN journal j ON j.org=x.org AND j.yr=x.yr AND j.id=x.id
LEFT JOIN journal r ON r.org=j.org AND r.yr=j.yr AND r.reversal=j.id;
