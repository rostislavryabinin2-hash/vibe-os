# Installs VibeOS binaries into %USERPROFILE%\VibeOS\bin and creates clean Desktop shortcuts.
$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
$baseDir = Join-Path $env:USERPROFILE "VibeOS"
$installDir = Join-Path $baseDir "bin"
$desktop = [Environment]::GetFolderPath('Desktop')

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Copy-Item -Force "$repo\target\release\vibe-os.exe" "$installDir\vibe-os.exe"
Copy-Item -Force "$repo\target\release\vibe-watchdog.exe" "$installDir\vibe-watchdog.exe"
Copy-Item -Force "$repo\scripts\restore-windows.ps1" "$baseDir\restore-windows.ps1"

$wsh = New-Object -ComObject WScript.Shell

# Main VibeOS shortcut (full OS mode with UAC prompt, V:\ 50 GB mount, Explorer off + watchdog)
$scMain = $wsh.CreateShortcut((Join-Path $desktop "VibeOS.lnk"))
$scMain.TargetPath = "$installDir\vibe-os.exe"
$scMain.WorkingDirectory = $installDir
$scMain.Description = "VibeOS — minimal Rust vibecoding OS shell (50 GB V:\ disk, Windows optimizer)"
$scMain.Save()

# Safe preview shortcut (no Explorer shutdown, no UAC)
$scSafe = $wsh.CreateShortcut((Join-Path $desktop "VibeOS (Safe Mode).lnk"))
$scSafe.TargetPath = "$installDir\vibe-os.exe"
$scSafe.Arguments = "--safe"
$scSafe.WorkingDirectory = $installDir
$scSafe.Description = "VibeOS without stopping explorer.exe"
$scSafe.Save()

Write-Host "Installed to $installDir and created Desktop shortcuts." -ForegroundColor Green
