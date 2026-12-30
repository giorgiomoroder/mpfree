"""Check the launcher contract using only stubs for sync, systemd and MPFree."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class PlayLauncher(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        source = Path(__file__).parent
        manifest = json.loads((source / "launcher.json").read_text())
        self.folder = self.root / manifest["name"]
        self.folder.mkdir()
        self.script = source / manifest["file"]
        self.log = self.folder / "trial/player.log"
        self.calls = self.root / "calls"
        self.kits = self.folder / "kits.bin"
        self.kits.write_bytes(b"test")
        self.player = self.folder / "mpfree"
        self.player.write_text("#!/bin/sh\necho player\n")
        # Never put the host's service manager on PATH.
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for cmd in ("mkdir", "chmod"):
            (self.bin / cmd).symlink_to(shutil.which(cmd))
        self.stub("systemctl", 'echo "ctl $*" >> "$calls"\nexit "$active"')
        self.stub("sync", 'echo sync >> "$calls"')
        self.stub("systemd-run", 'echo run >> "$calls"\nprintf "%s\\n" "$@"\nexit "$result"')

    def stub(self, name, body):
        path = self.bin / name
        path.write_text("#!/bin/sh\n" + body + "\n")
        path.chmod(0o700)

    def launch(self, active=0, result=0):
        env = {"AZ0X_SCRIPT_SRCDIR": str(self.folder), "PATH": str(self.bin),
               "calls": str(self.calls), "active": str(active), "result": str(result)}
        return subprocess.run(["/bin/sh", self.script], cwd=self.root, env=env,
                              capture_output=True).returncode

    def test_register_recovery_and_limits_together(self):
        self.assertEqual(self.launch(), 0)
        self.assertEqual(self.calls.read_text().splitlines(), [
            "ctl is-active --quiet acvs.service", "sync", "run"])
        args = self.log.read_text().splitlines()
        ctl = self.bin / "systemctl"
        self.assertIn(f"--property=ExecStartPre={ctl} stop acvs.service", args)
        self.assertIn(f"--property=ExecStopPost={ctl} --no-block start acvs.service", args)
        self.assertIn("--property=RuntimeMaxSec=90s", args)
        self.assertIn("--property=TimeoutStopSec=10s", args)
        self.assertIn("--property=TimeoutStartSec=30s", args)
        self.assertIn("--unit=mpfree-play-trial.service", args)
        folder = self.folder.resolve()
        self.assertEqual(args[args.index("--") + 1:], [
            str(folder / "mpfree"), "play", "--kits", str(folder / "kits.bin"),
            "--seconds", "60", "--gain-db", "-24"])
        self.assertTrue(self.player.stat().st_mode & 0o100)
        self.assertNotEqual(self.launch(), 0)
        self.assertEqual(self.log.read_text().splitlines(), args)
        self.assertEqual(self.calls.read_text().count("run"), 1)

    def test_inactive_akai(self):
        self.assertNotEqual(self.launch(active=3), 0)
        self.assertEqual(self.calls.read_text(), "ctl is-active --quiet acvs.service\n")

    def test_empty_kits(self):
        self.kits.write_bytes(b"")
        self.assertNotEqual(self.launch(), 0)
        self.assertFalse(self.calls.exists())

    def test_linked_binary(self):
        self.player.unlink()
        self.player.symlink_to(self.kits)
        self.assertNotEqual(self.launch(), 0)
        self.assertFalse(self.calls.exists())

    def test_linked_trial_folder(self):
        (self.folder / "trial").symlink_to(self.root)
        self.assertNotEqual(self.launch(), 0)
        self.assertFalse(self.calls.exists())
        self.assertFalse(self.log.exists())

    def test_failed_service_request_is_not_retried(self):
        self.assertEqual(self.launch(result=7), 7)
        self.assertNotEqual(self.launch(), 0)
        self.assertEqual(self.calls.read_text().count("run"), 1)

    def test_five_minutes_separate_runs_and_same_second_tap(self):
        manifest = json.loads((self.script.parent / "launcher-5min.json").read_text())
        self.script = Path(shutil.copyfile(self.script, self.folder / manifest["file"]))
        self.stub("date", "echo 20261229-120000")
        self.assertEqual(self.launch(), 0)
        first = self.folder / "session-20261229-120000/player.log"
        args = first.read_text().splitlines()
        self.assertIn("--property=RuntimeMaxSec=330s", args)
        self.assertIn("--unit=mpfree-play-trial.service", args)
        self.assertIn(f"--property=ExecStopPost={self.bin / 'systemctl'} --no-block start acvs.service", args)
        self.assertEqual(args[-4:], ["--seconds", "300", "--gain-db", "-24"])
        self.assertNotEqual(self.launch(), 0)
        self.stub("date", "echo 20261229-120600")
        self.assertEqual(self.launch(), 0)
        second = self.folder / "session-20261229-120600/player.log"
        self.assertEqual(second.read_text().splitlines(), args)
        self.assertEqual(first.read_text().splitlines(), args)
        self.assertEqual(self.calls.read_text().count("run"), 2)

    def full_player(self):
        manifest = json.loads((self.script.parent / "launcher-app.json").read_text())
        dest = self.root / "Launchers" / manifest["name"]
        dest.parent.mkdir()
        self.folder.rename(dest)
        self.folder = dest
        self.script = Path(shutil.copyfile(self.script, dest / manifest["file"]))
        self.stub("date", "echo 20261229-120000")
        return self.root / "MPFree Data"

    def test_app_storage_survives_relaunch_and_uses_normal_gain(self):
        data = self.full_player()
        self.assertEqual(self.launch(), 0)
        self.assertTrue(data.is_dir())
        log = self.folder / "session-20261229-120000/player.log"
        args = log.read_text().splitlines()
        self.assertIn("--property=RuntimeMaxSec=infinity", args)
        self.assertIn(f"--property=ExecStopPost={self.bin / 'systemctl'} --no-block start acvs.service", args)
        folder = self.folder.resolve()
        self.assertEqual(args[args.index("--") + 1:], [
            str(folder / "mpfree"), "app", "--launcher", "--kits",
            str(folder / "kits.bin"), "--data", str(data.resolve()), "--gain-db", "0"])
        (data / "FORMAT").write_text("mpfree-data 1\n")
        saved = data / "library" / "Projects" / "First song"
        saved.mkdir(parents=True)
        (saved / "sample").write_bytes(b"previous sample")
        self.stub("date", "echo 20261229-130000")
        self.assertEqual(self.launch(), 0)
        self.assertEqual((saved / "sample").read_bytes(), b"previous sample")

    def test_app_rejects_foreign_folder_before_closing_akai(self):
        data = self.full_player()
        data.mkdir()
        (data / ".private").write_bytes(b"untouched")
        self.assertNotEqual(self.launch(), 0)
        self.assertNotIn("run", self.calls.read_text())
        self.assertEqual((data / ".private").read_bytes(), b"untouched")

    def test_app_rejects_linked_storage(self):
        data = self.full_player()
        data.symlink_to(self.folder)
        self.assertNotEqual(self.launch(), 0)
        self.assertNotIn("run", self.calls.read_text())


if __name__ == "__main__":
    unittest.main()
