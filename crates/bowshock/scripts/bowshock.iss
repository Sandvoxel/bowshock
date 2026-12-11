; Inno Setup script for the Windows installer: `iscc /DVersion=<version> /DSourceExe=<path to bowshock.exe> crates\bowshock\scripts\bowshock.iss`
; writes target\dist\Bowshock-<version>-windows-x64-setup.exe. Per-user install by default (no administrator prompt); a Start Menu entry,
; an optional desktop icon, .bowshock / .bowasm opened by Bowshock, and an uninstaller. Unsigned until the release is signed.

#ifndef Version
  #error Pass /DVersion=<version>
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to bowshock.exe>
#endif

[Setup]
AppId={{6B0E4E2A-5C1F-4E7B-9C3A-2F8D1B6A9E41}
AppName=Bowshock
AppVersion={#Version}
AppPublisher=Bowshock
DefaultDirName={autopf}\Bowshock
DefaultGroupName=Bowshock
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\..\target\dist
OutputBaseFilename=Bowshock-{#Version}-windows-x64-setup
SetupIconFile=..\assets\icons\bowshock.ico
UninstallDisplayIcon={app}\bowshock.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
LicenseFile=..\..\..\LICENSE-MIT

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "bowshock.exe"; Flags: ignoreversion
Source: "..\..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Bowshock"; Filename: "{app}\bowshock.exe"
Name: "{group}\Uninstall Bowshock"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Bowshock"; Filename: "{app}\bowshock.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.bowshock"; ValueType: string; ValueName: ""; ValueData: "Bowshock.Rocket"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Bowshock.Rocket"; ValueType: string; ValueName: ""; ValueData: "Bowshock rocket"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Bowshock.Rocket\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\bowshock.exe,0"
Root: HKA; Subkey: "Software\Classes\Bowshock.Rocket\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bowshock.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.bowasm"; ValueType: string; ValueName: ""; ValueData: "Bowshock.Assembly"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Bowshock.Assembly"; ValueType: string; ValueName: ""; ValueData: "Bowshock assembly"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Bowshock.Assembly\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\bowshock.exe,0"
Root: HKA; Subkey: "Software\Classes\Bowshock.Assembly\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bowshock.exe"" ""%1"""

[Run]
Filename: "{app}\bowshock.exe"; Description: "{cm:LaunchProgram,Bowshock}"; Flags: nowait postinstall skipifsilent
