# VibeOS

**English** | [Русский](README.ru.md)

**VibeOS** is an ultra-lightweight vibecoding OS shell on top of Windows 10/11, written in **Rust** with a custom event-driven GPU engine (`wgpu` DX12 + true-sRGB WGSL SDF shaders + `glyphon`).

Built for developers on **8 GB RAM** laptops who want a zero-distraction AI coding workspace instead of Windows desktop bloat.

- **~18 MB RAM** (`WorkingSet`) & **0% CPU / 0% GPU** when idle (`ControlFlow::Wait`)
- **~5.4 MB** standalone binary — zero Electron, zero WebView, zero runtime bloat
- **Bilingual UI (English / Русский)** — auto-detects Windows locale on first launch, 1-click toggle in Settings
- **Ironclad Windows Recovery** — independent `vibe-watchdog.exe` (0.45 MB) restores `explorer.exe` and stopped services even on crash, plus a **Safe Mode** that never touches Windows

---

## Why VibeOS?

| Metric | Standard Windows 11 Desktop | VibeOS (Live Mode) |
|---|---|---|
| Shell Memory | `explorer.exe` + Search + Widgets + WebView2 | **`vibe-os.exe` ~18 MB RAM** |
| Idle CPU / GPU | Background telemetry & indexing | **0% CPU / 0% GPU** (event-driven redraw) |
| Workspace | Cluttered taskbar & notifications | **3-column OLED studio layout** (Roles · Stage · Live System Pulse) |
| Browser Profile | Heavy personal profile with 50 tabs | **Isolated `V:\chrome-profile`** on a 50 GB VHDX disk |
| Background Apps | Chrome & AI chat eat gigabytes in background | **EcoQoS RAM Diet** throttles idle Chrome/AI after 60s |

---

## Features

### 1. Custom Event-Driven Rust GPU Engine
- DirectX 12 (`wgpu` + software adapter fallback) with perceptual **true-sRGB** OLED obsidian shaders and smooth 120 FPS spring animations that drop to **0% CPU/GPU** the moment motion settles.
- Native **Bahnschrift** (DIN 1451) + **Consolas** typography via `glyphon` / `cosmic-text` with exact optical centering (never indexes all 300+ system fonts).
- **6 Studio Color Palettes** (*Sage, Amber, Cobalt, Coral, Monochrome, Lime*) and **3 Surface Materials** (*Glass, Solid, Soft Tint*).

### 2. Five Core Roles + 1-Click Silent Installer (No Browser Needed)
Switch any slot in **Settings → Apps** and install official builds silently via `winget`:
- **AI Agent (`Alt+1`)**: Antigravity, Claude Code, Codex, Cursor, Windsurf
- **Code Editor (`Alt+2`)**: VS Code, PyCharm, Zed, Cursor, Windsurf
- **Desktop AI (`Alt+3`)**: Gemini, Claude, ChatGPT, LM Studio, Cherry Studio
- **Browser (`Alt+4`)**: Chrome, Brave, Zen Browser, Comet
- **VPN & Proxy (`Alt+5`)**: Happ, Hiddify, v2rayN, AmneziaVPN
- **Dev Tools (`Settings → Dev Tools`)**: Git, GitHub CLI, Node.js LTS, Bun, uv (Python), Rust, Ollama, Windows Terminal, Figma, Bruno API

### 3. Dedicated 50 GB Dynamic Disk (`V:\`)
- Idempotently creates and mounts an expandable 50 GB VHDX (`V:\projects`, `V:\chrome-profile`, `V:\vibe-os`).
- Isolates your vibecoding projects and lightweight browser profile cleanly from your main `C:\` system drive.

### 4. Win32 Tiling, Command Palette & Guided Onboarding
- **Tiling presets**: `Focus 100%`, `Split 65/35` (Agent + Browser), `Split 50/50` (Agent + Desktop AI), floating VPN card.
- **Command Palette (`Alt+Space`)**: instant file search across `V:\projects` + built-in async micro-terminal (`git`, `cargo`, `npm`, stateful `cd`, 12s timeout).
- **Built-in 4-Step Guide** + **Live System Pulse Rail** (RAM ring chart, `V:` disk bar, online status, shortcut reference).

### 5. Safe by Design (Zero Risk to Windows)
- **Try Safe Mode first**: `vibe-os.exe --safe` runs without Admin/UAC and leaves `explorer.exe` and Windows services untouched.
- **Live Mode Protection**: saves original state atomically to `restore_state.json`, spawns `vibe-watchdog.exe` *before* stopping `explorer.exe`, and always restores `explorer.exe` with normal non-elevated (`LIMITED`) privileges.
- **Emergency Exit**: press `Ctrl+Alt+Shift+Backspace` at any time (or run `scripts/restore-windows.ps1`).

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Win` (short tap) or top-left screen corner | Summon / toggle VibeOS above any window |
| `Alt+1` .. `Alt+5` | Focus or launch: AI Agent, Code Editor, Desktop AI, Browser, VPN |
| `Alt+Space` | Command Palette & built-in micro-terminal |
| `Ctrl+Alt+Shift+Backspace` | Emergency exit & full Windows recovery |

---

## Quick Start

### Option A: Download Release Binaries
Download the latest `vibe-os.exe` and `vibe-watchdog.exe` from [GitHub Releases](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest):

```powershell
# Safe preview (no Admin required, Explorer stays running)
.\vibe-os.exe --safe

# Full VibeOS mode (mounts 50 GB V:\ disk, trims background bloat + watchdog)
.\vibe-os.exe
```

### Option B: Build from Source
Requirements: Windows 10/11 x64, Rust (edition 2024).

```powershell
# Run clippy & unit tests
cargo clippy --all-targets -- -W clippy::all
cargo test

# Build optimized release binaries
cargo build --release --bins

# Install to %USERPROFILE%\VibeOS\bin and create Desktop shortcuts
powershell -ExecutionPolicy Bypass -File .\scripts\install-vibeos.ps1
```

### Manual Windows Recovery
If you ever need to restore `explorer.exe` and Windows services manually:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\restore-windows.ps1
```

---

## License

MIT — see [LICENSE](LICENSE).
