# Security & Transparency Policy

VibeOS is an open-source Rust shell that operates close to the Windows desktop layer. Because it uses low-level Win32 APIs and ships unsigned community binaries, we want every behavior to be 100% transparent and auditable.

## 1. Windows SmartScreen Warning

VibeOS is an independent open-source project and does not currently pay for a commercial EV Code Signing certificate. As a result, Windows Defender SmartScreen may display *"Windows protected your PC"* on first launch.

To verify the authenticity of every release starting from `v0.5.2`:
1. **Reproducible CI builds:** Release archives (`VibeOS-v*-win64.zip`) are compiled directly from this repository's public source code on GitHub-hosted `windows-latest` runners via [`.github/workflows/release.yml`](.github/workflows/release.yml).
2. **SHA-256 verification:** Every release includes `SHA256SUMS.txt` with hashes for the `.zip` archive, `vibe-os.exe`, and `vibe-watchdog.exe`. Verify locally in PowerShell:
   ```powershell
   Get-FileHash .\VibeOS-v0.5.2-win64.zip -Algorithm SHA256
   ```
3. **Build it yourself:** You can always compile from source with `cargo build --release --bins` (zero hidden dependencies, 100% Rust).

---

## 2. Safe Mode vs Live Mode

| Behavior | Safe Mode (`Start-SafeMode.bat`) | Live Mode (`Start-VibeOS.bat`) |
|---|---|---|
| Administrator / UAC prompt | **No** | Yes (required for VHDX & service pause) |
| Stops `explorer.exe` | **No** | Temporarily paused; restored on exit or crash |
| Pauses background services | **No** | 6 non-essential services (see list below) |
| Creates/mounts 50 GB `V:\` VHDX | **No** (uses `%USERPROFILE%\VibeOS\projects`) | Yes (`%USERPROFILE%\VibeOS\vibe-disk.vhdx`) |
| Watchdog safety net | Not needed | Active (`vibe-watchdog.exe`) |

**Rule of thumb:** Always try **`Start-SafeMode.bat`** first. Live Mode also automatically falls back to Safe Mode (without asking for UAC) if `vibe-watchdog.exe` is missing from the same folder.

---

## 3. Exactly What Live Mode Changes (and Restores)

When running in Live Mode, VibeOS records the previous state of every modified service to `%LOCALAPPDATA%\VibeOS\restore_state.json` **before** changing anything:

- **Temporarily paused services (configurable in `config.toml`):**
  - `WSearch` (Windows Search indexing)
  - `SysMain` (Superfetch)
  - `DiagTrack` (Connected User Experiences and Telemetry)
  - `MapsBroker` (Downloaded Maps Manager)
  - `WerSvc` (Windows Error Reporting)
  - `TabletInputService` (Touch Keyboard & Handwriting)
  - *Note: Printing (`Spooler`), networking, audio, and Windows Defender are never stopped.*
- **Process EcoQoS (`PROCESS_POWER_THROTTLING_EXECUTION_SPEED`):** Applied only to idle background browser/AI chat processes after 60s of inactivity, and removed immediately when you focus them.
- **Crash-proof recovery:**
  - `vibe-watchdog.exe` runs as an independent 0.45 MB process monitoring `vibe-os.exe`. If `vibe-os.exe` exits unexpectedly or crashes, `vibe-watchdog.exe` automatically restarts `explorer.exe` (non-elevated) and restores all previously running services.
  - Press **`Ctrl+Alt+Shift+Backspace`** at any time for immediate emergency recovery.
  - Run **`Restore-Windows.bat`** (included in every release archive) to manually restore `explorer.exe` and all services even if VibeOS is not running.

---

## 4. Why VibeOS Uses `WH_KEYBOARD_LL` (Low-Level Keyboard Hook)

VibeOS registers a Win32 `WH_KEYBOARD_LL` hook in [`src/input/hooks.rs`](src/input/hooks.rs) strictly to intercept global shell hotkeys while other apps have focus:
- Short tap of `Win` → toggle VibeOS overlay
- `Alt+1` .. `Alt+5` → launch or focus the 5 workspace slots
- `Alt+Space` → open the Command Palette
- `Ctrl+Alt+Shift+Backspace` → emergency exit and restore Windows

**Privacy guarantee:**
- VibeOS **never** logs, stores, inspects, or transmits keystrokes.
- VibeOS contains **zero telemetry, zero analytics, and zero background network beacons**. The only network activity is:
  1. Checking local OS network connectivity (`InternetGetConnectedState` / adapter check) for the HUD online indicator.
  2. Running `winget install` when **you** explicitly click an install button in Settings.

---

## 5. Reporting a Vulnerability

If you discover a security issue, privilege escalation bug, or recovery edge case, please open a private security advisory on GitHub or report it via GitHub Issues (without posting sensitive exploit details publicly if high-severity). We aim to respond within 48 hours.
