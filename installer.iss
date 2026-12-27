; Build: cargo build --release, then: iscc installer.iss
#define Exe "target\release\asrock-rgb.exe"

[Setup]
AppId={{6C0B1B0E-6E0C-4B0B-9C57-3C1C6B3C7A52}
AppName=ASRock RGB
AppMutex=ASRockRgbRunning
AppVersion={#GetVersionNumbersString(Exe)}
DefaultDirName={autopf}\ASRock RGB
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardStyle=modern dynamic
MinVersion=10.0
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\asrock-rgb.exe
OutputDir=dist
OutputBaseFilename=ASRock-RGB-Setup

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; Versions 1.2 and 1.3 kept their live effects here.
Root: HKCU; Subkey: "Software\ASRock RGB"; ValueType: none; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "ASRock RGB"; ValueType: none; Flags: uninsdeletevalue

[Icons]
Name: "{autoprograms}\ASRock RGB"; Filename: "{app}\asrock-rgb.exe"
Name: "{autodesktop}\ASRock RGB"; Filename: "{app}\asrock-rgb.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\asrock-rgb.exe"; Description: "Open ASRock RGB"; Flags: nowait postinstall skipifsilent
