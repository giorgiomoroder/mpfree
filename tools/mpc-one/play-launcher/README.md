# MPFree 60s on an original MPC One

**Save or discard your Akai project before tapping.** A tap closes Akai
immediately and loses unsaved work. The trial runs as administrator. It
tries the interactive MPFree pad player for 60 seconds at −24 dB, then
requests the return of Akai. Keep the physical volume low. You may need to
restart the MPC if the handoff fails.

This is a one-use test of [Akai's documented app switch](https://github.com/inmusic-software/mpc-sdk/blob/main/features/code/launchers/docs/launching.md#stopping-the-mpc-application)
using Launchers on MPC 3.11. It makes no firmware or boot changes. Edits
inside the trial are temporary. For an initial check that leaves Akai
running, see [Hardware Check](../hardware-check-launcher/).

## Set up

1. Use an ARMv7 Linux build of the `mpfree` player for this MPC. Verify the
   build with [MPFree Preview](../preview-launcher/) first.
2. From the repository root, render the five MPFree drum kits to a new file
   with `cargo run --locked --manifest-path rust/Cargo.toml -p mpfree-factory --example launcher_kits -- kits.bin`.
3. Use a **new** `Launchers/MPFree 60s` folder on the User drive. Copy
   `mpfree`, `kits.bin` and `play.sh`, verify the copies, and copy
   `launcher.json` last. Only use trusted storage and files. If using SMB,
   use password protection on a private network and disable sharing before
   launching. Enable Launchers and reopen Mode.

## Run once

Stop playback and save any open project. Tap **MPFree 60s** once. Check the
screen, tap a pad, listen at low volume and try the Sample tab. Press the
physical **STOP** button to finish early. During a pad recording, the first
press finishes the take. Press STOP again to exit.

The script checks for an active Akai app and registers a temporary systemd
service with a 30-second start limit, a 90-second runtime limit and a
10-second stop limit. The service closes Akai before starting MPFree.
Its cleanup asks for Akai to start again on exit, including failure and
timeout. A request to start Akai cannot guarantee its screen comes back.
Allow time for Akai to load. If recovery fails, restart the MPC.

Read `trial/player.log` in the launcher's folder after the test. The
presence of the `trial` folder prevents another tap from closing Akai
again, even if the first attempt failed. Keep the log for diagnosis. For
another test, use a fresh launcher folder after Akai has returned.

Run `python3 tools/mpc-one/play-launcher/test_play.py` on the workstation
to check the launcher arguments and safeguards with simulated commands.
