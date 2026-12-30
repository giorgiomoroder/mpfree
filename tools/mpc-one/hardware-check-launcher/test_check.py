"""Exercise the launcher against fixtures without reading any real devices."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest


class HardwareCheck(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.folder = self.root / "MPFree Hardware Check"
        self.folder.mkdir()
        src = Path(__file__).parent
        manifest = json.loads((src / "launcher.json").read_text())
        self.script = self.folder / manifest["file"]
        script = (src / manifest["file"]).read_text()
        for name in ("sys", "proc", "dev"):
            script = script.replace(f"/{name}/", f"{self.root}/{name}/")
        self.script.write_text(script)
        self.output = self.folder / "hardware.txt"

    def put(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)

    def launch(self):
        subprocess.run(["/bin/sh", self.script], check=True, cwd=self.root,
                       env={"PATH": "/bin:/usr/bin", "AZ0X_SCRIPT_SRCDIR": str(self.folder)})

    def test_running_and_closed(self):
        self.put("proc/asound/card0/id", "Other\n")
        self.put("proc/asound/card1/id", "ACVA\n")
        self.put("proc/asound/card1/pcm0p/sub0/status", "state: RUNNING\nowner_pid: 5678\n")
        self.put("proc/asound/card1/pcm0c/sub0/status", "closed\n")
        self.put("sys/class/input/event3/device/name", "ILI2117 Touch\n")
        self.put("sys/class/graphics/fb0/virtual_size", "800,2560\n")
        self.put("proc/asound/cards", " 2 [MPCOne  ]: USB-Audio - MPC One\n")
        self.put("dev/snd/midiC2D0", "")
        self.launch()
        self.assertEqual(self.output.read_text().splitlines(), [
            "ACVA playback: RUNNING", "ACVA capture: closed",
            "Framebuffer virtual size: 800,2560", "Touchscreen: present",
            "Pad controller: present"])
        self.output.write_text("previous")
        self.launch()
        self.assertEqual(self.output.read_text(), "previous")

    def test_absent_devices_and_unrelated_midi(self):
        self.put("proc/asound/cards", " 2 [MPCOne ]: USB-Audio - MPC One\n")
        self.put("dev/snd/midiC1D0", "")
        self.launch()
        text = self.output.read_text()
        self.assertEqual(text.count("unknown"), 3)
        self.assertEqual(text.count("not detected"), 2)

    def test_refuse_redirected_output(self):
        self.output.symlink_to(self.root / "other")
        self.launch()
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
