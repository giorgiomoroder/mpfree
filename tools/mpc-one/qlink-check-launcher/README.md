# MPFree Q-Link Check

This optional MPC One diagnostic checks which lights Akai changes as Q-Link
banks advance. It leaves Akai running. It requires an existing debugfs mount,
a readable usbmon text interface and standard shell tools including sleep.
It works without the timeout command on MPC 3.11. It changes no
settings, loads no modules, and sends nothing to the controller.

1. Put only `check.sh` and then `launcher.json` in a fresh
   `Launchers/MPFree Q-Link Check` folder on the User drive. Launchers run
   as administrator. Use trusted files and storage.
2. In Akai stop playback and open Main. Tap **MPFree Q-Link Check** in Mode.
   The check runs silently. When Main reappears, wait two seconds.
   Press and release **Q-LINK** four separate times,
   about two seconds apart. Note which light comes on each time.
3. Leave the controls alone until 20 seconds have elapsed. Read `qlink.txt`
   in that folder. Repeated launches leave an existing file alone.

During the check Linux copies USB bus transfer summaries into a temporary
reader buffer. Other traffic is discarded in memory. The report records
only Q-LINK presses and releases and outgoing light CC numbers and values
(decimal), each preceded by the kernel timestamp in microseconds. It stops
logging after 4096 events at most. The usbmon text interface can truncate
long transfers, so a missing entry is inconclusive. An unavailable message
means a prerequisite was missing. No matching events can also mean the
reader failed to open.

Run `python3 tools/mpc-one/qlink-check-launcher/test_check.py` for simulated
tests. No MPC is needed.
