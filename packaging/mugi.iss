[Setup]
AppId=Mugi.Browser
AppName=Mugi
AppPublisher=WEP-56
AppPublisherURL=https://github.com/WEP-56/Mugi
AppVersion={#AppVersion}
VersionInfoVersion={#BaseVersion}.0
DefaultDirName={localappdata}\Programs\Mugi
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\mugi.exe
SetupIconFile=..\icon.ico
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "..\target\release\mugi.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\gumi\LICENSE-PawCursor"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\LICENSE-OpenArc.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\LICENSE-Quiet.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\Quiet-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\LICENSE-ternlet.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\browsers\NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Mugi"; Filename: "{app}\mugi.exe"; AppUserModelID: "Mugi.Browser"
Name: "{autodesktop}\Mugi"; Filename: "{app}\mugi.exe"; AppUserModelID: "Mugi.Browser"; Tasks: desktopicon

[Run]
Filename: "{app}\mugi.exe"; Description: "{cm:LaunchProgram,Mugi}"; Flags: postinstall nowait skipifsilent

[Code]
function HasWebView2(Root: Integer): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root,
    'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ExitCode: Integer;
begin
  Result := '';
  if HasWebView2(HKLM32) or HasWebView2(HKCU) then Exit;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'),
      '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, ExitCode)
      or not (HasWebView2(HKLM32) or HasWebView2(HKCU)) then
    Result := 'Mugi requires Microsoft Edge WebView2 Runtime. Check your internet connection or install the runtime and retry.';
end;

// Registration is opt-in from Mugi. Leave other copies and Windows UserChoice alone.
procedure RemoveNoteExtension(Ext: String);
begin
  RegDeleteValue(HKCU, 'Software\Classes\.' + Ext + '\OpenWithProgids', 'Mugi.Markdown');
  RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\SystemFileAssociations\.' + Ext + '\shell\MugiNote');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if Step <> usUninstall then Exit;
  if RegQueryStringValue(HKCU, 'Software\Classes\Mugi.Markdown\shell\open\command', '', Command)
    and (CompareText(Command, ExpandConstant('"{app}\mugi.exe" --note "%1"')) = 0) then
  begin
    RemoveNoteExtension('md');
    RemoveNoteExtension('markdown');
    RemoveNoteExtension('mdown');
    RemoveNoteExtension('mdx');
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'Mugi.Markdown');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Mugi\Notebook\Capabilities');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\Mugi.Markdown');
  end;
  if RegQueryStringValue(HKCU, 'Software\Classes\Mugi.BrowserURL\shell\open\command', '', Command)
    and (CompareText(Command, ExpandConstant('"{app}\mugi.exe" "%1"')) = 0) then
  begin
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'Mugi');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Clients\StartMenuInternet\Mugi');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\Mugi.BrowserURL');
  end;
end;
