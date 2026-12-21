"""Casos de recuperación locales con archivos temporales y procesos simulados."""
import argparse
import contextlib
import hashlib
import io
import json
from pathlib import Path
import sqlite3
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import uuid

import recuperar as restore


def tar(entries):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as archive:
        for name, kind, value in entries:
            entry = tarfile.TarInfo(name)
            entry.type = kind
            if entry.isreg():
                entry.size = len(value)
            if entry.islnk() or entry.issym():
                entry.linkname = "/etc/fila"
            archive.addfile(entry, io.BytesIO(value))
    return data.getvalue()


class Recovery(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.source = self.root / "completa"
        self.source.mkdir(mode=0o700)
        key = self.root / "identidad"
        key.write_bytes(b"fixture")
        key.chmod(0o600)
        self.instance = str(uuid.uuid4())
        self.args = argparse.Namespace(copia=self.source, destino=self.root / "nueva", identidad=key,
                                       huella=None, instancia=self.instance, formato_anterior=False,
                                       postgres_local=None, puerto=5432)
        self.files = [
            ("etc/fila/fila.env", tarfile.REGTYPE, b"example"),
            ("etc/systemd/system/fila.service", tarfile.REGTYPE, b"example"),
            (restore.PROFILE + "/fila.key", tarfile.REGTYPE, b"0" * 32),
        ]
        for stub in (patch.object(restore, "plaintext", lambda file, _: file.open("rb")),
                     patch("recuperar.shutil.which", return_value="/usr/bin/age"),
                     patch("recuperar.subprocess.run", side_effect=AssertionError("Proceso externo"))):
            stub.start()
            self.addCleanup(stub.stop)

    def save(self, name, data):
        file = self.source / name
        file.write_bytes(data)
        file.chmod(0o600)
        return restore.checksum(file)

    def prepare(self, pg=False, legacy=False):
        if not pg:
            db_path = self.root / "original.sqlite"
            with contextlib.closing(sqlite3.connect(db_path)) as db:
                db.executescript("CREATE TABLE workspace_mode (singleton INT, mode TEXT);"
                                 "INSERT INTO workspace_mode VALUES (1, 'local');"
                                 "CREATE TABLE installation (singleton INT, instance TEXT);")
                db.execute("INSERT INTO installation VALUES(1, ?)", (self.instance,))
                db.commit()
            self.files.append((restore.PROFILE + "/fila.sqlite", tarfile.REGTYPE, db_path.read_bytes()))
        meta = {"motor": "PostgreSQL" if pg else "SQLite", "anterior": "/opt/fila-0.15.32",
                "temporizador_activo": False, "unidades": ["fila.service"]}
        sums = self.save("perfil.tar.age", tar(self.files))
        if pg:
            sums += self.save("postgres.dump.age", b"PGDMP-example")
        if not legacy:
            meta["formato"] = 2
        version = self.save("version.json", json.dumps(meta).encode())
        if not legacy:
            sums += version
            sums += self.save("indice.age", sums)
        self.save("SHA256SUMS", sums)
        self.args.huella = hashlib.sha256(sums).hexdigest()

    def test_sqlite_in_new_tree(self):
        self.prepare()
        restore.recover(self.args)
        out = self.args.destino / "recuperada"
        self.assertEqual(json.loads((out / "recuperacion.json").read_text())["instancia"], self.instance)
        self.assertTrue((out / restore.PROFILE / "fila.sqlite").is_file())
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)

    def test_wrong_instance_does_not_publish(self):
        self.prepare()
        self.args.instancia = str(uuid.uuid4())
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.assertFalse(self.args.destino.exists())

    def test_pin_and_encrypted_index(self):
        self.prepare(pg=True)
        self.args.huella = "0" * 64
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.args.huella = None
        sums = restore.checksum(self.source / "perfil.tar.age")
        sums += self.save("postgres.dump.age", b"PGDMP-another")
        sums += restore.checksum(self.source / "version.json")
        sums += restore.checksum(self.source / "indice.age")
        self.save("SHA256SUMS", sums)
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.assertFalse(self.args.destino.exists())

    def test_invalid_tar_entries(self):
        for name, kind in [
            ("var/lib/fila/../../etc", tarfile.REGTYPE), ("/etc/fila/env", tarfile.REGTYPE),
            ("etc/systemd/system/other", tarfile.REGTYPE), ("etc/fila/link", tarfile.SYMTYPE),
            ("etc/fila/link", tarfile.LNKTYPE), ("etc/fila/pipe", tarfile.FIFOTYPE)
        ]:
            with self.subTest(name=name, kind=kind), self.assertRaises(restore.Refused):
                restore.unpack(io.BytesIO(tar([(name, kind, b"")])), self.root, ["fila.service"])
        with self.assertRaises(restore.Refused):
            restore.unpack(io.BytesIO(tar(self.files + self.files)), self.root, ["fila.service"])

    def test_legacy_is_explicit_and_pg_stays_offline(self):
        self.prepare(pg=True, legacy=True)
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.args.formato_anterior = True
        restore.recover(self.args)
        out = self.args.destino / "recuperada"
        report = json.loads((out / "recuperacion.json").read_text())
        self.assertEqual(report["estado"], "volcado_pendiente")
        self.assertNotIn("base", report)
        self.assertTrue((out / "postgres.dump").exists())

    def test_pg_requires_local_socket_and_pinned_copy(self):
        self.prepare(pg=True)
        self.args.postgres_local = Path("postgresql://remote/db")
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.args.postgres_local = Path("/run/postgresql")
        self.args.huella = None
        with self.assertRaises(restore.Refused):
            restore.recover(self.args)
        self.assertFalse(self.args.destino.exists())


if __name__ == "__main__":
    unittest.main()
