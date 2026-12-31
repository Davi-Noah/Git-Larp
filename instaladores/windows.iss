; Instalador do Windows, feito com o Inno Setup 6:
;   iscc /DVersao=0.1.0 /DPrograma=caminho\git-larp.exe instaladores\windows.iss

#ifndef Versao
  #error Informe a versão com /DVersao
#endif
#ifndef Programa
  #define Programa "..\target\release\git-larp.exe"
#endif

[Setup]
AppId={{7C1B0F0E-6D8B-4C55-9E0B-3F1E5A6C9D21}
AppName=Git Larp
AppVersion={#Versao}
AppPublisher=Davi Noah
AppPublisherURL=https://github.com/Davi-Noah/Git-Larp
; Só para a pessoa atual, sem pedir senha de administrador.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Git Larp
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\icones\git-larp.ico
UninstallDisplayIcon={app}\git-larp.exe
UninstallDisplayName=Git Larp
OutputDir=..\dist
OutputBaseFilename=Git-Larp-{#Versao}-Instalador
; O app em segundo plano é encerrado abaixo, sem perguntar.
CloseApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "{#Programa}"; DestDir: "{app}"; DestName: "git-larp.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\fontes\OFL.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Git Larp"; Filename: "{app}\git-larp.exe"
Name: "{autodesktop}\Git Larp"; Filename: "{app}\git-larp.exe"; Tasks: desktopicon

[Registry]
; Quem cria é o app, quando a pessoa pede para abrir junto com o computador.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Git Larp"; ValueType: none; Flags: uninsdeletevalue

[Run]
Filename: "{app}\git-larp.exe"; Description: "{cm:LaunchProgram,Git Larp}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM git-larp.exe"; Flags: runhidden; RunOnceId: "Encerrar"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Codigo: Integer;
begin
  { Em uma atualização, o executável antigo pode estar aberto na bandeja. }
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM git-larp.exe', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
  Result := '';
end;
