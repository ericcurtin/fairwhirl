; SPDX-License-Identifier: Apache-2.0
; The Windows installer, for Inno Setup 6. `cargo xtask package windows-x86_64` fills in Version, Arch, From and Icon.
; Players and records are in %APPDATA%\Fairwhirl. Nothing here touches them.
[Setup]
AppId={{6F0B8C0E-3B0B-4B7E-9C55-FA1C3A2D9E17}
AppName=Fairwhirl
AppVersion={#Version}
AppVerName=Fairwhirl {#Version}
VersionInfoVersion={#Version}
AppPublisher=Fairwhirl project
AppPublisherURL=https://github.com/ericcurtin/fairwhirl
PrivilegesRequired=lowest
DefaultDirName={autopf}\Fairwhirl
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed={#Arch}
ArchitecturesInstallIn64BitMode={#Arch}
MinVersion=10.0
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\fairwhirl.exe
CloseApplications=yes

[InstallDelete]
Type: filesandordirs; Name: "{app}\assets"
Type: filesandordirs; Name: "{app}\v*"

; An update puts new versions into folders of their own, see crates/update.
[UninstallDelete]
Type: filesandordirs; Name: "{app}\assets"
Type: filesandordirs; Name: "{app}\v*"
Type: files; Name: "{app}\fairwhirl.exe"

[Files]
Source: "{#From}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Fairwhirl"; Filename: "{app}\fairwhirl.exe"

[Run]
Filename: "{app}\fairwhirl.exe"; Description: "Start Fairwhirl"; Flags: nowait postinstall skipifsilent
