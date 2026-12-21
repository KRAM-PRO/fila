"""Casos de la transferencia S3 con datos sintéticos, sin red ni credenciales."""
import base64
import contextlib
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import archivo_s3 as storage
import recuperar as restore


class Memory:
    def __init__(self):
        self.items = {}

    def upload(self, key, data):
        storage.require(self.items.setdefault(key, data) == data)

    def download(self, key, maximum):
        data = self.items[key]
        storage.require(len(data) <= maximum)
        return data


class Archive(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name).resolve()
        self.batch = self.base / "20261223T041500Z-123456abcdef"
        self.root = self.batch / "completa"
        self.batch.mkdir(mode=0o700)
        self.root.mkdir(mode=0o700)
        self.store = Memory()
        small = patch.object(storage, "PART", 128)
        small.start()
        self.addCleanup(small.stop)
        deny = patch("archivo_s3.subprocess.run", side_effect=AssertionError("Proceso externo"))
        deny.start()
        self.addCleanup(deny.stop)

    def write(self, name, data):
        path = self.root / name
        path.write_bytes(data)
        path.chmod(0o600)
        return storage.digest(data) + "  " + name + "\n"

    def prepare(self, pg=True):
        sums = self.write("perfil.tar.age", storage.AGE + b"P" * 320)
        if pg:
            sums += self.write("postgres.dump.age", storage.AGE + b"D" * 512)
        metadata = json.dumps({"formato": 3, "anterior": "/opt/fila-0.15.33",
                               "copia": "/var/backups/fila/privada", "temporizador_activo": True,
                               "unidades": ["fila.service"], "motor": "PostgreSQL" if pg else "SQLite"})
        sums += self.write("version.json", metadata.encode())
        index = storage.encode({"version": metadata, "checksums": sums})
        sums += self.write("indice.age", storage.AGE + index)
        self.write("SHA256SUMS", sums.encode())
        self.pin = storage.fingerprint(self.batch)
        self.seal = storage.package(self.batch, self.pin)

    def test_roundtrip_only_sends_ciphertext_and_control(self):
        self.prepare()
        storage.send(self.store, self.root, self.seal, self.pin)
        self.assertEqual(list(self.store.items)[-1], storage.SEAL)
        self.assertTrue(all(not key.startswith("version") for key in self.store.items))
        self.assertNotIn(b"/var/backups", self.store.items[storage.SEAL])
        dest = self.base / "nuevo"
        storage.receive(self.store, dest, self.pin, 1024**2)
        downloaded = dest / "completa"
        self.assertFalse((downloaded / "version.json").exists())
        for name in self.seal["sizes"]:
            self.assertEqual((downloaded / name).read_bytes(), (self.root / name).read_bytes())

        @contextlib.contextmanager
        def fake_decrypt(path, _):
            yield io.BytesIO(path.read_bytes()[len(storage.AGE):])

        with patch.object(restore, "plaintext", fake_decrypt):
            for directory in (self.root, downloaded):
                meta, pin = restore.manifest(directory, None, self.pin, False)
                self.assertEqual(meta["motor"], "PostgreSQL")
                self.assertEqual(pin, self.pin)
            with self.assertRaises(restore.Refused):
                restore.manifest(downloaded, None, None, False)
        with self.assertRaises(storage.Refused):
            storage.receive(self.store, dest, self.pin, 1024**2)

    def test_interruption_no_seal_retry_and_corrupt_download(self):
        self.prepare(False)
        part = storage.part_name("perfil.tar.age", 128)
        self.store.items[part] = b"wrong"
        with self.assertRaises(storage.Refused):
            storage.send(self.store, self.root, self.seal, self.pin)
        self.assertNotIn(storage.SEAL, self.store.items)
        del self.store.items[part]
        storage.send(self.store, self.root, self.seal, self.pin)
        self.store.items[part] = b"x" * 128
        dest = self.base / "nuevo"
        with self.assertRaises(storage.Refused):
            storage.receive(self.store, dest, self.pin, 1024**2)
        self.assertFalse(dest.exists())

    def test_control_cannot_request_paths_or_bypass_limits(self):
        self.prepare()
        with self.assertRaises(storage.Refused):
            storage.layout(storage.encode(self.seal), "0" * 64, 1024**2)
        with self.assertRaises(storage.Refused):
            storage.layout(storage.encode(self.seal), self.pin, 1)
        self.seal["sizes"]["../otra"] = 20
        with self.assertRaises(storage.Refused):
            storage.layout(storage.encode(self.seal), self.pin, 1024**2)

    def test_conditional_create_requires_matching_head(self):
        client = storage.Client.__new__(storage.Client)
        client.tmp = self.base
        client.group = None
        data = b"ciphertext"
        meta = {"ChecksumSHA256": base64.b64encode(hashlib.sha256(data).digest()).decode(),
                "ContentLength": len(data)}
        with patch.object(client, "request", side_effect=[None, {}, meta]) as request:
            client.upload("block", data)
            write = request.call_args_list[1].args
            self.assertEqual(write[0], "put-object")
            self.assertEqual(write[-2:], ("--if-none-match", "*"))
        with patch.object(client, "request", return_value=meta) as request:
            client.upload("block", data)
            self.assertEqual(request.call_count, 1)
            with self.assertRaises(storage.Refused):
                client.upload("block", b"different")
        with patch.object(client, "request", return_value={"ContentLength": len(data)}):
            with self.assertRaises(storage.Refused):
                client.upload("block", data)

    def test_private_settings_only_and_static_credentials(self):
        dest = self.base / "destino.json"
        config = {"bucket": "fila-archivo", "prefix": "local", "region": "eu-west-1",
                  "endpoint": "https://s3.example.org", "desde_utc": "20261222T000000Z"}
        dest.write_bytes(storage.encode(config))
        dest.chmod(0o600)
        self.assertEqual(storage.settings(self.base), config)
        for endpoint in ("http://s3.example.org", "https://user@s3.example.org", "https://s3.example.org/path"):
            dest.write_bytes(storage.encode({**config, "endpoint": endpoint}))
            with self.assertRaises(storage.Refused):
                storage.settings(self.base)
        auth = self.base / "credenciales"
        auth.write_text("[default]\ncredential_process = invalid\n")
        auth.chmod(0o600)
        with self.assertRaises(storage.Refused):
            storage.credentials(self.base)


if __name__ == "__main__":
    unittest.main()
