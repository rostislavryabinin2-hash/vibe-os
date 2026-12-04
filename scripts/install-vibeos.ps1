# Installs VibeOS binaries into C:\Users\Patriot\VibeOS\bin and creates clean Desktop shortcuts.
$ErrorActionPreference = "Stop"

$repo = "C:\Users\Patriot\.gemini\antigravity\scratch\vibe-os"
$installDir = "C:\Users\Patriot\VibeOS\bin"
$desktop = [Environment]::GetFolderPath('Desktop')

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Copy-Item -Force "$repo\target\release\vibe-os.exe" "$installDir\vibe-os.exe"
Copy-Item -Force "$repo\target\release\vibe-watchdog.exe" "$installDir\vibe-watchdog.exe"
Copy-Item -Force "$repo\scripts\restore-windows.ps1" "C:\Users\Patriot\VibeOS\restore-windows.ps1"

# Remove temporary preview exe from Desktop if present
$oldDemo = Join-Path $desktop "VibeOS-Demo.exe"
if (Test-Path $oldDemo) {
    Remove-Item -Force $oldDemo -ErrorAction SilentlyContinue
}

$wsh = New-Object -ComObject WScript.Shell

# Main VibeOS shortcut (full OS mode with UAC prompt, V:\ 50 GB mount, Explorer off + watchdog)
$scMain = $wsh.CreateShortcut((Join-Path $desktop "VibeOS.lnk"))
$scMain.TargetPath = "$installDir\vibe-os.exe"
$scMain.WorkingDirectory = $installDir
$scMain.Description = "VibeOS — чистая вайбкодинг-ОС на Rust (диск V: 50 ГБ, оптимизация Windows)"
$scMain.Save()

# Safe preview shortcut (no Explorer shutdown, no UAC)
$scSafe = $wsh.CreateShortcut((Join-Path $desktop "VibeOS (Безопасный режим).lnk"))
$scSafe.TargetPath = "$installDir\vibe-os.exe"
$scSafe.Arguments = "--safe"
$scSafe.WorkingDirectory = $installDir
$scSafe.Description = "VibeOS без отключения explorer.exe"
$scSafe.Save()

Write-Host "Installed to $installDir and created Desktop shortcuts." -ForegroundColor Green
