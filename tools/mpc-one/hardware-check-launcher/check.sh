#!/bin/sh
# Read only kernel audio status and device names. Never open a device,
# touch the stock app, or collect serial numbers, process IDs or user data.
set -euC
cd "${AZ0X_SCRIPT_SRCDIR:?Missing launcher folder}"
[ ! -e hardware.txt ] && [ ! -L hardware.txt ] || exit 0

pcm_state() {
    if [ -r "$1" ] && read -r key value < "$1"; then
        case "$key" in
            closed) echo closed; return ;;
            state:)
                case "$value" in
                    OPEN|SETUP|PREPARED|RUNNING|XRUN|DRAINING|PAUSED|SUSPENDED|DISCONNECTED)
                        echo "$value"; return ;;
                esac ;;
        esac
    fi
    echo unknown
}

report() {
    playback=unknown
    capture=unknown
    for id in /proc/asound/card[0-9]*/id; do
        [ -r "$id" ] || continue
        if read -r card < "$id" && [ "$card" = ACVA ]; then
            playback=$(pcm_state "${id%/id}/pcm0p/sub0/status")
            capture=$(pcm_state "${id%/id}/pcm0c/sub0/status")
            break
        fi
    done
    printf 'ACVA playback: %s\nACVA capture: %s\n' "$playback" "$capture"

    size=unknown
    if [ -r /sys/class/graphics/fb0/virtual_size ] &&
        read -r pixels < /sys/class/graphics/fb0/virtual_size; then
        case "$pixels" in
            *[!0-9,]*) ;;
            *,*) size=$pixels ;;
        esac
    fi
    printf 'Framebuffer virtual size: %s\n' "$size"

    touch='not detected'
    for name in /sys/class/input/event*/device/name; do
        [ -r "$name" ] || continue
        if grep -qi 'ili2117' "$name"; then touch=present; break; fi
    done
    printf 'Touchscreen: %s\n' "$touch"

    pads='not detected'
    for midi in /dev/snd/midiC[0-9]*D0; do
        [ -e "$midi" ] || continue
        number=${midi##*midiC}
        number=${number%D0}
        case "$number" in ''|*[!0-9]*) continue ;; esac
        if grep -qi "^[[:space:]]*$number[[:space:]]*\[.*MPC[ _]One" /proc/asound/cards; then
            pads=present
            break
        fi
    done
    printf 'Pad controller: %s\n' "$pads"
}

report > hardware.txt
