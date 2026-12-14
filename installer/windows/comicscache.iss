; Inno Setup script for the ComicsCache Windows installer.
; GitHub Actions builds it (.github/workflows/windows-installer.yml); to build it yourself on Windows:
;   cargo build --release
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=0.1.0 installer\windows\comicscache.iss
; The setup .exe lands in target\installer\.
;
; The program is one self-contained .exe (themes and translations are built in), so that is
; all this installs. The library, settings, database and thumbnails live in %APPDATA%\ComicsCache, which
; neither installing, upgrading nor uninstalling touches.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\comicscache.exe"
#endif

#define AppName "ComicsCache"
#define AppExe "comicscache.exe"

[Setup]
; Keep this AppId the same in every release so new versions upgrade the old install instead of adding a second one.
AppId={{97AAF446-86BB-4FBC-8BC4-52EC303D6BF5}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=ComicsCache
AppPublisherURL=https://github.com/jm8515/ComicsCache
AppSupportURL=https://github.com/jm8515/ComicsCache/issues
AppUpdatesURL=https://github.com/jm8515/ComicsCache/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
; Installs for the current user without an admin prompt by default; the first page offers "all users" too.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\target\installer
OutputBaseFilename=ComicsCache-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
; Closes a running ComicsCache (it asks first) so the .exe can be replaced or removed.
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\NOTICE"; DestDir: "{app}"; DestName: "NOTICE.txt"; Flags: ignoreversion
Source: "..\..\assets\FONT-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Registry]
; ComicsCache adds this itself when "Start when I sign in" is on (Settings, Interface); uninstalling removes it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "{#AppName}"; Flags: uninsdeletevalue dontcreatekey

[Code]
// A ComicsCache hidden in the tray has no window for "close applications" to close, so ask it to quit
// first. The new .exe is used for that: older versions don't know --quit and would open a window.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  try
    ExtractTemporaryFile('{#AppExe}');
    Exec(ExpandConstant('{tmp}\{#AppExe}'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  except
    // Not fatal: "close applications" below still closes a ComicsCache whose window is open.
  end;
  Result := '';
end;

function InitializeUninstall(): Boolean;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{app}\{#AppExe}'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := True;
end;
