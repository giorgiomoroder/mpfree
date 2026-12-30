#!/bin/sh
# Interactive player. SAVE THE AKAI PROJECT BEFORE EVERY TAP.
# Closing acvs immediately discards unsaved edits. No boot changes.
set -euC
umask 077
cd "${AZ0X_SCRIPT_SRCDIR:?Missing launcher folder}"
dir=$(pwd -P)

# Keep the first trial one-shot,
# even after a failed launch. Never follow or overwrite past output.
case "${0##*/}" in
    play.sh)
        seconds=60
        log_dir=./trial
        ;;
    play-5min.sh|mpfree.sh)
        case "${0##*/}" in
            play-5min.sh) seconds=300 ;;
            mpfree.sh) seconds=0 ;;
        esac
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
if [ "$seconds" -eq 0 ]; then
    # Project files live outside the launcher so updates leave them alone.
    # Only use a dedicated folder on this same drive. Never adopt another
    # folder with content, follow symlinks, or replace a previous save.
    launchers=${dir%/*}
    [ "${launchers##*/}" = Launchers ] || exit 1
    data="${launchers%/*}/MPFree Data"
    [ ! -L "$data" ] || exit 1
    if [ ! -e "$data" ]; then mkdir "$data"; fi
    [ -d "$data" ] && [ -w "$data" ] || exit 1
    if [ -f "$data/FORMAT" ] && [ ! -L "$data/FORMAT" ]; then
        read -r version < "$data/FORMAT"
        [ "$version" = 'mpfree-data 1' ] || exit 1
    else
        for item in "$data"/* "$data"/.[!.]* "$data"/..?*; do
            if [ -e "$item" ] || [ -L "$item" ]; then
                echo 'Unrecognized MPFree Data folder. Akai left running.'
                exit 1
            fi
        done
    fi
    runtime=infinity
    set -- "$dir/mpfree" app --launcher --kits "$dir/kits.bin" --data "$data" --gain-db 0
else
    runtime=$((seconds + 30))s
    set -- "$dir/mpfree" play --kits "$dir/kits.bin" --seconds "$seconds" --gain-db -24
fi
sync

# Let systemd register the deadline and recovery *before* it closes Akai.
# A failed start, crash or timeout runs the same cleanup as a normal exit.
# Keep the service name fixed so concurrent launches cannot both take over.
exec systemd-run --unit=mpfree-play-trial.service --collect --wait --pipe \
    --service-type=exec \
    --property=TimeoutStartSec=30s \
    --property="RuntimeMaxSec=$runtime" \
    --property=TimeoutStopSec=10s \
    --property="ExecStartPre=$ctl stop acvs.service" \
    --property="ExecStopPost=$ctl --no-block start acvs.service" \
    -- "$@" \
    < /dev/null
