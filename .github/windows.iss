[Setup]
AppId=VisualSubSyncRS
AppName=VisualSubSync RS
AppVersion={#BuildVersion}
AppPublisher=gru123
DefaultDirName={localappdata}\Programs\VisualSubSync RS
PrivilegesRequired=lowest
ChangesAssociations=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\resources\vss.ico
OutputDir=..\out
OutputBaseFilename=VisualSubSync-RS-windows-x64-setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\vss-dark.exe
CloseApplications=yes

[Files]
Source: "..\package\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[INI]
Filename: "{app}\VisualSubSyncRS.install"; Section: "Setup"; Key: "Installed"; String: "1"

[UninstallDelete]
Type: files; Name: "{app}\VisualSubSyncRS.install"

[Icons]
Name: "{userprograms}\VisualSubSync RS"; Filename: "{app}\vss-dark.exe"; WorkingDir: "{app}"

[Registry]
Root: HKCU; Subkey: "Software\Classes\.vssprj\OpenWithProgids"; ValueType: string; ValueName: "VisualSubSyncRS.Project"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\VisualSubSyncRS.Project"; ValueType: string; ValueData: "VisualSubSync RS Project"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\VisualSubSyncRS.Project\DefaultIcon"; ValueType: string; ValueData: """{app}\vss-dark.exe"",0"
Root: HKCU; Subkey: "Software\Classes\VisualSubSyncRS.Project\shell\open\command"; ValueType: string; ValueData: """{app}\vss-dark.exe"" ""%1"""
