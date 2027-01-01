"""Run the launcher with simulated ALSA, debugfs and usbmon only."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class QLinkCheck(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        src = Path(__file__).parent
        manifest = json.loads((src / "launcher.json").read_text())
        self.folder = self.root / manifest["name"]
        self.folder.mkdir()
        self.script = self.folder / manifest["file"]
        self.script.write_text((src / manifest["file"]).read_text().replace(
            "/proc/", f"{self.root}/proc/"))
        self.output = self.folder / "qlink.txt"
        self.mounts = self.put("proc/mounts", f"debugfs {self.root}/debug debugfs rw 0 0\n")
        self.put("proc/asound/card0/usbid", "1234:abcd\n")
        self.put("proc/asound/card0/usbbus", "001/001\n")
        self.put("proc/asound/card2/usbid", "09e8:0046\n")
        self.address = self.put("proc/asound/card2/usbbus", "001/002\n")
        self.mon = self.put("debug/usb/usbmon/1u", "")
        # Substitute a shorter deadline, but require the real argument to be 20.
        self.timer = self.put("sleep", f"""#!{sys.executable}
import sys, time
assert sys.argv[1:] == ['20']
time.sleep(0.2)
""")
        self.timer.chmod(0o700)
        # The MPC ships without timeout. Offer only the required applets.
        for command in ("awk", "cat"):
            (self.root / command).symlink_to(shutil.which(command))

    def put(self, name, contents):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)
        return path

    def launch(self):
        result = subprocess.run(["/bin/sh", self.script], cwd=self.root, timeout=4,
                                check=True, capture_output=True,
                                env={"PATH": str(self.root),
                                     "AZ0X_SCRIPT_SRCDIR": str(self.folder)})
        self.assertEqual(result.stdout + result.stderr, b"")

    def test_only_controller_button_and_lights(self):
        self.mon.write_text("""abc 100 C Bi:1:002:1 0 12 = 1990317f 1990007f 1990547f
abc 101 S Bo:1:002:1 -115 16 = 1bb03b01 1BB03C03 1bbf0000 2bb03102
abc 102 C Bi:1:002:1 0 4 = 19900000
abc 103 C Bi:1:002:1 0 4 = 18800000
abc 104 C Bi:1:001:1 0 4 = 1990007f
abc 105 C Bi:2:002:1 0 4 = 1990007f
abc 106 S Bo:1:002:3 0 4 = 1bb03b01
abc 107 S Bo:1:002:1 0 12 = 04f04700 04460000 04aabbcc
abc 108 C Bo:1:002:1 0 4 = 1bb03b01
abc 109 C Bi:1:002:1 0 12 = 2990007f 0990007f 19992533
abc 110 S Bo:1:002:1 0 12 = 1bb0ff00 1bb001f0 1bb10000
abc 111 S Bo:1:002:1 0 4 = 1bb00003 1bb00f03
abc 112 S Bo:1:002:1 0 4 = 1bb00f
secret invalid S Bo:1:002:1 0 4 = 1bb00003
""")
        self.launch()
        self.assertEqual(self.output.read_text().splitlines(), [
            "100 Q-LINK press", "101 CC 59 1", "101 CC 60 3",
            "102 Q-LINK release", "103 Q-LINK release", "111 CC 0 3"])
        self.output.write_text("prior")
        self.launch()
        self.assertEqual(self.output.read_text(), "prior")

    def test_low_velocity_and_second_output_endpoint(self):
        self.mon.write_text("""abc 100 C Bi:1:002:1 0 4 = 19900001
abc 101 S Bo:1:002:2 -115 8 = 1bb04303 09903c64
abc 102 C Bi:1:002:1 0 4 = 18800001
""")
        self.launch()
        self.assertEqual(self.output.read_text().splitlines(), [
            "100 Q-LINK press", "101 CC 67 3", "102 Q-LINK release"])

    def test_no_debugfs(self):
        self.mounts.write_text("")
        self.launch()
        self.assertEqual(self.output.read_text(), "Unavailable: debugfs not mounted\n")

    def test_invalid_address(self):
        self.address.write_text("000/000\n")
        self.launch()
        self.assertEqual(self.output.read_text(), "Unavailable: controller address\n")

    def test_no_usbmon(self):
        self.mon.unlink()
        self.launch()
        self.assertEqual(self.output.read_text(), "Unavailable: usbmon reader\n")

    def test_no_sleep(self):
        self.timer.unlink()
        self.launch()
        self.assertEqual(self.output.read_text(), "Unavailable: sleep\n")

    def test_silent_reader_expires(self):
        self.mon.unlink()
        os.mkfifo(self.mon)
        self.launch()
        self.assertEqual(self.output.read_text(), "No matching events\n")

    def test_symlink(self):
        self.output.symlink_to(self.root / "elsewhere")
        self.launch()
        self.assertFalse(self.output.exists())

    def test_bounded_report(self):
        self.mon.write_text("abc 101 S Bo:1:002:1 -115 4 = 1bb03403\n" * 4200)
        self.launch()
        self.assertEqual(len(self.output.read_text().splitlines()), 4096)


if __name__ == "__main__":
    unittest.main()
