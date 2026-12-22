[Setup]
AppName=Lupard
AppVersion=0.1.0
AppPublisher=AsterLywin
DefaultDirName={autopf}\Lupard
DisableProgramGroupPage=yes
OutputBaseFilename=Lupard-Setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
UninstallDisplayIcon={app}\Lupard.exe

[Files]
Source: "..\dist\Lupard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\lupard-service.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\WinDivert.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\WinDivert64.sys"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Lupard"; Filename: "{app}\Lupard.exe"
Name: "{autodesktop}\Lupard"; Filename: "{app}\Lupard.exe"

[Run]
Filename: "{app}\lupard-service.exe"; Parameters: "--install"; Flags: runhidden waituntilterminated
Filename: "{app}\Lupard.exe"; Description: "Launch Lupard"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\lupard-service.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveLupardService"
