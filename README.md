# VibeOS

**English** | [Русский](README.ru.md) | [Security & Transparency](SECURITY.md)

[![CI](https://img.shields.io/github/actions/workflow/status/rostislavryabinin2-hash/vibe-os/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/rostislavryabinin2-hash/vibe-os/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/rostislavryabinin2-hash/vibe-os?style=flat-square&color=c4f236)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-4ce0b3?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Arch%20Linux%20ISO%20%7C%20Windows%2010%2F11-4d94ff?style=flat-square)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)

**VibeOS** is an ultra-lightweight vibecoding OS built in **Rust** on a custom event-driven GPU engine (`wgpu` Vulkan/GLES/DX12 + true-sRGB WGSL SDF shaders + `glyphon`).

Available **both** as a **true standalone 2nd OS (bootable Arch Linux Live/Dual-Boot ISO)** (~300 MB total OS RAM) and as a **Windows 10/11 desktop shell** — designed for developers on **8 GB RAM** laptops.

![VibeOS Live Tour](assets/demo.gif)

<p align="center">
  <img src="assets/desktop-en.png" width="100%" alt="VibeOS OLED Desktop" />
</p>
<p align="center">
  <img src="assets/settings-appearance-en.png" width="49%" alt="VibeOS Appearance: 6 Palettes, 3 Surface Styles, EN/RU" />
  <img src="assets/settings-apps-en.png" width="49%" alt="VibeOS Apps: 5 Core Roles with 1-Click Silent Installer" />
</p>

---

## Key Numbers

- **~4–25 MB active Working Set at idle** & **0% CPU / 0% GPU** (`ControlFlow::Wait`, zero Electron/WebView2; DX12 driver commit is reserved separately by Windows)
- **~5.4 MB** standalone native Rust binary — built reproducibly in GitHub Actions with `SHA256SUMS.txt`
- **31/31 verified `winget` packages** — swap AI agents, editors, desktop chats, browsers, VPNs, and dev tools in 1 click without opening a browser
- **Bilingual UI (English / Русский)** — auto-detects Windows locale on first launch + instant toggle in Settings
- **Safe by Design** — try **`Start-SafeMode.bat`** first (no Admin, leaves `explorer.exe` untouched); Live Mode is protected by an independent `vibe-watchdog.exe` (0.45 MB)

---

## Option 1: Standalone 2nd OS (Arch Linux Live USB / Dual-Boot)

1. Download **`VibeOS-v0.6.0-arch-x86_64.iso`** from [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest).
2. Flash it to a USB stick using **Ventoy**, **Rufus**, or **BalenaEtcher** and boot from USB (UEFI or Legacy BIOS).
3. You drop straight into the **VibeOS OLED desktop** in ~5 seconds — zero GNOME/KDE bloat (~300 MB total OS RAM, `zram` swap enabled, Intel/AMD Vulkan + GLES, PipeWire audio, NetworkManager **Wi-Fi** via 1-click button, Inter + JetBrains Mono fonts, Chromium + Alacritty preinstalled).
4. **Install permanently alongside Windows (Dual-Boot):** press **`Alt+Space`** and run `alacritty -e sudo vibe-install` — formats only your dedicated Linux partition, keeps Windows & EFI untouched, and installs `GRUB + os-prober` so you can pick **VibeOS** or **Windows** at boot.
5. Already on Arch Linux? Run `./linux/install-vibeos-arch.sh` to turn any clean Arch install into VibeOS.

---

## Option 2: Try on Windows 10/11 in 10 Seconds (Zero Risk)

1. Download **`VibeOS-v0.6.0-win64.zip`** (and optionally `SHA256SUMS.txt`) from [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest) and extract it anywhere.
2. Double-click **`Start-SafeMode.bat`** to explore the full UI, 6 palettes, command palette, and 1-click installer **without Admin rights and without touching Windows**.
3. Ready for maximum RAM savings? Run **`Start-VibeOS.bat`** — mounts a dedicated **50 GB `V:\` disk (VHDX)**, starts `vibe-watchdog.exe`, pauses 6 non-essential Windows background services, and keeps idle Browser/AI tabs in **EcoQoS**.
4. Click **Exit to Win** (or press **`Ctrl+Alt+Shift+Backspace`** anytime) to cleanly restore `explorer.exe` and all services.

> **Emergency recovery:** double-click **`Restore-Windows.bat`** (included in the zip) at any time to manually restore `explorer.exe` and Windows services.

---

## Windows SmartScreen & Live Mode Transparency

Because VibeOS is an independent open-source project without a commercial EV code-signing certificate, Windows SmartScreen may show *"Windows protected your PC"* on first launch.

- **Verifiable CI builds:** Every release starting from `v0.5.2` is compiled directly from this repo's source code via [`.github/workflows/release.yml`](.github/workflows/release.yml) and ships with **`SHA256SUMS.txt`**.
- **Exact services paused in Live Mode only:** `WSearch`, `SysMain`, `DiagTrack`, `MapsBroker`, `WerSvc`, `TabletInputService`. Printing (`Spooler`), networking, audio, and Windows Defender are **never** touched, and every paused service is recorded to `restore_state.json` and restored on exit or crash.
- **Why `WH_KEYBOARD_LL` is used:** Exclusively for global shell hotkeys (`Win`, `Alt+1..5`, `Alt+Space`, `Ctrl+Alt+Shift+Backspace`). Zero keystroke logging, zero telemetry, zero background beacons.
- Full technical breakdown: [**SECURITY.md**](SECURITY.md).

---

## Why VibeOS?

| Metric | Standard Windows 11 Desktop | VibeOS (Live Mode) |
|---|---|---|
| Shell Idle Footprint | `explorer.exe` + Search + Widgets + WebView2 | **`vibe-os.exe` ~4–25 MB idle Working Set** (zero Electron/WebView2) |
| Idle CPU / GPU | Background telemetry & indexing | **0% CPU / 0% GPU** (event-driven redraw) |
| Workspace | Cluttered taskbar & notifications | **3-column OLED studio layout** (Roles · Stage · Live System Pulse) |
| Browser Profile | Heavy personal profile with 50 tabs | **Isolated `V:\chrome-profile`** on a 50 GB VHDX disk |
| Background Apps | Chrome & AI chat eat gigabytes in background | **EcoQoS RAM Diet** throttles idle Chrome/AI after 60s |

---

## Features

### 1. Custom Event-Driven Rust GPU Engine
- DirectX 12 (`wgpu` + software adapter fallback) with perceptual **true-sRGB** OLED obsidian shaders and smooth 120 FPS spring physics that drops to **0% CPU/GPU** the moment motion settles.
- Native **Bahnschrift** (DIN 1451) + **Consolas** typography via `glyphon` / `cosmic-text` with exact optical centering (never indexes all 300+ system fonts).
- **6 Studio Color Palettes** (*Sage, Amber, Cobalt, Coral, Monochrome, Lime*) and **3 Surface Materials** (*Glass, Solid, Soft Tint*).

### 2. Five Core Roles + 1-Click Silent Installer (No Browser Needed)
Switch any slot in **Settings → Apps** and install verified official packages silently via `winget`:
- **AI Agent (`Alt+1`)**: Antigravity, Claude Code, Codex, Cursor, Windsurf
- **Code Editor (`Alt+2`)**: VS Code, PyCharm, Zed, Cursor, Windsurf
- **Desktop AI (`Alt+3`)**: Gemini, Claude, ChatGPT, LM Studio, Cherry Studio
- **Browser (`Alt+4`)**: Chrome, Brave, Zen Browser, Comet
- **VPN & Proxy (`Alt+5`)**: Happ, Hiddify, v2rayN, AmneziaVPN
- **Dev Tools (`Settings → Dev Tools`)**: Git, GitHub CLI, Node.js LTS, Bun, uv (Python), Rust, Ollama, Windows Terminal, Figma, Bruno API

### 3. Dedicated 50 GB Dynamic Disk (`V:\`) + Safe Mode Fallback
- Live Mode idempotently creates and mounts an expandable 50 GB VHDX (`V:\projects`, `V:\chrome-profile`, `V:\vibe-os`).
- Safe Mode automatically falls back to `%USERPROFILE%\VibeOS\projects` so creating, scrolling, and opening projects works cleanly even without Admin/VHDX.

### 4. Win32 Tiling, Command Palette & Laptop Essentials
- **Tiling presets**: `Focus 100%`, `Split 65/35` (Agent + Browser), `Split 50/50` (Agent + Desktop AI), floating VPN card, with automatic snap for freshly launched windows.
- **Command Palette (`Alt+Space`)**: instant file search + built-in async micro-terminal (`git`, `cargo`, `npm`, stateful `cd`, 12s timeout).
- **Live System Pulse Rail**: RAM ring chart, `V:` disk bar, online status + 1-click **Wi-Fi** button, laptop **battery indicator**, and built-in 4-step guide.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Win` (short tap) or top-left screen corner | Summon / toggle VibeOS above any window |
| `Alt+1` .. `Alt+5` | Focus or launch: AI Agent, Code Editor, Desktop AI, Browser, VPN |
| `Alt+Space` | Command Palette & built-in micro-terminal |
| `Ctrl+Alt+Shift+Backspace` | Emergency exit & full Windows recovery |

---

## Build from Source

Requirements: Windows 10/11 x64, Rust (edition 2024).

```powershell
# Run clippy & all unit tests
cargo clippy --all-targets -- -W clippy::all
cargo test

# Build optimized release binaries
cargo build --release --bins

# Install to %USERPROFILE%\VibeOS\bin and create Desktop shortcuts
powershell -ExecutionPolicy Bypass -File .\scripts\install-vibeos.ps1
```

---

## License

MIT — see [LICENSE](LICENSE).
