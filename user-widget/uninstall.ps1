# PC Monitor: desinstalação
# Remove a tarefa de inicialização, o app em C:\Program Files\PcMonitor e as configurações.
# O driver PawnIO não é removido (outros programas podem usá-lo); para remover:
#   winget uninstall --id namazso.PawnIO

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Start-Process powershell.exe -Verb RunAs -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`""
    exit
}

Get-Process PcMonitor -ErrorAction SilentlyContinue | Stop-Process -Force
Unregister-ScheduledTask -TaskName 'PcMonitor' -Confirm:$false -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500
Remove-Item (Join-Path $env:ProgramFiles 'PcMonitor') -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $env:APPDATA 'PcMonitor') -Recurse -Force -ErrorAction SilentlyContinue

Write-Host 'PC Monitor removido.' -ForegroundColor Green
Read-Host 'Enter para fechar'
