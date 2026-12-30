# MPFree Preview on the original MPC One

This is an offline check of the ARM player on MPC 3.11. It builds a demo kit in memory, presses **To keys** in the Sample editor, checks that the sound covers the keyboard and draws a single frame. It leaves the stock app running. It never opens the display, pads, MIDI or audio hardware. The preview does not establish whether the playable app can run alongside the stock app.

Put the static ARMv7 build of `mpfree`, `preview.sh` and `launcher.json` together in a new `Launchers/MPFree Preview` folder on the MPC's User drive. Copy the manifest last. Use only trusted files. Launchers run as administrator and the script grants the owner execute permission on its own copy of `mpfree` if needed. If transferring over SMB, use a password and a trusted network. Eject the share and turn sharing off before running the launcher.

With Launchers enabled, open the Mode menu and tap **MPFree Preview** once. The menu closes. Read `sampler.png` and `preview.log` in the same folder afterwards. A second tap leaves them alone. For a new run use a fresh folder. To remove the preview remove just its folder with the process finished. No firmware or startup changes are required.

[Akai launcher documentation](https://github.com/inmusic-software/mpc-sdk/blob/main/features/code/launchers/README.md)
