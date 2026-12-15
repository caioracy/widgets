# PC Monitor: gera o instalador dist\PcMonitor-Setup-<versão>.exe para mandar para outras pessoas.
#  1. Compila o app self-contained (com o .NET embutido: quem instala não precisa de nada)
#  2. Baixa o instalador do driver PawnIO (uma vez; confere o SHA-256)
#  3. Compila installer.iss com o Inno Setup
#
# Precisa do Inno Setup 6:  winget install --id JRSoftware.InnoSetup -e --scope user
# Uso: powershell -ExecutionPolicy Bypass -File build-installer.ps1

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$pawnUrl  = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe'
$pawnHash = '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032'

$version = ([xml](Get-Content PcMonitor.csproj)).Project.PropertyGroup.Version | Where-Object { $_ } | Select-Object -First 1

$iscc = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 não encontrado. Instale com: winget install --id JRSoftware.InnoSetup -e --scope user' }

# 1. App
Write-Host "Compilando PC Monitor $version..." -ForegroundColor Cyan
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true `
    -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=none -o dist\app
if ($LASTEXITCODE) { throw 'dotnet publish falhou.' }

# 2. PawnIO
$pawn = 'dist\PawnIO_setup.exe'
if (-not (Test-Path $pawn) -or (Get-FileHash $pawn -Algorithm SHA256).Hash -ne $pawnHash) {
    Write-Host 'Baixando o PawnIO...' -ForegroundColor Cyan
    Invoke-WebRequest $pawnUrl -OutFile $pawn -UseBasicParsing
    if ((Get-FileHash $pawn -Algorithm SHA256).Hash -ne $pawnHash) {
        Remove-Item $pawn
        throw 'O SHA-256 do PawnIO_setup.exe não bate com o esperado.'
    }
}

# 3. Instalador
Write-Host 'Gerando o instalador...' -ForegroundColor Cyan
& $iscc /Q "/DAppVersion=$version" installer.iss
if ($LASTEXITCODE) { throw 'O Inno Setup falhou.' }

$out = Join-Path $PSScriptRoot "dist\PcMonitor-Setup-$version.exe"
Write-Host ''
Write-Host "Pronto: $out ($([math]::Round((Get-Item $out).Length / 1MB, 1)) MB)" -ForegroundColor Green
