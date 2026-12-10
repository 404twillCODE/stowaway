; Inno Setup script. Build: ISCC /DAppVersion=0.1.0 installer\stowaway.iss
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{6E1C1B52-7A3F-4C5B-9D1E-5F0B2C7A9E41}
AppName=Stowaway
AppVersion={#AppVersion}
AppPublisher=404twillCODE
AppPublisherURL=https://github.com/404twillCODE/stowaway
DefaultDirName={autopf}\Stowaway
DefaultGroupName=Stowaway
DisableProgramGroupPage=yes
OutputDir=Output
OutputBaseFilename=Stowaway-{#AppVersion}-setup-x64
SetupIconFile=..\assets\stowaway.ico
UninstallDisplayIcon={app}\stowaway.exe
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
WizardStyle=modern
LicenseFile=..\LICENSE

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "startup"; Description: "Start Stowaway with Windows"; Flags: unchecked

[Files]
Source: "..\target\release\stowaway.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Stowaway"; Filename: "{app}\stowaway.exe"
Name: "{autodesktop}\Stowaway"; Filename: "{app}\stowaway.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Stowaway"; ValueData: """{app}\stowaway.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\stowaway.exe"; Description: "Launch Stowaway"; Flags: nowait postinstall skipifsilent

; User data (library database, artwork) lives in %APPDATA%\Stowaway and is deliberately left in place on uninstall.
