#!/bin/sh
# VibeOS X11 Session — zero desktop bloat, straight into Rust/wgpu OLED shell

export XDG_SESSION_TYPE=x11
export LANG=en_US.UTF-8

# Set clean solid obsidian root color before VibeOS appears
xsetroot -solid "#0b0e12" 2>/dev/null || true

# Instant EN/RU keyboard toggle via Alt+Shift
setxkbmap -layout us,ru -option grp:alt_shift_toggle 2>/dev/null || true

# Start PipeWire audio stack if systemd user session did not start it yet
if command -v pipewire >/dev/null 2>&1; then
    pgrep -x pipewire >/dev/null 2>&1 || (pipewire & sleep 0.2; pipewire-pulse & wireplumber &)
fi

# Start minimal Openbox window manager (handles focus/Alt+Tab/app windows, zero taskbar)
openbox &
sleep 0.3

# Launch VibeOS fullscreen shell (auto-restart if exited unexpectedly unless rebooting)
while true; do
    /usr/local/bin/vibe-os
    rc=$?
    # Exit cleanly on explicit reboot/shutdown or clean exit
    if [ "$rc" -eq 0 ]; then
        break
    fi
    sleep 1
done
