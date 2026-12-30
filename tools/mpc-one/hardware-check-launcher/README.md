# MPFree Hardware Check

This optional MPC One launcher takes a snapshot while Akai's app is running.
It reads Linux device names and status files. It leaves the screen, audio
streams, pads, stock app and startup settings alone.

1. On MPC 3.11, put only `check.sh` and then `launcher.json` in a new
   `Launchers/MPFree Hardware Check` folder on the User drive.
   [Launchers](https://github.com/inmusic-software/mpc-sdk/blob/main/features/code/launchers/docs/launching.md)
   run as administrator. Use trusted files and storage. If using a network
   share, protect it with a password and disable sharing before launching.
2. Stop the transport, reopen Mode and tap **MPFree Hardware Check** once.
   The menu closes. Read `hardware.txt` in the same folder afterwards.
   A second tap preserves the original report. Use a fresh folder for a new run.

The first two lines describe playback and recording on the MPC's built-in
audio device (ACVA), PCM 0, substream 0. `RUNNING` means a stream was active
at that instant, even if the transport was stopped. `closed` is a snapshot
and cannot guarantee future access. `unknown` means the check couldn't read
or recognize the status. The report does not identify the owner of a stream.

The framebuffer's virtual dimensions can include additional buffers and
differ from the visible screen. Touch and pad detection use the device names
the player expects. Presence alone tells us nothing about exclusive access
or whether input events reach MPFree.

Run `python3 tools/mpc-one/hardware-check-launcher/test_check.py` from the
repository root to test the script with simulated devices.
