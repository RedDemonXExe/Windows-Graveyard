; Inno Setup installer for StorageAI
#define MyAppName "StorageAI"
#define MyAppVersion "1.0"
#define MyAppExeName "StorageAI.exe"

[Setup]
AppId={{D52ECA8B-5AF7-4F56-A5D2-3B19BCF0A5EC}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
DefaultDirName={autopf}\Breakfast Studio\StorageAI
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=dist_setup
OutputBaseFilename=StorageAISetup
Compression=lzma
SolidCompression=yes
PrivilegesRequired=lowest

[Files]
Source: "publish\StorageAI.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Breakfast Studio\StorageAI"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\StorageAI"; Filename: "{app}\{#MyAppExeName}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch StorageAI"; Flags: nowait postinstall skipifsilent
