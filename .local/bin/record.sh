#!/bin/bash
PIDFILE="/tmp/wf_record.pid"

if [ -f "$PIDFILE" ]; then
    PID=$(cat "$PIDFILE")
    kill -INT "$PID" 2>/dev/null
    while kill -0 "$PID" 2>/dev/null; do sleep 0.1; done
    rm -f "$PIDFILE"

    notify-send "Recording Stopped" "Saved video to ~/Videos"
else
    mkdir -p "$HOME/Videos"
    FILE="$HOME/Videos/recording_$(date +%Y-%m-%d_%H-%M-%S).mp4"

    # Record default output at 60fps with AMD VAAPI and accurate BT.709 color tags
    wf-recorder \
        -d /dev/dri/renderD128 \
        -c hevc_vaapi \
        -F "scale_vaapi=format=nv12:out_color_matrix=bt709:out_color_primaries=bt709:out_color_transfer=bt709" \
        -p qp=16 \
        -r 60 \
        --audio \
        -f "$FILE" &

    PID=$!
    sleep 0.5
    if kill -0 "$PID" 2>/dev/null; then
        echo "$PID" > "$PIDFILE"
        notify-send "Recording Started" "Recording default screen..."
    else
        notify-send -u critical "Recording Failed" "Run script in terminal to inspect error"
    fi
fi

