; Build the app first (cargo build --release), then run: ISCC installer\spoke.iss
; The installer is written to target\installer\SpokeSetup.exe

#define AppExe "..\target\release\spoke.exe"
#define AppVersion GetVersionNumbersString(AppExe)

[Setup]
AppId={{6E0B7C1D-3B0E-4E57-9C0B-5A3C8E2F7A41}
AppName=Spoke
AppVersion={#AppVersion}
AppPublisher=Spoke
DefaultDirName={localappdata}\Spoke
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\spoke.ico
UninstallDisplayIcon={app}\spoke.exe
WizardStyle=modern
CloseApplications=no
; Makes Windows reload its saved icons, so shortcuts show a changed icon straight away.
ChangesAssociations=yes
OutputDir=..\target\installer
OutputBaseFilename=SpokeSetup

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Spoke"; Filename: "{app}\spoke.exe"
Name: "{autodesktop}\Spoke"; Filename: "{app}\spoke.exe"; Tasks: desktopicon

[Registry]
; Spoke adds this value itself when "launch on startup" is on.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Spoke"; ValueType: none; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\spoke.exe"; Description: "Start Spoke"; Flags: nowait postinstall skipifsilent

[Code]
const
  WM_COMMAND = $0111;
  QuitCommand = 1005;
  ControllerTitle = 'SpokeOverlayClass';

// Asks every running copy to quit, as "Quit Spoke" in the tray menu does. Windows does not allow
// the program to be replaced while a copy is open.
function CloseRunningCopies(): Boolean;
var
  Attempt: Integer;
  Controller: HWND;
begin
  for Attempt := 1 to 40 do
  begin
    Controller := FindWindowByWindowName(ControllerTitle);
    if Controller = 0 then
    begin
      Sleep(500);
      Result := True;
      Exit;
    end;
    PostMessage(Controller, WM_COMMAND, QuitCommand, 0);
    Sleep(250);
  end;
  Result := False;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if not CloseRunningCopies() then
    Result := 'Spoke is still running. Quit it from its icon near the clock, then try again.';
end;

function InitializeUninstall(): Boolean;
begin
  Result := CloseRunningCopies();
  if not Result then
    MsgBox('Spoke is still running. Quit it from its icon near the clock, then try again.', mbError, MB_OK);
end;
