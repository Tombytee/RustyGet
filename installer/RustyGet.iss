#ifndef AppVersion
  #define AppVersion "1.0.1"
#endif

[Setup]
AppId={{B8E71F6A-3D2C-4E91-9A54-71B0E42C1F09}
AppName=RustyGet
AppVersion={#AppVersion}
AppVerName=RustyGet v{#AppVersion}
AppPublisher=Tombytee
AppPublisherURL=https://github.com/Tombytee/RustyGet
AppSupportURL=https://github.com/Tombytee/RustyGet/issues
AppUpdatesURL=https://github.com/Tombytee/RustyGet/releases
DefaultDirName={autopf}\RustyGet
DefaultGroupName=RustyGet
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=RustyGet-Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\RustyGet.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\RustyGet.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\RustyGet"; Filename: "{app}\RustyGet.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\RustyGet"; Filename: "{app}\RustyGet.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\RustyGet"; ValueType: string; ValueName: "InstallMode"; ValueData: "Setup"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\RustyGet"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"

[Run]
Filename: "{app}\RustyGet.exe"; Description: "{cm:LaunchProgram,RustyGet}"; Parameters: "{code:GetLaunchParams}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\RustyGet.exe"; Parameters: "{code:GetLaunchParams}"; Flags: nowait skipifnotsilent; Check: ShouldRelaunchSilent

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    SaveStringToFile(ExpandConstant('{app}\install_mode.txt'), 'setup', False);
  end;
end;

function GetPostUpdateVersion: String;
var
  I: Integer;
  Param: String;
begin
  Result := '';
  for I := 1 to ParamCount do
  begin
    Param := ParamStr(I);
    if Pos('/POSTUPDATE=', UpperCase(Param)) = 1 then
    begin
      Result := Copy(Param, 13, Length(Param));
      Exit;
    end;
  end;
end;

function ShouldRelaunchSilent: Boolean;
begin
  Result := GetPostUpdateVersion <> '';
end;

function GetLaunchParams(Value: String): String;
var
  Ver: String;
begin
  Ver := GetPostUpdateVersion;
  if Ver <> '' then
    Result := '--post-update ' + Ver
  else
    Result := '';
end;
