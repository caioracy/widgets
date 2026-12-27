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
; O app é fechado (e a versão anterior, removida) em PrepareToInstall, então não precisa do aviso de "fechar aplicativos".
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

// Desinstalador da versão já instalada ('' se não houver). A chave usa o mesmo AppId do [Setup].
function PreviousUninstaller: String;
begin
  Result := '';
  RegQueryStringValue(HKA, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' +
    '{#StringChange(SetupSetting("AppId"), "{{", "{")}_is1', 'UninstallString', Result);
  Result := RemoveQuotes(Result);
end;

// Roda o desinstalador da versão anterior em silêncio e espera ele terminar.
// Ele apaga as configurações do usuário, então elas são guardadas antes e devolvidas depois.
function UninstallPrevious(Uninstaller: String): Boolean;
var
  Code, I: Integer;
  Settings, Backup: String;
  HasSettings: Boolean;
begin
  Settings := ExpandConstant('{userappdata}\PcMonitor\settings.json');
  Backup := ExpandConstant('{tmp}\settings.json');
  HasSettings := FileExists(Settings);
  if HasSettings and not CopyFile(Settings, Backup, False) then
  begin
    Log('Não foi possível guardar as configurações.');
    Result := False;
    Exit;
  end;

  Code := -1;
  Result := Exec(Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code)
    and (Code = 0);

  // O desinstalador continua numa cópia temporária: só acabou quando o arquivo original some.
  I := 0;
  while Result and FileExists(Uninstaller) and (I < 60) do
  begin
    Sleep(500);
    I := I + 1;
  end;
  Result := Result and not FileExists(Uninstaller);
  Log(Format('Desinstalação da versão anterior: código %d, ok %d', [Code, Ord(Result)]));

  if HasSettings then
  begin
    ForceDirectories(ExtractFileDir(Settings));
    if not CopyFile(Backup, Settings, False) then
      Log('Não foi possível devolver as configurações.');
  end;
end;

// Antes de instalar: fecha o app e remove a versão anterior, para ficar só uma no computador.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Uninstaller, OldExe: String;
begin
  Result := '';
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM PcMonitor.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500);

  // 1. Versão instalada por este instalador.
  Uninstaller := PreviousUninstaller;
  if (Uninstaller <> '') and FileExists(Uninstaller) then
    if not UninstallPrevious(Uninstaller) then
    begin
      Result := 'Não foi possível desinstalar a versão anterior do PC Monitor. ' +
        'Remova-a em Configurações > Aplicativos instalados e rode este instalador de novo.';
      Exit;
    end;

  // 2. Versão copiada pelo install.ps1, que não tem desinstalador.
  OldExe := ExpandConstant('{autopf}\PcMonitor\PcMonitor.exe');
  if FileExists(OldExe) then
  begin
    Log('Removendo a versão instalada pelo install.ps1.');
    Exec(ExpandConstant('{sys}\schtasks.exe'), '/Delete /TN PcMonitor /F', '', SW_HIDE, ewWaitUntilTerminated, Code);
    if not DeleteFile(OldExe) then
    begin
      Result := 'Não foi possível remover a versão anterior do PC Monitor em ' + OldExe + '. ' +
        'Feche o app e rode este instalador de novo.';
      Exit;
    end;
    RemoveDir(ExtractFileDir(OldExe));
  end;
end;
