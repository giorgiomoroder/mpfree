#!/bin/sh
# Passive, one-shot MPC One Q-Link light check. Only the filtered stream
# reaches disk. Never mount debugfs, load usbmon or open a MIDI device.
set -euC
umask 077
cd "${AZ0X_SCRIPT_SRCDIR:?Missing launcher folder}"
[ ! -e qlink.txt ] && [ ! -L qlink.txt ] || exit 0
exec > qlink.txt

unavailable() {
    printf 'Unavailable: %s\n' "$1"
    exit 0
}

for tool in awk cat sleep; do
    command -v "$tool" >/dev/null 2>&1 || unavailable "$tool"
done
dfs=$(awk '$3 == "debugfs" {print $2; exit}' /proc/mounts)
[ -n "$dfs" ] || unavailable 'debugfs not mounted'
address=
for card in /proc/asound/card[0-9]*; do
    [ -r "$card/usbid" ] && [ -r "$card/usbbus" ] || continue
    read -r id < "$card/usbid" || continue
    [ "$id" = '09e8:0046' ] || continue
    [ -z "$address" ] || unavailable 'ambiguous controller'
    read -r address < "$card/usbbus" || unavailable 'controller address'
done
case "$address" in
    [0-9][0-9][0-9]/[0-9][0-9][0-9]) ;;
    *) unavailable 'MPC One controller' ;;
esac
bus=${address%%/*}
bus=${bus#0}
bus=${bus#0}
dev=${address##*/}
[ "$bus" != 0 ] && [ "$dev" != 000 ] || unavailable 'controller address'
mon="$dfs/usb/usbmon/${bus}u"
[ -r "$mon" ] || unavailable 'usbmon reader'

# MPC One 3.11 lacks timeout. Keep the deadline independent of incoming
# events. Stop and reap only our reader on expiry or early shell exit.
stop_reader() {
    kill "$reader" 2>/dev/null || :
    wait "$reader" 2>/dev/null || :
}
read_bus() (
    cat "$mon" 2>/dev/null &
    reader=$!
    trap 'stop_reader; exit 1' HUP INT TERM
    sleep 20 || :
    stop_reader
)

# usbmon 1u records are timestamped in microseconds.
# Accept only bulk IN 1 or OUT 1/2, cable 1, channel 1 and complete events.
read_bus | awk -v device="$bus:$dev:" '
function byte(s) {
    return (index(hex,substr(s,1,1))-1)*16 + index(hex,substr(s,2,1))-1
}
BEGIN { hex="0123456789abcdef" }
$2 ~ /^[0-9]+$/ && $7 == "=" && $6 ~ /^[0-9]+$/ && $6 <= 64 && $6 % 4 == 0 {
    incoming = ($3 == "C" && $4 == "Bi:" device "1" && $5 == "0")
    out_ep = ($4 == "Bo:" device "1" || $4 == "Bo:" device "2")
    outgoing = ($3 == "S" && out_ep && ($5 == "-115" || $5 == "0"))
    if (!incoming && !outgoing) next
    for (i=8; i<=NF && (i-7)*4 <= $6; i++) {
        word=tolower($i)
        if (length(word) != 8 || word !~ /^[0-9a-f]+$/) break
        if (incoming && word ~ /^(1990|1880)00[0-7][0-9a-f]$/) {
            pressed = (substr(word,1,4) == "1990" && substr(word,7,2) != "00")
            print $2, "Q-LINK", (pressed ? "press" : "release")
            seen++
        } else if (outgoing && word ~ /^1bb0[0-7][0-9a-f][0-7][0-9a-f]$/) {
            print $2, "CC", byte(substr(word,5,2)), byte(substr(word,7,2))
            seen++
        }
        if (seen >= 4096) exit
    }
}
END { if (!seen) print "No matching events" }
'
