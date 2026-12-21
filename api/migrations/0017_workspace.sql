CREATE TABLE workspace_mode (
 singleton BIGINT PRIMARY KEY CHECK(singleton=1), mode TEXT NOT NULL CHECK(mode IN ('demo','local'))
);
INSERT INTO workspace_mode SELECT 1,'demo' WHERE EXISTS(SELECT 1 FROM demo_org) OR EXISTS(SELECT 1 FROM account);
