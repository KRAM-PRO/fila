-- A demo role belongs to one login, never to the user's membership.
CREATE TABLE demo_view(
    sid TEXT PRIMARY KEY REFERENCES access_session(sid) ON DELETE CASCADE,
    org TEXT NOT NULL, yr BIGINT NOT NULL, role TEXT NOT NULL,
    member BIGINT NOT NULL DEFAULT 0,
    CHECK (role IN ('socio','cajero','camarero','invitado','cocina','acceso')),
    CHECK ((role='socio' AND member>0) OR (role<>'socio' AND member=0))
);
