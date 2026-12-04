# VibeOS Emergency Windows Restore Script
# Запустите этот скрипт с правами администратора, если explorer.exe или службы не вернулись автоматически.
$ErrorActionPreference = "SilentlyContinue"

Write-Host "[VibeOS Restore] Restoring AutoRestartShell..." -ForegroundColor Cyan
Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "AutoRestartShell" -Value 1 -Type DWord

$statePaths = @(
    "$env:LOCALAPPDATA\VibeOS\restore_state.json",
    "$env:USERPROFILE\VibeOS\restore_state.json"
)
Get-ChildItem "C:\Users\*\AppData\Local\VibeOS\restore_state.json" -ErrorAction SilentlyContinue | ForEach-Object {
    $statePaths += $_.FullName
}

$servicesToStart = @("WSearch", "SysMain", "Spooler", "DiagTrack", "MapsBroker", "TabletInputService", "WerSvc")
foreach ($sp in ($statePaths | Select-Object -Unique)) {
    if (Test-Path $sp) {
        try {
            $state = Get-Content $sp -Raw | ConvertFrom-Json
            if ($state.stopped_services) {
                $servicesToStart = $state.stopped_services
            }
            Write-Host "[VibeOS Restore] Loaded restore state from $sp" -ForegroundColor Green
            break
        } catch {}
    }
}

foreach ($svc in $servicesToStart) {
    Write-Host "[VibeOS Restore] Starting service $svc..."
    Start-Service -Name $svc -ErrorAction SilentlyContinue
}

if (-not (Get-Process -Name "explorer" -ErrorAction SilentlyContinue)) {
    Write-Host "[VibeOS Restore] Starting non-elevated explorer.exe..." -ForegroundColor Green
    $task = "VibeOS_RestoreExplorer"
    schtasks /Create /TN $task /TR "C:\Windows\explorer.exe" /SC ONLOGON /RL LIMITED /F | Out-Null
    schtasks /Run /TN $task | Out-Null
    $ok = $false
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep -Milliseconds 200
        if (Get-Process -Name "explorer" -ErrorAction SilentlyContinue) { $ok = $true; break }
    }
    schtasks /Delete /TN $task /F | Out-Null
    if (-not $ok) {
        Start-Process "C:\Windows\explorer.exe"
    }
}

Write-Host "[VibeOS Restore] Done." -ForegroundColor Green
