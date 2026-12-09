#!/bin/bash

if pgrep -f "gpu-screen-recorder -w" >/dev/null; then
    pkill -SIGINT -f "gpu-screen-recorder -w"
    while pgrep -f "gpu-screen-recorder -w" >/dev/null; do sleep 0.1; done
    notify-send "Recording Stopped" "Saved 60fps video to ~/Videos"
    exit 0
fi

mkdir -p "$HOME/Videos"
FILE="$HOME/Videos/recording_$(date +%Y-%m-%d_%H-%M-%S).mp4"

notify-send "Recording Started" "Recording 60fps screen..."

gpu-screen-recorder \
    -w screen \
    -f 60 \
    -k hevc \
    -q very_high \
    -cr full \
    -a default_output \
    -o "$FILE"

