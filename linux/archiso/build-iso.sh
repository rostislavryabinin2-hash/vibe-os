#!/usr/bin/env bash
# Builds a bootable VibeOS Arch Linux ISO (UEFI + BIOS) using official archiso releng as base.
# Expected environment: Arch Linux host or archlinux:latest container with `archiso` installed.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VIBE_BIN="${1:-$REPO_ROOT/target/release/vibe-os}"
OUT_DIR="${2:-$REPO_ROOT/dist}"
VERSION="${3:-0.6.0}"

if [ ! -f "$VIBE_BIN" ]; then
    echo "[ERROR] Compiled Linux binary not found at: $VIBE_BIN"
    echo "Run: cargo build --release --bin vibe-os"
    exit 1
fi

if ! command -v mkarchiso >/dev/null 2>&1; then
    echo "[ERROR] mkarchiso not found. Install archiso first: pacman -S --noconfirm archiso"
    exit 1
fi

WORK_BASE="/tmp/vibeos-archiso-work"
PROFILE_DIR="$WORK_BASE/profile"
BUILD_WORK="$WORK_BASE/work"

rm -rf "$WORK_BASE"
mkdir -p "$PROFILE_DIR" "$BUILD_WORK" "$OUT_DIR"

echo "[1/5] Copying official ArchISO releng profile..."
cp -a /usr/share/archiso/configs/releng/. "$PROFILE_DIR/"

echo "[2/5] Merging VibeOS packages..."
grep -Ev '^\s*(#|$)' "$REPO_ROOT/linux/archiso/packages.extra.x86_64" >> "$PROFILE_DIR/packages.x86_64"
# Deduplicate package list while keeping order
awk '!seen[$0]++' "$PROFILE_DIR/packages.x86_64" > "$PROFILE_DIR/packages.x86_64.tmp"
mv "$PROFILE_DIR/packages.x86_64.tmp" "$PROFILE_DIR/packages.x86_64"

echo "[3/5] Applying VibeOS airootfs overlay & binary..."
cp -a "$REPO_ROOT/linux/archiso/airootfs/." "$PROFILE_DIR/airootfs/"
install -Dm755 "$VIBE_BIN" "$PROFILE_DIR/airootfs/usr/local/bin/vibe-os"
chmod 755 "$PROFILE_DIR/airootfs/usr/local/bin/vibe-install"
chmod 755 "$PROFILE_DIR/airootfs/etc/skel/.xinitrc"

# Configure live user `vibe` (password: vibe) + locales + NetworkManager
cat > "$PROFILE_DIR/airootfs/etc/hostname" <<'EOF'
vibeos
EOF

cat > "$PROFILE_DIR/airootfs/etc/locale.gen" <<'EOF'
en_US.UTF-8 UTF-8
ru_RU.UTF-8 UTF-8
EOF

cat > "$PROFILE_DIR/airootfs/etc/locale.conf" <<'EOF'
LANG=en_US.UTF-8
EOF

# Create `vibe` user in live image via systemd-sysusers + pre-seeded passwd/group/shadow
if ! grep -q '^vibe:' "$PROFILE_DIR/airootfs/etc/passwd"; then
    echo 'vibe:x:1000:1000:VibeOS User:/home/vibe:/bin/bash' >> "$PROFILE_DIR/airootfs/etc/passwd"
fi
if ! grep -q '^vibe:' "$PROFILE_DIR/airootfs/etc/group"; then
    echo 'vibe:x:1000:' >> "$PROFILE_DIR/airootfs/etc/group"
fi
if grep -q '^wheel:' "$PROFILE_DIR/airootfs/etc/group"; then
    sed -i 's/^wheel:\([^:]*\):\([^:]*\):\(.*\)$/wheel:\1:\2:\3,vibe/; s/:,/: /; s/: /:/' "$PROFILE_DIR/airootfs/etc/group"
else
    echo 'wheel:x:998:vibe' >> "$PROFILE_DIR/airootfs/etc/group"
fi
# Passwordless / default password hash for `vibe` ("vibe")
VIBE_HASH=$(openssl passwd -6 vibe)
if ! grep -q '^vibe:' "$PROFILE_DIR/airootfs/etc/shadow"; then
    echo "vibe:${VIBE_HASH}:19900:0:99999:7:::" >> "$PROFILE_DIR/airootfs/etc/shadow"
fi
if ! grep -q '^vibe:' "$PROFILE_DIR/airootfs/etc/gshadow"; then
    echo 'vibe:!::' >> "$PROFILE_DIR/airootfs/etc/gshadow"
fi

# Populate /home/vibe from /etc/skel inside airootfs
mkdir -p "$PROFILE_DIR/airootfs/home/vibe/VibeOS/projects"
cp -a "$PROFILE_DIR/airootfs/etc/skel/." "$PROFILE_DIR/airootfs/home/vibe/"

# Enable NetworkManager and fix /home/vibe ownership on first boot
mkdir -p "$PROFILE_DIR/airootfs/etc/systemd/system/multi-user.target.wants"
ln -sf /usr/lib/systemd/system/NetworkManager.service \
    "$PROFILE_DIR/airootfs/etc/systemd/system/multi-user.target.wants/NetworkManager.service"

cat > "$PROFILE_DIR/airootfs/etc/systemd/system/vibeos-firstboot.service" <<'EOF'
[Unit]
Description=VibeOS Live Home Ownership & Locale Init
Before=getty@tty1.service

[Service]
Type=oneshot
ExecStart=/bin/sh -c 'chown -R 1000:1000 /home/vibe; chmod 755 /home/vibe/.xinitrc; locale-gen >/dev/null 2>&1 || true'

[Install]
WantedBy=multi-user.target
EOF
ln -sf /etc/systemd/system/vibeos-firstboot.service \
    "$PROFILE_DIR/airootfs/etc/systemd/system/multi-user.target.wants/vibeos-firstboot.service"

echo "[4/5] Customizing profiledef.sh..."
sed -i "s/^iso_name=.*/iso_name=\"vibeos\"/" "$PROFILE_DIR/profiledef.sh"
sed -i "s/^iso_label=.*/iso_label=\"VIBEOS_ARCH\"/" "$PROFILE_DIR/profiledef.sh"
sed -i "s/^iso_publisher=.*/iso_publisher=\"VibeOS <https:\/\/github.com\/rostislavryabinin2-hash\/vibe-os>\"/" "$PROFILE_DIR/profiledef.sh"
sed -i "s/^iso_application=.*/iso_application=\"VibeOS Arch Linux Live\/Install ISO\"/" "$PROFILE_DIR/profiledef.sh"
sed -i "s/^iso_version=.*/iso_version=\"${VERSION}\"/" "$PROFILE_DIR/profiledef.sh"

# Ensure executable permissions in profiledef.sh
cat >> "$PROFILE_DIR/profiledef.sh" <<'EOF'

file_permissions["/usr/local/bin/vibe-os"]="0:0:755"
file_permissions["/usr/local/bin/vibe-install"]="0:0:755"
file_permissions["/etc/sudoers.d/vibe"]="0:0:440"
file_permissions["/etc/skel/.xinitrc"]="0:0:755"
file_permissions["/home/vibe/.xinitrc"]="1000:1000:755"
EOF

echo "[5/5] Building bootable ISO with mkarchiso..."
mkarchiso -v -w "$BUILD_WORK" -o "$OUT_DIR" "$PROFILE_DIR"

BUILT_ISO=$(ls -t "$OUT_DIR"/vibeos-*.iso | head -n 1)
FINAL_ISO="$OUT_DIR/VibeOS-v${VERSION}-arch-x86_64.iso"
if [ -n "$BUILT_ISO" ] && [ "$BUILT_ISO" != "$FINAL_ISO" ]; then
    mv "$BUILT_ISO" "$FINAL_ISO"
fi
echo "[OK] Built bootable ISO: $FINAL_ISO ($(du -h "$FINAL_ISO" | cut -f1))"
