# PC Monitor: instalação
#  1. Instala o driver PawnIO (necessário para ler a temperatura da CPU)
#  2. Copia o PcMonitor.exe para C:\Program Files\PcMonitor
#  3. Cria a tarefa "PcMonitor" que abre o app como admin ao entrar no Windows (sem aviso do UAC)
#  4. Inicia o app
#
# Uso: botão direito > "Executar com o PowerShell" (pede permissão de admin uma vez)
#      ou: powershell -ExecutionPolicy Bypass -File install.ps1 [-SkipPawnIO]

param([switch]$SkipPawnIO)

$ErrorActionPreference = 'Stop'

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"")
    if ($SkipPawnIO) { $argList += '-SkipPawnIO' }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $argList
    exit
}

$source = Join-Path $PSScriptRoot 'publish\PcMonitor.exe'
$dir = Join-Path $env:ProgramFiles 'PcMonitor'
$exe = Join-Path $dir 'PcMonitor.exe'
$user = "$env:USERDOMAIN\$env:USERNAME"

try {
    if (-not (Test-Path $source)) { throw "Não achei $source. Rode o build antes (veja o README)." }

    # 1. PawnIO
    if (-not $SkipPawnIO) {
        if (Get-CimInstance Win32_SystemDriver -Filter "Name='PawnIO'") {
            Write-Host 'PawnIO já instalado.' -ForegroundColor DarkGray
        } else {
            Write-Host 'Instalando o driver PawnIO...' -ForegroundColor Cyan
            winget install --id namazso.PawnIO -e --silent --accept-package-agreements --accept-source-agreements
        }
    }

    # 2. Copiar o app (fecha a instância aberta, se houver)
    Get-Process PcMonitor -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item $source $exe -Force
    Write-Host "App copiado para $dir" -ForegroundColor Cyan

    # 3. Tarefa de inicialização (admin, sem UAC)
    $action    = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $dir
    $trigger   = New-ScheduledTaskTrigger -AtLogOn -User $user
    $trigger.Delay = 'PT5S'
    $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
    $settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
                    -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
    Register-ScheduledTask -TaskName 'PcMonitor' -Action $action -Trigger $trigger -Principal $principal `
        -Settings $settings -Description 'PC Monitor: monitor de CPU, GPU, RAM e temperaturas na bandeja.' -Force | Out-Null
    Write-Host 'Tarefa de inicialização criada.' -ForegroundColor Cyan

    # 4. Iniciar
    Start-ScheduledTask -TaskName 'PcMonitor'
    Write-Host ''
    Write-Host 'Pronto! O PC Monitor está na bandeja (perto do relógio).' -ForegroundColor Green
    Write-Host 'Se o ícone ficar escondido, arraste-o da setinha ^ para a barra de tarefas.'
}
catch {
    Write-Host "Erro: $_" -ForegroundColor Red
}
Read-Host 'Enter para fechar'
