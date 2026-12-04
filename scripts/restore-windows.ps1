# VibeOS Emergency Windows Restore Script
# Запустите этот скрипт с правами администратора, если explorer.exe или службы не вернулись автоматически.
$ErrorActionPreference = "SilentlyContinue"

Write-Host "[VibeOS Restore] Restoring AutoRestartShell..." -ForegroundColor Cyan
Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "AutoRestartShell" -Value 1 -Type DWord

$statePaths = @(
    "$env:LOCALAPPDATA\VibeOS\restore_state.json",
    "$env:USERPROFILE\VibeOS\restore_state.json"
)

$servicesToStart = @("WSearch", "SysMain", "Spooler", "Themes", "TabletInputService")
foreach ($sp in $statePaths) {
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
    Write-Host "[VibeOS Restore] Starting explorer.exe..." -ForegroundColor Green
    Start-Process "explorer.exe"
}

Write-Host "[VibeOS Restore] Done." -ForegroundColor Green
