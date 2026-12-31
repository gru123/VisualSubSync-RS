[Setup]
AppId=VisualSubSyncRS
AppName=VisualSubSync RS
AppVersion={#BuildVersion}
AppPublisher=gru123
DefaultDirName={localappdata}\Programs\VisualSubSync RS
PrivilegesRequired=lowest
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

[Icons]
Name: "{userprograms}\VisualSubSync RS"; Filename: "{app}\vss-dark.exe"; WorkingDir: "{app}"
