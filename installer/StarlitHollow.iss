; Setup .exe installer (Inno Setup 6). Built by build-installers.ps1,
; which passes /DVersion=... /DExePath=... /DIconPath=... /DOutDir=...

[Setup]
AppId={{15C64622-1617-472C-AFBD-EA766EE66F0C}
AppName=Starlit Hollow
AppVersion={#Version}
AppVerName=Starlit Hollow {#Version} (beta - unreleased)
AppPublisher=Starlit Hollow
DefaultDirName={autopf}\Starlit Hollow
DefaultGroupName=Starlit Hollow
DisableProgramGroupPage=yes
OutputDir={#OutDir}
OutputBaseFilename=StarlitHollow-Setup-{#Version}
SetupIconFile={#IconPath}
UninstallDisplayIcon={app}\starlit-hollow.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; lets the player choose "just for me" (no admin rights) or everyone
PrivilegesRequiredOverridesAllowed=dialog
; a newer version installs straight over the old one: same folder, same
; "just for me" / "everyone" choice, and a running game is closed first
UsePreviousAppDir=yes
UsePreviousPrivileges=yes
UsePreviousTasks=yes
CloseApplications=force

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "starlit-hollow.exe"; Flags: ignoreversion
Source: "{#IconPath}"; DestDir: "{app}"; DestName: "starlit-hollow.ico"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Starlit Hollow"; Filename: "{app}\starlit-hollow.exe"; WorkingDir: "{app}"; IconFilename: "{app}\starlit-hollow.ico"
Name: "{autodesktop}\Starlit Hollow"; Filename: "{app}\starlit-hollow.exe"; WorkingDir: "{app}"; IconFilename: "{app}\starlit-hollow.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\starlit-hollow.exe"; Description: "Play Starlit Hollow now"; Flags: nowait postinstall skipifsilent
; after an in-game update (a silent install) the game starts again by itself
Filename: "{app}\starlit-hollow.exe"; Flags: nowait runasoriginaluser; Check: WizardSilent
