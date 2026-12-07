; Instalador de Opensourcemusic para Windows (Inno Setup 6).
; Se instala solo para el usuario actual: no pide permisos de administrador.
; Compilar: iscc /DVersion=0.1.0 windows\installer.iss

#ifndef Version
  #define Version "0.1.0"
#endif

[Setup]
AppId={{6F1C2B9E-7A31-4C1E-9D5B-0C8E5A3F2D17}
AppName=Opensourcemusic
AppVersion={#Version}
AppPublisher=Opensourcemusic
AppPublisherURL=https://github.com/Ritzy0891/Opensourcemusic
DefaultDirName={localappdata}\Programs\Opensourcemusic
DefaultGroupName=Opensourcemusic
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Opensourcemusic-{#Version}-Windows-instalador
SetupIconFile=opensourcemusic.ico
UninstallDisplayIcon={app}\bin\opensourcemusic.exe
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\dist\Opensourcemusic\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Opensourcemusic"; Filename: "{app}\bin\opensourcemusic.exe"; WorkingDir: "{app}\bin"
Name: "{autodesktop}\Opensourcemusic"; Filename: "{app}\bin\opensourcemusic.exe"; WorkingDir: "{app}\bin"; Tasks: desktopicon

[Run]
Filename: "{app}\bin\opensourcemusic.exe"; Description: "{cm:LaunchProgram,Opensourcemusic}"; Flags: nowait postinstall skipifsilent
