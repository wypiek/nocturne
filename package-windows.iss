#ifndef AppVersion
  #error Please run package-windows.ps1
#endif

[Setup]
AppId=Nocturne.Wypiek.MusicPlayer
AppName=Nocturne
AppVersion={#AppVersion}
AppPublisher=wypiek
AppPublisherURL=https://github.com/wypiek/nocturne
DefaultDirName={localappdata}\Programs\Nocturne
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
SetupIconFile=assets\nocturne.ico
UninstallDisplayIcon={app}\Nocturne.exe
OutputDir=target\release
OutputBaseFilename=Nocturne-{#AppVersion}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\nocturne.exe"; DestDir: "{app}"; DestName: "Nocturne.exe"; Flags: ignoreversion
Source: "assets\*-OFL.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Nocturne"; Filename: "{app}\Nocturne.exe"
Name: "{autodesktop}\Nocturne"; Filename: "{app}\Nocturne.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Nocturne.exe"; Description: "Launch Nocturne"; Flags: nowait postinstall skipifsilent
