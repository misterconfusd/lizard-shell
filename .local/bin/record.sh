#!/bin/bash
PIDFILE="/tmp/wf_virtual.pid"
VIRT_OUT="Virtual-1"

if [ -f "$PIDFILE" ]; then
    PID=$(cat "$PIDFILE")
    kill -INT "$PID" 2>/dev/null
    while kill -0 "$PID" 2>/dev/null; do sleep 0.1; done
    rm -f "$PIDFILE"

    pkill -f "wl-mirror $VIRT_OUT"
    niri msg output "$VIRT_OUT" off
    notify-send "Recording Stopped" "Saved native 1080p60 video to ~/Videos"
else
    lsmod | grep -q "^vkms" || pkexec modprobe vkms

    mkdir -p "$HOME/Videos"
    FILE="$HOME/Videos/yt_native1080p_$(date +%Y-%m-%d_%H-%M-%S).mp4"

    # Enable Virtual-1, force 1920x1080@60, and open live mirror window
    niri msg output "$VIRT_OUT" on
    sleep 0.2
    niri msg output "$VIRT_OUT" mode "1920x1080@60.000"
    sleep 0.2
    wl-mirror "$VIRT_OUT" &

    # Record Virtual-1 at true 1:1 1080p60 using AMD hardware encoding
    wf-recorder \
        -o "$VIRT_OUT" \
        -d /dev/dri/renderD128 \
        -c hevc_vaapi \
        -F "scale_vaapi=format=nv12" \
        -r 60 \
        -p qp=16 \
        --audio \
        -f "$FILE" &

    PID=$!
    sleep 0.5
    if kill -0 "$PID" 2>/dev/null; then
        echo "$PID" > "$PIDFILE"
        notify-send "1080p Virtual Monitor Live" "Move windows to Virtual-1 to record"
    else
        pkill -f "wl-mirror $VIRT_OUT"
        niri msg output "$VIRT_OUT" off
        notify-send -u critical "Recording Failed" "Run script in terminal to inspect error"
    fi
fi

