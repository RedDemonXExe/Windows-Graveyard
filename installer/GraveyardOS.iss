; Windows GraveyardOS 0.1.0
#define AppName "Windows GraveyardOS"
#define AppVersion "0.1.0"

[Setup]
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={autopf}\GraveyardOS
DefaultGroupName=Windows GraveyardOS
OutputDir=..\dist
OutputBaseFilename=GraveyardOS-Setup
Compression=lzma2/ultra64
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayName=System5050 - Restore Windows Explorer

[Files]
Source: "..\dist\graveyard-stage\graveyard-shell.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\graveyard-stage\graveyard-fs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\graveyard-stage\graveyard-term.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\graveyard-stage\system5050.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\GraveyardOS Shell"; Filename: "{app}\graveyard-shell.exe"
Name: "{group}\Graveyard Term"; Filename: "{app}\graveyard-term.exe"
Name: "{group}\System5050 (Restore Windows)"; Filename: "{app}\system5050.exe"; Parameters: "--restore"
Name: "{commondesktop}\GraveyardOS Shell"; Filename: "{app}\graveyard-shell.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut for GraveyardOS Shell"; GroupDescription: "Additional shortcuts:"

[UninstallRun]
Filename: "{app}\system5050.exe"; Parameters: "--restore"; Flags: runhidden waituntilterminated
