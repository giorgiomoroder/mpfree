# MPFree on an original MPC One running MPC 3.11

**Save your Akai project before every launch.** Tapping the tile immediately
closes Akai and discards unsaved edits. **Turn down the MPC and speakers
before launching.** The full player's master now starts at **0 dB**, 6 dB
above the previous version and 30 dB above the timed trials.

These optional launchers use [Akai's documented app switch](https://github.com/inmusic-software/mpc-sdk/blob/main/features/code/launchers/docs/launching.md#stopping-the-mpc-application).
They leave firmware and boot settings alone. The USB creator and its
3.10.1 startup instructions are a separate way to run MPFree.

## Display

The red startup screen shows the app version, the current loading step and a
progress bar. It ignores touches until the app is ready. If startup fails,
the error stays on screen.

The default theme uses amber and bitmap lettering across the player. Open
**Prefs → Appearance → Screen and lights → Desaturate** to shift the text
toward warm white and darken the background while keeping amber highlights.

## Play and save

1. Save in Akai, stop playback and open **Mode → MPFree**. Choose a kit
   with the wheel or touchscreen. Tap a pad and slowly raise the volume.
   Browser auditions have their own level.
2. **STOP** stops the transport. **SHIFT + BROWSE** saves the project.
   Wait for confirmation. The first save gets a name like **Project 1**.
   Use **BROWSE → Projects** to open it. Use Save as to name a copy.
3. **SHIFT + STOP** stops playback and opens the exit screen. Choose
   **Return to Akai**. If the project has unsaved changes, choose
   **Save and exit** to keep them. Cancel to stay in MPFree. If saving
   fails, cancel and check storage before leaving.

The full player has no session timer. It creates **MPFree Data** at the
top level of the launcher's drive. Projects live under
`MPFree Data/library/Projects`. Settings, recordings and samples also
live under **MPFree Data**. Back up this whole folder while the player is
closed. Update the launcher separately. Check free space before recording
long takes. Some screens still call the primary project drive the USB stick.

## Set up

Launchers run as administrator. Only install trusted code. Use password
protection on a private network for SMB transfers. Disable sharing when
you finish transferring files. The full launcher skips the USB first-run
setup and scanning for native plugins on the shared drive.

1. Use a static ARMv7 Linux build of this fork's `mpfree` player. The
   full player requires `app --launcher` support. You can check the build
   with [MPFree Preview](../preview-launcher/) and run the optional
   [Hardware Check](../hardware-check-launcher/) with Akai still open.
2. From the repository root, render the five MPFree drum kits to a new file
   with `cargo run --locked --manifest-path rust/Cargo.toml -p mpfree-factory --example launcher_kits -- kits.bin`.
3. Choose one row below. Create a new folder of that name under
   `Launchers` on the User drive. Copy `mpfree`, `kits.bin` and the
   indicated script. Verify them and copy the manifest as
   `launcher.json` last. Enable Launchers and reopen Mode.

| Folder and tile | Copy `play.sh` as | Manifest source | Session | Starting level |
| --- | --- | --- | --- | --- |
| MPFree | `mpfree.sh` | `launcher-app.json` | Open-ended with saving | 0 dB |
| MPFree 60s | `play.sh` | `launcher.json` | Single use | −30 dB |
| MPFree 5 min | `play-5min.sh` | `launcher-5min.json` | Repeatable trial | −30 dB |

The regular USB version starts at −6 dB. The two timed trials cap gain
at −24 dB. Their edits are temporary.
**STOP** exits a trial early. During pad recording press it once to
finish the take and again to exit.

## Recovery and logs

The script checks for an active Akai app and registers a temporary systemd
service. The service closes Akai before starting MPFree. Cleanup requests
Akai on normal exit, failed startup or a crash. Both trials also have
a runtime limit 30 seconds longer than the play time. The full player can
run indefinitely. If it freezes or Akai fails to return, you may need
to restart the MPC. Unsaved edits may be lost.

Read `session-YYYYMMDD-HHMMSS/player.log` under the launcher's folder
after each run. The 60-second test uses `trial/player.log` and leaves
the folder in place to prevent a second launch. All three tiles share
one service name to prevent overlapping sessions.

On the full launcher, look for `output check` in that log. For roughly the
first five minutes of playback it reports each channel's peak and loudest 100 ms RMS
in roughly three-second intervals. Idle intervals after the first are
skipped. The readings use the final digital samples offered to playback,
including browser preview and output mute. They cannot measure the rear
volume knob, cable or speaker. The log also shows the current master fader
and the highest live pad velocity in the interval, including repeats and
arpeggios. Full Level and the pad curve can change the reported velocity.
No sound is generated or recorded by this check.

Run `python3 tools/mpc-one/play-launcher/test_play.py` on the workstation
to check launcher arguments and safeguards with simulated commands.
