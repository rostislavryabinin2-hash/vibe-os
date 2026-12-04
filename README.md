# VibeOS

**English** | [Русский](README.ru.md)

[![Release](https://img.shields.io/github/v/release/rostislavryabinin2-hash/vibe-os?style=flat-square&color=c4f236)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-4ce0b3?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-4d94ff?style=flat-square)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)

**VibeOS** is an ultra-lightweight vibecoding OS shell on top of Windows 10/11, built in **Rust** on a custom event-driven GPU engine (`wgpu` DX12 + true-sRGB WGSL SDF shaders + `glyphon`).

Designed for developers on **8 GB RAM** laptops who want a zero-distraction AI coding environment instead of Windows desktop bloat.

![VibeOS OLED Desktop](assets/desktop-en.png)

<p align="center">
  <img src="assets/settings-appearance-en.png" width="49%" alt="VibeOS Appearance: 6 Palettes, 3 Surface Styles, EN/RU" />
  <img src="assets/settings-apps-en.png" width="49%" alt="VibeOS Apps: 5 Core Roles with 1-Click Silent Installer" />
</p>

---

## Key Numbers

- **~18–25 MB RAM** (`WorkingSet`) & **0% CPU / 0% GPU** at idle (`ControlFlow::Wait`)
- **~5.4 MB** standalone native binary — zero Electron, zero WebView2, zero runtime bloat
- **31/31 verified `winget` packages** — swap AI agents, editors, desktop chats, browsers, VPNs, and dev tools in 1 click without opening a browser
- **Bilingual UI (English / Русский)** — auto-detects Windows locale on first launch + instant toggle in Settings
- **Safe by Design** — try **`Start-SafeMode.bat`** first (no Admin, leaves `explorer.exe` untouched); Live Mode is protected by an independent `vibe-watchdog.exe` (0.45 MB)

---

## Try It in 10 Seconds (Zero Risk)

1. Download **`VibeOS-v0.5.1-win64.zip`** from [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest) and extract it anywhere.
2. Double-click **`Start-SafeMode.bat`** to explore the full UI, themes, command palette, and 1-click installer **without Admin rights and without touching Windows**.
3. Ready for maximum RAM savings? Run **`Start-VibeOS.bat`** — mounts a dedicated **50 GB `V:\` disk (VHDX)**, starts `vibe-watchdog.exe`, pauses Windows background bloat, and keeps idle Browser/AI tabs in **EcoQoS**.
4. Click **Exit to Win** (or press **`Ctrl+Alt+Shift+Backspace`** anytime) to cleanly restore `explorer.exe` and all services.

> **Emergency recovery:** double-click **`Restore-Windows.bat`** (included in the zip) at any time to manually restore `explorer.exe` and Windows services.

---

## Why VibeOS?

| Metric | Standard Windows 11 Desktop | VibeOS (Live Mode) |
|---|---|---|
| Shell Memory | `explorer.exe` + Search + Widgets + WebView2 | **`vibe-os.exe` ~18–25 MB RAM** |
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
- Safe Mode automatically falls back to `%USERPROFILE%\VibeOS\projects` so creating and opening projects works cleanly even without Admin/VHDX.

### 4. Win32 Tiling, Command Palette & Guided Onboarding
- **Tiling presets**: `Focus 100%`, `Split 65/35` (Agent + Browser), `Split 50/50` (Agent + Desktop AI), floating VPN card, with automatic snap for freshly launched windows.
- **Command Palette (`Alt+Space`)**: instant file search + built-in async micro-terminal (`git`, `cargo`, `npm`, stateful `cd`, 12s timeout).
- **Built-in 4-Step Guide** + **Live System Pulse Rail** (RAM ring chart, `V:` disk bar, online status, shortcut reference).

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
