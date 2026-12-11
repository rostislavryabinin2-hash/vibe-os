#!/usr/bin/env bash
# Turn any clean Arch Linux installation into VibeOS (full OLED Rust shell + Openbox + zram)
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then
    echo "Run this script as your normal user (with sudo privileges), not directly as root."
    exit 1
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_USER="$USER"

echo "[1/5] Installing VibeOS system packages via pacman..."
sudo pacman -Syu --noconfirm --needed \
    xorg-server xorg-xinit xorg-xrandr xorg-setxkbmap xf86-input-libinput \
    mesa vulkan-intel vulkan-radeon vulkan-swrast \
    openbox wmctrl xdotool alacritty chromium \
    networkmanager pipewire pipewire-pulse pipewire-alsa wireplumber \
    inter-font ttf-jetbrains-mono ttf-dejavu \
    git curl zram-generator base-devel rustup

echo "[2/5] Building native Linux vibe-os binary..."
if ! command -v cargo >/dev/null 2>&1; then
    rustup default stable
fi
(cd "$REPO_ROOT" && cargo build --release --bin vibe-os)
sudo install -Dm755 "$REPO_ROOT/target/release/vibe-os" /usr/local/bin/vibe-os

echo "[3/5] Installing Openbox & X11 VibeOS session config..."
mkdir -p "$HOME/.config/openbox" "$HOME/VibeOS/projects"
cp -f "$REPO_ROOT/linux/archiso/airootfs/etc/skel/.config/openbox/rc.xml" "$HOME/.config/openbox/rc.xml"
cp -f "$REPO_ROOT/linux/archiso/airootfs/etc/skel/.xinitrc" "$HOME/.xinitrc"
chmod 755 "$HOME/.xinitrc"

if ! grep -q 'startx' "$HOME/.bash_profile" 2>/dev/null; then
    cat "$REPO_ROOT/linux/archiso/airootfs/etc/skel/.bash_profile" >> "$HOME/.bash_profile"
fi

echo "[4/5] Enabling zram (50% RAM compressed swap) and NetworkManager..."
sudo cp -f "$REPO_ROOT/linux/archiso/airootfs/etc/systemd/zram-generator.conf" /etc/systemd/zram-generator.conf
sudo systemctl enable --now NetworkManager.service || true

echo "[5/5] Configuring TTY1 autologin for $TARGET_USER..."
sudo mkdir -p /etc/systemd/system/getty@tty1.service.d
sudo tee /etc/systemd/system/getty@tty1.service.d/autologin.conf >/dev/null <<EOF
[Service]
ExecStart=
ExecStart=-/sbin/agetty -o '-p -f -- \\u' --noclear --autologin $TARGET_USER %I \$TERM
EOF

echo ""
echo "[OK] VibeOS installed on Arch Linux! Reboot to boot straight into VibeOS: sudo systemctl reboot"
