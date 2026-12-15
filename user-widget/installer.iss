; PC Monitor: instalador (Inno Setup 6).
; Não compile direto: rode build-installer.ps1, que gera dist\app\PcMonitor.exe e baixa o PawnIO antes.

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{21B3ABA4-18F5-462A-B85F-9D3F1552A3F6}
AppName=PC Monitor
AppVersion={#AppVersion}
AppVerName=PC Monitor {#AppVersion}
DefaultDirName={autopf}\PcMonitor
DisableProgramGroupPage=yes
OutputDir=dist
OutputBaseFilename=PcMonitor-Setup-{#AppVersion}
SetupIconFile=app.ico
UninstallDisplayIcon={app}\PcMonitor.exe
UninstallDisplayName=PC Monitor
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; O app é fechado em PrepareToInstall, então não precisa do aviso de "fechar aplicativos".
CloseApplications=no
; As configurações ficam no AppData de quem instalou; o desinstalador apaga essa pasta.
UsedUserAreasWarning=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "startup"; Description: "Iniciar com o Windows (como admin, sem aviso do UAC)"
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; Flags: unchecked

[Files]
Source: "dist\app\PcMonitor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "dist\PawnIO_setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: PawnIONeeded

[Icons]
Name: "{autoprograms}\PC Monitor"; Filename: "{app}\PcMonitor.exe"
Name: "{autodesktop}\PC Monitor"; Filename: "{app}\PcMonitor.exe"; Tasks: desktopicon

[Run]
; Driver de kernel que permite ler a temperatura da CPU.
Filename: "{tmp}\PawnIO_setup.exe"; Parameters: "-install -silent"; StatusMsg: "Instalando o driver PawnIO..."; Flags: waituntilterminated; Check: PawnIONeeded
; Tarefa de inicialização: a mesma que o menu do app liga e desliga.
Filename: "{app}\PcMonitor.exe"; Parameters: "--startup on"; StatusMsg: "Configurando a inicialização..."; Flags: runhidden waituntilterminated; Tasks: startup
Filename: "{app}\PcMonitor.exe"; Parameters: "--startup off"; Flags: runhidden waituntilterminated; Tasks: not startup
Filename: "{app}\PcMonitor.exe"; Description: "Abrir o PC Monitor agora"; Flags: postinstall nowait skipifsilent runascurrentuser

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM PcMonitor.exe"; Flags: runhidden; RunOnceId: "KillApp"
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /TN PcMonitor /F"; Flags: runhidden; RunOnceId: "DeleteTask"

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\PcMonitor"

[Code]
function PawnIONeeded: Boolean;
begin
  Result := not RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\PawnIO');
end;

// Fecha o app aberto (numa atualização) para poder substituir o .exe.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM PcMonitor.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500);
  Result := '';
end;
