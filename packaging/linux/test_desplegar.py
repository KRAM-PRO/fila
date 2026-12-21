"""Pruebas aisladas del flujo, sin systemd, base de datos ni cuentas reales."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, call, patch

import desplegar as deploy


class Activation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.old = self.root / "fila-1.0.0"
        self.new = self.root / "fila-1.0.1"
        self.link = self.root / "fila"
        self.link.symlink_to(self.old)
        self.marker = self.root / "maintenance"
        self.control = Mock()
        self.start = Mock()
        self.state = Mock(return_value={"ActiveState": "inactive"})
        self.backup = Mock()
        patches = patch.multiple(deploy, MARKER=self.marker, CURRENT=self.link,
                                 state=self.state, systemctl=self.control, start=self.start)
        patches.start()
        self.addCleanup(patches.stop)

    def deploy(self, timer=True):
        deploy.change(self.old, self.new, [deploy.SERVER, deploy.WORKER, deploy.TIMER],
                      timer, "metadata", self.backup)

    def test_backup_before_switch(self):
        def backup():
            self.assertTrue(self.marker.exists())
            self.assertEqual(self.link.readlink(), self.old)
            self.control.assert_called_with("stop", deploy.SERVER)

        self.backup.side_effect = backup
        self.deploy()
        self.assertEqual(self.link.readlink(), self.new)
        self.start.assert_called_once_with(self.new)
        self.assertFalse(self.marker.exists())
        self.assertEqual(self.control.call_args_list, [
            call("stop", deploy.TIMER), call("stop", deploy.SERVER), call("start", deploy.TIMER)
        ])

    def test_do_not_enable_disabled_timer(self):
        self.deploy(timer=False)
        self.control.assert_called_once_with("stop", deploy.SERVER)

    def test_do_not_interrupt_inflight_messages(self):
        self.state.return_value = {"ActiveState": "activating"}
        with self.assertRaises(deploy.Refused):
            self.deploy()
        self.backup.assert_not_called()
        self.start.assert_not_called()
        self.assertEqual(self.control.call_args_list, [
            call("stop", deploy.TIMER), call("start", deploy.TIMER)
        ])
        self.assertFalse(self.marker.exists())

    def test_failed_backup_restarts_previous_version(self):
        self.backup.side_effect = OSError("full")
        with self.assertRaises(OSError):
            self.deploy()
        self.assertEqual(self.link.readlink(), self.old)
        self.start.assert_called_once_with(self.old)
        self.assertFalse(self.marker.exists())

    def test_possible_migration_keeps_maintenance(self):
        self.start.side_effect = deploy.Refused("startup")
        with self.assertRaises(deploy.Refused):
            self.deploy()
        self.assertEqual(self.link.readlink(), self.new)
        self.start.assert_called_once_with(self.new)
        self.assertEqual(self.marker.read_text(), "metadata")
        self.control.assert_called_with("stop", deploy.SERVER)
        self.assertNotIn(call("start", deploy.TIMER), self.control.call_args_list)

    def test_do_not_overwrite_recovery_marker(self):
        self.marker.write_text("pending")
        with self.assertRaises(FileExistsError):
            self.deploy()
        self.assertEqual(self.marker.read_text(), "pending")
        self.control.assert_not_called()

    def test_no_partial_snapshot_on_pg_failure(self):
        folder = self.root / "snapshot"
        folder.mkdir()
        with patch.object(deploy, "profile"), patch.object(deploy, "credentials"), \
             patch.object(deploy, "encrypted", side_effect=["digest", deploy.Refused("pg")]):
            with self.assertRaises(deploy.Refused):
                deploy.snapshot(folder, "key", [], True, Mock(), "metadata")
        self.assertFalse((folder / "completa").exists())


class Database(unittest.TestCase):
    def test_credentials_not_in_environment(self):
        env, secret = deploy.postgres(
            "postgresql://fila:ejemplo%3A1%5Cprueba@db.example.org:5433/fila?sslmode=verify-full")
        self.assertEqual(secret, "ejemplo:1\\prueba")
        self.assertEqual(env["PGSSLMODE"], "verify-full")
        self.assertEqual(env["PGPORT"], "5433")
        self.assertNotIn("ejemplo", str(env))

    def test_reject_ambiguous_connections(self):
        for url in ["sqlite:///tmp/fila.sqlite", "postgresql://fila@localhost/db?host=otro",
                    "postgres://fila@db:0/fila", "postgres://fila@db/otra/base",
                    "postgres://fila:una%0Alinea@db/fila", "postgres://fila@db/a=b"]:
            with self.subTest(url=url), self.assertRaises(deploy.Refused):
                deploy.postgres(url)


if __name__ == "__main__":
    unittest.main()
