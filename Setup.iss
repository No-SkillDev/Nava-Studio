[Setup]
AppId=NavaStudio07
AppName=Nava Studio 0.7
AppVersion=0.7.0
AppVerName=Nava Studio 0.7.0
VersionInfoVersion=0.7.0.0
DefaultDirName={localappdata}\Programs\Nava Studio 0.7
DefaultGroupName=Nava Studio 0.7
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
UninstallDisplayIcon={app}\Nava.exe
SetupIconFile=assets\Nava.ico
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
#ifdef SmokeTest
Uninstallable=no
CreateUninstallRegKey=no
OutputDir=..\..\work
OutputBaseFilename=Smoke07Stable
#else
OutputDir=..
OutputBaseFilename=Nava-0.7-Setup
#endif

[Files]
Source: "Nava.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "obs-ffmpeg-mux.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "obs-nvenc-test.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "obs-amf-test.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "runtime\*"; DestDir: "{app}\runtime"; Flags: ignoreversion recursesubdirs
Source: "assets\*.bmp"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs
Source: "fonts\*"; DestDir: "{app}\fonts"; Flags: ignoreversion recursesubdirs
Source: "licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs
Source: "verification\*"; DestDir: "{app}\verification"; Flags: ignoreversion recursesubdirs
Source: "*.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Nava Studio 0.7"; Filename: "{app}\Nava.exe"; WorkingDir: "{app}"
