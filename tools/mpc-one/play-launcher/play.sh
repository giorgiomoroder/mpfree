#!/bin/sh
# Timed interactive player. SAVE THE AKAI PROJECT BEFORE EVERY TAP.
# Closing acvs immediately discards unsaved edits. No boot changes.
set -euC
umask 077
cd "${AZ0X_SCRIPT_SRCDIR:?Missing launcher folder}"
dir=$(pwd -P)

# Only the five-minute tile is reusable. Keep the first trial one-shot,
# even after a failed launch. Never follow or overwrite past output.
case "${0##*/}" in
    play.sh)
        seconds=60
        log_dir=./trial
        ;;
    play-5min.sh)
        seconds=300
        stamp=$(date -u +%Y%m%d-%H%M%S)
        log_dir=./session-$stamp
        ;;
    *) exit 1 ;;
esac
mkdir "$log_dir" || exit 1
exec > "$log_dir/player.log" 2>&1
for file in ./mpfree ./kits.bin; do
    if [ -L "$file" ] || [ ! -f "$file" ] || [ ! -s "$file" ] || [ ! -r "$file" ]; then
        echo "Missing or invalid $file. Akai left running."
        exit 1
    fi
done
if [ ! -x ./mpfree ]; then chmod u+x ./mpfree; fi
[ -x ./mpfree ]
ctl=$(command -v systemctl)
case "$ctl" in /*) ;; *) exit 1 ;; esac
"$ctl" is-active --quiet acvs.service
sync

# Let systemd register the deadline and recovery *before* it closes Akai.
# A failed start, crash or timeout runs the same cleanup as a normal exit.
# Keep the service name fixed so concurrent launches cannot both take over.
exec systemd-run --unit=mpfree-play-trial.service --collect --wait --pipe \
    --service-type=exec \
    --property=TimeoutStartSec=30s \
    --property="RuntimeMaxSec=$((seconds + 30))s" \
    --property=TimeoutStopSec=10s \
    --property="ExecStartPre=$ctl stop acvs.service" \
    --property="ExecStopPost=$ctl --no-block start acvs.service" \
    -- "$dir/mpfree" play --kits "$dir/kits.bin" --seconds "$seconds" --gain-db -24 \
    < /dev/null
